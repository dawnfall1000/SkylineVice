//! Baseline scalar/vector ALU over the shared semantics table (`sem`, moved from sv-rt): SOP1/SOP2/SOPK/SOPC and
//! VOP1/VOP2/VOP3/VOP3P/VOPC including SDWA, input modifiers, output modifiers and clamp. No new semantics live
//! here; x2's `alu` handler runs before this one and extends coverage. Cross-lane forms (DPP, readlane, permlane,
//! writelane) belong to `wave` (x4) and are not claimed.
use crate::builder::op;
use crate::ctx::{Ctx, EXEC, VCC};
use crate::cpu::Cpu;
use crate::decode::{Enc, Inst, Src, src9};
use crate::handlers::InstLower;
use crate::sem::{self, Be, FCmp, SIn, ValuIn};
use crate::sr::isa::{VOp, vop_fields};
use anyhow::{Context, Result, bail};

pub struct BaseAlu;
pub static HANDLER: BaseAlu = BaseAlu;

const CROSS_LANE: &[&str] = &["v_readlane_b32", "v_readfirstlane_b32", "v_writelane_b32", "v_permlanex16_b32", "v_permlane16_b32", "v_movrels_b32", "v_movreld_b32", "v_movrelsd_b32"];

fn salu_operands(i: &Inst) -> Result<(Src, Src)> {
    let wd = i.w[0];
    Ok(match i.enc {
        Enc::SOP1 => (src9(wd & 0xff, i.lit())?, Src::K(0, 0)),
        Enc::SOP2 | Enc::SOPC => (src9(wd & 0xff, i.lit())?, src9((wd >> 8) & 0xff, i.lit())?),
        _ => {
            let imm = i.simm16() as u16 as i16 as i32 as u32;
            let k = Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 });
            if i.name == "s_movk_i32" { (k, Src::K(0, 0)) } else { (Src::S((wd >> 16) & 0x7f), k) }
        }
    })
}

/// Whether the shared semantics implement a scalar op (probe on the CPU backend).
fn salu_known(n: &str) -> bool {
    if sem::scmp(&mut Cpu, n, 1, 1).ok().flatten().is_some() {
        return true;
    }
    let z = SIn { a: [1u32, 0], b: [1, 0], scc: 0, old: [0, 0], exec: [0, 0] };
    matches!(sem::salu(&mut Cpu, n, z), Ok(Some(_)))
}

fn valu_known(i: &Inst) -> bool {
    let n = i.name;
    if vop_fields(i).is_err() {
        return false;
    }
    if let Ok(m) = vop_fields(i) {
        if m.dpp.is_some() {
            return false; // DPP lane transfer: wave (x4)
        }
    }
    if CROSS_LANE.contains(&n) {
        return false;
    }
    if matches!(n, "v_cndmask_b32" | "v_addc_u32" | "v_pk_add_f16" | "v_mad_mixlo_f16" | "v_mad_mixhi_f16") {
        return true;
    }
    if n.starts_with("v_cmp") {
        return sem::vcmp(&mut Cpu, n, 0, 0).is_ok();
    }
    matches!(sem::valu(&mut Cpu, n, ValuIn { s: [0u32, 0, 0], old: 0 }), Ok(Some(_)))
}

fn is_float_dst(name: &str) -> bool {
    (name.ends_with("_f32") && !name.starts_with("v_cvt_u32") && !name.starts_with("v_cvt_i32") && !name.starts_with("v_cvt_flr"))
        || name.starts_with("v_cube")
}

impl InstLower for BaseAlu {
    fn name(&self) -> &'static str {
        "base_alu"
    }
    fn claims(&self, i: &Inst) -> bool {
        match i.enc {
            Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => !i.name.starts_with("s_waitcnt") && salu_known(i.name),
            Enc::VOP1 | Enc::VOP2 | Enc::VOP3 | Enc::VOP3P | Enc::VOPC => valu_known(i),
            _ => false,
        }
    }
    fn lower(&self, cx: &mut Ctx<'_>, _idx: usize, i: &Inst) -> Result<()> {
        match i.enc {
            Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => salu(cx, i),
            _ => valu(cx, i),
        }
    }
}

fn salu(cx: &mut Ctx<'_>, i: &Inst) -> Result<()> {
    let (a, b) = salu_operands(i)?;
    let (a0, b0) = (cx.src(a), cx.src(b));
    if let Some(c) = sem::scmp(&mut cx.b, i.name, a0, b0)? {
        cx.set_scc(c);
        return Ok(());
    }
    let d = (i.w[0] >> 16) & 0x7f;
    let z = cx.b.ku(0);
    // Load only operands the shared semantics actually read. In the projected
    // model, a dummy load of every EXEC/SCC/destination would falsely claim
    // that even s_mov_b32 observes a whole-wave mask.
    let a1 = if i.name.ends_with("_b64") && i.name != "s_bfm_b64" { cx.src64(a).1 } else { z };
    let b1 = if i.enc == Enc::SOP2 && matches!(i.name,
        "s_and_b64" | "s_or_b64" | "s_andn2_b64" | "s_orn2_b64" | "s_nand_b64" | "s_nor_b64" | "s_cselect_b64"
    ) { cx.src64(b).1 } else { z };
    let sc = if matches!(i.name, "s_addc_u32" | "s_subb_u32" | "s_cselect_b32" | "s_cselect_b64") { cx.scc() } else { z };
    let old0 = if matches!(i.name, "s_bitset0_b32" | "s_bitset1_b32") { cx.s(d) } else { z };
    let (e0, e1) = if i.name.ends_with("_saveexec_b64") { cx.s64(EXEC) }
        else if i.name.ends_with("_saveexec_b32") { (cx.s(EXEC), z) } else { (z, z) };
    let out = sem::salu(&mut cx.b, i.name, SIn { a: [a0, a1], b: [b0, b1], scc: sc, old: [old0, z], exec: [e0, e1] })?
        .with_context(|| format!("unsupported scalar op {}", i.name))?;
    if out.dwords >= 1 {
        cx.set_s(d, out.d[0]);
    }
    if out.dwords == 2 {
        cx.set_s(d + 1, out.d[1]);
    }
    if let Some(x) = out.exec {
        cx.set_s(EXEC, x[0]);
        cx.set_s(EXEC + 1, x[1]);
    }
    if let Some(c) = out.scc {
        cx.set_scc(c);
    }
    Ok(())
}

fn fmods(cx: &mut Ctx<'_>, x: u32, m: &VOp, k: usize) -> u32 {
    let mut x = x;
    if (m.abs >> k) & 1 == 1 {
        x = Be::fabs(&mut cx.b, x);
    }
    if (m.neg >> k) & 1 == 1 {
        x = Be::fneg(&mut cx.b, x);
    }
    x
}

fn valu(cx: &mut Ctx<'_>, i: &Inst) -> Result<()> {
    let m = vop_fields(i)?;
    let name = i.name;
    let t = cx.b.t_u32;
    let mut s = [0u32; 3];
    for k in 0..3 {
        if k == 2 && matches!(name, "v_cndmask_b32" | "v_addc_u32") {
            continue; // consumed by mask_bit below, not as a numeric word
        }
        let mut x = cx.src(m.src[k]);
        if k < 2 {
            x = sem::sdwa_src(&mut cx.b, x, m.ssel[k], m.ssext[k]);
        }
        s[k] = if i.enc == Enc::VOP3P { x } else { fmods(cx, x, &m, k) };
    }
    if name.starts_with("v_cmp") {
        let c = sem::vcmp(&mut cx.b, name, s[0], s[1])?;
        if name.starts_with("v_cmpx_") {
            cx.set_lane_mask(EXEC, c);
        } else {
            cx.set_lane_mask(m.sdst.unwrap_or(VCC), c);
        }
        return Ok(());
    }
    let maskbase = if i.enc == Enc::VOP3 {
        match m.src[2] {
            Src::S(r) => r,
            _ => VCC,
        }
    } else {
        VCC
    };
    let old = cx.v(m.dst);
    let mut r = match name {
        "v_mad_mixlo_f16" | "v_mad_mixhi_f16" => {
            let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
            let (os, ohi) = (i.w[0] >> 11, ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2));
            let (ng, ab) = (i.w[1] >> 29, i.w[0] >> 8);
            sem::mad_mix(
                &mut cx.b,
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
            let mb = cx.mask_bit(maskbase);
            let c = cx.b.to_bool(mb);
            cx.b.emit(op::SELECT, t, &[c, s[1], s[0]])
        }
        "v_addc_u32" => {
            let mb = cx.mask_bit(maskbase);
            let s0 = Be::add(&mut cx.b, s[0], s[1]);
            let sum = Be::add(&mut cx.b, s0, mb);
            let c1 = Be::ult(&mut cx.b, s0, s[0]);
            let c2 = Be::ult(&mut cx.b, sum, s0);
            let c = Be::or(&mut cx.b, c1, c2);
            cx.set_lane_mask(m.sdst.unwrap_or(VCC), c);
            sum
        }
        "v_pk_add_f16" => {
            let opsel = i.w[0] >> 11;
            let opsel_hi = ((i.w[1] >> 27) & 3) | (((i.w[0] >> 14) & 1) << 2);
            let bit = |x: u32, k: usize| (x >> k) & 1 == 1;
            sem::pk_add_f16_sel(
                &mut cx.b,
                s[0],
                s[1],
                [bit(opsel, 0), bit(opsel, 1)],
                [bit(opsel_hi, 0), bit(opsel_hi, 1)],
                [bit(i.w[1] >> 29, 0), bit(i.w[1] >> 29, 1)],
                [bit(i.w[0] >> 8, 0), bit(i.w[0] >> 8, 1)],
            )
        }
        _ => match sem::valu(&mut cx.b, name, ValuIn { s, old })? {
            Some(x) => x,
            None => bail!("unsupported VALU {name}"),
        },
    };
    if is_float_dst(name) {
        if m.omod != 0 {
            let k = cx.b.kf(match m.omod {
                1 => 2.0,
                2 => 4.0,
                _ => 0.5,
            });
            let ku = cx.b.tu(k);
            r = Be::fmul(&mut cx.b, r, ku);
        }
        if m.clamp {
            let (k0, k1) = (cx.b.kf(0.0), cx.b.kf(1.0));
            let (k0u, k1u) = (cx.b.tu(k0), cx.b.tu(k1));
            let a = Be::fmin(&mut cx.b, r, k1u);
            let c = Be::fmax(&mut cx.b, a, k0u);
            let eqself = Be::fcmp(&mut cx.b, FCmp::Eq, r, r);
            r = Be::sel(&mut cx.b, eqself, c, k0u);
        }
    } else if name.starts_with("v_mad_mix") && m.omod == 0 {
    } else if name == "v_pk_add_f16" && m.omod == 0 {
        if m.clamp {
            r = sem::pk_clamp_f16(&mut cx.b, r);
        }
    } else if m.clamp || m.omod != 0 {
        bail!("clamp/omod on non-float op {name}");
    }
    r = sem::sdwa_dst(&mut cx.b, r, old, m.dsel, m.dunused);
    cx.set_v(m.dst, r);
    Ok(())
}
