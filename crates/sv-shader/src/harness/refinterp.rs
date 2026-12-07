//! CPU Wave64 reference interpreter for decoded RDNA2 programs (any stage), generalised from the sv-rt
//! `startup_rt_sr_lower/interp.rs`. The ALU/VALU/DS/wave semantics are the same code paths the lowering uses
//! (`sem::*` over the `Cpu` backend); what changed is the memory model: the sv-rt version resolves every access
//! through an SR-specific `Plan`, this one is address based so it can run programs the SR planner cannot
//! (any V#/T# loaded at run time, 64-bit global/flat accesses, exports).
//!
//! Contract and limits:
//!  * one logical wave (`n <= 64` lanes) in lockstep with EXEC masks, scalar branches, SCC/VCC;
//!  * buffer/SMEM/flat memory is a `Mem` implementation; `SparseMem` returns a deterministic hash for unmapped
//!    dwords and counts them, so a smoke run is reproducible but its numbers only carry meaning where the
//!    caller mapped real data;
//!  * image instructions go to `Mem::image` (T#/S# words are passed through, texel filtering is NOT modelled
//!    here: x3 owns image semantics; `SparseMem` answers with synthetic texels and flags the run `synthetic_image`);
//!  * exports are recorded per lane in `Env::exports`; interpolation (`v_interp_*`) and LDS-param reads are
//!    refused as unsupported until x4 defines the PS input contract;
//!  * the instruction budget bounds loops; exhausting it is reported as `Outcome::Budget`, not as a pass.
use crate::cpu::Cpu;
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::isa::{VOp, vop_fields};
use crate::sem::{self, SIn, ValuIn};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;

/// Address-space model behind SMEM/MUBUF/FLAT/MIMG.
pub trait Mem {
    fn read32(&mut self, addr: u64) -> u32;
    fn write32(&mut self, addr: u64, v: u32);
    /// `op` is the image mnemonic. `t` = T# dwords, `s` = S# dwords, `coord` the packed integer/float address words.
    fn image(&mut self, op: &str, t: [u32; 8], s: Option<[u32; 4]>, coord: [u32; 4]) -> [u32; 4];
}

pub fn hash32(mut x: u64) -> u32 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
    x ^= x >> 33;
    x as u32
}

#[derive(Default, Clone, Debug)]
pub struct SparseMem {
    pub seed: u64,
    pub dwords: BTreeMap<u64, u32>,
    pub unmapped_reads: u64,
    pub writes: u64,
    pub synthetic_image: u64,
}

impl SparseMem {
    pub fn new(seed: u64) -> Self {
        SparseMem { seed, ..Default::default() }
    }
    pub fn map(&mut self, base: u64, data: &[u32]) {
        for (k, d) in data.iter().enumerate() {
            self.dwords.insert((base & !3) + 4 * k as u64, *d);
        }
    }
}

impl Mem for SparseMem {
    fn read32(&mut self, addr: u64) -> u32 {
        let a = addr & !3;
        match self.dwords.get(&a) {
            Some(v) => *v,
            None => {
                self.unmapped_reads += 1;
                hash32(a ^ self.seed)
            }
        }
    }
    fn write32(&mut self, addr: u64, v: u32) {
        self.writes += 1;
        self.dwords.insert(addr & !3, v);
    }
    fn image(&mut self, op: &str, t: [u32; 8], s: Option<[u32; 4]>, c: [u32; 4]) -> [u32; 4] {
        self.synthetic_image += 1;
        let mut h = self.seed ^ op.len() as u64;
        for x in t.iter().chain(s.iter().flatten()).chain(c.iter()) {
            h = h.rotate_left(7) ^ u64::from(*x);
        }
        [0, 1, 2, 3].map(|k| hash32(h ^ k) & 0x00ff_ffff | 0x3f00_0000)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    /// Active lanes at entry (1..=64).
    pub lanes: usize,
    pub wave32: bool,
    pub lds_dwords: u32,
    /// Initial SGPR values (register, value).
    pub sgprs: Vec<(u32, u32)>,
    /// Initial VGPR values: `vgprs[reg][lane]`.
    pub vgprs: Vec<Vec<u32>>,
    pub budget: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Export {
    pub lane: u8,
    pub target: u8,
    pub done: bool,
    pub vals: [u32; 4],
    pub en: u8,
}

#[derive(Default)]
pub struct Env {
    pub mem: SparseMem,
    pub exports: Vec<Export>,
    pub retired: u64,
    /// Mnemonics executed at least once (for opcode-coverage cross-checks against the static census).
    pub executed: BTreeMap<&'static str, u64>,
    pub dump: Option<(Vec<u32>, Vec<[u32; 64]>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ended,
    Budget,
}

struct Wave {
    meta: Meta,
    n: usize,
    s: [u32; 128],
    v: Vec<[u32; 64]>,
    scc: u32,
    lds: Vec<u32>,
}

impl Wave {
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
            if i.enc == Enc::VOP3 && sem::is_src16(name) {
                let bit = |f: u8, k: usize| (f >> k) & 1 == 1;
                a = sem::src16_mod(&mut Cpu, a, bit(m.opsel, 0), bit(m.abs, 0), bit(m.neg, 0));
                b = sem::src16_mod(&mut Cpu, b, bit(m.opsel, 1), bit(m.abs, 1), bit(m.neg, 1));
            } else {
                a = fmods(a, &m, 0);
                b = fmods(b, &m, 1);
            }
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
            s[k] = if i.enc == Enc::VOP3P {
                x
            } else if i.enc == Enc::VOP3 && sem::is_src16(name) {
                // r44 k1: op_sel source half and f16 abs/neg, as base_alu
                let bit = |f: u8| (f >> k) & 1 == 1;
                sem::src16_mod(&mut Cpu, x, bit(m.opsel), bit(m.abs), bit(m.neg))
            } else {
                fmods(x, &m, k)
            };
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
                if idx < crate::isa::MOVREL_WINDOW {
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
            n16 if crate::pk16::shift16_name(n16) => crate::pk16::shift16(&mut Cpu, n16, s[0], s[1]),
            pk if crate::pk16::handles(pk) => {
                let sel = if i.enc == Enc::VOP3P { crate::pk16::PkSel::from_words(i.w[0], i.w[1]) } else { crate::pk16::PkSel::identity() };
                let s3 = if pk == "v_pk_fmac_f16" { [s[0], s[1], old] } else { s };
                crate::pk16::eval(&mut Cpu, pk, s3, &sel)?.ok_or_else(|| anyhow::anyhow!("pk16 refused {pk}"))?
            }
            _ => match sem::valu(&mut Cpu, name, ValuIn { s, old })? {
                Some(x) => x,
                None => bail!("unsupported VALU {name}"),
            },
        };
        if crate::pk16::handles(name) {
            // clamp handled inside pk16::eval for VOP3P; VOP2 pk_fmac has none
        } else if (m.omod != 0 || m.clamp) && crate::pk16::f16_float_dst(name) {
            r = crate::pk16::f16_result_mod(&mut Cpu, r, m.omod, m.clamp);
        } else if float_out {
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
        if i.enc == Enc::VOP3 && m.opsel & 8 != 0 && sem::is_dst16(name) {
            r = sem::dst16_hi(&mut Cpu, r, old);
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

enum Flow {
    Next,
    Jump(u32),
    End,
}

fn cond(c: bool, i: &Inst) -> Flow {
    if c { Flow::Jump(i.branch_target()) } else { Flow::Next }
}

/// Run one wave to `s_endpgm` (or until the budget is spent).
pub fn run(prog: &Program, meta: &Meta, env: &mut Env) -> Result<Outcome> {
    let n = meta.lanes;
    ensure!((1..=64).contains(&n), "lane count {n} not in 1..=64");
    ensure!(meta.lds_dwords <= 16384, "lds too large");
    let mut w = Wave {
        meta: meta.clone(),
        n,
        s: [0; 128],
        v: vec![[0u32; 64]; 4],
        scc: 0,
        lds: vec![0; meta.lds_dwords as usize + 1],
    };
    for (r, x) in &meta.sgprs {
        ensure!((*r as usize) < 106, "initial SGPR {r} out of range");
        w.s[*r as usize] = *x;
    }
    for (r, lanes) in meta.vgprs.iter().enumerate() {
        for (l, x) in lanes.iter().enumerate().take(n) {
            w.set_v(l, r as u32, *x);
        }
    }
    w.s[126] = if n >= 32 { u32::MAX } else { (1u32 << n) - 1 };
    w.s[127] = if meta.wave32 { 0 } else if n >= 64 { u32::MAX } else if n > 32 { (1u32 << (n - 32)) - 1 } else { 0 };
    let mut idx = 0usize;
    let mut budget = if meta.budget == 0 { 1_000_000 } else { meta.budget };
    loop {
        if budget == 0 {
            env.dump = Some((w.s.to_vec(), w.v.clone()));
            return Ok(Outcome::Budget);
        }
        budget -= 1;
        let i = *prog.ins.get(idx).context("pc left the program")?;
        env.retired += 1;
        *env.executed.entry(i.name).or_default() += 1;
        match step(&mut w, env, &i)? {
            Flow::Next => idx += 1,
            Flow::Jump(pc) => idx = prog.index_of(pc).with_context(|| format!("bad branch target {pc:#x}"))?,
            Flow::End => {
                env.dump = Some((w.s.to_vec(), w.v.clone()));
                return Ok(Outcome::Ended);
            }
        }
    }
}

fn step(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    match i.enc {
        Enc::EXP => export(w, env, i),
        Enc::FLAT => flat(w, env, i),
        Enc::SOPP => Ok(match i.name {
            "s_endpgm" | "s_trap" => Flow::End,
            "s_branch" => Flow::Jump(i.branch_target()),
            "s_cbranch_scc0" => cond(w.scc == 0, i),
            "s_cbranch_scc1" => cond(w.scc != 0, i),
            "s_cbranch_vccz" => cond(w.mask_zero(106), i),
            "s_cbranch_vccnz" => cond(!w.mask_zero(106), i),
            "s_cbranch_execz" => cond(w.mask_zero(126), i),
            "s_cbranch_execnz" => cond(!w.mask_zero(126), i),
            // nop/waitcnt/prefetch/sendmsg/barrier: a single wave needs no ordering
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
        Enc::SMEM => smem(w, env, i),
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => valu(w, i),
        Enc::MUBUF => mubuf(w, env, i),
        Enc::MIMG => mimg(w, env, i),
        Enc::DS => ds(w, i),
        _ => bail!("unsupported {:?} {}", i.enc, i.name),
    }
}

fn smem_dwords(name: &str) -> Option<usize> {
    let t = name.strip_prefix("s_buffer_load_").or_else(|| name.strip_prefix("s_load_"))?;
    Some(match t {
        "dword" => 1,
        "dwordx2" => 2,
        "dwordx4" => 4,
        "dwordx8" => 8,
        "dwordx16" => 16,
        _ => return None,
    })
}

fn smem(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let n = smem_dwords(i.name).with_context(|| format!("unsupported SMEM {}", i.name))?;
    let sbase = ((i.w[0] & 0x3f) * 2) as usize;
    let sdata = ((i.w[0] >> 6) & 0x7f) as usize;
    let imm = (((i.w[1] & 0x1f_ffff) as i32) << 11 >> 11) as i64;
    let soff = (i.w[1] >> 25) & 0x7f;
    let so = if soff == 125 { 0 } else { u64::from(w.sget(src9(soff, None)?)) };
    let off = (imm as u64).wrapping_add(so);
    let buffer = i.name.starts_with("s_buffer");
    let (base, limit) = if buffer {
        let (w0, w1, w2) = (w.s[sbase], w.s[sbase + 1], w.s[sbase + 2]);
        (u64::from(w0) | (u64::from(w1 & 0xffff) << 32), Some(u64::from(w2)))
    } else {
        ((u64::from(w.s[sbase]) | (u64::from(w.s[sbase + 1]) << 32)) & 0xffff_ffff_ffff, None)
    };
    for k in 0..n {
        let o = off + 4 * k as u64;
        let x = if limit.is_some_and(|l| o + 4 > l) { 0 } else { env.mem.read32(base.wrapping_add(o)) };
        w.s[sdata + k] = x;
    }
    Ok(Flow::Next)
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

fn mubuf(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    let w1 = i.w[1];
    let (off, offen, idxen) = (wd & 0xfff, (wd >> 12) & 1 == 1, (wd >> 13) & 1 == 1);
    let glc = (wd >> 14) & 1 == 1;
    let (vaddr, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
    let srsrc = (((w1 >> 16) & 0x1f) * 4) as usize;
    let soffset = w.sget(src9((w1 >> 24) & 0xff, None)?);
    let (d0, d1, d2) = (w.s[srsrc], w.s[srsrc + 1], w.s[srsrc + 2]);
    let base = u64::from(d0) | (u64::from(d1 & 0xffff) << 32);
    let stride = u64::from((d1 >> 16) & 0x3fff);
    let range = if stride == 0 { u64::from(d2) } else { u64::from(d2) * stride };
    let name = i.name;
    ensure!(
        matches!(name, "buffer_load_format_x" | "buffer_load_format_xyz" | "buffer_store_format_x" | "buffer_load_dword" | "buffer_load_dwordx2" | "buffer_load_dwordx3" | "buffer_load_dwordx4" | "buffer_load_ushort" | "buffer_store_dword" | "buffer_store_dwordx2" | "buffer_store_dwordx3" | "buffer_store_dwordx4" | "buffer_atomic_add"),
        "unsupported MUBUF {name}"
    );
    let nd = mubuf_dwords(name);
    let store = name.contains("store");
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let mut r = vaddr as usize;
        let index = if idxen {
            let x = w.v.get(r).map_or(0, |a| a[l]);
            r += 1;
            x
        } else {
            0
        };
        let voff = if offen { w.v.get(r).map_or(0, |a| a[l]) } else { 0 };
        let rel = u64::from(index) * stride + u64::from(voff) + u64::from(off) + u64::from(soffset);
        // Whole access outside the descriptor range: loads read 0, stores/atomics are dropped (hardware range check).
        let inside = rel + 4 * nd.max(1) as u64 <= range || (name == "buffer_load_ushort" && rel + 2 <= range);
        let addr = base.wrapping_add(rel);
        if name == "buffer_load_ushort" {
            let x = if inside { env.mem.read32(addr) } else { 0 };
            w.set_v(l, vdata, if addr & 2 == 0 { x & 0xffff } else { x >> 16 });
        } else if name == "buffer_atomic_add" {
            if inside {
                let old = env.mem.read32(addr);
                env.mem.write32(addr, old.wrapping_add(w.v.get(vdata as usize).map_or(0, |a| a[l])));
                if glc {
                    w.set_v(l, vdata, old);
                }
            } else if glc {
                w.set_v(l, vdata, 0);
            }
        } else if store {
            if inside {
                for k in 0..nd {
                    let x = w.vsrc(l, Src::V(vdata + k as u32));
                    env.mem.write32(addr + 4 * k as u64, x);
                }
            }
        } else {
            for k in 0..nd {
                let x = if inside { env.mem.read32(addr + 4 * k as u64) } else { 0 };
                w.set_v(l, vdata + k as u32, x);
            }
        }
    }
    Ok(Flow::Next)
}

/// Flat/global loads and stores of 1..4 dwords. Segment 2 (global): 64-bit address from the `vaddr` pair, or
/// `saddr` + 32-bit `vaddr` when `saddr != 0x7f`. Scratch/LDS segments are refused (x3/x4 own those contracts).
fn flat(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let seg = (i.w[0] >> 14) & 3;
    ensure!(seg == 2, "{}: flat segment {seg} (only global is modelled)", i.name);
    let t = i.name.strip_prefix("flat_").or_else(|| i.name.strip_prefix("global_")).unwrap_or(i.name);
    let (store, nd) = match t {
        "load_dword" => (false, 1),
        "load_dwordx2" => (false, 2),
        "load_dwordx3" => (false, 3),
        "load_dwordx4" => (false, 4),
        "store_dword" => (true, 1),
        "store_dwordx2" => (true, 2),
        "store_dwordx3" => (true, 3),
        "store_dwordx4" => (true, 4),
        _ => bail!("unsupported flat op {}", i.name),
    };
    let (vaddr, vdata, saddr, vdst) = ((i.w[1] & 0xff) as usize, ((i.w[1] >> 8) & 0xff) as u32, (i.w[1] >> 16) & 0x7f, (i.w[1] >> 24) & 0xff);
    let off = i64::from((((i.w[0] & 0xfff) << 20) as i32) >> 20);
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let a = if saddr == 0x7f {
            u64::from(w.v.get(vaddr).map_or(0, |x| x[l])) | (u64::from(w.v.get(vaddr + 1).map_or(0, |x| x[l])) << 32)
        } else {
            let sb = u64::from(w.s[saddr as usize]) | (u64::from(w.s[saddr as usize + 1]) << 32);
            sb.wrapping_add(u64::from(w.v.get(vaddr).map_or(0, |x| x[l])))
        }
        .wrapping_add(off as u64);
        for k in 0..nd {
            if store {
                let x = w.vsrc(l, Src::V(vdata + k as u32));
                env.mem.write32(a + 4 * k as u64, x);
            } else {
                let x = env.mem.read32(a + 4 * k as u64);
                w.set_v(l, vdst + k as u32, x);
            }
        }
    }
    Ok(Flow::Next)
}

fn export(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let (en, target) = ((i.w[0] & 0xf) as u8, ((i.w[0] >> 4) & 0x3f) as u8);
    let (compr, done) = ((i.w[0] >> 10) & 1 == 1, (i.w[0] >> 11) & 1 == 1);
    ensure!(!compr, "compressed export (target {target}) not modelled");
    let vs = [i.w[1] & 0xff, (i.w[1] >> 8) & 0xff, (i.w[1] >> 16) & 0xff, (i.w[1] >> 24) & 0xff];
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let mut vals = [0u32; 4];
        for k in 0..4 {
            if (en >> k) & 1 == 1 {
                vals[k] = w.v.get(vs[k] as usize).map_or(0, |x| x[l]);
            }
        }
        env.exports.push(Export { lane: l as u8, target, done, vals, en });
    }
    Ok(Flow::Next)
}

fn mimg(w: &mut Wave, env: &mut Env, i: &Inst) -> Result<Flow> {
    let wd = i.w[0];
    let w1 = i.w[1];
    ensure!((wd >> 17) & 1 == 0, "d16 image access");
    let dim = ((wd >> 3) & 7) as u8;
    ensure!(matches!(dim, 0 | 1 | 2 | 4 | 5), "unsupported image dim {dim}");
    let dmask = (wd >> 8) & 0xf;
    let glc = (wd >> 13) & 1 == 1;
    let (vaddr0, vdata) = (w1 & 0xff, (w1 >> 8) & 0xff);
    let srsrc = (((w1 >> 16) & 0x1f) * 4) as usize;
    let ssamp = (((w1 >> 21) & 0x1f) * 4) as usize;
    let name = i.name;
    ensure!(
        matches!(name, "image_load" | "image_store" | "image_sample" | "image_sample_l" | "image_sample_lz" | "image_sample_c_lz" | "image_gather4_lz" | "image_get_resinfo" | "image_atomic_or"),
        "unsupported MIMG {name}"
    );
    let nsa = (wd >> 1) & 3;
    let mut av = [vaddr0; 4];
    if nsa > 0 {
        for (k, a) in av.iter_mut().enumerate().skip(1) {
            *a = (i.w[2] >> (8 * (k - 1))) & 0xff;
        }
    }
    let sampled = name.contains("sample") || name.contains("gather");
    let ncoord = match dim { 0 => 1, 1 | 4 => 2, _ => 3 } + usize::from(name.ends_with("_l") || name.contains("_c_"));
    let t: [u32; 8] = std::array::from_fn(|k| w.s[srsrc + k]);
    let s: Option<[u32; 4]> = sampled.then(|| std::array::from_fn(|k| w.s[ssamp + k]));
    let ndst = dmask.count_ones().max(1) as usize;
    for l in 0..w.n {
        if !w.lane_active(l) {
            continue;
        }
        let mut c = [0u32; 4];
        for (k, ck) in c.iter_mut().enumerate().take(ncoord.min(4)) {
            let reg = if nsa > 0 { av[k] } else { vaddr0 + k as u32 };
            *ck = w.v.get(reg as usize).map_or(0, |x| x[l]);
        }
        let r = env.mem.image(name, t, s, c);
        if name == "image_store" || (name == "image_atomic_or" && !glc) {
            continue;
        }
        for (k, x) in r.iter().enumerate().take(ndst) {
            w.set_v(l, vdata + k as u32, *x);
        }
    }
    Ok(Flow::Next)
}

/// Static support predicate for the interpreter itself: `None` = executable, `Some(reason)` = refused.
/// Used by the batch driver to rank interpreter gaps without running anything.
pub fn unsupported_reason(i: &Inst) -> Option<String> {
    use crate::sem::{salu, scmp, valu as svalu, vcmp};
    let n = i.name;
    match i.enc {
        Enc::SOPP => None,
        Enc::SMEM => smem_dwords(n).is_none().then(|| format!("SMEM {n}")),
        Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => {
            let z = SIn { a: [1u32, 0], b: [1, 0], scc: 0, old: [0, 0], exec: [0, 0] };
            if scmp(&mut Cpu, n, 1, 1).ok().flatten().is_some() || matches!(salu(&mut Cpu, n, z), Ok(Some(_))) {
                None
            } else {
                Some(format!("SALU {n}"))
            }
        }
        Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => {
            if let Err(e) = vop_fields(i) {
                return Some(format!("VOP fields {n}: {e}"));
            }
            if crate::isa::WAVE_OPS.contains(&n) || n.starts_with("v_cmp") && vcmp(&mut Cpu, n, 0, 0).is_ok() {
                return None;
            }
            match svalu(&mut Cpu, n, ValuIn { s: [0u32, 0, 0], old: 0 }) {
                Ok(Some(_)) => None,
                _ => Some(format!("VALU {n}")),
            }
        }
        Enc::MUBUF => (!matches!(n, "buffer_load_format_x" | "buffer_load_format_xyz" | "buffer_store_format_x" | "buffer_load_dword" | "buffer_load_dwordx2" | "buffer_load_dwordx3" | "buffer_load_dwordx4" | "buffer_load_ushort" | "buffer_store_dword" | "buffer_store_dwordx2" | "buffer_store_dwordx3" | "buffer_store_dwordx4" | "buffer_atomic_add"))
            .then(|| format!("MUBUF {n}")),
        Enc::MIMG => (!matches!(n, "image_load" | "image_store" | "image_sample" | "image_sample_l" | "image_sample_lz" | "image_sample_c_lz" | "image_gather4_lz" | "image_get_resinfo" | "image_atomic_or")).then(|| format!("MIMG {n}")),
        Enc::DS => (!matches!(n, "ds_read_b32" | "ds_read2_b32" | "ds_write_b32" | "ds_write2_b32" | "ds_write_b64" | "ds_add_u32" | "ds_add_rtn_u32" | "ds_or_b32" | "ds_write_addtid_b32" | "ds_read_addtid_b32")).then(|| format!("DS {n}")),
        Enc::MTBUF => Some(format!("MTBUF {n}")),
        Enc::FLAT => (!matches!(n, "flat_load_dword" | "flat_load_dwordx2" | "flat_load_dwordx3" | "flat_load_dwordx4" | "flat_store_dword" | "flat_store_dwordx2" | "flat_store_dwordx3" | "flat_store_dwordx4")).then(|| format!("FLAT {n}")),
        Enc::EXP => None,
        Enc::VINTRP => Some(format!("{}: requires rasterizer interpolation inputs", i.name)),
    }
}

/// Deterministic smoke inputs for any program: SGPR 0..15 = 64-bit pointers/words into synthetic memory,
/// VGPR0..2 = lane x/y/z for an `wx` x `wy` workgroup. NOT the hardware dispatch ABI (x4 owns that); it exists to
/// push every reachable-by-data instruction through the interpreter and surface unsupported ones.
pub fn smoke_meta(workgroup: [u32; 3], lds_dwords: u32, seed: u64) -> Meta {
    let n = ((workgroup[0] * workgroup[1] * workgroup[2]) as usize).clamp(1, 64);
    let (wx, wy) = (workgroup[0].max(1) as usize, workgroup[1].max(1) as usize);
    let mut vg = vec![vec![0u32; n]; 3];
    for l in 0..n {
        vg[0][l] = (l % wx) as u32;
        vg[1][l] = ((l / wx) % wy) as u32;
        vg[2][l] = (l / (wx * wy)) as u32;
    }
    let sg = (0..16u32).map(|r| (r, if r % 2 == 0 { 0x1000_0000 + r * 0x10000 } else { 0 })).collect();
    Meta { lanes: n, wave32: false, lds_dwords: lds_dwords.min(16384), sgprs: sg, vgprs: vg, budget: seed.wrapping_mul(0) + 200_000 }
}
