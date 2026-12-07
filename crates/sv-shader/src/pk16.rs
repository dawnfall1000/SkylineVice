//! r52 v2: packed 16-bit VALU (VOP3P `v_pk_*` except `v_pk_add_f16`/`v_*_mix*`, which `sem` already owns, plus the VOP2
//! `v_pk_fmac_f16`) and the 16-bit integer shifts of VOP3, written once over the `Be` primitives so the lowering, the
//! CPU reference interpreter and the probe share one definition.
//!
//! Rounding contract (RDNA2 default shader mode: round-to-nearest-even, f16 denormals preserved on input and output):
//! * `mul`, `min`, `max`: an f16 x f16 product needs 22 bits and min/max return an operand, so widening to f32 and
//!   one RNE narrowing is the single rounding the hardware performs.
//! * `fma`: the exact `a*b + c` is rounded once. f32 `fma` followed by an f16 narrowing can round twice (the f32
//!   result may land on an f16 tie), so the f32 sum is reduced to *round-to-odd* with an exact TwoSum error term
//!   (`a*b` is exact in f32, TwoSum is exact barring overflow, which cannot happen at f16 magnitudes); narrowing a
//!   round-to-odd 24-bit value to 11 bits with RNE equals RNE of the exact value (13 spare bits). This relies on the
//!   emitter keeping `fadd/fsub/fmul` un-reassociated (`NoContraction` is already decorated by both emitters).
//! * Float NaN/inf follow `f16_to_f32` / `f32_to_f16_rne` and the backend `fmin/fmax` (non-NaN operand wins), exactly
//!   as the existing `v_min_f16`/`v_mul_f16`.
//! * `neg`/`neg_hi` flip bit 15 of the selected half (float ops only); VOP3P has no `abs`. Integer ops ignore them.
//! * `clamp` on float ops clamps each half to [0,1] with NaN -> 0 (`sem::pk_clamp_f16`). Integer `clamp` is refused:
//!   no menu stage uses it and its saturation point for the 16-bit mad forms is not pinned down.
use crate::sem::{self, Be, FCmp};
use anyhow::{Result, bail};

/// VOP3P operand selects. `lo[k]`/`hi[k]`: which half of source `k` feeds the low/high result half.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PkSel {
    pub lo: [bool; 3],
    pub hi: [bool; 3],
    pub neg_lo: [bool; 3],
    pub neg_hi: [bool; 3],
    pub clamp: bool,
}

impl PkSel {
    /// Decode from the two VOP3P instruction dwords.
    pub fn from_words(w0: u32, w1: u32) -> Self {
        let b = |m: u32| [m & 1 != 0, m & 2 != 0, m & 4 != 0];
        Self {
            lo: b(w0 >> 11),
            hi: b(((w1 >> 27) & 3) | (((w0 >> 14) & 1) << 2)),
            neg_lo: b(w1 >> 29),
            neg_hi: b(w0 >> 8),
            clamp: w0 & (1 << 15) != 0,
        }
    }
    /// The implicit selects of the VOP2 `v_pk_fmac_f16`: lane-wise, no modifiers.
    pub fn identity() -> Self {
        Self { lo: [false; 3], hi: [true; 3], ..Self::default() }
    }
}

/// Packed ops this module evaluates (`v_pk_add_f16` stays in `sem`).
pub fn handles(name: &str) -> bool {
    matches!(
        name,
        "v_pk_mad_i16" | "v_pk_mul_lo_u16" | "v_pk_add_i16" | "v_pk_sub_i16" | "v_pk_lshlrev_b16" | "v_pk_lshrrev_b16"
            | "v_pk_ashrrev_i16" | "v_pk_max_i16" | "v_pk_min_i16" | "v_pk_mad_u16" | "v_pk_add_u16" | "v_pk_sub_u16"
            | "v_pk_max_u16" | "v_pk_min_u16" | "v_pk_fma_f16" | "v_pk_mul_f16" | "v_pk_min_f16" | "v_pk_max_f16"
            | "v_pk_fmac_f16"
    )
}

/// Number of source operands the op reads (VOP3P encoding; `v_pk_fmac_f16` also reads its destination).
pub fn nsrc(name: &str) -> usize {
    match name {
        "v_pk_mad_i16" | "v_pk_mad_u16" | "v_pk_fma_f16" => 3,
        _ => 2,
    }
}

fn is_float(name: &str) -> bool {
    name.ends_with("_f16")
}

/// 16-bit half `hi` of `v`, zero-extended or (signed) sign-extended to 32 bits.
fn half<B: Be>(b: &mut B, v: B::V, hi: bool, signed: bool) -> B::V {
    let k16 = b.k(16);
    match (hi, signed) {
        (true, false) => b.shr(v, k16),
        (true, true) => b.sar(v, k16),
        (false, false) => {
            let m = b.k(0xffff);
            b.and(v, m)
        }
        (false, true) => {
            let t = b.shl(v, k16);
            b.sar(t, k16)
        }
    }
}

fn pack<B: Be>(b: &mut B, lo: B::V, hi: B::V) -> B::V {
    let m = b.k(0xffff);
    let l = b.and(lo, m);
    let k16 = b.k(16);
    let h = b.shl(hi, k16);
    b.or(l, h)
}

fn fcmp_nz<B: Be>(b: &mut B, v: B::V) -> B::V {
    let z = b.k(0);
    b.fcmp(FCmp::Lg, v, z)
}

/// `a*b + c` on f16 bit patterns (low 16 bits), one RNE rounding of the exact value; result f16 bits.
pub fn fma_f16<B: Be>(b: &mut B, a: B::V, c: B::V, d: B::V) -> B::V {
    let x = sem::f16_to_f32(b, a);
    let y = sem::f16_to_f32(b, c);
    let z = sem::f16_to_f32(b, d);
    let p = b.fmul(x, y); // exact: 11 x 11 bits
    let s = b.fadd(p, z);
    // TwoSum (Knuth): s + e == p + z exactly.
    let bb = b.fsub(s, p);
    let sbb = b.fsub(s, bb);
    let e1 = b.fsub(p, sbb);
    let e2 = b.fsub(z, bb);
    let e = b.fadd(e1, e2);
    let inexact = fcmp_nz(b, e);
    let abs_mask = b.k(0x7fff_ffff);
    let sabs = b.and(s, abs_mask);
    let inf = b.k(0x7f80_0000);
    let finite = b.ult(sabs, inf);
    let one = b.k(1);
    let odd = b.and(s, one);
    let even = b.xor(odd, one);
    let t = b.and(inexact, finite);
    let adjust = b.and(t, even);
    // Move s one ulp toward the exact value: magnitude grows iff sign(e) == sign(s).
    let k31 = b.k(31);
    let sneg = b.shr(s, k31);
    let z0 = b.k(0);
    let eneg = b.fcmp(FCmp::Lt, e, z0);
    let grow = b.eq(eneg, sneg);
    let minus1 = b.k(u32::MAX);
    let delta = b.sel(grow, one, minus1);
    let s_odd = b.add(s, delta);
    let r = b.sel(adjust, s_odd, s);
    sem::f32_to_f16_rne(b, r)
}

/// Evaluate a packed op on already-loaded source dwords. `Ok(None)`: not a packed op of this module.
/// `s[2]` is the third source (`mad`/`fma`); for `v_pk_fmac_f16` it is the old destination.
pub fn eval<B: Be>(b: &mut B, name: &str, s: [B::V; 3], sel: &PkSel) -> Result<Option<B::V>> {
    if !handles(name) {
        return Ok(None);
    }
    let float = is_float(name);
    let n = nsrc(name).max(if name == "v_pk_fmac_f16" { 3 } else { 0 });
    let mut out = [b.k(0); 2];
    for (lane, o) in out.iter_mut().enumerate() {
        let hi_lane = lane == 1;
        let pick = |k: usize| if hi_lane { sel.hi[k] } else { sel.lo[k] };
        let neg = |k: usize| if hi_lane { sel.neg_hi[k] } else { sel.neg_lo[k] };
        let mut op = [b.k(0); 3];
        for k in 0..n {
            let signed = matches!(name, "v_pk_max_i16" | "v_pk_min_i16") || (name == "v_pk_ashrrev_i16" && k == 1);
            let mut h = half(b, s[k], pick(k), signed && !float);
            if float && neg(k) {
                let sg = b.k(0x8000);
                h = b.xor(h, sg);
            }
            op[k] = h;
        }
        *o = match name {
            "v_pk_fma_f16" | "v_pk_fmac_f16" => fma_f16(b, op[0], op[1], op[2]),
            "v_pk_mul_f16" | "v_pk_min_f16" | "v_pk_max_f16" => {
                let x = sem::f16_to_f32(b, op[0]);
                let y = sem::f16_to_f32(b, op[1]);
                let r = match name {
                    "v_pk_mul_f16" => b.fmul(x, y),
                    "v_pk_min_f16" => b.fmin(x, y),
                    _ => b.fmax(x, y),
                };
                sem::f32_to_f16_rne(b, r)
            }
            "v_pk_add_i16" | "v_pk_add_u16" => b.add(op[0], op[1]),
            "v_pk_sub_i16" | "v_pk_sub_u16" => b.sub(op[0], op[1]),
            "v_pk_mul_lo_u16" => b.mul(op[0], op[1]),
            "v_pk_mad_i16" | "v_pk_mad_u16" => {
                let p = b.mul(op[0], op[1]);
                b.add(p, op[2])
            }
            // reversed shifts: S1 shifted by S0[3:0]
            "v_pk_lshlrev_b16" | "v_pk_lshrrev_b16" | "v_pk_ashrrev_i16" => {
                let m = b.k(15);
                let amt = b.and(op[0], m);
                match name {
                    "v_pk_lshlrev_b16" => b.shl(op[1], amt),
                    "v_pk_lshrrev_b16" => b.shr(op[1], amt),
                    _ => b.sar(op[1], amt),
                }
            }
            "v_pk_max_i16" | "v_pk_min_i16" => {
                let lt = b.slt(op[0], op[1]);
                if name == "v_pk_max_i16" { b.sel(lt, op[1], op[0]) } else { b.sel(lt, op[0], op[1]) }
            }
            _ => {
                // v_pk_max_u16 / v_pk_min_u16
                let lt = b.ult(op[0], op[1]);
                if name == "v_pk_max_u16" { b.sel(lt, op[1], op[0]) } else { b.sel(lt, op[0], op[1]) }
            }
        };
    }
    let r = pack(b, out[0], out[1]);
    if sel.clamp {
        if !float {
            bail!("clamp on integer {name}: no menu stage uses it and the 16-bit saturation point is unverified");
        }
        return Ok(Some(sem::pk_clamp_f16(b, r)));
    }
    Ok(Some(r))
}

/// Non-packed 16-bit integer shifts of VOP3 (`v_lshlrev_b16`, `v_lshrrev_b16`, `v_ashrrev_i16`): D = S1 shifted by
/// S0[3:0], 16-bit result zero-extended (the shared table's 16-bit-result convention; VOP3 `op_sel[3]` placement is
/// applied by the caller). Sources arrive already 16-bit selected by `sem::src16_mod`.
pub fn shift16_name(name: &str) -> bool {
    matches!(
        name,
        "v_lshlrev_b16" | "v_lshrrev_b16" | "v_ashrrev_i16" | "v_add_nc_u16" | "v_sub_nc_u16" | "v_mul_lo_u16"
    )
}

pub fn shift16<B: Be>(b: &mut B, name: &str, a: B::V, c: B::V) -> B::V {
    // plain 16-bit integer binaries share the entry point (wrap-around, low 16 bits)
    let m16 = b.k(0xffff);
    match name {
        "v_add_nc_u16" => {
            let r = b.add(a, c);
            return b.and(r, m16);
        }
        "v_sub_nc_u16" => {
            let r = b.sub(a, c);
            return b.and(r, m16);
        }
        "v_mul_lo_u16" => {
            let r = b.mul(a, c);
            return b.and(r, m16);
        }
        _ => {}
    }
    let m = b.k(15);
    let amt = b.and(a, m);
    let r = match name {
        "v_lshlrev_b16" => b.shl(c, amt),
        "v_lshrrev_b16" => {
            let v = b.and(c, m16);
            b.shr(v, amt)
        }
        _ => {
            let k16 = b.k(16);
            let t = b.shl(c, k16);
            let sx = b.sar(t, k16);
            b.sar(sx, amt)
        }
    };
    b.and(r, m16)
}

/// f16-destination `omod`/`clamp` for VOP2/VOP1/VOP3 (`v_max_f16 ... clamp`): applied on the widened value, then one
/// narrowing. omod 1 = x2, 2 = x4, 3 = /2 (exact scalings); clamp = [0,1] with NaN -> 0.
pub fn f16_result_mod<B: Be>(b: &mut B, r: B::V, omod: u8, clamp: bool) -> B::V {
    let mut f = sem::f16_to_f32(b, r);
    if omod != 0 {
        let k = b.k(match omod {
            1 => 2.0f32,
            2 => 4.0,
            _ => 0.5,
        }
        .to_bits());
        f = b.fmul(f, k);
    }
    if clamp {
        let z = b.k(0);
        let one = b.k(1.0f32.to_bits());
        let m = b.fmin(f, one);
        let c = b.fmax(m, z);
        let ok = b.fcmp(FCmp::Eq, f, f);
        f = b.sel(ok, c, z);
    }
    sem::f32_to_f16_rne(b, f)
}

/// Whether `name` produces an f16 result that `omod`/`clamp` apply to.
pub fn f16_float_dst(name: &str) -> bool {
    matches!(
        name,
        "v_add_f16" | "v_sub_f16" | "v_subrev_f16" | "v_mul_f16" | "v_fma_f16" | "v_min_f16" | "v_max_f16" | "v_mac_f16"
            | "v_fmac_f16" | "v_min3_f16" | "v_max3_f16" | "v_med3_f16" | "v_rcp_f16" | "v_sqrt_f16" | "v_rsq_f16"
    )
}
