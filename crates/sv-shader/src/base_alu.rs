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
use anyhow::{Context, Result, bail, ensure};

pub struct BaseAlu;
pub static HANDLER: BaseAlu = BaseAlu;

const CROSS_LANE: &[&str] = &["v_readlane_b32", "v_readfirstlane_b32", "v_writelane_b32", "v_permlanex16_b32", "v_permlane16_b32", "v_movrels_b32", "v_movreld_b32", "v_movrelsd_b32"];

fn salu_operands(i: &Inst) -> Result<(Src, Src)> {
    let wd = i.w[0];
    Ok(match i.enc {
        Enc::SOP1 => (src9(wd & 0xff, i.lit())?, Src::K(0, 0)),
        Enc::SOP2 | Enc::SOPC => (src9(wd & 0xff, i.lit())?, src9((wd >> 8) & 0xff, i.lit())?),
        _ => {
            // SOPK SIMM16 is sign-extended except for the unsigned compares, which compare against SIMM16.u
            // (zero-extended; RDNA ISA S_CMPK_*_U32). The SR table spells SOPK 10/11 `s_cmp_lg_u32`/`s_cmp_gt_u32`.
            let imm = if sopk_cmp(i).is_some_and(|n| n.ends_with("_u32")) {
                i.simm16() & 0xffff
            } else {
                i.simm16() as u16 as i16 as i32 as u32
            };
            let k = Src::K(imm, if imm >> 31 != 0 { u32::MAX } else { 0 });
            if i.name == "s_movk_i32" { (k, Src::K(0, 0)) } else { (Src::S((wd >> 16) & 0x7f), k) }
        }
    })
}

/// SOPK compare -> the SOPC compare of the shared semantics (r44 k1). The SR table names SOPK 7/10/11 with the
/// SOPC spelling (`s_cmp_lt_i32`, `s_cmp_lg_u32`, `s_cmp_gt_u32`); the r44 rows use the ISA `s_cmpk_*` names.
fn sopk_cmp(i: &Inst) -> Option<&'static str> {
    if i.enc != Enc::SOPK {
        return None;
    }
    Some(match i.name {
        "s_cmpk_eq_i32" => "s_cmp_eq_i32",
        "s_cmpk_lg_i32" => "s_cmp_lg_i32",
        "s_cmpk_gt_i32" => "s_cmp_gt_i32",
        "s_cmpk_ge_i32" => "s_cmp_ge_i32",
        "s_cmpk_lt_i32" | "s_cmp_lt_i32" => "s_cmp_lt_i32",
        "s_cmpk_le_i32" => "s_cmp_le_i32",
        "s_cmpk_eq_u32" => "s_cmp_eq_u32",
        "s_cmpk_lg_u32" | "s_cmp_lg_u32" => "s_cmp_lg_u32",
        "s_cmpk_gt_u32" | "s_cmp_gt_u32" => "s_cmp_gt_u32",
        "s_cmpk_ge_u32" => "s_cmp_ge_u32",
        "s_cmpk_lt_u32" => "s_cmp_lt_u32",
        "s_cmpk_le_u32" => "s_cmp_le_u32",
        _ => return None,
    })
}

/// Whether the shared semantics implement a scalar op (probe on the CPU backend).
fn salu_known(n: &str) -> bool {
    if matches!(n, "s_cmp_eq_u64" | "s_cmp_lg_u64") {
        return true; // 64-bit compares (r43 j2): both halves, lowered in `salu`
    }
    if sem::scmp(&mut Cpu, n, 1, 1).ok().flatten().is_some() {
        return true;
    }
    let z = SIn { a: [1u32, 0], b: [1, 0], scc: 0, old: [0, 0], exec: [0, 0] };
    matches!(sem::salu(&mut Cpu, n, z), Ok(Some(_)))
}

fn valu_known(i: &Inst) -> bool {
    let n = i.name;
    if n == "v_lshrrev_b64" {
        return vop_fields(i).is_ok_and(|m| plain_lshr64(i, &m));
    }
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
    if !op16_ok(i) {
        return false;
    }
    if matches!(n, "v_cndmask_b32" | "v_addc_u32" | "v_subrev_co_ci_u32" | "v_mad_u64_u32" | "v_pk_add_f16" | "v_mad_mixlo_f16" | "v_mad_mixhi_f16") || crate::pk16::shift16_name(n) {
        return true;
    }
    if cmp64(n).is_some() {
        return m_ok_cmp64(i);
    }
    if n.starts_with("v_cmp") {
        return sem::vcmp(&mut Cpu, n, 0, 0).is_ok();
    }
    matches!(sem::valu(&mut Cpu, n, ValuIn { s: [0u32, 0, 0], old: 0 }), Ok(Some(_)))
}

/// r44 k1: 16-bit operands. VOP3 sources of a 16-bit op take `op_sel` and f16 abs/neg through `sem::src16_mod`, and
/// `op_sel[3]` writes the high half of a 16-bit result (`sem::dst16_hi`). Refused: f16-style modifiers on an integer
/// 16-bit op, SDWA abs/neg on a 16-bit source (`fmods` is the f32 form), and op_sel on any op this cannot honour.
fn op16_ok(i: &Inst) -> bool {
    let n = i.name;
    let Ok(m) = vop_fields(i) else { return true };
    let src16 = sem::is_src16(n);
    if src16 && (m.neg & 7 != 0 || m.abs & 7 != 0) && (i.enc != Enc::VOP3 || !n.contains("_f16")) {
        return false;
    }
    // VOP3b forms (carry-out / div_scale / mad_u64) keep SDST in bits 14:8, so only 16-bit ops read `opsel` here.
    if i.enc == Enc::VOP3 && m.opsel != 0 && (src16 || sem::is_dst16(n)) {
        let dst_ok = m.opsel & 8 == 0 || sem::is_dst16(n);
        let src_ok = m.opsel & 7 == 0 || src16;
        if !(dst_ok && src_ok) {
            return false;
        }
    }
    true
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
            Enc::SOP1 | Enc::SOP2 | Enc::SOPK | Enc::SOPC => {
                !i.name.starts_with("s_waitcnt") && salu_known(sopk_cmp(i).unwrap_or(i.name))
            }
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
    if matches!(i.name, "s_cmp_eq_u64" | "s_cmp_lg_u64") {
        // SCC = (S0[63:0] == S1[63:0]) (lg: !=); both operands are 64-bit SGPR pairs or 64-bit constants.
        let (x0, x1) = cx.src64(a);
        let (y0, y1) = cx.src64(b);
        let e0 = cx.b.eq(x0, y0);
        let e1 = cx.b.eq(x1, y1);
        let mut e = cx.b.and(e0, e1);
        if i.name == "s_cmp_lg_u64" {
            let one = cx.b.ku(1);
            e = cx.b.xor(e, one);
        }
        cx.set_scc(e);
        return Ok(());
    }
    let (a0, b0) = (cx.src(a), cx.src(b));
    if let Some(c) = sem::scmp(&mut cx.b, sopk_cmp(i).unwrap_or(i.name), a0, b0)? {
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

// VOP3 300h reads a single count and a doubleword value. Only ordinary
// aligned SGPR pairs, VCC, EXEC, constants and complete VGPR pairs qualify.
fn plain_lshr64(i: &Inst, m: &VOp) -> bool {
    let literal = i.vop3_src_raw(0) == 255 || i.vop3_src_raw(1) == 255;
    i.enc == Enc::VOP3 && i.op == 0x300 && i.nw == 2 + u8::from(literal)
        && i.w[0] & !0xff == 0xd700_0000 // no ABS, OP_SEL or CLAMP
        && m.neg == 0 && m.omod == 0 && m.dst < 255
        && match m.src[1] {
            Src::V(r) => r < 255,
            Src::S(r) => (r <= 104 && r % 2 == 0) || matches!(r, VCC | EXEC),
            Src::K(..) => true,
            _ => false,
        }
}

fn valu(cx: &mut Ctx<'_>, i: &Inst) -> Result<()> {
    let m = vop_fields(i)?;
    let name = i.name;
    if name == "v_lshrrev_b64" {
        ensure!(plain_lshr64(i, &m), "unsupported v_lshrrev_b64 encoding or register pair");
        // Read both halves before either predicated write. The count and
        // the pair may overlap the destination. src64 checks projected masks.
        let count = cx.src(m.src[0]);
        let (lo, hi) = match m.src[1] {
            Src::V(r) => (cx.v(r), cx.v(r + 1)),
            other => cx.src64(other),
        };
        let [lo, hi] = sem::shr64(&mut cx.b, lo, hi, count);
        cx.set_v(m.dst, lo);
        cx.set_v(m.dst + 1, hi);
        return Ok(());
    }
    let t = cx.b.t_u32;
    let mut s = [0u32; 3];
    let acc = crate::regs::access(i);
    for k in 0..3 {
        if k == 2 && matches!(name, "v_cndmask_b32" | "v_addc_u32" | "v_subrev_co_ci_u32") {
            continue; // consumed by mask_bit below, not as a numeric word
        }
        // r44-k3: a two-source VOP3 (`v_mul_lo_u32 v1, 13, v2, s0`) carries an unused src2 field: not an operand read
        if let (Src::S(r), Some(a)) = (m.src[k], acc) {
            if k >= 1 && r < 128 && !a.reads_s(r) {
                continue;
            }
        }
        let mut x = cx.src(m.src[k]);
        if k < 2 {
            x = sem::sdwa_src(&mut cx.b, x, m.ssel[k], m.ssext[k]);
        }
        s[k] = if i.enc == Enc::VOP3P {
            x
        } else if i.enc == Enc::VOP3 && sem::is_src16(name) {
            let bit = |f: u8| (f >> k) & 1 == 1;
            sem::src16_mod(&mut cx.b, x, bit(m.opsel), bit(m.abs), bit(m.neg))
        } else {
            fmods(cx, x, &m, k)
        };
    }
    if name == "v_mad_u64_u32" {
        // RDNA2 VOP3B 0x176: {carry, D[64]} = S0.u32 * S1.u32 + S2.u64 (carry = carry out of the 64-bit sum).
        // The unsigned 32x32 product is exact in 64 bits, so the product never overflows on its own. A literal or
        // inline constant in the 64-bit S2 uses the crate's `Src::K(lo, hi)` extension; modifiers other than the
        // SDST field are refused.
        ensure!(i.enc == Enc::VOP3 && m.omod == 0 && !m.clamp && m.dpp.is_none(), "v_mad_u64_u32 modifiers");
        let p_lo = cx.b.mul(s[0], s[1]);
        let p_hi = Be::mulhi_u(&mut cx.b, s[0], s[1]);
        let (a_lo, a_hi) = match m.src[2] {
            Src::V(r) => (cx.v(r), cx.v(r + 1)),
            o => cx.src64(o),
        };
        let lo = Be::add(&mut cx.b, p_lo, a_lo);
        let c1 = Be::ult(&mut cx.b, lo, p_lo);
        let h1 = Be::add(&mut cx.b, p_hi, a_hi);
        let c2 = Be::ult(&mut cx.b, h1, p_hi);
        let hi = Be::add(&mut cx.b, h1, c1);
        let c3 = Be::ult(&mut cx.b, hi, h1);
        let carry = Be::or(&mut cx.b, c2, c3);
        cx.set_lane_mask(m.sdst.unwrap_or(VCC), carry);
        cx.set_v(m.dst, lo);
        cx.set_v(m.dst + 1, hi);
        return Ok(());
    }
    if let Some((kind, signed)) = cmp64(name) {
        // r43 j2: 64-bit integer compares (VOP3 form). Operands are VGPR pairs, SGPR pairs or 64-bit constants;
        // integer compares take no input modifiers (checked in `m_ok_cmp64`).
        let mut x = [(0u32, 0u32); 2];
        for k in 0..2 {
            x[k] = match m.src[k] {
                Src::V(r) => (cx.v(r), cx.v(r + 1)),
                o => cx.src64(o),
            };
        }
        let c = cmp64_value(&mut cx.b, kind, signed, x[0], x[1]);
        if name.starts_with("v_cmpx_") {
            cx.set_lane_mask(EXEC, c);
        } else {
            cx.set_lane_mask(m.sdst.unwrap_or(VCC), c);
        }
        return Ok(());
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
        "v_subrev_co_ci_u32" => {
            // D = S1 - S0 - carry_in; carry out = borrow = S1 < S0 + carry_in (unwrapped)
            let mb = cx.mask_bit(maskbase);
            let d0 = Be::sub(&mut cx.b, s[1], s[0]);
            let res = Be::sub(&mut cx.b, d0, mb);
            let b1 = Be::ult(&mut cx.b, s[1], s[0]);
            let b2 = Be::ult(&mut cx.b, d0, mb);
            let c = Be::or(&mut cx.b, b1, b2);
            cx.set_lane_mask(m.sdst.unwrap_or(VCC), c);
            res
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
        n16 if crate::pk16::shift16_name(n16) => crate::pk16::shift16(&mut cx.b, n16, s[0], s[1]),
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
    if i.enc == Enc::VOP3 && m.opsel & 8 != 0 {
        r = sem::dst16_hi(&mut cx.b, r, old);
    }
    r = sem::sdwa_dst(&mut cx.b, r, old, m.dsel, m.dunused);
    cx.set_v(m.dst, r);
    Ok(())
}

/// `v_cmp[x]_{lt,eq,le,gt,ne,ge}_{u64,i64}` -> (kind, signed).
fn cmp64(n: &str) -> Option<(&str, bool)> {
    let r = n.strip_prefix("v_cmpx_").or_else(|| n.strip_prefix("v_cmp_"))?;
    let (kind, ty) = r.rsplit_once('_')?;
    let signed = match ty {
        "u64" => false,
        "i64" => true,
        _ => return None,
    };
    matches!(kind, "lt" | "eq" | "le" | "gt" | "ne" | "ge").then_some((kind, signed))
}

/// The 64-bit compare form is the plain VOP3 encoding without modifiers (no SDWA/DPP, no neg/abs/omod/clamp), or
/// (r44 k1) the VOPC e32 encoding without SDWA/DPP: src0 a 64-bit SGPR pair / constant / VGPR pair, vsrc1 a VGPR
/// pair; the result goes to VCC, or for `v_cmpx` to EXEC only (gfx10 e32 cmpx), as the VOP3 path writes it.
fn m_ok_cmp64(i: &Inst) -> bool {
    let plain = |m: &crate::sr::isa::VOp| {
        m.neg & 3 == 0 && m.abs & 3 == 0 && m.omod == 0 && !m.clamp && m.dpp.is_none() && m.ssel == [6, 6]
    };
    matches!(i.enc, Enc::VOP3 | Enc::VOPC) && i.dpp_sdwa().is_none() && vop_fields(i).is_ok_and(|m| plain(&m))
}

#[test]
fn logical_shift_pair_claims_only_unmodified_vop3_with_complete_pairs() {
    let words = [0xd700_000fu32, 0x0000_d500, 0xbf81_0000]; // v[15:16], v0, vcc
    let bytes = words.map(u32::to_le_bytes).concat();
    let i = crate::decode::decode_program_general(&bytes).unwrap().ins[0];
    assert_eq!(i.name, "v_lshrrev_b64");
    assert!(HANDLER.claims(&i));
    let pair = |src: u32| {
        let mut op = i;
        op.w[1] = (src << 9) | 256;
        HANDLER.claims(&op)
    };
    for src in [0, 104, EXEC, 128, 193, 256 + 15, 256 + 254] {
        assert!(pair(src), "pair {src}");
    }
    for src in [1, 105, 107, 124, 125, 127, 253, 256 + 255] {
        assert!(!pair(src), "pair {src}");
    }
    let mut literal = i;
    literal.w[1] = (255 << 9) | 256;
    assert!(!HANDLER.claims(&literal));
    literal.nw = 3;
    literal.w[2] = 0x8000_0000;
    assert!(HANDLER.claims(&literal));
    for (word, bits) in [(0, 0xf0), (0, 0x100), (0, 0x800), (0, 0x8000), (1, 1 << 27), (1, 1 << 29)] {
        let mut bad = i;
        bad.w[word] |= bits;
        assert!(!HANDLER.claims(&bad), "word {word} bits {bits:#x}");
    }
}

/// 0/1 value of a 64-bit integer comparison of (lo, hi) pairs.
fn cmp64_value<B: Be>(b: &mut B, kind: &str, signed: bool, x: (B::V, B::V), y: (B::V, B::V)) -> B::V {
    let one = b.k(1);
    let hi_eq = b.eq(x.1, y.1);
    let lo_eq = b.eq(x.0, y.0);
    let eq = b.and(hi_eq, lo_eq);
    // x < y: high words compare (signed or unsigned), low words unsigned when the high words are equal
    let lt_of = |b: &mut B, p: (B::V, B::V), q: (B::V, B::V)| {
        let hi_lt = if signed { b.slt(p.1, q.1) } else { b.ult(p.1, q.1) };
        let lo_lt = b.ult(p.0, q.0);
        let t = b.and(hi_eq, lo_lt);
        b.or(hi_lt, t)
    };
    match kind {
        "eq" => eq,
        "ne" => b.xor(eq, one),
        "lt" => lt_of(b, x, y),
        "gt" => lt_of(b, y, x),
        "ge" => {
            let l = lt_of(b, x, y);
            b.xor(l, one)
        }
        _ => {
            // le
            let g = lt_of(b, y, x);
            b.xor(g, one)
        }
    }
}
