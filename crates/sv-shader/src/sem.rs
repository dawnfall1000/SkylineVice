//! Backend-generic ALU semantics of the SR program instruction set.
//!
//! The same code drives (a) the CPU Wave64 reference interpreter (`V = u32`, one call per lane) and (b) the
//! SPIR-V emitter (`V` = SSA id). All values are 32-bit patterns; floating-point ops reinterpret them. Booleans
//! are 0/1 patterns. VALU results are the per-lane value; wave-level effects (masks, lane reads, memory) live in
//! the backends.
use anyhow::{Result, bail};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FCmp {
    Lt,
    Eq,
    Le,
    Gt,
    Lg,
    Ge,
    Nge,
    Nlg,
    Ngt,
    Nle,
    Neq,
    Nlt,
}

pub trait Be {
    type V: Copy;
    fn k(&mut self, x: u32) -> Self::V;
    fn add(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn sub(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn mul(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn mulhi_u(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn mulhi_s(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn and(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn or(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn xor(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn not(&mut self, a: Self::V) -> Self::V;
    /// Shifts use the low 5 bits of `n`.
    fn shl(&mut self, a: Self::V, n: Self::V) -> Self::V;
    fn shr(&mut self, a: Self::V, n: Self::V) -> Self::V;
    fn sar(&mut self, a: Self::V, n: Self::V) -> Self::V;
    fn ult(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn slt(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn eq(&mut self, a: Self::V, b: Self::V) -> Self::V;
    /// `c != 0 ? a : b`.
    fn sel(&mut self, c: Self::V, a: Self::V, b: Self::V) -> Self::V;
    fn brev(&mut self, a: Self::V) -> Self::V;
    /// Index of the lowest set bit, all-ones for 0.
    fn ctz(&mut self, a: Self::V) -> Self::V;
    fn popc(&mut self, a: Self::V) -> Self::V;
    // floating point
    fn fadd(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn fsub(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn fmul(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn ffma(&mut self, a: Self::V, b: Self::V, c: Self::V) -> Self::V;
    fn fmin(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn fmax(&mut self, a: Self::V, b: Self::V) -> Self::V;
    fn fneg(&mut self, a: Self::V) -> Self::V;
    fn fabs(&mut self, a: Self::V) -> Self::V;
    fn frcp(&mut self, a: Self::V) -> Self::V;
    fn frsq(&mut self, a: Self::V) -> Self::V;
    fn fsqrt(&mut self, a: Self::V) -> Self::V;
    fn fexp2(&mut self, a: Self::V) -> Self::V;
    fn flog2(&mut self, a: Self::V) -> Self::V;
    /// sin/cos of `2*pi*x`
    fn fsin(&mut self, a: Self::V) -> Self::V;
    fn fcos(&mut self, a: Self::V) -> Self::V;
    fn ffloor(&mut self, a: Self::V) -> Self::V;
    fn fceil(&mut self, a: Self::V) -> Self::V;
    fn ftrunc(&mut self, a: Self::V) -> Self::V;
    fn frne(&mut self, a: Self::V) -> Self::V;
    /// Ordered compare, or its negation for the `n*` forms; false/true as 0/1.
    fn fcmp(&mut self, c: FCmp, a: Self::V, b: Self::V) -> Self::V;
    fn f2u(&mut self, a: Self::V) -> Self::V;
    fn f2i(&mut self, a: Self::V) -> Self::V;
    fn u2f(&mut self, a: Self::V) -> Self::V;
    fn i2f(&mut self, a: Self::V) -> Self::V;
}

// ---- helpers over the primitives ------------------------------------------------------------------------------

fn fconst<B: Be>(b: &mut B, x: f32) -> B::V {
    b.k(x.to_bits())
}

/// `v_fract_f32`: x - floor(x), clamped just below 1.0.
fn ffract<B: Be>(b: &mut B, a: B::V) -> B::V {
    let f = b.ffloor(a);
    let d = b.fsub(a, f);
    let one_m = b.k(0x3f7f_ffff);
    b.fmin(d, one_m)
}

fn isnan<B: Be>(b: &mut B, a: B::V) -> B::V {
    let ab = b.fabs(a);
    let c = b.fcmp(FCmp::Eq, ab, ab);
    let one = b.k(1);
    b.xor(c, one)
}

pub fn fmed3<B: Be>(b: &mut B, x: B::V, y: B::V, z: B::V) -> B::V {
    // median = max(min(x,y), min(max(x,y), z))
    let mn = b.fmin(x, y);
    let mx = b.fmax(x, y);
    let t = b.fmin(mx, z);
    b.fmax(mn, t)
}

fn imed3<B: Be>(b: &mut B, x: B::V, y: B::V, z: B::V, signed: bool) -> B::V {
    let lt = |b: &mut B, p: B::V, q: B::V| if signed { b.slt(p, q) } else { b.ult(p, q) };
    let c = lt(b, x, y);
    let mn = b.sel(c, x, y);
    let mx = b.sel(c, y, x);
    let c2 = lt(b, mx, z);
    let t = b.sel(c2, mx, z);
    let c3 = lt(b, mn, t);
    b.sel(c3, t, mn)
}

/// f32 -> f16 bits (round to nearest even), low 16 bits of the result.
pub fn f32_to_f16_rne<B: Be>(b: &mut B, a: B::V) -> B::V {
    f32_to_f16(b, a, false)
}
/// f32 -> f16 bits (round toward zero; overflow saturates to the max finite value).
pub fn f32_to_f16_rtz<B: Be>(b: &mut B, a: B::V) -> B::V {
    f32_to_f16(b, a, true)
}
fn f32_to_f16<B: Be>(b: &mut B, a: B::V, rtz: bool) -> B::V {
    let k = |b: &mut B, x: u32| b.k(x);
    let sign = {
        let t = k(b, 16);
        let s = b.shr(a, t);
        let m = k(b, 0x8000);
        b.and(s, m)
    };
    let ab = {
        let m = k(b, 0x7fff_ffff);
        b.and(a, m)
    };
    let exp = {
        let t = k(b, 23);
        b.shr(ab, t)
    };
    let mant = {
        let m = k(b, 0x7f_ffff);
        b.and(ab, m)
    };
    // Normal half range (exp 113..=142): rebias, keep the top 10 mantissa bits, round.
    let e5 = {
        let c = k(b, 112);
        let d = b.sub(exp, c);
        let t = k(b, 10);
        b.shl(d, t)
    };
    let m10 = {
        let t = k(b, 13);
        b.shr(mant, t)
    };
    let mut normal = b.or(e5, m10);
    // Denormal half range (exp 102..=112, see is_den): shift the full significand.
    let sig = {
        let m = k(b, 0x80_0000);
        b.or(mant, m)
    };
    let dsh = {
        let c = k(b, 126);
        b.sub(c, exp)
    };
    let mut denorm = b.shr(sig, dsh);
    if !rtz {
        // Round to nearest even on the discarded bits of the normal path (13 bits).
        let low = {
            let m = k(b, 0x1fff);
            b.and(mant, m)
        };
        let half = k(b, 0x1000);
        let gt = b.ult(half, low);
        let eqh = b.eq(low, half);
        let odd = {
            let o = k(b, 1);
            b.and(normal, o)
        };
        let tie_up = b.and(eqh, odd);
        let up = b.or(gt, tie_up);
        normal = b.add(normal, up);
        // Denormal rounding: discarded bits = sig & ((1<<dsh)-1)
        let one = k(b, 1);
        let ones = b.shl(one, dsh);
        let mask = b.sub(ones, one);
        let lowd = b.and(sig, mask);
        let t1 = k(b, 1);
        let hd = {
            let sh = b.sub(dsh, t1);
            b.shl(one, sh)
        };
        let gtd = b.ult(hd, lowd);
        let eqd = b.eq(lowd, hd);
        let oddd = b.and(denorm, one);
        let tied = b.and(eqd, oddd);
        let upd = b.or(gtd, tied);
        denorm = b.add(denorm, upd);
    }
    // Select by exponent.
    let c143 = k(b, 143);
    let big = {
        let lt = b.ult(exp, c143);
        let one = k(b, 1);
        b.xor(lt, one)
    };
    let nan_inf = {
        let c = k(b, 255);
        b.eq(exp, c)
    };
    let is_nan = {
        let z = k(b, 0);
        let nz = b.eq(mant, z);
        let one = k(b, 1);
        let nnz = b.xor(nz, one);
        b.and(nan_inf, nnz)
    };
    let c113 = k(b, 113);
    let is_norm = {
        let lt = b.ult(exp, c113);
        let one = k(b, 1);
        b.xor(lt, one)
    };
    // r52 v2: exp 102 (2^-25 < |x| < 2^-24) still rounds up to the smallest f16 denormal (its tie at exactly 2^-25 goes to 0)
    let c103 = k(b, 102);
    let is_den = {
        let lt = b.ult(exp, c103);
        let one = k(b, 1);
        b.xor(lt, one)
    };
    let zero = k(b, 0);
    let mut r = b.sel(is_den, denorm, zero);
    r = b.sel(is_norm, normal, r);
    let ovf = if rtz { k(b, 0x7bff) } else { k(b, 0x7c00) };
    // normal-path rounding may carry into exp 31 (= inf), which is the correct RNE overflow result.
    r = b.sel(big, ovf, r);
    let inf = k(b, 0x7c00);
    r = b.sel(nan_inf, inf, r);
    let qnan = k(b, 0x7e00);
    r = b.sel(is_nan, qnan, r);
    b.or(r, sign)
}

/// f16 bits (low 16 bits of `a`) -> f32 pattern.
pub fn f16_to_f32<B: Be>(b: &mut B, a: B::V) -> B::V {
    let m16 = b.k(0xffff);
    let h = b.and(a, m16);
    let sign = {
        let m = b.k(0x8000);
        let s = b.and(h, m);
        let t = b.k(16);
        b.shl(s, t)
    };
    let exp = {
        let t = b.k(10);
        let s = b.shr(h, t);
        let m = b.k(0x1f);
        b.and(s, m)
    };
    let mant = {
        let m = b.k(0x3ff);
        b.and(h, m)
    };
    // Normal: (exp+112)<<23 | mant<<13. Inf/NaN: exp 31 -> 255.
    let normal = {
        let c = b.k(112);
        let e = b.add(exp, c);
        let t = b.k(23);
        let es = b.shl(e, t);
        let t13 = b.k(13);
        let ms = b.shl(mant, t13);
        b.or(es, ms)
    };
    let infnan = {
        let e = b.k(0xff << 23);
        let t13 = b.k(13);
        let ms = b.shl(mant, t13);
        b.or(e, ms)
    };
    // Denormal: mant * 2^-24 exactly, via float multiply.
    let den = {
        let f = b.u2f(mant);
        let sc = fconst(b, 5.960_464_5e-8);
        b.fmul(f, sc)
    };
    let c31 = b.k(31);
    let is_inf = b.eq(exp, c31);
    let z = b.k(0);
    let is_den = b.eq(exp, z);
    let mut r = b.sel(is_inf, infnan, normal);
    r = b.sel(is_den, den, r);
    b.or(r, sign)
}

/// `v_cmp_class_f32`.
fn fclass<B: Be>(b: &mut B, x: B::V, mask: B::V) -> B::V {
    let abs = {
        let m = b.k(0x7fff_ffff);
        b.and(x, m)
    };
    let neg = {
        let t = b.k(31);
        b.shr(x, t)
    };
    let zero = b.k(0);
    let one = b.k(1);
    let is_nan = {
        let c = b.k(0x7f80_0000);
        b.ult(c, abs)
    };
    let quiet = {
        let t = b.k(22);
        let s = b.shr(abs, t);
        b.and(s, one)
    };
    let is_inf = {
        let c = b.k(0x7f80_0000);
        b.eq(abs, c)
    };
    let is_zero = b.eq(abs, zero);
    let is_den = {
        let c = b.k(0x80_0000);
        let lt = b.ult(abs, c);
        let nz = b.xor(is_zero, one);
        b.and(lt, nz)
    };
    // class bit index
    let bit = |b: &mut B, n: u32| b.k(1 << n);
    let mut cls = zero;
    // NaN: bit0 signaling, bit1 quiet
    let nan_cls = {
        let b1 = bit(b, 1);
        let b0 = bit(b, 0);
        let sig = b.sel(quiet, b1, b0);
        b.sel(is_nan, sig, zero)
    };
    cls = b.or(cls, nan_cls);
    let pick = |b: &mut B, cond: B::V, neg_bit: u32, pos_bit: u32| {
        let nb = bit(b, neg_bit);
        let pb = bit(b, pos_bit);
        let v = b.sel(neg, nb, pb);
        let z = b.k(0);
        b.sel(cond, v, z)
    };
    let inf_c = {
        let c = b.eq(is_inf, one);
        pick(b, c, 2, 9)
    };
    cls = b.or(cls, inf_c);
    let zero_c = pick(b, is_zero, 5, 6);
    cls = b.or(cls, zero_c);
    let den_c = pick(b, is_den, 4, 7);
    cls = b.or(cls, den_c);
    // normal: not nan/inf/zero/denorm
    let normal = {
        let n1 = b.xor(is_nan, one);
        let n2 = b.xor(is_inf, one);
        let n3 = b.xor(is_zero, one);
        let n4 = b.xor(is_den, one);
        let a1 = b.and(n1, n2);
        let a2 = b.and(n3, n4);
        b.and(a1, a2)
    };
    let norm_c = pick(b, normal, 3, 8);
    cls = b.or(cls, norm_c);
    let hit = b.and(cls, mask);
    let z = b.k(0);
    let eqz = b.eq(hit, z);
    b.xor(eqz, one)
}

fn cube<B: Be>(b: &mut B, which: u8, x: B::V, y: B::V, z: B::V) -> B::V {
    let ax = b.fabs(x);
    let ay = b.fabs(y);
    let az = b.fabs(z);
    let zmaj = {
        let c1 = b.fcmp(FCmp::Ge, az, ax);
        let c2 = b.fcmp(FCmp::Ge, az, ay);
        b.and(c1, c2)
    };
    let ymaj = {
        let c = b.fcmp(FCmp::Ge, ay, ax);
        let one = b.k(1);
        let nz = b.xor(zmaj, one);
        b.and(c, nz)
    };
    let zero = fconst(b, 0.0);
    let zneg = b.fcmp(FCmp::Lt, z, zero);
    let yneg = b.fcmp(FCmp::Lt, y, zero);
    let xneg = b.fcmp(FCmp::Lt, x, zero);
    let sel3 = |b: &mut B, zv: B::V, yv: B::V, xv: B::V| {
        let t = b.sel(ymaj, yv, xv);
        b.sel(zmaj, zv, t)
    };
    match which {
        0 => {
            // cubeid
            let c5 = fconst(b, 5.0);
            let c4 = fconst(b, 4.0);
            let c3 = fconst(b, 3.0);
            let c2 = fconst(b, 2.0);
            let c1 = fconst(b, 1.0);
            let c0 = fconst(b, 0.0);
            let zv = b.sel(zneg, c5, c4);
            let yv = b.sel(yneg, c3, c2);
            let xv = b.sel(xneg, c1, c0);
            sel3(b, zv, yv, xv)
        }
        1 => {
            // cubesc
            let nx = b.fneg(x);
            let zv = b.sel(zneg, nx, x);
            let nz = b.fneg(z);
            let xv = b.sel(xneg, z, nz);
            sel3(b, zv, x, xv)
        }
        2 => {
            // cubetc
            let ny = b.fneg(y);
            let nz = b.fneg(z);
            let yv = b.sel(yneg, nz, z);
            sel3(b, ny, yv, ny)
        }
        _ => {
            let two = fconst(b, 2.0);
            let zz = b.fmul(two, z);
            let yy = b.fmul(two, y);
            let xx = b.fmul(two, x);
            sel3(b, zz, yy, xx)
        }
    }
}

/// Operands of a VALU op already resolved to values (input modifiers applied by the caller).
pub struct ValuIn<V> {
    pub s: [V; 3],
    /// Current value of the destination (for `v_mac_f32`, `v_fmac_f32`).
    pub old: V,
}

/// Ops that only need per-lane operand values. Wave-level ops (lane reads/writes, compares into masks, carry,
/// `cndmask`, `movrels`, memory) are `None`.
pub fn valu<B: Be>(b: &mut B, name: &str, i: ValuIn<B::V>) -> Result<Option<B::V>> {
    let [a, c, d] = i.s;
    let one = b.k(1);
    let r = match name {
        "v_mov_b32" => a,
        "v_cvt_f32_i32" => b.i2f(a),
        "v_cvt_f32_u32" => b.u2f(a),
        "v_cvt_u32_f32" => b.f2u(a),
        "v_cvt_i32_f32" => b.f2i(a),
        "v_cvt_flr_i32_f32" => {
            let f = b.ffloor(a);
            b.f2i(f)
        }
        "v_cvt_off_f32_i4" => {
            // signed 4-bit value / 16
            let m = b.k(0xf);
            let n = b.and(a, m);
            let t = b.k(28);
            let s = b.shl(n, t);
            let si = b.sar(s, t);
            let f = b.i2f(si);
            let inv = fconst(b, 0.0625);
            b.fmul(f, inv)
        }
        "v_cvt_f32_ubyte0" | "v_cvt_f32_ubyte1" | "v_cvt_f32_ubyte2" | "v_cvt_f32_ubyte3" => {
            let n = u32::from(name.as_bytes()[name.len() - 1] - b'0') * 8;
            let sh = b.k(n);
            let s = b.shr(a, sh);
            let m = b.k(0xff);
            let v = b.and(s, m);
            b.u2f(v)
        }
        "v_cvt_f16_f32" => f32_to_f16_rne(b, a),
        "v_cvt_f32_f16" => f16_to_f32(b, a),
        "v_fract_f32" => ffract(b, a),
        "v_trunc_f32" => b.ftrunc(a),
        "v_ceil_f32" => b.fceil(a),
        "v_rndne_f32" => b.frne(a),
        "v_floor_f32" => b.ffloor(a),
        "v_exp_f32" => b.fexp2(a),
        "v_log_f32" => b.flog2(a),
        "v_rcp_f32" | "v_rcp_iflag_f32" => b.frcp(a),
        "v_rsq_f32" => b.frsq(a),
        "v_sqrt_f32" => b.fsqrt(a),
        "v_sin_f32" => b.fsin(a),
        "v_cos_f32" => b.fcos(a),
        "v_ffbl_b32" => b.ctz(a),
        "v_rcp_f16" => {
            let f = f16_to_f32(b, a);
            let r = b.frcp(f);
            f32_to_f16_rne(b, r)
        }
        // VOP2 / VOP3
        "v_add_f32" => b.fadd(a, c),
        "v_sub_f32" => b.fsub(a, c),
        "v_subrev_f32" => b.fsub(c, a),
        "v_mul_f32" => b.fmul(a, c),
        "v_mul_u32_u24" => {
            let m = b.k(0xff_ffff);
            let x = b.and(a, m);
            let y = b.and(c, m);
            b.mul(x, y)
        }
        "v_mad_u32_u24" => {
            let m = b.k(0xff_ffff);
            let x = b.and(a, m);
            let y = b.and(c, m);
            let p = b.mul(x, y);
            b.add(p, d)
        }
        "v_min_f32" => b.fmin(a, c),
        "v_max_f32" => b.fmax(a, c),
        "v_min_i32" => {
            let lt = b.slt(a, c);
            b.sel(lt, a, c)
        }
        "v_max_i32" => {
            let lt = b.slt(a, c);
            b.sel(lt, c, a)
        }
        "v_min_u32" => {
            let lt = b.ult(a, c);
            b.sel(lt, a, c)
        }
        "v_max_u32" => {
            let lt = b.ult(a, c);
            b.sel(lt, c, a)
        }
        "v_lshrrev_b32" => b.shr(c, a),
        "v_ashrrev_i32" => b.sar(c, a),
        "v_lshlrev_b32" => b.shl(c, a),
        "v_and_b32" => b.and(a, c),
        "v_or_b32" => b.or(a, c),
        "v_xor_b32" => b.xor(a, c),
        "v_mac_f32" => {
            let p = b.fmul(a, c);
            b.fadd(p, i.old)
        }
        "v_fmac_f32" => b.ffma(a, c, i.old),
        // v_madmk: D = S0*K + S1 (K is the literal, delivered as s[2]); v_madak: D = S0*S1 + K
        "v_madmk_f32" => {
            let p = b.fmul(a, d);
            b.fadd(p, c)
        }
        "v_madak_f32" => {
            let p = b.fmul(a, c);
            b.fadd(p, d)
        }
        "v_fmaak_f32" => b.ffma(a, c, d),
        "v_add_nc_u32" | "v_add_i32" => b.add(a, c),
        "v_sub_nc_u32" => b.sub(a, c),
        "v_subrev_nc_u32" => b.sub(c, a),
        "v_cvt_pkrtz_f16_f32" => {
            let lo = f32_to_f16_rtz(b, a);
            let hi = f32_to_f16_rtz(b, c);
            let t = b.k(16);
            let h = b.shl(hi, t);
            b.or(lo, h)
        }
        "v_add_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let s = b.fadd(x, y);
            f32_to_f16_rne(b, s)
        }
        // r43 j2: f16 min through exact f32 widening; the f32 min returns one operand, so rounding back is exact.
        "v_min_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let m = b.fmin(x, y);
            f32_to_f16_rne(b, m)
        }
        "v_mul_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let s = b.fmul(x, y);
            f32_to_f16_rne(b, s)
        }
        "v_fma_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let z = f16_to_f32(b, d);
            let s = b.ffma(x, y, z);
            f32_to_f16_rne(b, s)
        }
        // VOP3-only
        "v_mad_f32" => {
            let p = b.fmul(a, c);
            b.fadd(p, d)
        }
        "v_fma_f32" => b.ffma(a, c, d),
        "v_cubeid_f32" => cube(b, 0, a, c, d),
        "v_cubesc_f32" => cube(b, 1, a, c, d),
        "v_cubetc_f32" => cube(b, 2, a, c, d),
        "v_cubema_f32" => cube(b, 3, a, c, d),
        "v_bfe_u32" => {
            let m31 = b.k(31);
            let off = b.and(c, m31);
            let w = b.and(d, m31);
            let s = b.shr(a, off);
            let sh1 = b.shl(one, w);
            let mask = b.sub(sh1, one);
            // width 0 -> 0; width 32 handled by the low-5-bit rule (as hardware: width&31)
            b.and(s, mask)
        }
        "v_bfe_i32" => {
            let m31 = b.k(31);
            let off = b.and(c, m31);
            let w = b.and(d, m31);
            let c32 = b.k(32);
            let ow = b.add(off, w);
            let left0 = b.sub(c32, ow);
            let zero = b.k(0);
            let neg = b.slt(left0, zero);
            let left = b.sel(neg, zero, left0);
            let right = b.sub(c32, w);
            let sl = b.shl(a, left);
            let sr = b.sar(sl, right);
            let wz = b.eq(w, zero);
            b.sel(wz, zero, sr)
        }
        "v_bfi_b32" => {
            let x = b.and(a, c);
            let na = b.not(a);
            let y = b.and(na, d);
            b.or(x, y)
        }
        "v_min3_f32" => {
            let m = b.fmin(a, c);
            b.fmin(m, d)
        }
        "v_max3_f32" => {
            let m = b.fmax(a, c);
            b.fmax(m, d)
        }
        "v_med3_f32" => fmed3(b, a, c, d),
        "v_min3_i32" | "v_min3_u32" => {
            let sg = name.ends_with("i32");
            let lt = if sg { b.slt(a, c) } else { b.ult(a, c) };
            let m = b.sel(lt, a, c);
            let lt2 = if sg { b.slt(m, d) } else { b.ult(m, d) };
            b.sel(lt2, m, d)
        }
        "v_max3_i32" | "v_max3_u32" => {
            let sg = name.ends_with("i32");
            let gt = if sg { b.slt(c, a) } else { b.ult(c, a) };
            let m = b.sel(gt, a, c);
            let gt2 = if sg { b.slt(d, m) } else { b.ult(d, m) };
            b.sel(gt2, m, d)
        }
        "v_med3_i32" => imed3(b, a, c, d, true),
        "v_mul_lo_u32" => b.mul(a, c),
        "v_mul_hi_u32" => b.mulhi_u(a, c),
        "v_xad_u32" => {
            let x = b.xor(a, c);
            b.add(x, d)
        }
        "v_lshl_add_u32" => {
            let s = b.shl(a, c);
            b.add(s, d)
        }
        "v_ldexp_f32" => {
            // a * 2^(int c): build the scale by exponent arithmetic in two steps to avoid overflow of 2^c.
            let lim_hi = b.k(255);
            let lim_lo = b.k((-255i32) as u32);
            let lt = b.slt(c, lim_lo);
            let cl = b.sel(lt, lim_lo, c);
            let gt = b.slt(lim_hi, cl);
            let cc = b.sel(gt, lim_hi, cl);
            // split cc into two halves (each within [-127,127])
            let t = b.k(1);
            let half = b.sar(cc, t);
            let rest = b.sub(cc, half);
            let mk = |b: &mut B, e: B::V| {
                let bias = b.k(127);
                let be = b.add(e, bias);
                let t23 = b.k(23);
                b.shl(be, t23)
            };
            let s1 = mk(b, half);
            let s2 = mk(b, rest);
            let r1 = b.fmul(a, s1);
            b.fmul(r1, s2)
        }
        "v_bcnt_u32_b32" => {
            let p = b.popc(a);
            b.add(p, c)
        }
        "v_add3_u32" => {
            let s = b.add(a, c);
            b.add(s, d)
        }
        "v_lshl_or_b32" => {
            let s = b.shl(a, c);
            b.or(s, d)
        }
        "v_and_or_b32" => {
            let x = b.and(a, c);
            b.or(x, d)
        }
        "v_or3_b32" => {
            let x = b.or(a, c);
            b.or(x, d)
        }
        "v_cvt_pk_u8_f32" => {
            // D = (sat_u8(S0) << (8*S1[1:0])) | (S2 & ~(0xff << (8*S1[1:0])))
            let zero = fconst(b, 0.0);
            let mx = fconst(b, 255.0);
            let t = b.fmax(a, zero);
            let t = b.fmin(t, mx);
            let r = b.frne(t);
            let u = b.f2u(r);
            let m3 = b.k(3);
            let sh = b.and(c, m3);
            let t8 = b.k(3);
            let sh8 = b.shl(sh, t8);
            let v = b.shl(u, sh8);
            let ff = b.k(0xff);
            let m = b.shl(ff, sh8);
            let nm = b.not(m);
            let keep = b.and(d, nm);
            b.or(v, keep)
        }
        // r44 k1: ops reached once the decode span covers the full r43 inventory (RDNA ISA definitions).
        "v_not_b32" => b.not(a),
        "v_bfrev_b32" => b.brev(a),
        // first one bit from the MSB; 0xffffffff when S0 == 0 (`ctz` of 0 is all ones on every backend)
        "v_ffbh_u32" => {
            let r = b.brev(a);
            b.ctz(r)
        }
        "v_xor3_b32" => {
            let x = b.xor(a, c);
            b.xor(x, d)
        }
        // D = ((1 << S0[4:0]) - 1) << S1[4:0]
        "v_bfm_b32" => {
            let m31 = b.k(31);
            let w = b.and(a, m31);
            let off = b.and(c, m31);
            let sh = b.shl(one, w);
            let m = b.sub(sh, one);
            b.shl(m, off)
        }
        // D = ({S0, S1} >> S2[4:0])[31:0]; alignbyte shifts by 8 * S2[1:0]
        "v_alignbit_b32" | "v_alignbyte_b32" => {
            let n = if name == "v_alignbit_b32" {
                let m31 = b.k(31);
                b.and(d, m31)
            } else {
                let m3 = b.k(3);
                let k3 = b.k(3);
                let x = b.and(d, m3);
                b.shl(x, k3)
            };
            let lo = b.shr(c, n);
            // S0 << (32 - n) without a 32-bit shift: (S0 << 1) << (31 - n)
            let m31 = b.k(31);
            let inv = b.sub(m31, n);
            let s1 = b.shl(a, one);
            let hi = b.shl(s1, inv);
            b.or(lo, hi)
        }
        "v_med3_u32" => imed3(b, a, c, d, false),
        "v_mul_hi_i32" => b.mulhi_s(a, c),
        // D = |S0 - S1| + S2 (unsigned)
        "v_sad_u32" => {
            let lt = b.ult(a, c);
            let x = b.sub(c, a);
            let y = b.sub(a, c);
            let ad = b.sel(lt, x, y);
            b.add(ad, d)
        }
        // f16 arithmetic through exact f32 widening, as v_add_f16 / v_min_f16 (binary16 -> binary32 double
        // rounding is innocuous for + - * since 24 >= 2*11 + 2; max returns one operand)
        "v_sub_f16" | "v_subrev_f16" | "v_max_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let s = match name {
                "v_sub_f16" => b.fsub(x, y),
                "v_subrev_f16" => b.fsub(y, x),
                _ => b.fmax(x, y),
            };
            f32_to_f16_rne(b, s)
        }
        // three-operand f16 min/max/median: the f32 forms return one widened operand, so narrowing is exact
        "v_min3_f16" | "v_max3_f16" | "v_med3_f16" => {
            let x = f16_to_f32(b, a);
            let y = f16_to_f32(b, c);
            let z = f16_to_f32(b, d);
            let s = match name {
                "v_min3_f16" => {
                    let m = b.fmin(x, y);
                    b.fmin(m, z)
                }
                "v_max3_f16" => {
                    let m = b.fmax(x, y);
                    b.fmax(m, z)
                }
                _ => fmed3(b, x, y, z),
            };
            f32_to_f16_rne(b, s)
        }
        "v_sqrt_f16" | "v_rsq_f16" | "v_exp_f16" | "v_sin_f16" | "v_cos_f16" => {
            let x = f16_to_f32(b, a);
            let s = match name {
                "v_sqrt_f16" => b.fsqrt(x),
                "v_rsq_f16" => b.frsq(x),
                "v_exp_f16" => b.fexp2(x),
                "v_sin_f16" => b.fsin(x),
                _ => b.fcos(x),
            };
            f32_to_f16_rne(b, s)
        }
        // f16 -> u16, saturating (NaN and negatives -> 0)
        "v_cvt_u16_f16" => {
            let x = f16_to_f32(b, a);
            let u = b.f2u(x);
            let mx = b.k(0xffff);
            let big = b.ult(mx, u);
            b.sel(big, mx, u)
        }
        // D = (int)floor(S0 + 0.5)
        "v_cvt_rpi_i32_f32" => {
            let h = fconst(b, 0.5);
            let s = b.fadd(a, h);
            let f = b.ffloor(s);
            b.f2i(f)
        }
        // D = {sat_u16(S1), sat_u16(S0)}
        "v_cvt_pk_u16_u32" => {
            let mx = b.k(0xffff);
            let ga = b.ult(mx, a);
            let lo = b.sel(ga, mx, a);
            let gc = b.ult(mx, c);
            let hi0 = b.sel(gc, mx, c);
            let k16 = b.k(16);
            let hi = b.shl(hi0, k16);
            b.or(lo, hi)
        }
        // D = {unorm16(S1), unorm16(S0)}: clamp to [0, 1] (NaN -> 0), scale by 65535, round to nearest even
        "v_cvt_pknorm_u16_f32" => {
            let unorm = |b: &mut B, x: B::V| {
                let z = fconst(b, 0.0);
                let o = fconst(b, 1.0);
                let nan = isnan(b, x);
                let lo = b.fmax(x, z);
                let cl = b.fmin(lo, o);
                let v = b.sel(nan, z, cl);
                let s = fconst(b, 65535.0);
                let m = b.fmul(v, s);
                let r = b.frne(m);
                b.f2u(r)
            };
            let lo = unorm(b, a);
            let hi0 = unorm(b, c);
            let k16 = b.k(16);
            let hi = b.shl(hi0, k16);
            b.or(lo, hi)
        }
        // D = {S1.f16, S0.f16} (op_sel / modifiers refused by the caller)
        "v_pack_b32_f16" => {
            let m = b.k(0xffff);
            let lo = b.and(a, m);
            let k16 = b.k(16);
            let hi = b.shl(c, k16);
            b.or(lo, hi)
        }
        _ => return Ok(None),
    };
    Ok(Some(r))
}

#[cfg(test)]
mod r44_k1_tests {
    use super::*;
    use crate::cpu::Cpu;

    fn v(name: &str, a: u32, c: u32, d: u32) -> u32 {
        valu(&mut Cpu, name, ValuIn { s: [a, c, d], old: 0 }).unwrap().unwrap()
    }

    #[test]
    fn bit_ops() {
        assert_eq!(v("v_ffbh_u32", 0x0001_0000, 0, 0), 15);
        assert_eq!(v("v_ffbh_u32", 0, 0, 0), u32::MAX);
        assert_eq!(v("v_bfm_b32", 4, 8, 0), 0xf00);
        assert_eq!(v("v_alignbit_b32", 0x1234_5678, 0x9abc_def0, 8), 0x789a_bcde);
        assert_eq!(v("v_alignbit_b32", 0x1234_5678, 0x9abc_def0, 0), 0x9abc_def0);
        assert_eq!(v("v_alignbyte_b32", 0x1234_5678, 0x9abc_def0, 1), 0x789a_bcde);
        assert_eq!(v("v_sad_u32", 3, 10, 5), 12);
        assert_eq!(v("v_cvt_pk_u16_u32", 0x1_0000, 7, 0), 0x0007_ffff);
        assert_eq!(v("v_med3_f16", 0x3c00, 0x4000, 0x3800), 0x3c00); // med(1, 2, 0.5) = 1
    }

    #[test]
    fn scalar_ops() {
        let s = |name: &str, a: [u32; 2], b: [u32; 2]| {
            salu(&mut Cpu, name, SIn { a, b, scc: 0, old: [0, 0], exec: [0xf, 0] }).unwrap().unwrap()
        };
        assert_eq!(s("s_ff1_i32_b64", [0, 0x10], [0, 0]).d[0], 36);
        assert_eq!(s("s_ff1_i32_b64", [0, 0], [0, 0]).d[0], u32::MAX);
        assert_eq!(s("s_flbit_i32_b32", [1, 0], [0, 0]).d[0], 31);
        assert_eq!(s("s_abs_i32", [(-5i32) as u32, 0], [0, 0]).d[0], 5);
        assert_eq!(s("s_ashr_i32", [0x8000_0000, 0], [35, 0]).d[0], 0xf000_0000);
        let r = s("s_bitreplicate_b64_b32", [0x8000_0001, 0], [0, 0]);
        assert_eq!((r.d[0], r.d[1]), (3, 0xc000_0000));
        // shifted-out bits set SCC (RDNA ISA S_LSHL*_ADD_U32)
        assert_eq!(s("s_lshl3_add_u32", [0x2000_0000, 0], [0, 0]).scc, Some(1));
        let r = s("s_andn1_saveexec_b32", [0x3, 0], [0, 0]);
        assert_eq!((r.d[0], r.exec.map(|e| e[0])), (0xf, Some(0xc)));
        assert_eq!(s("s_pack_hh_b32_b16", [0x1234_5678, 0], [0x9abc_def0, 0]).d[0], 0x9abc_1234);
    }

    #[test]
    fn scalar_bitcmp_zero_and_one_mask_the_bit_index() {
        // standard_vehicle_2lyr 0-5276 at 0x94: s_bitcmp0_b32 s90, 13.
        let code: Vec<_> = [0xbf0c_8d5au32, 0xbf81_0000].into_iter().flat_map(u32::to_le_bytes).collect();
        let program = crate::decode::decode_program_general(&code).unwrap();
        assert_eq!(program.stop, None);
        let name = program.ins[0].name;
        assert_eq!(name, "s_bitcmp0_b32");
        for index in [13, 45, 31, u32::MAX] {
            let mask = 1u32 << (index & 31);
            for (value, bit) in [(mask, 1), (!mask, 0)] {
                assert_eq!(scmp(&mut Cpu, name, value, index).unwrap(), Some(1 ^ bit));
                assert_eq!(scmp(&mut Cpu, "s_bitcmp1_b32", value, index).unwrap(), Some(bit));
            }
        }
    }

    #[test]
    fn scalar_signed_bit_field_extract() {
        for (src, control, expected) in [
            // The low signed halves used by meshlet_culling CS656 at 0x1cc and 0x1d4.
            (0xabcd_8001, 0x0010_0000, 0xffff_8001u32),
            (0xabcd_7fff, 0x0010_0000, 0x7fff),
            (0xffff_0000, 0x0010_0000, 0),
            (0x0000_00a0, 0x0004_0004, 0xffff_fffa),
            (0xffff_ffff, 0x0000_001f, 0),
            (0x8000_0001, 0x0020_0000, 0x8000_0001),
            (0x9000_0000, 0x0008_001c, 0xffff_fff9),
            (0x8000_0000, 0x0040_003f, 0xffff_ffff),
        ] {
            let input = SIn {
                a: [src, 0],
                b: [control, 0],
                scc: u32::from(expected == 0),
                old: [0; 2],
                exec: [0; 2],
            };
            let r = salu(&mut Cpu, "s_bfe_i32", input).unwrap().unwrap();
            assert_eq!(r.dwords, 1);
            assert_eq!(r.d[0], expected, "src={src:#x} control={control:#x}");
            assert_eq!(r.scc, Some(u32::from(expected != 0)));
        }
    }

    #[test]
    fn f16_operands() {
        let mut b = Cpu;
        assert_eq!(src16_mod(&mut b, 0x3c00_4000, true, false, true), 0xbc00);
        assert_eq!(dst16_hi(&mut b, 0x0000_4000, 0x1111_2222), 0x4000_2222);
        assert_eq!(vcmp(&mut b, "v_cmp_lt_i16", 0xffff, 0x0001).unwrap(), 1); // -1 < 1
        assert_eq!(vcmp(&mut b, "v_cmp_lt_u16", 0xffff, 0x0001).unwrap(), 0);
        assert_eq!(vcmp(&mut b, "v_cmp_u_f32", 0x7fc0_0000, 0).unwrap(), 1);
    }
}

// ---- 16-bit VOP3 operands (r44 k1) ---------------------------------------------------------------------------

/// Non-packed VALU op whose sources are 16-bit (`_f16` / `_u16` / `_i16` / `_b16` operand type), excluding the
/// f32-source conversions and the packed / mix forms, which decode their own op_sel and modifiers.
pub fn is_src16(n: &str) -> bool {
    if n.starts_with("v_pk_") || n.starts_with("v_mad_mix") || n.starts_with("v_fma_mix") || n.starts_with("v_interp_") {
        return false;
    }
    if matches!(n, "v_cvt_pkrtz_f16_f32" | "v_cvt_f16_f32" | "v_cvt_pknorm_u16_f32" | "v_cvt_pknorm_i16_f32" | "v_cvt_pk_u16_u32" | "v_cvt_pk_i16_i32") {
        return false;
    }
    ["_f16", "_u16", "_i16", "_b16"].iter().any(|s| n.ends_with(s))
}

/// VALU ops of the shared table whose result is one 16-bit half: VOP3 `op_sel[3]` writes it to D[31:16] and keeps
/// D[15:0] (RDNA ISA VOP3 op_sel). Without `op_sel[3]` the result keeps this table's zero-extended convention.
pub fn is_dst16(n: &str) -> bool {
    matches!(
        n,
        "v_add_f16" | "v_sub_f16" | "v_subrev_f16" | "v_mul_f16" | "v_fma_f16" | "v_min_f16" | "v_max_f16" | "v_rcp_f16"
            | "v_min3_f16" | "v_max3_f16" | "v_med3_f16"
            | "v_sqrt_f16" | "v_rsq_f16" | "v_exp_f16" | "v_sin_f16" | "v_cos_f16" | "v_cvt_u16_f16" | "v_cvt_f16_f32"
            | "v_lshlrev_b16" | "v_lshrrev_b16" | "v_ashrrev_i16" | "v_add_nc_u16" | "v_sub_nc_u16" | "v_mul_lo_u16"
    )
}

/// One 16-bit VOP3 source: `op_sel[k]` selects S[31:16], then f16 `abs` clears bit 15 and `neg` flips it.
pub fn src16_mod<B: Be>(b: &mut B, x: B::V, hi: bool, abs: bool, neg: bool) -> B::V {
    let x = if hi {
        let k16 = b.k(16);
        b.shr(x, k16)
    } else {
        x
    };
    let m = b.k(if abs { 0x7fff } else { 0xffff });
    let x = b.and(x, m);
    if neg {
        let s = b.k(0x8000);
        b.xor(x, s)
    } else {
        x
    }
}

/// Write a 16-bit result to D[31:16] keeping D[15:0] (`op_sel[3]`).
pub fn dst16_hi<B: Be>(b: &mut B, r: B::V, old: B::V) -> B::V {
    let m = b.k(0xffff);
    let lo = b.and(old, m);
    let rl = b.and(r, m);
    let k16 = b.k(16);
    let hi = b.shl(rl, k16);
    b.or(lo, hi)
}

/// `v_cmp*` condition on already-modified operands.
pub fn vcmp<B: Be>(b: &mut B, name: &str, x: B::V, y: B::V) -> Result<B::V> {
    let n = name.strip_prefix("v_cmpx_").or_else(|| name.strip_prefix("v_cmp_")).unwrap_or("");
    let (kind, ty) = n.rsplit_once('_').unwrap_or((n, ""));
    let fc = |c: FCmp, b: &mut B, x, y| b.fcmp(c, x, y);
    Ok(match (ty, kind) {
        ("f32", "lt") => fc(FCmp::Lt, b, x, y),
        ("f32", "eq") => fc(FCmp::Eq, b, x, y),
        ("f32", "le") => fc(FCmp::Le, b, x, y),
        ("f32", "gt") => fc(FCmp::Gt, b, x, y),
        ("f32", "lg") => fc(FCmp::Lg, b, x, y),
        ("f32", "ge") => fc(FCmp::Ge, b, x, y),
        ("f32", "nge") => fc(FCmp::Nge, b, x, y),
        ("f32", "nlg") => fc(FCmp::Nlg, b, x, y),
        ("f32", "ngt") => fc(FCmp::Ngt, b, x, y),
        ("f32", "nle") => fc(FCmp::Nle, b, x, y),
        ("f32", "neq") => fc(FCmp::Neq, b, x, y),
        ("f32", "nlt") => fc(FCmp::Nlt, b, x, y),
        ("f32", "class") => fclass(b, x, y),
        // r44 k1: unordered (either operand NaN) / ordered (neither); f16 operands widen exactly (NaN stays NaN)
        ("f32", "u") | ("f32", "o") | ("f16", "u") | ("f16", "o") => {
            let (x, y) = if ty == "f16" { (f16_to_f32(b, x), f16_to_f32(b, y)) } else { (x, y) };
            let nx = isnan(b, x);
            let ny = isnan(b, y);
            let u = b.or(nx, ny);
            if kind == "u" {
                u
            } else {
                let o = one_v(b);
                b.xor(u, o)
            }
        }
        // r44 k1: every ordered/unordered f16 compare on the exactly widened values (class is not widened: an
        // f16 denormal widens to an f32 normal)
        ("f16", k) if k != "class" => {
            let fx = f16_to_f32(b, x);
            let fy = f16_to_f32(b, y);
            let c = match k {
                "lt" => FCmp::Lt,
                "eq" => FCmp::Eq,
                "le" => FCmp::Le,
                "gt" => FCmp::Gt,
                "lg" => FCmp::Lg,
                "ge" => FCmp::Ge,
                "nge" => FCmp::Nge,
                "nlg" => FCmp::Nlg,
                "ngt" => FCmp::Ngt,
                "nle" => FCmp::Nle,
                "neq" => FCmp::Neq,
                "nlt" => FCmp::Nlt,
                _ => bail!("compare {name} not implemented"),
            };
            fc(c, b, fx, fy)
        }
        // r44 k1: 16-bit integer compares read S[15:0] (zero- or sign-extended)
        ("u16", k) | ("i16", k) => {
            let k16 = b.k(16);
            let ext = |b: &mut B, v: B::V| {
                let s = b.shl(v, k16);
                if ty == "i16" { b.sar(s, k16) } else { b.shr(s, k16) }
            };
            let (x, y) = (ext(b, x), ext(b, y));
            let n32 = format!("v_cmp_{k}_{}", if ty == "i16" { "i32" } else { "u32" });
            return vcmp(b, &n32, x, y);
        }
        ("u32", k) | ("i32", k) => {
            let signed = ty == "i32";
            let lt = |b: &mut B, p, q| if signed { b.slt(p, q) } else { b.ult(p, q) };
            match k {
                "lt" => lt(b, x, y),
                "gt" => lt(b, y, x),
                "le" => {
                    let g = lt(b, y, x);
                    let o = one_v(b);
                    b.xor(g, o)
                }
                "ge" => {
                    let l = lt(b, x, y);
                    let o = one_v(b);
                    b.xor(l, o)
                }
                "eq" => b.eq(x, y),
                "ne" => {
                    let e = b.eq(x, y);
                    let o = one_v(b);
                    b.xor(e, o)
                }
                _ => bail!("{name}"),
            }
        }
        _ => bail!("compare {name} not implemented"),
    })
}

fn one_v<B: Be>(b: &mut B) -> B::V {
    b.k(1)
}

// ---- scalar ALU -------------------------------------------------------------------------------------------------

pub struct SIn<V> {
    /// ssrc0 / ssrc1 as (lo, hi); 32-bit ops read only `[0]`.
    pub a: [V; 2],
    pub b: [V; 2],
    pub scc: V,
    /// Current destination value (read-modify ops).
    pub old: [V; 2],
    /// EXEC (lo, hi) for the `saveexec` family; the destination receives the old EXEC.
    pub exec: [V; 2],
}

pub struct SOut<V> {
    pub d: [V; 2],
    /// Number of destination dwords written (0, 1 or 2).
    pub dwords: u8,
    pub scc: Option<V>,
    pub exec: Option<[V; 2]>,
}

fn nonzero<B: Be>(b: &mut B, x: B::V) -> B::V {
    let z = b.k(0);
    let e = b.eq(x, z);
    let o = b.k(1);
    b.xor(e, o)
}

fn shl64<B: Be>(b: &mut B, lo: B::V, hi: B::V, n: B::V) -> [B::V; 2] {
    let m = b.k(63);
    let n = b.and(n, m);
    let c32 = b.k(32);
    let big = {
        let lt = b.ult(n, c32);
        let o = b.k(1);
        b.xor(lt, o)
    };
    let m31 = b.k(31);
    let n5 = b.and(n, m31);
    let nlo = b.shl(lo, n5);
    let one = b.k(1);
    let inv = b.sub(m31, n5);
    let carry = {
        let t = b.shr(lo, one);
        b.shr(t, inv)
    };
    let nhi = {
        let t = b.shl(hi, n5);
        b.or(t, carry)
    };
    let zero = b.k(0);
    let rlo = b.sel(big, zero, nlo);
    let rhi = b.sel(big, nlo, nhi);
    [rlo, rhi]
}

#[test]
fn logical_shift_pair_matches_six_bit_counts_across_word_boundaries() {
    let value = 0x8123_4567_fedc_ba98u64;
    for count in [0, 1, 31, 32, 33, 63, 64, 65, u32::MAX] {
        let expected = value.wrapping_shr(count);
        assert_eq!(
            shr64(&mut crate::cpu::Cpu, value as u32, (value >> 32) as u32, count),
            [expected as u32, (expected >> 32) as u32],
            "count {count}"
        );
    }
}

pub(crate) fn shr64<B: Be>(b: &mut B, lo: B::V, hi: B::V, n: B::V) -> [B::V; 2] {
    let m = b.k(63);
    let n = b.and(n, m);
    let c32 = b.k(32);
    let big = {
        let lt = b.ult(n, c32);
        let o = b.k(1);
        b.xor(lt, o)
    };
    let m31 = b.k(31);
    let n5 = b.and(n, m31);
    let nhi = b.shr(hi, n5);
    let one = b.k(1);
    let inv = b.sub(m31, n5);
    let carry = {
        let t = b.shl(hi, one);
        b.shl(t, inv)
    };
    let nlo = {
        let t = b.shr(lo, n5);
        b.or(t, carry)
    };
    let zero = b.k(0);
    let rlo = b.sel(big, nhi, nlo);
    let rhi = b.sel(big, zero, nhi);
    [rlo, rhi]
}

/// Scalar ALU ops except branches and memory. `None` = not a scalar ALU op of this table.
pub fn salu<B: Be>(b: &mut B, name: &str, i: SIn<B::V>) -> Result<Option<SOut<B::V>>> {
    let z = b.k(0);
    let o1 = b.k(1);
    let [a0, a1] = i.a;
    let [b0, b1] = i.b;
    let one32 = |d: B::V, scc: Option<B::V>| SOut { d: [d, z], dwords: 1, scc, exec: None };
    let two = |lo: B::V, hi: B::V, scc: Option<B::V>| SOut { d: [lo, hi], dwords: 2, scc, exec: None };
    let sign = |b: &mut B, x: B::V| {
        let t = b.k(31);
        b.shr(x, t)
    };
    Ok(Some(match name {
        "s_mov_b32" | "s_movk_i32" => one32(a0, None),
        "s_mov_b64" => two(a0, a1, None),
        "s_not_b32" => {
            let r = b.not(a0);
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        "s_not_b64" => {
            let l = b.not(a0);
            let h = b.not(a1);
            let t = b.or(l, h);
            let s = nonzero(b, t);
            two(l, h, Some(s))
        }
        "s_brev_b32" => {
            let r = b.brev(a0);
            one32(r, None)
        }
        "s_bcnt1_i32_b32" => {
            let r = b.popc(a0);
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        "s_bcnt1_i32_b64" => {
            let l = b.popc(a0);
            let h = b.popc(a1);
            let r = b.add(l, h);
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        "s_ff1_i32_b32" => {
            let r = b.ctz(a0);
            one32(r, None)
        }
        "s_bitset0_b32" => {
            let m31 = b.k(31);
            let n = b.and(a0, m31);
            let bit = b.shl(o1, n);
            let nb = b.not(bit);
            let r = b.and(i.old[0], nb);
            one32(r, None)
        }
        "s_bitset1_b32" => {
            let m31 = b.k(31);
            let n = b.and(a0, m31);
            let bit = b.shl(o1, n);
            let r = b.or(i.old[0], bit);
            one32(r, None)
        }
        "s_and_saveexec_b64" | "s_orn2_saveexec_b64" | "s_andn1_saveexec_b64" => {
            let (el, eh) = (i.exec[0], i.exec[1]);
            let (nl, nh) = match name {
                "s_and_saveexec_b64" => (b.and(a0, el), b.and(a1, eh)),
                "s_orn2_saveexec_b64" => {
                    let na0 = b.not(el);
                    let na1 = b.not(eh);
                    (b.or(a0, na0), b.or(a1, na1))
                }
                _ => {
                    let na0 = b.not(a0);
                    let na1 = b.not(a1);
                    (b.and(na0, el), b.and(na1, eh))
                }
            };
            let t = b.or(nl, nh);
            let s = nonzero(b, t);
            let mut r = two(el, eh, Some(s));
            r.exec = Some([nl, nh]);
            r
        }
        "s_and_saveexec_b32" | "s_orn2_saveexec_b32" | "s_andn1_saveexec_b32" => {
            let el = i.exec[0];
            let nl = if name == "s_and_saveexec_b32" {
                b.and(a0, el)
            } else if name == "s_andn1_saveexec_b32" {
                // r44 k1: EXEC = ~S0 & EXEC (RDNA ISA S_ANDN1_SAVEEXEC_B32)
                let na = b.not(a0);
                b.and(na, el)
            } else {
                let ne = b.not(el);
                b.or(a0, ne)
            };
            let s = nonzero(b, nl);
            let mut r = one32(el, Some(s));
            r.exec = Some([nl, z]);
            r
        }
        // SOP2
        "s_add_u32" | "s_addc_u32" => {
            let cin = if name == "s_addc_u32" { i.scc } else { z };
            let s0 = b.add(a0, b0);
            let r = b.add(s0, cin);
            // carry out
            let c1 = b.ult(s0, a0);
            let c2 = b.ult(r, s0);
            let c = b.or(c1, c2);
            one32(r, Some(c))
        }
        "s_sub_u32" | "s_subb_u32" => {
            let cin = if name == "s_subb_u32" { i.scc } else { z };
            let s0 = b.sub(a0, b0);
            let r = b.sub(s0, cin);
            let c1 = b.ult(a0, b0);
            let c2 = b.ult(s0, cin);
            let c = b.or(c1, c2);
            one32(r, Some(c))
        }
        "s_add_i32" | "s_addk_i32" => {
            let r = b.add(a0, b0);
            let sa = sign(b, a0);
            let sb = sign(b, b0);
            let sr = sign(b, r);
            let same = b.eq(sa, sb);
            let diff = b.xor(sa, sr);
            let ov = b.and(same, diff);
            one32(r, Some(ov))
        }
        "s_sub_i32" => {
            let r = b.sub(a0, b0);
            let sa = sign(b, a0);
            let sb = sign(b, b0);
            let sr = sign(b, r);
            let differ = b.xor(sa, sb);
            let diff = b.xor(sa, sr);
            let ov = b.and(differ, diff);
            one32(r, Some(ov))
        }
        "s_min_i32" => {
            let lt = b.slt(a0, b0);
            let r = b.sel(lt, a0, b0);
            one32(r, Some(lt))
        }
        "s_min_u32" => {
            let lt = b.ult(a0, b0);
            let r = b.sel(lt, a0, b0);
            one32(r, Some(lt))
        }
        // r43 j2: SCC = S0 > S1 (RDNA2 ISA S_MAX_I32 / S_MAX_U32)
        "s_max_i32" => {
            let gt = b.slt(b0, a0);
            let r = b.sel(gt, a0, b0);
            one32(r, Some(gt))
        }
        "s_max_u32" => {
            let gt = b.ult(b0, a0);
            let r = b.sel(gt, a0, b0);
            one32(r, Some(gt))
        }
        "s_cselect_b32" => {
            let r = b.sel(i.scc, a0, b0);
            one32(r, None)
        }
        "s_cselect_b64" => {
            let l = b.sel(i.scc, a0, b0);
            let h = b.sel(i.scc, a1, b1);
            two(l, h, None)
        }
        "s_and_b32" | "s_or_b32" | "s_xor_b32" | "s_andn2_b32" | "s_orn2_b32" | "s_nand_b32" | "s_nor_b32" => {
            let r = match name {
                "s_and_b32" => b.and(a0, b0),
                "s_or_b32" => b.or(a0, b0),
                "s_xor_b32" => b.xor(a0, b0),
                "s_andn2_b32" => {
                    let n = b.not(b0);
                    b.and(a0, n)
                }
                "s_orn2_b32" => {
                    let n = b.not(b0);
                    b.or(a0, n)
                }
                "s_nand_b32" => {
                    let t = b.and(a0, b0);
                    b.not(t)
                }
                _ => {
                    let t = b.or(a0, b0);
                    b.not(t)
                }
            };
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        "s_and_b64" | "s_or_b64" | "s_andn2_b64" | "s_orn2_b64" | "s_nand_b64" | "s_nor_b64" => {
            let f = |b: &mut B, x: B::V, y: B::V| match name {
                "s_and_b64" => b.and(x, y),
                "s_or_b64" => b.or(x, y),
                "s_andn2_b64" => {
                    let n = b.not(y);
                    b.and(x, n)
                }
                "s_orn2_b64" => {
                    let n = b.not(y);
                    b.or(x, n)
                }
                "s_nand_b64" => {
                    let t = b.and(x, y);
                    b.not(t)
                }
                _ => {
                    let t = b.or(x, y);
                    b.not(t)
                }
            };
            let l = f(b, a0, b0);
            let h = f(b, a1, b1);
            let t = b.or(l, h);
            let s = nonzero(b, t);
            two(l, h, Some(s))
        }
        "s_lshl_b32" | "s_lshr_b32" => {
            let r = if name == "s_lshl_b32" { b.shl(a0, b0) } else { b.shr(a0, b0) };
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        "s_lshl_b64" | "s_lshr_b64" => {
            let [l, h] = if name == "s_lshl_b64" { shl64(b, a0, a1, b0) } else { shr64(b, a0, a1, b0) };
            let t = b.or(l, h);
            let s = nonzero(b, t);
            two(l, h, Some(s))
        }
        "s_bfm_b32" => {
            let m31 = b.k(31);
            let w = b.and(a0, m31);
            let off = b.and(b0, m31);
            let sh = b.shl(o1, w);
            let m = b.sub(sh, o1);
            let r = b.shl(m, off);
            one32(r, None)
        }
        "s_bfm_b64" => {
            // ((1 << a[5:0]) - 1) << b[5:0]
            let m63 = b.k(63);
            let w = b.and(a0, m63);
            let off = b.and(b0, m63);
            let [pl, ph] = shl64(b, o1, z, w);
            // (1<<w) - 1 as 64-bit
            let ml = b.sub(pl, o1);
            let borrow = b.ult(pl, o1);
            let mh = b.sub(ph, borrow);
            let [rl, rh] = shl64(b, ml, mh, off);
            two(rl, rh, None)
        }
        "s_mul_i32" => one32(b.mul(a0, b0), None),
        "s_mul_hi_u32" => one32(b.mulhi_u(a0, b0), None),
        "s_bfe_i32" => {
            let m31 = b.k(31);
            let off = b.and(b0, m31);
            let t16 = b.k(16);
            let wsh = b.shr(b0, t16);
            let m7f = b.k(0x7f);
            let w = b.and(wsh, m7f);
            // Extend the source sign first so fields crossing bit 31 keep it.
            // For a shorter field, move its own sign to bit 31 and extend again.
            let shifted = b.sar(a0, off);
            let c32 = b.k(32);
            let short = b.ult(w, c32);
            let pad = b.sub(c32, w);
            let pad = b.and(pad, m31);
            let pad = b.sel(short, pad, z);
            let aligned = b.shl(shifted, pad);
            let field = b.sar(aligned, pad);
            let empty = b.eq(w, z);
            let r = b.sel(empty, z, field);
            let sc = nonzero(b, r);
            one32(r, Some(sc))
        }
        "s_bfe_u32" => {
            let m31 = b.k(31);
            let off = b.and(b0, m31);
            let t16 = b.k(16);
            let wsh = b.shr(b0, t16);
            let m7f = b.k(0x7f);
            let w = b.and(wsh, m7f);
            let s = b.shr(a0, off);
            let c32 = b.k(32);
            let full = b.ult(w, c32);
            let sh = b.shl(o1, w);
            let m = b.sub(sh, o1);
            let ones = b.k(u32::MAX);
            let mask = b.sel(full, m, ones);
            let r = b.and(s, mask);
            let sc = nonzero(b, r);
            one32(r, Some(sc))
        }
        "s_lshl1_add_u32" | "s_lshl2_add_u32" | "s_lshl3_add_u32" | "s_lshl4_add_u32" => {
            let n = match name {
                "s_lshl1_add_u32" => 1,
                "s_lshl2_add_u32" => 2,
                "s_lshl3_add_u32" => 3,
                _ => 4,
            };
            let nn = b.k(n);
            let s = b.shl(a0, nn);
            let r = b.add(s, b0);
            // SCC = ((S0 << n) + S1) >= 2^32 over 64 bits (RDNA ISA): the bits shifted out of S0 or the carry of
            // the 32-bit add (r44 k1: the shifted-out bits were missing).
            let c = b.ult(r, s);
            let back = b.k(32 - n);
            let out = b.shr(a0, back);
            let lost = nonzero(b, out);
            let c = b.or(c, lost);
            one32(r, Some(c))
        }
        // r44 k1 (RDNA ISA): D = S0.i >> S1[4:0] (arithmetic), SCC = D != 0
        "s_ashr_i32" => {
            let m31 = b.k(31);
            let n = b.and(b0, m31);
            let r = b.sar(a0, n);
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        // D = |S0.i| (0x80000000 stays), SCC = D != 0
        "s_abs_i32" => {
            let neg = sign(b, a0);
            let n = b.sub(z, a0);
            let r = b.sel(neg, n, a0);
            let s = nonzero(b, r);
            one32(r, Some(s))
        }
        // first one bit from the MSB, -1 for 0; no SCC
        "s_flbit_i32_b32" => {
            let r = b.brev(a0);
            one32(b.ctz(r), None)
        }
        // first one bit of the 64-bit value from the LSB, -1 for 0; no SCC
        "s_ff1_i32_b64" => {
            let lo = b.ctz(a0);
            let hi = b.ctz(a1);
            let k32 = b.k(32);
            let h32 = b.add(hi, k32);
            let hz = b.eq(a1, z);
            let all1 = b.k(u32::MAX);
            let hr = b.sel(hz, all1, h32);
            let lz = b.eq(a0, z);
            one32(b.sel(lz, hr, lo), None)
        }
        // D = {S1[31:16], S0[15:0]} / {S1[31:16], S0[31:16]}
        "s_pack_lh_b32_b16" | "s_pack_hh_b32_b16" => {
            let m = b.k(0xffff);
            let k16 = b.k(16);
            let lo = if name == "s_pack_lh_b32_b16" { b.and(a0, m) } else { b.shr(a0, k16) };
            let mh = b.k(0xffff_0000);
            let hi = b.and(b0, mh);
            one32(b.or(lo, hi), None)
        }
        // D[2i+1:2i] = S0[i] for i in 0..32; no SCC
        "s_bitreplicate_b64_b32" => {
            let spread = |b: &mut B, x: B::V| {
                let steps: [(u32, u32); 4] = [(8, 0x00ff_00ff), (4, 0x0f0f_0f0f), (2, 0x3333_3333), (1, 0x5555_5555)];
                let mut x = x;
                for (sh, m) in steps {
                    let k = b.k(sh);
                    let t = b.shl(x, k);
                    let o = b.or(x, t);
                    let mk = b.k(m);
                    x = b.and(o, mk);
                }
                let t = b.shl(x, o1);
                b.or(x, t)
            };
            let m = b.k(0xffff);
            let lo16 = b.and(a0, m);
            let k16 = b.k(16);
            let hi16 = b.shr(a0, k16);
            let l = spread(b, lo16);
            let h = spread(b, hi16);
            two(l, h, None)
        }
        "s_pack_ll_b32_b16" => {
            let m = b.k(0xffff);
            let lo = b.and(a0, m);
            let k16 = b.k(16);
            let hi = b.shl(b0, k16);
            one32(b.or(lo, hi), None)
        }
        "s_mulk_i32" => one32(b.mul(a0, b0), None),
        _ => return Ok(None),
    }))
}

/// SOPC / SOPK compares: result is SCC.
pub fn scmp<B: Be>(b: &mut B, name: &str, x: B::V, y: B::V) -> Result<Option<B::V>> {
    let one = b.k(1);
    let ge = |b: &mut B, c: B::V| b.xor(c, one);
    Ok(Some(match name {
        "s_cmp_lt_i32" => b.slt(x, y),
        "s_cmp_le_i32" => {
            let g = b.slt(y, x);
            ge(b, g)
        }
        "s_cmp_gt_i32" => b.slt(y, x),
        "s_cmp_ge_i32" => {
            let l = b.slt(x, y);
            ge(b, l)
        }
        "s_cmp_eq_u32" | "s_cmp_eq_i32" => b.eq(x, y),
        "s_cmp_lg_u32" | "s_cmp_lg_i32" => {
            let e = b.eq(x, y);
            ge(b, e)
        }
        "s_cmp_gt_u32" => b.ult(y, x),
        "s_cmp_ge_u32" => {
            let l = b.ult(x, y);
            ge(b, l)
        }
        "s_cmp_lt_u32" => b.ult(x, y),
        "s_cmp_le_u32" => {
            let g = b.ult(y, x);
            ge(b, g)
        }
        "s_bitcmp0_b32" | "s_bitcmp1_b32" => {
            let m31 = b.k(31);
            let n = b.and(y, m31);
            let s = b.shr(x, n);
            let bit = b.and(s, one);
            if name == "s_bitcmp0_b32" { b.xor(bit, one) } else { bit }
        }
        _ => return Ok(None),
    }))
}

// ---- SDWA sub-dword access ------------------------------------------------------------------------------------

/// SDWA source select: 0..=3 byte, 4 word0, 5 word1, 6 dword; zero- or sign-extended.
pub fn sdwa_src<B: Be>(b: &mut B, v: B::V, sel: u8, sext: bool) -> B::V {
    if sel == 6 {
        return v;
    }
    let (shift, bits) = match sel {
        0..=3 => (u32::from(sel) * 8, 8u32),
        4 => (0, 16),
        _ => (16, 16),
    };
    let up = b.k(32 - bits - shift);
    let down = b.k(32 - bits);
    let t = b.shl(v, up);
    if sext { b.sar(t, down) } else { b.shr(t, down) }
}

/// SDWA destination: place the low `bits` of `res` at the selected lane, other bits per `unused`
/// (0 pad with zero, 1 sign-extend, 2 preserve `old`).
pub fn sdwa_dst<B: Be>(b: &mut B, res: B::V, old: B::V, sel: u8, unused: u8) -> B::V {
    if sel == 6 {
        return res;
    }
    let (shift, bits) = match sel {
        0..=3 => (u32::from(sel) * 8, 8u32),
        4 => (0, 16),
        _ => (16, 16),
    };
    let mask = ((1u64 << bits) - 1) as u32;
    let km = b.k(mask);
    let ks = b.k(shift);
    let field = {
        let t = b.and(res, km);
        b.shl(t, ks)
    };
    let pm = b.k(mask << shift);
    match unused {
        2 => {
            let npm = b.not(pm);
            let keep = b.and(old, npm);
            b.or(keep, field)
        }
        1 => {
            // sign extend the field into the whole dword, then keep only the selected field's bits of the
            // field and fill the rest with the sign.
            let up = b.k(32 - bits);
            let t = b.shl(res, up);
            let sx = b.sar(t, up);
            let npm = b.not(pm);
            let fill = b.and(sx, npm);
            b.or(fill, field)
        }
        _ => field,
    }
}

// ---- packed half arithmetic ---------------------------------------------------------------------------------

/// `v_pk_add_f16` with op_sel/neg handled by the caller: adds the halves of two packed operands.
pub fn pk_add_f16<B: Be>(b: &mut B, a: B::V, c: B::V) -> B::V {
    let lo_a = f16_to_f32(b, a);
    let t16 = b.k(16);
    let ah = b.shr(a, t16);
    let hi_a = f16_to_f32(b, ah);
    let lo_c = f16_to_f32(b, c);
    let ch = b.shr(c, t16);
    let hi_c = f16_to_f32(b, ch);
    let lo = b.fadd(lo_a, lo_c);
    let hi = b.fadd(hi_a, hi_c);
    let l = f32_to_f16_rne(b, lo);
    let h = f32_to_f16_rne(b, hi);
    let hs = b.shl(h, t16);
    b.or(l, hs)
}

/// One half of a packed operand as f16 bits (`hi` selects the upper half), converted to f32.
pub fn half_of<B: Be>(b: &mut B, a: B::V, hi: bool) -> B::V {
    let v = if hi {
        let t16 = b.k(16);
        b.shr(a, t16)
    } else {
        a
    };
    f16_to_f32(b, v)
}

/// `v_pk_add_f16` with VOP3P selects: result.lo = a.half[lo_sel0] + c.half[lo_sel1]; result.hi likewise with
/// hi selects; `neg_lo`/`neg_hi` negate the corresponding operand half.
pub fn pk_add_f16_sel<B: Be>(
    b: &mut B,
    a: B::V,
    c: B::V,
    lo_sel: [bool; 2],
    hi_sel: [bool; 2],
    neg_lo: [bool; 2],
    neg_hi: [bool; 2],
) -> B::V {
    let half = |b: &mut B, v: B::V, hi: bool, neg: bool| {
        let f = half_of(b, v, hi);
        if neg { b.fneg(f) } else { f }
    };
    let x0 = half(b, a, lo_sel[0], neg_lo[0]);
    let y0 = half(b, c, lo_sel[1], neg_lo[1]);
    let x1 = half(b, a, hi_sel[0], neg_hi[0]);
    let y1 = half(b, c, hi_sel[1], neg_hi[1]);
    let lo = b.fadd(x0, y0);
    let hi = b.fadd(x1, y1);
    let l = f32_to_f16_rne(b, lo);
    let h = f32_to_f16_rne(b, hi);
    let t16 = b.k(16);
    let hs = b.shl(h, t16);
    b.or(l, hs)
}

/// VOP3P `clamp` on a packed-f16 result: each half is clamped to [0, 1] (NaN -> 0), as `v_max_f16(v_min_f16(x,1),0)`.
pub fn pk_clamp_f16<B: Be>(b: &mut B, x: B::V) -> B::V {
    let t16 = b.k(16);
    let z = b.k(0);
    let one = b.k(1.0f32.to_bits());
    let mut out = [z, z];
    for (k, o) in out.iter_mut().enumerate() {
        let h = if k == 0 { x } else { b.shr(x, t16) };
        let f = f16_to_f32(b, h);
        let m = b.fmin(f, one);
        let c = b.fmax(m, z);
        let ok = b.fcmp(FCmp::Eq, f, f);
        let c = b.sel(ok, c, z);
        *o = f32_to_f16_rne(b, c);
    }
    let hs = b.shl(out[1], t16);
    b.or(out[0], hs)
}

/// Per-lane result of resolving a DPP16 / `v_permlanex16` access.
#[derive(Clone, Copy)]
pub struct LaneXfer<V> {
    /// Source lane to read (valid only where `valid` is non-zero).
    pub src: V,
    /// 1 when the source lane exists for this control and is readable (EXEC-enabled, or `fi`).
    pub valid: V,
    /// 1 when the destination lane is written (row/bank mask, and `bound_ctrl` or a valid source).
    pub wen: V,
}

/// EXEC bit of lane `lane` (0..63) from the two EXEC dwords.
pub fn exec_bit<B: Be>(b: &mut B, exec: [B::V; 2], lane: B::V) -> B::V {
    let k5 = b.k(5);
    let k31 = b.k(31);
    let k1 = b.k(1);
    let wsel = b.shr(lane, k5);
    let w = b.sel(wsel, exec[1], exec[0]);
    let sh = b.and(lane, k31);
    let x = b.shr(w, sh);
    b.and(x, k1)
}

/// DPP16 lane selection (`dpp_ctrl` per the RDNA2 ISA: quad_perm, row_shl/shr/ror, wave_*1, row_mirror,
/// row_half_mirror, row_share, row_xmask). `wave_lanes` is 32 or 64. Controls that do not exist on gfx10.3
/// (`row_bcast`) are refused.
pub fn dpp_resolve<B: Be>(
    b: &mut B,
    ctrl: u32,
    bound_ctrl: bool,
    fi: bool,
    row_mask: u32,
    bank_mask: u32,
    lane: B::V,
    wave_lanes: u32,
    exec: [B::V; 2],
) -> anyhow::Result<LaneXfer<B::V>> {
    let one = b.k(1);
    let k15 = b.k(15);
    let k16 = b.k(16);
    let l15 = b.and(lane, k15);
    let rowbase = b.sub(lane, l15);
    let nlane = b.k(wave_lanes);
    let nmask = b.k(wave_lanes - 1);
    let n = ctrl & 15;
    let kn = b.k(n);
    let (src, range_ok) = match ctrl {
        0..=0xff => {
            let k3 = b.k(3);
            let l3 = b.and(lane, k3);
            let sh = b.add(l3, l3);
            let kc = b.k(ctrl);
            let sel = b.shr(kc, sh);
            let sel = b.and(sel, k3);
            let qb = b.sub(lane, l3);
            (b.add(qb, sel), one)
        }
        0x101..=0x10f => {
            let s = b.add(lane, kn);
            let e = b.add(l15, kn);
            let lt = b.ult(e, k16);
            (s, lt)
        }
        0x111..=0x11f => {
            let s = b.sub(lane, kn);
            let comp = b.sub(k16, kn);
            let e = b.add(l15, comp);
            let lt = b.ult(e, k16);
            (s, b.xor(lt, one))
        }
        0x121..=0x12f => {
            let comp = b.sub(k16, kn);
            let e = b.add(l15, comp);
            let e = b.and(e, k15);
            (b.add(rowbase, e), one)
        }
        0x130 => {
            let s = b.add(lane, one);
            (s, b.ult(s, nlane))
        }
        0x134 => {
            let s = b.add(lane, one);
            (b.and(s, nmask), one)
        }
        0x138 => {
            let s = b.sub(lane, one);
            let z = b.k(0);
            let ne = b.eq(lane, z);
            (s, b.xor(ne, one))
        }
        0x13c => {
            let s = b.sub(lane, one);
            (b.and(s, nmask), one)
        }
        0x140 => {
            let m = b.sub(k15, l15);
            (b.add(rowbase, m), one)
        }
        0x141 => {
            let k7 = b.k(7);
            let l7 = b.and(lane, k7);
            let base8 = b.sub(lane, l7);
            let m = b.sub(k7, l7);
            (b.add(base8, m), one)
        }
        0x150..=0x15f => (b.add(rowbase, kn), one),
        0x160..=0x16f => {
            let x = b.xor(l15, kn);
            (b.add(rowbase, x), one)
        }
        _ => anyhow::bail!("DPP control {ctrl:#x} is not a gfx10.3 control"),
    };
    let src = b.and(src, nmask);
    let eb = exec_bit(b, exec, src);
    let fi_k = b.k(u32::from(fi));
    let readable = b.or(eb, fi_k);
    let valid = b.and(range_ok, readable);
    let k3 = b.k(3);
    let rsh = b.k(4);
    let rowi = b.shr(lane, rsh);
    let rm = b.k(row_mask);
    let rbit = b.shr(rm, rowi);
    let rbit = b.and(rbit, one);
    let bsh = b.k(2);
    let bnk = b.shr(lane, bsh);
    let bnk = b.and(bnk, k3);
    let bm = b.k(bank_mask);
    let bbit = b.shr(bm, bnk);
    let bbit = b.and(bbit, one);
    let en = b.and(rbit, bbit);
    let bc = b.k(u32::from(bound_ctrl));
    let ok = b.or(bc, valid);
    let wen = b.and(en, ok);
    Ok(LaneXfer { src, valid, wen })
}

/// `v_permlanex16_b32`: lane `i` of a 16-row reads lane `sel[i & 15]` of the *other* row of the same 32-lane half;
/// `sel` is the 16 nibbles of `{s2, s1}`.
pub fn permlanex16_resolve<B: Be>(
    b: &mut B,
    s1: B::V,
    s2: B::V,
    fi: bool,
    bound_ctrl: bool,
    lane: B::V,
    exec: [B::V; 2],
) -> LaneXfer<B::V> {
    let one = b.k(1);
    let k7 = b.k(7);
    let k8 = b.k(8);
    let k15 = b.k(15);
    let k16 = b.k(16);
    let k4 = b.k(4);
    let l15 = b.and(lane, k15);
    let l7 = b.and(lane, k7);
    let lo_half = b.ult(l15, k8);
    let word = b.sel(lo_half, s1, s2);
    let k2 = b.k(2);
    let sh = b.shl(l7, k2);
    let nib = b.shr(word, sh);
    let nib = b.and(nib, k15);
    let l4 = b.shr(lane, k4);
    let other = b.xor(l4, one);
    let other = b.and(other, one);
    let rowsel = b.shl(other, k4);
    let k_hi = b.k(0xffff_ffe0);
    let half = b.and(lane, k_hi);
    let hr = b.or(half, rowsel);
    let src = b.or(hr, nib);
    let eb = exec_bit(b, exec, src);
    let fi_k = b.k(u32::from(fi));
    let valid = b.or(eb, fi_k);
    let _ = k16;
    let bc = b.k(u32::from(bound_ctrl));
    let wen = b.or(bc, valid);
    LaneXfer { src, valid, wen }
}

/// `v_mad_mix{lo,hi}_f16`: operands are f32 or (`opsel_hi`) one f16 half chosen by `opsel`, `neg`/`abs` apply after
/// conversion; the fused result is rounded to f16 and written to one half of the destination, the other half is kept.
pub fn mad_mix<B: Be>(
    b: &mut B,
    s: [B::V; 3],
    opsel: [bool; 3],
    opsel_hi: [bool; 3],
    neg: [bool; 3],
    abs: [bool; 3],
    clamp: bool,
    hi_dst: bool,
    old: B::V,
) -> B::V {
    let mut f = [s[0]; 3];
    for k in 0..3 {
        let mut x = if opsel_hi[k] { half_of(b, s[k], opsel[k]) } else { s[k] };
        if abs[k] {
            x = b.fabs(x);
        }
        if neg[k] {
            x = b.fneg(x);
        }
        f[k] = x;
    }
    let mut r = b.ffma(f[0], f[1], f[2]);
    if clamp {
        let z = b.k(0);
        let one = b.k(1.0f32.to_bits());
        let m = b.fmin(r, one);
        let c = b.fmax(m, z);
        let ok = b.fcmp(FCmp::Eq, r, r);
        r = b.sel(ok, c, z);
    }
    let h = f32_to_f16_rne(b, r);
    let k16 = b.k(16);
    let kffff = b.k(0xffff);
    let h = b.and(h, kffff);
    if hi_dst {
        let lo = b.and(old, kffff);
        let hs = b.shl(h, k16);
        b.or(lo, hs)
    } else {
        let kh = b.k(0xffff_0000);
        let hi = b.and(old, kh);
        b.or(hi, h)
    }
}
