//! General ALU adapter for the menu FXDB forms. Shared value semantics stay in
//! `sem`; the frozen SR instruction handlers are not changed by this module.

use crate::api::{Stage, WaveModel};
use crate::builder::{cap, op};
use crate::ctx::{Ctx, EXEC, VCC};
use crate::decode::{Enc, Inst, M0, Program, Src, src9};
use crate::handlers::InstLower;
use crate::sem::{self, Be, FCmp, ValuIn};
use crate::sr::isa::{VOp, vop_fields};
use anyhow::{Result, bail, ensure};

const SCOPE_SUBGROUP: u32 = 3;
const COMPUTE_PGM_RSRC1: u32 = 0x212;
const COMPUTE_PGM_RSRC3: u32 = 0x228;

pub struct Alu;
pub static HANDLER: Alu = Alu;

impl InstLower for Alu {
    fn name(&self) -> &'static str {
        "menu-alu"
    }

    fn claims(&self, i: &Inst) -> bool {
        matches!(
            i.name,
            "s_bfe_u64"
                | "s_quadmask_b64"
                | "s_wqm_b64"
                | "v_movreld_b32"
                | "v_add_lshl_u32"
                | "v_addc_u32"
                | "v_subrev_co_ci_u32"
                | "v_add_co_u32"
                | "v_cndmask_b32"
                | "v_mac_f32"
                | "v_fmac_f32"
                | "v_pk_fmac_f16"
        ) || is_compare(i)
            || matches!(i.enc, Enc::VOP3P)
            || (i.dpp_sdwa().is_some() && !is_lane_instruction(i.name))
    }

    fn prepare(&self, cx: &mut Ctx, program: &Program) -> Result<()> {
        for (idx, i) in program.ins.iter().enumerate() {
            match i.name {
                "v_movreld_b32" => {
                    relative_span(cx).map_err(|why| cx.unsupported(idx, why.to_string()))?;
                }
                _ => {}
            }
            if let Some((tag, ctrl)) = i.dpp_sdwa() {
                let projected_quad = tag == 250 && cx.projects_wave() && (ctrl >> 8) & 511 <= 0xff
                    && (!cx.wave32 || cx.projected_wqm_at(idx));
                if cx.input.stage == Stage::Pixel && matches!(tag, 233 | 234 | 250) && !projected_quad {
                    return Err(cx.unsupported(
                        idx,
                        "fragment DPP requires a full-quad participation contract",
                    ));
                }
                if tag == 250
                    && matches!((ctrl >> 8) & 511, 0x130 | 0x134 | 0x138 | 0x13c)
                    && !cx.input.wave32
                {
                    cx.require_workgroup_wave("DPP16 wave-wide lane transfer")?;
                }
            }
        }
        Ok(())
    }

    fn lower(&self, cx: &mut Ctx, idx: usize, i: &Inst) -> Result<()> {
        let result = if matches!(i.enc, Enc::SOP1 | Enc::SOP2) {
            scalar(cx, i)
        } else if i.name == "v_pk_fmac_f16" {
            pk_fmac(cx, i)
        } else if i.enc == Enc::VOP3P {
            packed(cx, i)
        } else {
            vector(cx, i)
        };
        result.map_err(|why| cx.unsupported(idx, why.to_string()))
    }
}

fn is_compare(i: &Inst) -> bool {
    // 64-bit integer compares take both register halves: `base_alu` owns them (r43 j2).
    matches!(i.enc, Enc::VOPC | Enc::VOP3)
        && i.name.starts_with("v_cmp")
        && !(i.name.ends_with("_u64") || i.name.ends_with("_i64"))
}

fn is_lane_instruction(name: &str) -> bool {
    name.starts_with("v_permlane")
        || matches!(
            name,
            "v_readlane_b32" | "v_writelane_b32" | "v_readfirstlane_b32"
        )
}

fn invert<B: Be>(b: &mut B, pred: B::V) -> B::V {
    let one = b.k(1);
    b.xor(pred, one)
}

fn nz<B: Be>(b: &mut B, v: B::V) -> B::V {
    let zero = b.k(0);
    let eq = b.eq(v, zero);
    invert(b, eq)
}

/// Expand each nonempty quad to four bits. This is purely mask arithmetic;
/// changing a fragment's real EXEC population additionally requires a WQM model.
pub(crate) fn quad_expand<B: Be>(b: &mut B, v: B::V) -> B::V {
    let one = b.k(1);
    let two = b.k(2);
    let low = b.k(0x1111_1111);
    let v1 = b.shr(v, one);
    let pair = b.or(v, v1);
    let pair2 = b.shr(pair, two);
    let quads = b.or(pair, pair2);
    let quads = b.and(quads, low);
    let fifteen = b.k(15);
    b.mul(quads, fifteen)
}

pub(crate) fn quad_compact<B: Be>(b: &mut B, v: B::V) -> B::V {
    let expanded = quad_expand(b, v);
    let mut result = b.k(0);
    let one = b.k(1);
    for i in 0..8 {
        let src_bit = b.k(i * 4);
        let dst_bit = b.k(i);
        let shifted = b.shr(expanded, src_bit);
        let bit = b.and(shifted, one);
        let bit = b.shl(bit, dst_bit);
        result = b.or(result, bit);
    }
    result
}

/// Safe on SPIR-V: shifts by 32 are never issued, including the zero-width case.
fn low_mask<B: Be>(b: &mut B, count: B::V) -> B::V {
    let one = b.k(1);
    let thirty_two = b.k(32);
    let full = b.k(u32::MAX);
    let bit = b.shl(one, count); // Be shifts mask the count.
    let partial = b.sub(bit, one);
    let small = b.ult(count, thirty_two);
    b.sel(small, partial, full)
}

pub(crate) fn bfe64<B: Be>(b: &mut B, [lo, hi]: [B::V; 2], word: B::V) -> [B::V; 2] {
    let k63 = b.k(63);
    let offset = b.and(word, k63);
    let k31 = b.k(31);
    let n = b.and(offset, k31);
    let k32 = b.k(32);
    let low_half = b.ult(offset, k32);
    let zero = b.k(0);
    let one = b.k(1);
    let tail = b.shr(hi, n);
    let carry = b.shl(hi, one);
    let inverse = b.sub(k31, n);
    let carry = b.shl(carry, inverse);
    let head = b.shr(lo, n);
    let head = b.or(head, carry);
    let head = b.sel(low_half, head, tail);
    let tail = b.sel(low_half, tail, zero);

    let k16 = b.k(16);
    let k127 = b.k(127);
    let count = b.shr(word, k16);
    let count = b.and(count, k127);
    let valid_hi = b.ult(k32, count);
    let high_count = b.sub(count, k32);
    let high_count = b.sel(valid_hi, high_count, zero);
    let low_mask_word = low_mask(b, count);
    let high_mask_word = low_mask(b, high_count);
    [b.and(head, low_mask_word), b.and(tail, high_mask_word)]
}

fn scalar(cx: &mut Ctx, i: &Inst) -> Result<()> {
    let dst = i.sdst7();
    let [lo, hi] = [i.w[0] & 255, (i.w[0] >> 8) & 255];
    let src = src9(lo, i.lit())?;
    let (a, b) = cx.src64(src);
    let [lo, hi] = match i.name {
        "s_bfe_u64" => {
            let src1 = src9(hi, i.lit())?;
            let control = cx.src(src1);
            bfe64(&mut cx.b, [a, b], control)
        }
        "s_quadmask_b64" => {
            let low = quad_compact(&mut cx.b, a);
            let high = quad_compact(&mut cx.b, b);
            let eight = cx.b.k(8);
            let high = cx.b.shl(high, eight);
            [cx.b.or(low, high), cx.b.k(0)]
        }
        "s_wqm_b64" => [quad_expand(&mut cx.b, a), quad_expand(&mut cx.b, b)],
        _ => bail!("not an extended scalar ALU op: {}", i.name),
    };
    let pair = cx.b.or(lo, hi);
    let scc = nz(&mut cx.b, pair);
    if dst != 125 {
        cx.set_s64(dst, (lo, hi));
    }
    cx.set_scc(scc);
    Ok(())
}

fn float_sign<B: Be>(b: &mut B, mut v: B::V, sign: u32, abs: bool, neg: bool) -> B::V {
    if abs {
        let mask = b.k(!sign);
        v = b.and(v, mask);
    }
    if neg {
        let sign = b.k(sign);
        v = b.xor(v, sign);
    }
    v
}

fn fp_unit_clamp<B: Be>(b: &mut B, val: B::V) -> B::V {
    let one = b.k(1f32.to_bits());
    let zero = b.k(0);
    let limit = b.fmin(val, one);
    let clamped = b.fmax(limit, zero);
    let ordered = b.fcmp(FCmp::Eq, val, val);
    b.sel(ordered, clamped, zero)
}

fn packed(cx: &mut Ctx, i: &Inst) -> Result<()> {
    let [w0, w1, ..] = i.w;
    let lo = w0 >> 11;
    let hi = ((w1 >> 27) & 3) | (((w0 >> 14) & 1) << 2);
    let neg = w1 >> 29;
    let neg_hi = w0 >> 8;
    let clamp = w0 & (1 << 15) != 0;
    let bit = |mask: u32, idx: usize| (mask >> idx) & 1 != 0;
    let bits = |m| [bit(m, 0), bit(m, 1), bit(m, 2)];
    let dst = w0 & 255;
    let s0 = cx.src(src9(i.vop3_src_raw(0), i.lit())?);
    let s1 = cx.src(src9(i.vop3_src_raw(1), i.lit())?);
    let result = match i.name {
        // 0x20 has the mixed-precision packing of V_FMA_MIX_F32, not
        // the VOP3 FMA format: each operand independently selects f32/f16.
        "v_fma_f32" | "v_fma_mix_f32" | "v_mad_mix_f32" if i.op == 0x20 => {
            let s2 = cx.src(src9(i.vop3_src_raw(2), i.lit())?);
            let mut s = [s0, s1, s2];
            for (k, value) in s.iter_mut().enumerate() {
                let a = if bit(hi, k) {
                    sem::half_of(&mut cx.b, *value, bit(lo, k))
                } else {
                    *value
                };
                *value = float_sign(&mut cx.b, a, 1 << 31, bit(neg_hi, k), bit(neg, k));
            }
            let result = cx.b.ffma(s[0], s[1], s[2]);
            if clamp {
                fp_unit_clamp(&mut cx.b, result)
            } else {
                result
            }
        }
        "v_mad_mixlo_f16" | "v_mad_mixhi_f16" => {
            let s2 = cx.src(src9(i.vop3_src_raw(2), i.lit())?);
            let old = cx.v(dst);
            sem::mad_mix(
                &mut cx.b,
                [s0, s1, s2],
                bits(lo),
                bits(hi),
                bits(neg),
                bits(neg_hi),
                clamp,
                i.name == "v_mad_mixhi_f16",
                old,
            )
        }
        "v_pk_add_f16" => {
            let low = |x| [bit(x, 0), bit(x, 1)];
            let r = sem::pk_add_f16_sel(&mut cx.b, s0, s1, low(lo), low(hi), low(neg), low(neg_hi));
            if clamp {
                sem::pk_clamp_f16(&mut cx.b, r)
            } else {
                r
            }
        }
        name if crate::pk16::handles(name) => {
            let sel = crate::pk16::PkSel::from_words(w0, w1);
            let s2 = if crate::pk16::nsrc(name) > 2 { cx.src(src9(i.vop3_src_raw(2), i.lit())?) } else { s1 };
            crate::pk16::eval(&mut cx.b, name, [s0, s1, s2], &sel)?
                .ok_or_else(|| anyhow::anyhow!("pk16 refused {name}"))?
        }
        _ => bail!("unsupported VOP3P form {} (opcode {:#x})", i.name, i.op),
    };
    cx.set_v(dst, result);
    Ok(())
}

/// VOP2 `v_pk_fmac_f16`: D.f16x2 = S0.f16x2 * S1.f16x2 + D.f16x2, lane-wise, no modifiers (SDWA/DPP refused).
fn pk_fmac(cx: &mut Ctx, i: &Inst) -> Result<()> {
    ensure!(i.dpp_sdwa().is_none(), "SDWA/DPP form of v_pk_fmac_f16");
    let m = vector_operands(i)?;
    let (s0, s1) = (cx.src(m.src[0]), cx.src(m.src[1]));
    let acc = cx.v(m.dst);
    let r = crate::pk16::eval(&mut cx.b, i.name, [s0, s1, acc], &crate::pk16::PkSel::identity())?
        .ok_or_else(|| anyhow::anyhow!("pk16 refused {}", i.name))?;
    cx.set_v(m.dst, r);
    Ok(())
}

fn cmp_name(name: &str) -> Result<(&str, &str)> {
    name.strip_prefix("v_cmpx_")
        .or_else(|| name.strip_prefix("v_cmp_"))
        .and_then(|s| s.rsplit_once('_'))
        .ok_or_else(|| anyhow::anyhow!("bad VOPC name {name}"))
}

pub(crate) fn compare<B: Be>(b: &mut B, name: &str, a: B::V, c: B::V) -> Result<B::V> {
    let (kind, ty) = cmp_name(name)?;
    let f = match kind {
        "lt" => Some(FCmp::Lt),
        "eq" => Some(FCmp::Eq),
        "le" => Some(FCmp::Le),
        "gt" => Some(FCmp::Gt),
        "lg" => Some(FCmp::Lg),
        "ge" => Some(FCmp::Ge),
        "nge" => Some(FCmp::Nge),
        "nlg" => Some(FCmp::Nlg),
        "ngt" => Some(FCmp::Ngt),
        "nle" => Some(FCmp::Nle),
        "neq" => Some(FCmp::Neq),
        "nlt" => Some(FCmp::Nlt),
        _ => None,
    };
    if matches!(ty, "f32" | "f16") {
        if matches!(kind, "f" | "t" | "tru") {
            return Ok(b.k(u32::from(kind != "f")));
        }
        let a = if ty == "f16" {
            sem::f16_to_f32(b, a)
        } else {
            a
        };
        // Class compares interpret src1 as the ten-bit class mask, not a float.
        if kind == "class" {
            ensure!(
                ty == "f32",
                "f16 class requires classification before f32 widening"
            );
            return sem::vcmp(b, name, a, c);
        }
        let c = if ty == "f16" {
            sem::f16_to_f32(b, c)
        } else {
            c
        };
        if matches!(kind, "o" | "u") {
            let ax = b.fcmp(FCmp::Eq, a, a);
            let cx = b.fcmp(FCmp::Eq, c, c);
            let ordered = b.and(ax, cx);
            return Ok(if kind == "o" {
                ordered
            } else {
                invert(b, ordered)
            });
        }
        if let Some(f) = f {
            return Ok(b.fcmp(f, a, c));
        }
    }
    if matches!(ty, "u32" | "i32") {
        if matches!(kind, "f" | "t") {
            return Ok(b.k(u32::from(kind != "f")));
        }
        if matches!(kind, "lg" | "neq") {
            let eq = b.eq(a, c);
            return Ok(invert(b, eq));
        }
    }
    sem::vcmp(b, name, a, c)
}

fn relative_span(cx: &Ctx) -> Result<u32> {
    if cx.input.stage != Stage::Compute {
        // r44-k3 (inference, recorded in the handoff): the container carries no register table outside compute, so the
        // array is bounded by the highest VGPR the program itself names. A dynamic index past the last named register
        // would read a register the program never defines (undefined in the title as well).
        let mut hi = 0u32;
        for i in &cx.prog.ins {
            if let Some(a) = crate::regs::access(i) {
                for r in 0..256u32 {
                    if a.reads_v(r) || a.writes_v(r) {
                        hi = hi.max(r + 1);
                    }
                }
            }
        }
        ensure!(hi > 0, "relative VGPR access: no VGPR named by the program");
        return Ok(hi);
    }
    let reg = |num| {
        cx.input
            .shader_registers
            .iter()
            .rev()
            .find(|r| r.0 == num)
            .map(|p| p.1)
    };
    // Shared VGPR numbering differs: do not flatten it into the private file.
    if let Some(rsrc3) = reg(COMPUTE_PGM_RSRC3) {
        ensure!(
            rsrc3 & 15 == 0,
            "relative VGPR access with shared VGPR allocation"
        );
    }
    let rsrc1 = reg(COMPUTE_PGM_RSRC1)
        .ok_or_else(|| anyhow::anyhow!("relative VGPR access needs COMPUTE_PGM_RSRC1"))?;
    let granule = if cx.input.wave32 { 8 } else { 4 };
    Ok((((rsrc1 & 63) + 1) * granule).min(256))
}

fn relative_move(cx: &mut Ctx, m: &VOp, source: u32, dst_relative: bool) -> Result<()> {
    let limit = relative_span(cx)?;
    let m0 = cx.s(M0);
    if dst_relative {
        ensure!(
            m.dst < limit,
            "relative VGPR destination base exceeds allocation"
        );
        for r in m.dst..limit {
            let delta = cx.b.k(r - m.dst);
            let hit = cx.b.eq(m0, delta);
            let old = cx.v(r);
            let result = cx.b.sel(hit, source, old);
            cx.set_v(r, result);
        }
    } else {
        let Src::V(base) = m.src[0] else {
            bail!("relative VGPR source is not a VGPR")
        };
        ensure!(base < limit, "relative VGPR source base exceeds allocation");
        // Mirror the pinned decoder's out-of-range read-to-v0 behavior.
        let mut result = cx.v(0);
        for r in base..limit {
            let delta = cx.b.k(r - base);
            let hit = cx.b.eq(m0, delta);
            let value = cx.v(r);
            result = cx.b.sel(hit, value, result);
        }
        cx.set_v(m.dst, result);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Transfer {
    source: u32,
    write: u32,
}

/// A fragment quad is spatial, not an arbitrary consecutive set of subgroup
/// invocation IDs. Use four constant-index broadcasts (SPIR-V 1.3) so each
/// lane may independently select the ISA's source index.
fn pixel_quad(cx: &mut Ctx, ctrl: u32, raw: u32, bound: bool, fetch_inactive: bool) -> Transfer {
    cx.b.capability(cap::GROUP_NON_UNIFORM);
    cx.b.capability(cap::GROUP_NON_UNIFORM_QUAD);
    // Only identity comparisons of the quad members' lane ids; the number itself is not observed.
    let lane = cx.quad_probe_lane();
    let active = cx.lane_active();
    let active = cx.b.bool_u(active);
    let scope = cx.b.k(SCOPE_SUBGROUP);
    let ty = cx.b.t_u32;
    let zero = cx.b.k(0);
    let one = cx.b.k(1);
    let (mut value, mut readable) = (zero, zero);
    for d in 0..4 {
        let dst_index = cx.b.k(d);
        let src_index = cx.b.k((ctrl >> (2 * d)) & 3);
        let dst_lane = cx.b.emit(
            op::GROUP_NON_UNIFORM_QUAD_BROADCAST,
            ty,
            &[scope, lane, dst_index],
        );
        let is_dest = cx.b.eq(lane, dst_lane);
        let candidate = cx.b.emit(
            op::GROUP_NON_UNIFORM_QUAD_BROADCAST,
            ty,
            &[scope, raw, src_index],
        );
        let valid = if fetch_inactive {
            one
        } else {
            cx.b.emit(
                op::GROUP_NON_UNIFORM_QUAD_BROADCAST,
                ty,
                &[scope, active, src_index],
            )
        };
        value = cx.b.sel(is_dest, candidate, value);
        readable = cx.b.sel(is_dest, valid, readable);
    }
    Transfer {
        source: cx.b.sel(readable, value, zero),
        write: if bound { one } else { readable },
    }
}

fn lane_read(cx: &mut Ctx<'_>, raw: u32, src: u32, lane: u32) -> (u32, u32) {
    // EXEC does not describe physical presence (notably a short final wave).
    // Never shuffle from an absent invocation or read uninitialized workgroup storage.
    let one = cx.b.k(1);
    let (lo, hi) = cx.ballot(one);
    let present = sem::exec_bit(&mut cx.b, [lo, hi], src);
    let safe = cx.b.sel(present, src, lane);
    (cx.read_lane(raw, safe), present)
}

fn transfer(cx: &mut Ctx<'_>, i: &Inst, m: &VOp, raw: u32) -> Result<Option<Transfer>> {
    if let Some(d) = m.dpp {
        if cx.input.stage == Stage::Pixel {
            ensure!(
                d.ctrl <= 0xff && d.row_mask == 15 && d.bank_mask == 15,
                "fragment DPP needs verified quad permutation and full row/bank masks"
            );
            return Ok(Some(pixel_quad(cx, d.ctrl, raw, d.bound_ctrl, d.fi)));
        }
        if crate::wave32_dpp::allows_native_rows(cx)
            && i.dpp_sdwa().is_some_and(|(tag, ext)| crate::wave32_dpp::is_row(tag, ext))
        {
            let (source, write) = crate::wave32_dpp::transfer(cx, i, raw)?;
            return Ok(Some(Transfer { source, write }));
        }
        let lane = cx.lane_id();
        let (lo, hi) = cx.s64(EXEC);
        let model_width = if cx.input.wave32 { 32 } else { 64 };
        ensure!(
            cx.input.wave32 || cx.wave == WaveModel::Workgroup || d.row_mask == 15,
            "wave64 DPP row mask requires full logical-wave lane identity"
        );
        let xfer = sem::dpp_resolve(
            &mut cx.b,
            d.ctrl,
            d.bound_ctrl,
            d.fi,
            d.row_mask,
            d.bank_mask,
            lane,
            model_width,
            [lo, hi],
        )?;
        // Shuffle outside the ISA EXEC mask, then select the bound behavior.
        let (x, present) = lane_read(cx, raw, xfer.src, lane);
        let zero = cx.b.k(0);
        let valid = cx.b.and(xfer.valid, present);
        let write = if d.bound_ctrl {
            xfer.wen
        } else {
            cx.b.and(xfer.wen, present)
        };
        return Ok(Some(Transfer {
            source: cx.b.sel(valid, x, zero),
            write,
        }));
    }
    if let Some((tag @ (233 | 234), ext)) = i.dpp_sdwa() {
        ensure!(
            cx.input.stage != Stage::Pixel,
            "fragment DPP8 has no verified cross-quad mapping"
        );
        let lane = cx.lane_id();
        let low_mask = cx.b.k(7);
        let mask = cx.b.k(!7);
        let local = cx.b.and(lane, low_mask);
        let row = cx.b.and(lane, mask);
        let table = cx.b.k(ext >> 8);
        let three = cx.b.k(3);
        let shift = cx.b.mul(local, three);
        let src = cx.b.shr(table, shift);
        let src = cx.b.and(src, low_mask);
        let src = cx.b.or(row, src);
        let one = cx.b.k(1);
        let (lo, hi) = cx.s64(EXEC);
        let valid = if tag == 234 {
            one
        } else {
            sem::exec_bit(&mut cx.b, [lo, hi], src)
        };
        let (value, present) = lane_read(cx, raw, src, lane);
        let can_fetch = cx.b.and(valid, present);
        let zero = cx.b.k(0);
        // Unlike DPP16 without BOUND_CTRL, DPP8 does not suppress the
        // destination write for an EXEC-inactive source; the operand is zero.
        return Ok(Some(Transfer {
            source: cx.b.sel(can_fetch, value, zero),
            write: present,
        }));
    }
    Ok(None)
}

fn vector_operands(i: &Inst) -> Result<VOp> {
    let extension = i.dpp_sdwa();
    ensure!(
        extension.is_none() || i.enc != Enc::VOP2 || !matches!(i.op, 0x20 | 0x21 | 0x2c | 0x2d),
        "combined DPP/SDWA and embedded VOP2 literal is not in the menu audit"
    );
    if let Some((233 | 234, ext)) = extension {
        // The SR decoder refuses DPP8. Decode the regular VOP fields with
        // src0 replaced by the extension's VGPR. Keep the extension in Inst.
        let mut base = *i;
        base.w[0] = (base.w[0] & !511) | (256 + (ext & 255));
        return vop_fields(&base);
    }
    vop_fields(i)
}

fn mask_operand(i: &Inst, src: Src) -> Result<u32> {
    if i.enc == Enc::VOP3 {
        let Src::S(reg) = src else {
            bail!("VOP3 mask operand is not an SGPR pair")
        };
        Ok(reg)
    } else {
        Ok(VCC)
    }
}

fn src_is_half(i: &Inst) -> bool {
    (is_compare(i) && i.name.ends_with("_f16")) || i.name == "v_cvt_f32_f16"
}

fn float_destination(name: &str) -> bool {
    (name.ends_with("_f32")
        && !name.starts_with("v_cvt_u32")
        && !name.starts_with("v_cvt_i32")
        && !name.starts_with("v_cvt_flr"))
        || name.starts_with("v_cvt_f32_")
        || name.starts_with("v_cube")
}

fn vector(cx: &mut Ctx, i: &Inst) -> Result<()> {
    let mut m = vector_operands(i)?;
    let carry_op = matches!(i.name, "v_addc_u32" | "v_subrev_co_ci_u32" | "v_add_co_u32");
    if carry_op && i.enc == Enc::VOP3 {
        // VOP3B uses this field for SDST, not ABS.
        m.abs = 0;
        m.opsel = 0;
    }
    let old = if is_compare(i) {
        cx.b.k(0)
    } else {
        cx.v(m.dst)
    };
    let zero = cx.b.k(0);
    let mut s = [zero; 3];
    let raw = cx.src(m.src[0]);
    let xfer = transfer(cx, i, &m, raw)?;
    let mut reg0 = raw;
    if let Some(x) = xfer {
        reg0 = x.source;
    }
    for (n, out) in s
        .iter_mut()
        .take(if i.enc == Enc::VOP1 { 1 } else { 3 })
        .enumerate()
    {
        if n == 2 && matches!(i.name, "v_cndmask_b32" | "v_addc_u32" | "v_subrev_co_ci_u32" | "v_add_co_u32" | "v_mac_f32" | "v_fmac_f32") {
            // Mask operands consume one lane bit. The MACs consume their tied
            // destination; the unused VOP3 SRC2 field does not read an SGPR.
            continue;
        }
        let mut v = if n == 0 { reg0 } else { cx.src(m.src[n]) };
        if n < 2 {
            v = sem::sdwa_src(&mut cx.b, v, m.ssel[n], m.ssext[n]);
        }
        let abs = m.abs & (1 << n) != 0;
        let neg = m.neg & (1 << n) != 0;
        let sign = if src_is_half(i) { 1 << 15 } else { 1 << 31 };
        *out = float_sign(&mut cx.b, v, sign, abs, neg);
    }
    if is_compare(i) {
        let mut bit = compare(&mut cx.b, i.name, s[0], s[1])?;
        if let Some(x) = xfer {
            bit = cx.b.and(bit, x.write);
        }
        write_compare(
            cx,
            if i.name.starts_with("v_cmpx_") {
                EXEC
            } else {
                m.sdst.unwrap_or(VCC)
            },
            bit,
        );
        return Ok(());
    }
    if i.name == "v_movreld_b32" {
        ensure!(
            i.enc == Enc::VOP1 && xfer.is_none() && i.dpp_sdwa().is_none(),
            "relative move modifiers"
        );
        return relative_move(cx, &m, s[0], i.name == "v_movreld_b32");
    }
    let result = match i.name {
        "v_cndmask_b32" => {
            let mask = cx.mask_bit(mask_operand(i, m.src[2])?);
            cx.b.sel(mask, s[1], s[0])
        }
        "v_addc_u32" | "v_add_co_u32" => {
            let c = if i.name == "v_addc_u32" {
                cx.mask_bit(mask_operand(i, m.src[2])?)
            } else {
                zero
            };
            let sum = cx.b.add(s[0], s[1]);
            let res = cx.b.add(sum, c);
            let c0 = cx.b.ult(sum, s[0]);
            let c1 = cx.b.ult(res, sum);
            let co = cx.b.or(c0, c1);
            write_compare(cx, m.sdst.unwrap_or(VCC), co);
            res
        }
        // RDNA2 VOP2 0x2a: D = S1 - S0 - carry_in(VCC); VCC = borrow out (S1 < S0 + carry_in, evaluated without wrap).
        "v_subrev_co_ci_u32" => {
            let c = cx.mask_bit(mask_operand(i, m.src[2])?);
            let diff = cx.b.sub(s[1], s[0]);
            let res = cx.b.sub(diff, c);
            let b0 = cx.b.ult(s[1], s[0]);
            let b1 = cx.b.ult(diff, c);
            let bo = cx.b.or(b0, b1);
            write_compare(cx, m.sdst.unwrap_or(VCC), bo);
            res
        }
        "v_add_lshl_u32" => {
            let sum = cx.b.add(s[0], s[1]);
            cx.b.shl(sum, s[2])
        }
        name => {
            let accumulator = if matches!(name, "v_mac_f32" | "v_fmac_f32") {
                float_sign(&mut cx.b, old, 1 << 31, m.abs & 4 != 0, m.neg & 4 != 0)
            } else {
                old
            };
            sem::valu(
                &mut cx.b,
                name,
                ValuIn {
                    s,
                    old: accumulator,
                },
            )?
            .ok_or_else(|| anyhow::anyhow!("unsupported ALU operation {name}"))?
        }
    };
    let mut result = if (m.omod != 0 || m.clamp) && crate::pk16::f16_float_dst(i.name) {
        crate::pk16::f16_result_mod(&mut cx.b, result, m.omod, m.clamp)
    } else if m.omod != 0 || m.clamp {
        ensure!(
            float_destination(i.name),
            "unsupported result modifier on {}",
            i.name
        );
        let result = if m.omod != 0 {
            let factor = match m.omod {
                1 => 2f32,
                2 => 4f32,
                _ => 0.5f32,
            };
            let k = cx.b.k(factor.to_bits());
            cx.b.fmul(result, k)
        } else {
            result
        };
        if m.clamp {
            fp_unit_clamp(&mut cx.b, result)
        } else {
            result
        }
    } else {
        result
    };
    result = sem::sdwa_dst(&mut cx.b, result, old, m.dsel, m.dunused);
    if let Some(x) = xfer {
        result = cx.b.sel(x.write, result, old);
    }
    cx.set_v(m.dst, result);
    Ok(())
}

fn write_compare(cx: &mut Ctx, dst: u32, bit: u32) {
    cx.set_lane_mask(dst, bit);
}

#[cfg(test)]
mod tests {
    use super::{bfe64, compare, quad_compact, quad_expand};
    use crate::cpu::Cpu;

    #[test]
    fn unsigned_bfe_covers_dword_boundaries() {
        let source = 0xcafe_beef_f00d_1234u64;
        let pair = [source as u32, (source >> 32) as u32];
        for offset in 0..64 {
            for count in 0..128 {
                let mask = if count >= 64 {
                    u64::MAX
                } else {
                    (1u64 << count) - 1
                };
                let expected = (source >> offset) & mask;
                let [lo, hi] = bfe64(&mut Cpu, pair, count << 16 | offset);
                assert_eq!(u64::from(lo) | (u64::from(hi) << 32), expected);
            }
        }
    }

    #[test]
    fn quad_masks_round_trip_all_patterns() {
        for active in 0u32..256 {
            let individual = (0..8).fold(0, |acc, i| acc | (((active >> i) & 1) << (4 * i + 3)));
            let expanded = (0..8).fold(0, |acc, i| acc | (15 * ((active >> i) & 1) << (4 * i)));
            assert_eq!(quad_expand(&mut Cpu, individual), expanded);
            assert_eq!(quad_compact(&mut Cpu, individual), active);
        }
    }

    #[test]
    fn fp16_unordered_compare_and_integer_not_equal() -> anyhow::Result<()> {
        assert_eq!(compare(&mut Cpu, "v_cmp_ge_f16", 0x8000, 0)?, 1);
        assert_eq!(compare(&mut Cpu, "v_cmp_ge_f16", 0x7e00, 0)?, 0);
        assert_eq!(compare(&mut Cpu, "v_cmp_neq_f16", 0x7e00, 0x7e00)?, 1);
        assert_eq!(compare(&mut Cpu, "v_cmpx_ne_u32", 0xffff_ffff, 0)?, 1);
        Ok(())
    }
}
