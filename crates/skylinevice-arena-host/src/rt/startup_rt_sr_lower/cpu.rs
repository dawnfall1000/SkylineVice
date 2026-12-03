//! CPU `Be` (scalar u32 patterns): reference arithmetic for the interpreter and constant folding.
use super::sem::{Be, FCmp};

pub(crate) struct Cpu;

/// The lowering declares `DenormFlushToZero` for 32-bit floats (the console's default FP_DENORM_32 mode, assumed; the
/// per-program MODE value is not recovered): float arithmetic inputs and outputs that are denormal become +-0.
fn ftz(x: f32) -> f32 {
    if x.is_subnormal() { if x.is_sign_negative() { -0.0 } else { 0.0 } } else { x }
}
fn f(x: u32) -> f32 {
    ftz(f32::from_bits(x))
}
fn u(x: f32) -> u32 {
    ftz(x).to_bits()
}
fn b2u(c: bool) -> u32 {
    u32::from(c)
}

impl Be for Cpu {
    type V = u32;
    fn k(&mut self, x: u32) -> u32 {
        x
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        a.wrapping_add(b)
    }
    fn sub(&mut self, a: u32, b: u32) -> u32 {
        a.wrapping_sub(b)
    }
    fn mul(&mut self, a: u32, b: u32) -> u32 {
        a.wrapping_mul(b)
    }
    fn mulhi_u(&mut self, a: u32, b: u32) -> u32 {
        ((u64::from(a) * u64::from(b)) >> 32) as u32
    }
    fn mulhi_s(&mut self, a: u32, b: u32) -> u32 {
        ((i64::from(a as i32) * i64::from(b as i32)) >> 32) as u32
    }
    fn and(&mut self, a: u32, b: u32) -> u32 {
        a & b
    }
    fn or(&mut self, a: u32, b: u32) -> u32 {
        a | b
    }
    fn xor(&mut self, a: u32, b: u32) -> u32 {
        a ^ b
    }
    fn not(&mut self, a: u32) -> u32 {
        !a
    }
    fn shl(&mut self, a: u32, n: u32) -> u32 {
        a << (n & 31)
    }
    fn shr(&mut self, a: u32, n: u32) -> u32 {
        a >> (n & 31)
    }
    fn sar(&mut self, a: u32, n: u32) -> u32 {
        ((a as i32) >> (n & 31)) as u32
    }
    fn ult(&mut self, a: u32, b: u32) -> u32 {
        b2u(a < b)
    }
    fn slt(&mut self, a: u32, b: u32) -> u32 {
        b2u((a as i32) < (b as i32))
    }
    fn eq(&mut self, a: u32, b: u32) -> u32 {
        b2u(a == b)
    }
    fn sel(&mut self, c: u32, a: u32, b: u32) -> u32 {
        if c != 0 { a } else { b }
    }
    fn brev(&mut self, a: u32) -> u32 {
        a.reverse_bits()
    }
    fn ctz(&mut self, a: u32) -> u32 {
        if a == 0 { u32::MAX } else { a.trailing_zeros() }
    }
    fn popc(&mut self, a: u32) -> u32 {
        a.count_ones()
    }
    fn fadd(&mut self, a: u32, b: u32) -> u32 {
        u(f(a) + f(b))
    }
    fn fsub(&mut self, a: u32, b: u32) -> u32 {
        u(f(a) - f(b))
    }
    fn fmul(&mut self, a: u32, b: u32) -> u32 {
        u(f(a) * f(b))
    }
    fn ffma(&mut self, a: u32, b: u32, c: u32) -> u32 {
        u(f(a).mul_add(f(b), f(c)))
    }
    fn fmin(&mut self, a: u32, b: u32) -> u32 {
        let (x, y) = (f(a), f(b));
        if x.is_nan() {
            u(y)
        } else if y.is_nan() {
            u(x)
        } else {
            u(x.min(y))
        }
    }
    fn fmax(&mut self, a: u32, b: u32) -> u32 {
        let (x, y) = (f(a), f(b));
        if x.is_nan() {
            u(y)
        } else if y.is_nan() {
            u(x)
        } else {
            u(x.max(y))
        }
    }
    fn fneg(&mut self, a: u32) -> u32 {
        a ^ 0x8000_0000
    }
    fn fabs(&mut self, a: u32) -> u32 {
        a & 0x7fff_ffff
    }
    fn frcp(&mut self, a: u32) -> u32 {
        u(1.0 / f(a))
    }
    fn frsq(&mut self, a: u32) -> u32 {
        u(1.0 / f(a).sqrt())
    }
    fn fsqrt(&mut self, a: u32) -> u32 {
        u(f(a).sqrt())
    }
    fn fexp2(&mut self, a: u32) -> u32 {
        u(f(a).exp2())
    }
    fn flog2(&mut self, a: u32) -> u32 {
        u(f(a).log2())
    }
    fn fsin(&mut self, a: u32) -> u32 {
        u((f(a) * std::f32::consts::TAU).sin())
    }
    fn fcos(&mut self, a: u32) -> u32 {
        u((f(a) * std::f32::consts::TAU).cos())
    }
    fn ffloor(&mut self, a: u32) -> u32 {
        u(f(a).floor())
    }
    fn fceil(&mut self, a: u32) -> u32 {
        u(f(a).ceil())
    }
    fn ftrunc(&mut self, a: u32) -> u32 {
        u(f(a).trunc())
    }
    fn frne(&mut self, a: u32) -> u32 {
        u(f(a).round_ties_even())
    }
    fn fcmp(&mut self, c: FCmp, a: u32, b: u32) -> u32 {
        let (x, y) = (f(a), f(b));
        b2u(match c {
            FCmp::Lt => x < y,
            FCmp::Eq => x == y,
            FCmp::Le => x <= y,
            FCmp::Gt => x > y,
            FCmp::Lg => x < y || x > y,
            FCmp::Ge => x >= y,
            FCmp::Nge => !(x >= y),
            FCmp::Nlg => !(x < y || x > y),
            FCmp::Ngt => !(x > y),
            FCmp::Nle => !(x <= y),
            FCmp::Neq => !(x == y),
            FCmp::Nlt => !(x < y),
        })
    }
    fn f2u(&mut self, a: u32) -> u32 {
        let x = f(a);
        if x.is_nan() || x <= 0.0 {
            0
        } else if x >= 4_294_967_296.0 {
            u32::MAX
        } else {
            x as u32
        }
    }
    fn f2i(&mut self, a: u32) -> u32 {
        let x = f(a);
        if x.is_nan() {
            0
        } else {
            (x.clamp(-2_147_483_648.0, 2_147_483_520.0) as i32) as u32
        }
    }
    fn u2f(&mut self, a: u32) -> u32 {
        u(a as f32)
    }
    fn i2f(&mut self, a: u32) -> u32 {
        u(a as i32 as f32)
    }
}
