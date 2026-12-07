//! CPU Wave64 reference interpreter for the decoded SR programs. Executes one workgroup (one logical wave of
//! up to 64 lanes) in lockstep; it is the specification the SPIR-V lowering is checked against.
use super::cpu::Cpu;
use super::decode::{Enc, Inst, Program, Src, src9};
use super::isa::{VOp, vop_fields};
use super::plan::{Origin, Plan, SampSrc, Site, smem_dwords, smem_fields};
use super::sem::{self, SIn, ValuIn};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Meta {
    pub workgroup: [u32; 3],
    pub wave32: bool,
    pub lds_dwords: u32,
    pub user_dwords: u32,
    pub wg_id: [bool; 3],
    pub id_components: u8,
    /// Fixture knob: the lowered module also dumps its final SGPR/VGPR state into a `DEBUG` buffer.
    pub debug_dump: bool,
    /// Fixture knob: stop (and dump) at the first instruction with `pc >= stop_pc`.
    pub stop_pc: u32,
    /// Pixel-shader program run as a compute pixel pass: v2/v3 receive the pixel centre (POS_X/POS_Y float inputs).
    pub pixel: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Image {
    /// 0 1D, 1 2D, 2 3D, 4 1D array, 5 2D array.
    pub dim: u8,
    /// width, height, depth-or-layers
    pub size: [u32; 3],
    pub texels: Vec<[u32; 4]>,
}

#[derive(Clone, Debug, Default)]
pub struct Env {
    pub user: Vec<u32>,
    pub regions: BTreeMap<String, Vec<u32>>,
    pub bufs: BTreeMap<String, Vec<u32>>,
    pub strides: BTreeMap<String, u32>,
    pub imgs: BTreeMap<String, Image>,
    pub samplers: BTreeMap<String, [u32; 4]>,
    /// Number of instructions retired (all lanes counted once).
    pub retired: u64,
    /// Fixture knob: treat every sampler as nearest-filtered (exact comparison against a GPU with point samplers).
    pub point_sampling: bool,
    /// Final (SGPR, VGPR) state of the last interpreted group when `Meta::debug_dump` is set.
    pub dump: Option<(Vec<u32>, Vec<[u32; 64]>)>,
    /// Block-entry sequence (block indices) of the last interpreted group when `Meta::debug_dump` is set.
    pub trace: Vec<u32>,
    /// Dispatch initiator 0x20 (USE_THREAD_DIMENSIONS): the dispatch counts are threads; lanes whose global thread id
    /// is at or beyond this limit start with EXEC off. `None` = group counts (all lanes run).
    pub thread_limits: Option<[u32; 3]>,
}

/// Sampler state decoded from the four S# dwords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamplerState {
    pub clamp: [u8; 3],
    pub mag_linear: bool,
    pub min_linear: bool,
    pub mip_linear: bool,
    pub min_lod: u32,
    pub max_lod: u32,
}

pub fn sampler_state(w: [u32; 4]) -> SamplerState {
    SamplerState {
        clamp: [(w[0] & 7) as u8, ((w[0] >> 3) & 7) as u8, ((w[0] >> 6) & 7) as u8],
        min_lod: w[1] & 0xfff,
        max_lod: (w[1] >> 12) & 0xfff,
        mag_linear: (w[2] >> 20) & 3 != 0,
        min_linear: (w[2] >> 22) & 3 != 0,
        mip_linear: (w[2] >> 26) & 3 == 2,
    }
}

pub fn dim_coords(dim: u8) -> usize {
    match dim {
        0 => 1,
        1 | 4 => 2,
        2 | 5 => 3,
        _ => 0,
    }
}

pub fn origin_key(plan: &Plan, o: Origin, dyn_idx: &BTreeMap<u32, u32>) -> String {
    let mut k = plan.origin_path(o);
    if let Some(l) = o.dyn_load {
        k = format!("{}#{}", k.trim_end_matches("[]"), dyn_idx.get(&l).copied().unwrap_or(0));
    }
    k
}

struct Wave<'a> {
    plan: &'a Plan,
    meta: &'a Meta,
    n: usize,
    s: [u32; 128],
    v: Vec<[u32; 64]>,
    scc: u32,
    lds: Vec<u32>,
    dyn_idx: BTreeMap<u32, u32>,
}

impl Wave<'_> {
    fn exec(&self) -> [u32; 2] {
        [self.s[126], self.s[127]]
    }
    fn lane_active(&self, l: usize) -> bool {
        let e = self.s[126 + (l >> 5)];
        (e >> (l & 31)) & 1 == 1
    }
    fn sget(&self, src: Src) -> u32 {
        match src {
            Src::S(r) => self.s[r as usize],
            Src::K(lo, _) => lo,
            Src::Scc => self.scc,
            Src::Vccz => u32::from(self.mask_zero(106)),
            Src::Execz => u32::from(self.mask_zero(126)),
            Src::Null | Src::V(_) => 0,
        }
    }
    fn shi(&self, src: Src) -> u32 {
        match src {
            Src::S(r) => self.s[(r as usize + 1).min(127)],
            Src::K(_, hi) => hi,
            _ => 0,
        }
    }
    fn mask_zero(&self, base: usize) -> bool {
        if self.meta.wave32 { self.s[base] == 0 } else { self.s[base] | self.s[base + 1] == 0 }
    }
    fn vsrc(&self, l: usize, src: Src) -> u32 {
        match src {
            Src::V(r) => self.v.get(r as usize).map_or(0, |x| x[l]),
            o => self.sget(o),
        }
    }
    fn set_v(&mut self, l: usize, r: u32, x: u32) {
        let r = r as usize;
        while self.v.len() <= r {
            self.v.push([0; 64]);
        }
        self.v[r][l] = x;
    }
    fn mask_bit(&self, base: usize, l: usize) -> u32 {
        (self.s[base + (l >> 5)] >> (l & 31)) & 1
    }
    fn write_mask(&mut self, base: usize, bits: [u32; 2]) {
        self.s[base] = bits[0];
        if !self.meta.wave32 {
            self.s[base + 1] = bits[1];
        }
    }
}

fn is_float_dst(name: &str) -> bool {
    (name.ends_with("_f32") && !name.starts_with("v_cvt_u32") && !name.starts_with("v_cvt_i32") && !name.starts_with("v_cvt_flr"))
        || name.starts_with("v_cube")
}

fn fmods(x: u32, m: &VOp, k: usize) -> u32 {
    let mut x = x;
    if (m.abs >> k) & 1 == 1 {
        x &= 0x7fff_ffff;
    }
    if (m.neg >> k) & 1 == 1 {
        x ^= 0x8000_0000;
    }
    x
}

pub fn run(prog: &Program, plan: &Plan, meta: &Meta, env: &mut Env, group: [u32; 3]) -> Result<()> {
    let n = (meta.workgroup[0] * meta.workgroup[1] * meta.workgroup[2]) as usize;
    ensure!((1..=64).contains(&n), "workgroup larger than one logical wave");
    ensure!(meta.lds_dwords <= 16384, "lds");
    let mut w = Wave {
        plan,
        meta,
        n,
        s: [0; 128],
        v: vec![[0u32; 64]; 4],
        scc: 0,
        lds: vec![0; meta.lds_dwords as usize + 1],
        dyn_idx: BTreeMap::new(),
    };
    for (k, x) in env.user.iter().enumerate().take(meta.user_dwords as usize) {
        w.s[k] = *x;
    }
    let mut sp = meta.user_dwords as usize;
    for (k, on) in meta.wg_id.iter().enumerate() {
        if *on {
            w.s[sp] = group[k];
            sp += 1;
        }
    }
    let wx = meta.workgroup[0] as usize;
    let wy = meta.workgroup[1] as usize;
    for l in 0..n {
        let (x, y, z) = (l % wx, (l / wx) % wy, l / (wx * wy));
        if meta.pixel {
            w.set_v(l, 2, ((group[0] as f32) * wx as f32 + x as f32 + 0.5).to_bits());
            w.set_v(l, 3, ((group[1] as f32) * wy as f32 + y as f32 + 0.5).to_bits());
            continue;
        }
        w.v[0][l] = x as u32;
        if meta.id_components >= 2 {
            w.v[1][l] = y as u32;
        }
        if meta.id_components >= 3 {
            w.v[2][l] = z as u32;
        }
    }
    w.s[126] = if n >= 32 { u32::MAX } else { (1u32 << n) - 1 };
    w.s[127] = if n >= 64 { u32::MAX } else if n > 32 { (1u32 << (n - 32)) - 1 } else { 0 };
    if meta.wave32 {
        w.s[127] = 0;
    }
    if let Some(lim) = env.thread_limits {
        let mut ex = [0u32; 2];
        for l in 0..n {
            let (x, y, z) = (l % wx, (l / wx) % wy, l / (wx * wy));
            let g = [group[0] as u64 * wx as u64 + x as u64, group[1] as u64 * wy as u64 + y as u64, group[2] as u64 * meta.workgroup[2] as u64 + z as u64];
            if (0..3).all(|k| g[k] < u64::from(lim[k])) {
                ex[l >> 5] |= 1 << (l & 31);
            }
        }
        w.s[126] = ex[0];
        w.s[127] = if meta.wave32 { 0 } else { ex[1] };
    }
    let mut idx = 0usize;
    let mut budget = 20_000_000u64;
    loop {
        ensure!(budget > 0, "instruction budget exhausted");
        budget -= 1;
        let i = *prog.ins.get(idx).context("pc left the program")?;
        if i.pc >= meta.stop_pc {
            if meta.debug_dump {
                env.dump = Some((w.s.to_vec(), w.v.clone()));
            }
            return Ok(());
        }
        env.retired += 1;
        if meta.debug_dump {
            if let Some(b) = plan.blocks.iter().position(|b| b.first == idx) {
                env.trace.push(b as u32);
            }
        }
        match step(&mut w, env, idx, &i)? {
            Flow::Next => idx += 1,
            Flow::Jump(pc) => idx = prog.index_of(pc).context("bad branch target")?,
            Flow::End => {
                if meta.debug_dump {
                    env.dump = Some((w.s.to_vec(), w.v.clone()));
                }
                return Ok(());
            }
        }
    }
}

enum Flow {
    Next,
    Jump(u32),
    End,
}

fn cond(c: bool, i: &Inst) -> Flow {
    if c { Flow::Jump(i.branch_target()) } else { Flow::Next }
}

fn step(w: &mut Wave, env: &mut Env, idx: usize, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    match i.enc {
        Enc::EXP => Ok(Flow::Next), // the accepted NULL export has no effect
        Enc::FLAT => flat(w, env, idx, i),
        Enc::SOPP => Ok(match i.name {
            "s_endpgm" | "s_trap" => Flow::End,
            "s_branch" => Flow::Jump(i.branch_target()),
            "s_cbranch_scc0" => cond(w.scc == 0, i),
            "s_cbranch_scc1" => cond(w.scc != 0, i),
            "s_cbranch_vccz" => cond(w.mask_zero(106), i),
            "s_cbranch_vccnz" => cond(!w.mask_zero(106), i),
            "s_cbranch_execz" => cond(w.mask_zero(126), i),
            "s_cbranch_execnz" => cond(!w.mask_zero(126), i),
            _ => Flow::Next,
        }),
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => {
            let (a, b): (Src, Src) = match i.enc {
                Enc::SOP1 => (src9(wd & 0xff, i.lit())?, Src::K(0, 0)),
                Enc::SOP2 | Enc::SOPC => (src9(wd & 0xff, i.lit())?, src9((wd >> 8) & 0xff, i.lit())?),
                _ => {
                    let imm = i.simm16() as u16 as i16 as i32 as u32;
                    let k = Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 });
                    if i.name == "s_movk_i32" { (k, Src::K(0, 0)) } else { (Src::S((wd >> 16) & 0x7f), k) }
                }
            };
            if let Some(c) = sem::scmp(&mut Cpu, i.name, w.sget(a), w.sget(b))? {
                w.scc = c;
                return Ok(Flow::Next);
            }
            let d = ((wd >> 16) & 0x7f) as usize;
            let sin = SIn {
                a: [w.sget(a), w.shi(a)],
                b: [w.sget(b), w.shi(b)],
                scc: w.scc,
                old: [w.s[d], w.s[(d + 1).min(127)]],
                exec: w.exec(),
            };
            let out = sem::salu(&mut Cpu, i.name, sin)?.with_context(|| format!("unsupported scalar op {}", i.name))?;
            if out.dwords >= 1 {
                w.s[d] = out.d[0];
            }
            if out.dwords == 2 {
                w.s[d + 1] = out.d[1];
            }
            if let Some(e) = out.exec {
                w.s[126] = e[0];
                w.s[127] = if w.meta.wave32 { 0 } else { e[1] };
            }
            if let Some(c) = out.scc {
                w.scc = c;
            }
            Ok(Flow::Next)
        }
        Enc::SMEM => smem(w, env, idx, i),
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => valu(w, i),
        Enc::MUBUF => mubuf(w, env, idx, i),
        Enc::MIMG => mimg(w, env, idx, i),
        Enc::DS => ds(w, i),
        _ => bail!("unsupported {}", i.name),
    }
}

fn smem(w: &mut Wave, env: &mut Env, idx: usize, i: &Inst) -> Result<Flow> {
    let (_, sd, _, soff) = smem_fields(i);
    let n = smem_dwords(i.name).context("smem")? as usize;
    let Site::SLoad { region, byte, soffset, .. } = w.plan.sites[idx] else { bail!("no site for {}", i.name) };
    let dynv = if soffset.is_some() { w.s[soff as usize] } else { 0 };
    if soffset.is_some() {
        w.dyn_idx.insert(idx as u32, dynv / (n as u32 * 4));
    }
    let path = w.plan.path(region);
    let base = byte.wrapping_add(dynv);
    for k in 0..n {
        let wi = (base / 4) as usize + k;
        w.s[sd as usize + k] = env.regions.get(&path).and_then(|r| r.get(wi)).copied().unwrap_or(0);
    }
    Ok(Flow::Next)
}

fn valu(w: &mut Wave, i: &Inst) -> Result<Flow> {
    let m = vop_fields(i)?;
    let name = i.name;
    let nl = w.n;
    let float_out = is_float_dst(name);
    if name == "v_readfirstlane_b32" {
        let first = (0..nl).find(|&l| w.lane_active(l)).unwrap_or(0);
        let val = w.vsrc(first, m.src[0]);
        w.s[m.dst as usize] = val;
        return Ok(Flow::Next);
    }
    if name == "v_readlane_b32" {
        let lane = (w.sget(m.src[1]) & 63) as usize;
        let val = w.vsrc(lane, m.src[0]);
        w.s[m.dst as usize] = val;
        return Ok(Flow::Next);
    }
    if name == "v_writelane_b32" {
        let lane = (w.sget(m.src[1]) & 63) as usize;
        let val = w.sget(m.src[0]);
        w.set_v(lane, m.dst, val);
        return Ok(Flow::Next);
    }
    if name.starts_with("v_cmp") {
        let mut bits = [0u32; 2];
        for l in 0..nl {
            if !w.lane_active(l) {
                continue;
            }
            let (mut a, mut b) = (w.vsrc(l, m.src[0]), w.vsrc(l, m.src[1]));
            a = sem::sdwa_src(&mut Cpu, a, m.ssel[0], m.ssext[0]);
            b = sem::sdwa_src(&mut Cpu, b, m.ssel[1], m.ssext[1]);
            a = fmods(a, &m, 0);
            b = fmods(b, &m, 1);
            if sem::vcmp(&mut Cpu, name, a, b)? != 0 {
                bits[l >> 5] |= 1 << (l & 31);
            }
        }
        if name.starts_with("v_cmpx_") {
            w.s[126] = bits[0];
            w.s[127] = if w.meta.wave32 { 0 } else { bits[1] };
        } else {
            let base = m.sdst.unwrap_or(106) as usize;
            w.write_mask(base, bits);
        }
        return Ok(Flow::Next);
    }
    let maskbase = if i.enc == Enc::VOP3 {
        match m.src[2] {
            Src::S(r) => r as usize,
            _ => 106,
        }
    } else {
        106
    };
    let mut carry_out = [0u32; 2];
    let mut results: Vec<(usize, u32)> = vec![];
    for l in 0..nl {
        if !w.lane_active(l) {
            continue;
        }
        let mut s = [0u32; 3];
        for k in 0..3 {
            let mut x = w.vsrc(l, m.src[k]);
            if k < 2 {
                x = sem::sdwa_src(&mut Cpu, x, m.ssel[k], m.ssext[k]);
            }
            s[k] = if i.enc == Enc::VOP3P { x } else { fmods(x, &m, k) };
        }
        let old = w.v.get(m.dst as usize).map_or(0, |r| r[l]);
        let mut wen = true;
        let wave_lanes = if w.meta.wave32 { 32 } else { 64 };
        let exec = [w.s[126], w.s[127]];
        if let Some(d) = m.dpp {
            let x = sem::dpp_resolve(&mut Cpu, d.ctrl, d.bound_ctrl, d.fi, d.row_mask, d.bank_mask, l as u32, wave_lanes, exec)?;
            let raw = if x.valid != 0 { w.vsrc(x.src as usize, m.src[0]) } else { 0 };
            s[0] = fmods(raw, &m, 0);
            wen = x.wen != 0;
        }
        if name == "v_permlanex16_b32" {
            let o = i.w[0] >> 11;
            let x = sem::permlanex16_resolve(&mut Cpu, s[1], s[2], o & 1 == 1, (o >> 1) & 1 == 1, l as u32, exec);
            s[0] = if x.valid != 0 { w.vsrc(x.src as usize, m.src[0]) } else { 0 };
            wen = x.wen != 0;
        }
        let mut r = match name {
            "v_movrels_b32" => {
                let idx = w.s[124];
                if idx < super::isa::MOVREL_WINDOW {
                    match m.src[0] {
                        Src::V(r0) => w.v.get((r0 + idx) as usize).map_or(0, |x| x[l]),
                        _ => bail!("v_movrels_b32 source is not a VGPR"),
                    }
                } else {
                    0
                }
            }
            "v_permlanex16_b32" => s[0],
            "v_mad_mixlo_f16" | "v_mad_mixhi_f16" => {
                let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
                let (os, ohi) = (i.w[0] >> 11, ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2));
                let (ng, ab) = (i.w[1] >> 29, i.w[0] >> 8);
                sem::mad_mix(
                    &mut Cpu,
                    s,
                    [bit(os, 0), bit(os, 1), bit(os, 2)],
                    [bit(ohi, 0), bit(ohi, 1), bit(ohi, 2)],
                    [bit(ng, 0), bit(ng, 1), bit(ng, 2)],
                    [bit(ab, 0), bit(ab, 1), bit(ab, 2)],
                    m.clamp,
                    name == "v_mad_mixhi_f16",
                    old,
                )
            }
            "v_cndmask_b32" => {
                if w.mask_bit(maskbase, l) == 1 { s[1] } else { s[0] }
            }
            "v_subrev_co_ci_u32" => {
                let cin = u64::from(w.mask_bit(maskbase, l));
                if u64::from(s[1]) < u64::from(s[0]) + cin {
                    carry_out[l >> 5] |= 1 << (l & 31);
                }
                s[1].wrapping_sub(s[0]).wrapping_sub(cin as u32)
            }
            "v_addc_u32" => {
                let cin = u64::from(w.mask_bit(maskbase, l));
                let sum = u64::from(s[0]) + u64::from(s[1]) + cin;
                if (sum >> 32) & 1 == 1 {
                    carry_out[l >> 5] |= 1 << (l & 31);
                }
                sum as u32
            }
            "v_pk_add_f16" => {
                let opsel = i.w[0] >> 11;
                let opsel_hi = ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2);
                let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
                sem::pk_add_f16_sel(
                    &mut Cpu,
                    s[0],
                    s[1],
                    [bit(opsel, 0), bit(opsel, 1)],
                    [bit(opsel_hi, 0), bit(opsel_hi, 1)],
                    [bit(i.w[1] >> 29, 0), bit(i.w[1] >> 29, 1)],
                    [bit(i.w[0] >> 8, 0), bit(i.w[0] >> 8, 1)],
                )
            }
            _ => match sem::valu(&mut Cpu, name, ValuIn { s, old })? {
                Some(x) => x,
                None => bail!("unsupported VALU {name}"),
            },
        };
        if float_out {
            if m.omod != 0 {
                let f = f32::from_bits(r);
                r = (match m.omod {
                    1 => f * 2.0,
                    2 => f * 4.0,
                    _ => f * 0.5,
                })
                .to_bits();
            }
            if m.clamp {
                let f = f32::from_bits(r);
                r = (if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }).to_bits();
            }
        } else if name.starts_with("v_mad_mix") && m.omod == 0 {
        } else if name == "v_pk_add_f16" && m.omod == 0 {
            if m.clamp {
                r = sem::pk_clamp_f16(&mut Cpu, r);
            }
        } else if m.clamp || m.omod != 0 {
            bail!("clamp/omod on non-float op {name}");
        }
        r = sem::sdwa_dst(&mut Cpu, r, old, m.dsel, m.dunused);
        if wen {
            results.push((l, r));
        }
    }
    if name == "v_addc_u32" || name == "v_subrev_co_ci_u32" {
        w.write_mask(m.sdst.unwrap_or(106) as usize, carry_out);
    }
    for (l, r) in results {
        w.set_v(l, m.dst, r);
    }
    Ok(Flow::Next)
}

fn buf_key(w: &Wave, idx: usize) -> Result<String> {
    match w.plan.sites[idx] {
        Site::Buf { origin } => Ok(origin_key(w.plan, origin, &w.dyn_idx)),
        _ => bail!("no buffer site"),
    }
}

pub fn mubuf_dwords(name: &str) -> usize {
    match name {
        "buffer_load_format_x" | "buffer_store_format_x" | "buffer_load_dword" | "buffer_store_dword" | "buffer_atomic_add"
        | "buffer_load_ushort" => 1,
        "buffer_load_dwordx2" | "buffer_store_dwordx2" => 2,
        "buffer_load_dwordx3" | "buffer_store_dwordx3" | "buffer_load_format_xyz" => 3,
        _ => 4,
    }
}

fn mubuf(w: &mut Wave, env: &mut Env, idx: usize, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    let w1 = i.w[1];
    let (off, offen, idxen) = (wd & 0xfff, (wd >> 12) & 1 == 1, (wd >> 13) & 1 == 1);
    let glc = (wd >> 14) & 1 == 1;
    let (vaddr, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
    let soffset = {
        let s = src9((w1 >> 24) & 0xff, None)?;
        w.sget(s)
    };
    let key = buf_key(w, idx)?;
    let stride = env.strides.get(&key).copied().unwrap_or(0);
    let name = i.name;
    let nd = mubuf_dwords(name);
    let store = name.contains("store");
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let mut r = vaddr as usize;
        let index = if idxen {
            let x = w.v[r][l];
            r += 1;
            x
        } else {
            0
        };
        let voff = if offen { w.v[r][l] } else { 0 };
        let addr = u64::from(index) * u64::from(stride) + u64::from(voff) + u64::from(off) + u64::from(soffset);
        let word = (addr / 4) as usize;
        let buf = env.bufs.entry(key.clone()).or_default();
        // A whole access outside the buffer is dropped (stores/atomics) or reads zero (loads), like the hardware range
        // check; buffers never grow.
        let inside = word + nd.max(1) <= buf.len();
        if name == "buffer_load_ushort" {
            let x = if inside { buf[word] } else { 0 };
            let v = if addr & 2 == 0 { x & 0xffff } else { x >> 16 };
            w.set_v(l, vdata, v);
        } else if name == "buffer_atomic_add" {
            if inside {
                let old = buf[word];
                buf[word] = old.wrapping_add(w.v[vdata as usize][l]);
                if glc {
                    w.set_v(l, vdata, old);
                }
            } else if glc {
                w.set_v(l, vdata, 0);
            }
        } else if store {
            if inside {
                for k in 0..nd {
                    buf[word + k] = w.vsrc(l, Src::V(vdata + k as u32));
                }
            }
        } else {
            for k in 0..nd {
                let x = if inside { buf[word + k] } else { 0 };
                w.set_v(l, vdata + k as u32, x);
            }
        }
    }
    Ok(Flow::Next)
}

fn flat(w: &mut Wave, env: &mut Env, idx: usize, i: &Inst) -> Result<Flow> {
    let Site::Flat { region } = w.plan.sites[idx] else { bail!("no flat site") };
    let (vaddr, vdst) = (i.w[1] & 0xff, (i.w[1] >> 24) & 0xff);
    let n = super::plan::flat_dwords(i.name);
    let off = i64::from(super::plan::flat_offset(i));
    let path = w.plan.path(region);
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let a = w.v.get(vaddr as usize).map_or(0, |x| x[l]);
        let byte = i64::from(a) + off;
        let data = env.regions.get(&path);
        let words: Vec<u32> = (0..n)
            .map(|k| {
                if byte < 0 {
                    return 0;
                }
                let wi = (byte as usize) / 4 + k;
                let inside = (byte as usize) / 4 + n <= data.map_or(0, |d| d.len());
                if inside { data.unwrap()[wi] } else { 0 }
            })
            .collect();
        for (k, x) in words.into_iter().enumerate() {
            w.set_v(l, vdst + k as u32, x);
        }
    }
    Ok(Flow::Next)
}

fn ds(w: &mut Wave, i: &Inst) -> Result<Flow> {
    let (o0, o1) = (i.w[0] & 0xff, (i.w[0] >> 8) & 0xff);
    let off16 = i.w[0] & 0xffff;
    let (addr, d0, d1, vdst) = (i.w[1] & 0xff, (i.w[1] >> 8) & 0xff, (i.w[1] >> 16) & 0xff, (i.w[1] >> 24) & 0xff);
    ensure!((i.w[0] >> 17) & 1 == 0, "GDS access in {}", i.name);
    let name = i.name;
    let nlds = w.lds.len();
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let a = w.vsrc(l, Src::V(addr));
        // Out-of-range LDS accesses: reads return 0, writes and atomics are dropped (each dword independently).
        let at = |b: u32| -> Option<usize> {
            let x = (b / 4) as usize;
            (x < nlds).then_some(x)
        };
        match name {
            "ds_read_b32" => {
                let x = at(a.wrapping_add(off16)).map_or(0, |p| w.lds[p]);
                w.set_v(l, vdst, x);
            }
            "ds_read2_b32" => {
                let x = at(a.wrapping_add(o0 * 4)).map_or(0, |p| w.lds[p]);
                let y = at(a.wrapping_add(o1 * 4)).map_or(0, |p| w.lds[p]);
                w.set_v(l, vdst, x);
                w.set_v(l, vdst + 1, y);
            }
            "ds_write_b32" => {
                if let Some(p) = at(a.wrapping_add(off16)) {
                    w.lds[p] = w.vsrc(l, Src::V(d0));
                }
            }
            "ds_write2_b32" => {
                if let Some(p) = at(a.wrapping_add(o0 * 4)) {
                    w.lds[p] = w.vsrc(l, Src::V(d0));
                }
                if let Some(q) = at(a.wrapping_add(o1 * 4)) {
                    w.lds[q] = w.vsrc(l, Src::V(d1));
                }
            }
            "ds_write_b64" => {
                let base = a.wrapping_add(off16);
                if let Some(p) = at(base) {
                    w.lds[p] = w.vsrc(l, Src::V(d0));
                }
                if let Some(q) = at(base.wrapping_add(4)) {
                    w.lds[q] = w.vsrc(l, Src::V(d0 + 1));
                }
            }
            "ds_add_u32" | "ds_add_rtn_u32" | "ds_or_b32" => {
                let rtn = name == "ds_add_rtn_u32";
                if let Some(p) = at(a.wrapping_add(off16)) {
                    let old = w.lds[p];
                    let v = w.vsrc(l, Src::V(d0));
                    w.lds[p] = if name == "ds_or_b32" { old | v } else { old.wrapping_add(v) };
                    if rtn {
                        w.set_v(l, vdst, old);
                    }
                } else if rtn {
                    w.set_v(l, vdst, 0);
                }
            }
            "ds_write_addtid_b32" => {
                if let Some(p) = at((w.s[124] & 0xffff).wrapping_add(off16).wrapping_add(l as u32 * 4)) {
                    w.lds[p] = w.vsrc(l, Src::V(d0));
                }
            }
            "ds_read_addtid_b32" => {
                let x = at((w.s[124] & 0xffff).wrapping_add(off16).wrapping_add(l as u32 * 4)).map_or(0, |p| w.lds[p]);
                w.set_v(l, vdst, x);
            }
            _ => bail!("DS {name}"),
        }
    }
    Ok(Flow::Next)
}

/// `image_load` semantics: a coordinate outside the image reads zero (the sampler address mode does not apply).
fn texel_exact(img: &Image, c: [i64; 3]) -> [u32; 4] {
    let (w, h, d) = (i64::from(img.size[0]), i64::from(img.size[1].max(1)), i64::from(img.size[2].max(1)));
    let inside = match img.dim {
        0 => c[0] >= 0 && c[0] < w,
        1 | 4 => c[0] >= 0 && c[0] < w && c[1] >= 0 && c[1] < h,
        _ => c[0] >= 0 && c[0] < w && c[1] >= 0 && c[1] < h && c[2] >= 0 && c[2] < d,
    };
    if inside { texel_at(img, c) } else { [0; 4] }
}

fn texel_at(img: &Image, c: [i64; 3]) -> [u32; 4] {
    let cl = |v: i64, n: u32| v.clamp(0, i64::from(n.max(1)) - 1) as usize;
    let x = cl(c[0], img.size[0]);
    let (w_, h_) = (img.size[0] as usize, img.size[1].max(1) as usize);
    let lin = match img.dim {
        0 => x,
        1 => cl(c[1], img.size[1]) * w_ + x,
        2 | 5 => (cl(c[2], img.size[2]) * h_ + cl(c[1], img.size[1])) * w_ + x,
        4 => cl(c[1], img.size[1]) * w_ + x,
        _ => 0,
    };
    img.texels.get(lin).copied().unwrap_or([0; 4])
}

fn mimg(w: &mut Wave, env: &mut Env, idx: usize, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    let w1 = i.w[1];
    ensure!((wd >> 17) & 1 == 0, "d16 image access");
    let dim = ((wd >> 3) & 7) as u8;
    ensure!(matches!(dim, 0 | 1 | 2 | 4 | 5), "unsupported image dim {dim}");
    let dmask = (wd >> 8) & 0xf;
    let (vaddr0, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
    let nsa = (wd >> 1) & 3;
    let mut av = [vaddr0, 0, 0, 0, 0];
    if nsa > 0 {
        for k in 0..4 {
            av[1 + k] = (i.w[2] >> (8 * k)) & 0xff;
        }
    }
    let Site::Img { origin, samp } = w.plan.sites[idx] else { bail!("no image site") };
    let key = origin_key(w.plan, origin, &w.dyn_idx);
    let name = i.name;
    let nc = dim_coords(dim);
    let glc = (wd >> 13) & 1 == 1;
    let img = env.imgs.get(&key).cloned().unwrap_or_default();
    let sampler = match samp {
        Some(SampSrc::Const(wds)) => Some(sampler_state(wds)),
        Some(SampSrc::Desc(o)) => env.samplers.get(&origin_key(w.plan, o, &w.dyn_idx)).map(|x| sampler_state(*x)),
        None => None,
    };
    let sampler = sampler.map(|mut s| {
        if env.point_sampling {
            s.mag_linear = false;
            s.min_linear = false;
        }
        s
    });
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let addr = |w: &Wave, k: usize| -> u32 {
            let r = if nsa > 0 { av[k.min(4)] } else { vaddr0 + k as u32 };
            w.v.get(r as usize).map_or(0, |x| x[l])
        };
        match name {
            "image_load" | "image_store" | "image_atomic_or" => {
                let mut c = [0i64; 3];
                for (k, cc) in c.iter_mut().enumerate().take(nc) {
                    *cc = i64::from(addr(w, k) as i32);
                }
                if name == "image_load" {
                    let t = texel_exact(&img, c);
                    let mut o = 0;
                    for comp in 0..4 {
                        if (dmask >> comp) & 1 == 1 {
                            w.set_v(l, vdata + o, t[comp]);
                            o += 1;
                        }
                    }
                } else {
                    let image = env.imgs.entry(key.clone()).or_default();
                    ensure!(image.size[0] > 0, "store to unbound image {key}");
                    let (iw, ih, id) = (i64::from(image.size[0]), i64::from(image.size[1].max(1)), i64::from(image.size[2].max(1)));
                    let in_range = match image.dim {
                        0 => c[0] >= 0 && c[0] < iw,
                        1 | 4 => c[0] >= 0 && c[0] < iw && c[1] >= 0 && c[1] < ih,
                        _ => c[0] >= 0 && c[0] < iw && c[1] >= 0 && c[1] < ih && c[2] >= 0 && c[2] < id,
                    };
                    if !in_range {
                        continue; // out-of-bounds writes are dropped
                    }
                    let lin = match image.dim {
                        0 => c[0],
                        1 | 4 => c[1] * iw + c[0],
                        _ => (c[2] * ih + c[1]) * iw + c[0],
                    } as usize;
                    if name == "image_store" {
                        let mut o = 0;
                        for comp in 0..4 {
                            if (dmask >> comp) & 1 == 1 {
                                image.texels[lin][comp] = w.v[(vdata + o) as usize][l];
                                o += 1;
                            }
                        }
                    } else {
                        let old = image.texels[lin][0];
                        image.texels[lin][0] = old | w.v[vdata as usize][l];
                        if glc {
                            w.set_v(l, vdata, old);
                        }
                    }
                }
            }
            "image_get_resinfo" => {
                let mut o = 0;
                let sz = [
                    img.size[0],
                    if matches!(img.dim, 1 | 2 | 5 | 4) { img.size[1] } else { 0 },
                    if img.dim == 2 { img.size[2] } else { 0 },
                    1,
                ];
                for comp in 0..4 {
                    if (dmask >> comp) & 1 == 1 {
                        w.set_v(l, vdata + o, sz[comp]);
                        o += 1;
                    }
                }
            }
            _ => {
                let sam = sampler.context("sampling instruction without a sampler")?;
                let cmp = name.contains("_c_");
                ensure!(!cmp, "depth-compare sampling is not implemented in the reference interpreter");
                ensure!(name != "image_sample" && name != "image_sample_l" || sam.min_lod == 0, "lod");
                let mut cs = [0f32; 3];
                for (j, cc) in cs.iter_mut().enumerate().take(nc.min(3)) {
                    *cc = f32::from_bits(addr(w, j));
                }
                let (iw, ih) = (img.size[0] as f32, img.size[1].max(1) as f32);
                if name.starts_with("image_gather4") {
                    let comp = dmask.trailing_zeros() as usize;
                    let (u, v) = (cs[0] * iw - 0.5, cs[1] * ih - 0.5);
                    let (x0, y0) = (u.floor() as i64, v.floor() as i64);
                    let ts = [
                        texel_at(&img, [x0, y0 + 1, 0]),
                        texel_at(&img, [x0 + 1, y0 + 1, 0]),
                        texel_at(&img, [x0 + 1, y0, 0]),
                        texel_at(&img, [x0, y0, 0]),
                    ];
                    for (j, t) in ts.iter().enumerate() {
                        w.set_v(l, vdata + j as u32, t[comp]);
                    }
                    continue;
                }
                ensure!(matches!(img.dim, 1), "sampling: only 2D images in the reference interpreter");
                let mut texel = [0f32; 4];
                if sam.mag_linear || sam.min_linear {
                    let (u, v) = (cs[0] * iw - 0.5, cs[1] * ih - 0.5);
                    let (x0, y0) = (u.floor(), v.floor());
                    let (fx, fy) = (u - x0, v - y0);
                    let (x0, y0) = (x0 as i64, y0 as i64);
                    let t = [
                        texel_at(&img, [x0, y0, 0]),
                        texel_at(&img, [x0 + 1, y0, 0]),
                        texel_at(&img, [x0, y0 + 1, 0]),
                        texel_at(&img, [x0 + 1, y0 + 1, 0]),
                    ];
                    let wt = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
                    for c in 0..4 {
                        for j in 0..4 {
                            texel[c] += f32::from_bits(t[j][c]) * wt[j];
                        }
                    }
                } else {
                    let t = texel_at(&img, [(cs[0] * iw).floor() as i64, (cs[1] * ih).floor() as i64, 0]);
                    for c in 0..4 {
                        texel[c] = f32::from_bits(t[c]);
                    }
                }
                let mut o = 0;
                for comp in 0..4 {
                    if (dmask >> comp) & 1 == 1 {
                        w.set_v(l, vdata + o, texel[comp].to_bits());
                        o += 1;
                    }
                }
            }
        }
    }
    Ok(Flow::Next)
}
