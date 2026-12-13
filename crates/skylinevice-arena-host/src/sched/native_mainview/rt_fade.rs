//! Placement fade before the scene layer tests at 063FF174..063FF2A0.
use super::{Placement, field};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::Result;

pub(super) struct Curve {
    lanes: [f32; 4],
    limits: [f32; 4],
    radius: f32,
    bits: usize,
    count: u32,
}

impl Curve {
    pub(super) fn read(m: &dyn TitleMemory, object: usize, lanes: [f32; 4]) -> Result<Self> {
        let bits = m.u64_at(field(object, 0x2e8, 8)?)? as usize;
        let mut limits = [0.; 4];
        for (i, limit) in limits.iter_mut().enumerate() {
            *limit = m.f32_at(m.global(0x0a94_2c40 + 4 * i as u32))?;
        }
        Ok(Self {
            lanes,
            limits,
            bits,
            radius: m.f32_at(field(object, 0x25c, 4)?)?,
            count: if bits == 0 {
                0
            } else {
                m.u32_at(field(object, 0x2f4, 4)?)?
            },
        })
    }

    pub(super) fn visible(
        &self,
        m: &dyn TitleMemory,
        placement: &Placement,
        record: usize,
        scale: f32,
    ) -> Result<bool> {
        let n = placement.ordinal;
        let start = if n < self.count
            && m.u32_at(field(self.bits, (n as usize >> 5) * 4, 4)?)? & (1 << (n & 31)) != 0
        {
            crate::startup_ambient_sky::f16_to_f32(m.u16_at(field(record, 0x3c, 2)?)?)
        } else {
            0.
        };
        Ok(self.test(placement.distance2(), self.radius * scale, start))
    }

    fn test(&self, distance2: f32, radius: f32, start: f32) -> bool {
        let [lo, hi, base, top] = self.limits;
        let [x, y, width, multiplier] = self.lanes;
        // MINSS takes the second operand on unordered inputs. The stock
        // scale uses the bounded radius itself, without subtracting lo.
        let bounded = if radius < lo { lo } else { min_ss(hi, radius) };
        let distance = engine_distance(distance2) / ((bounded * (top - base)) / (hi - lo) + base);
        let upper = min_ss(x, y - 1e-7);
        let down = saturate((upper - distance) / (y - upper) + 1.);
        let lower = start * multiplier;
        let begin = min_ss(lower - width, lower - 1e-7);
        let up = saturate((distance - begin) / (lower - begin));
        // VUCOMISS 1, product then JA. Unordered is not above.
        !(1. > up * down)
    }
}

fn min_ss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
fn saturate(a: f32) -> f32 {
    if a < 0. { 0. } else { min_ss(1., a) }
}

fn engine_distance(d: f32) -> f32 {
    if !(d >= f32::MIN_POSITIVE) {
        return 0.;
    }
    use core::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
    // SAFETY: SSE is baseline on the x86-64 executing host.
    let r = unsafe { _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(d))) };
    let correction = (d * (r * r)).mul_add(-0.5, 0.5);
    d * correction.mul_add(r, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn both_fades_must_be_full() {
        let c = Curve {
            lanes: [10., 12., 2., 1.],
            limits: [1., 5., 1., 1.],
            radius: 1.,
            bits: 0,
            count: 0,
        };
        assert!(c.test(0., 1., 0.));
        assert!(!c.test(9., 1., 4.));
        assert!(c.test(25., 1., 4.));
        assert!(!c.test(121., 1., 4.));
    }
    #[test]
    fn bitset_uses_original_ordinal_and_bounds_half_read() -> Result<()> {
        let mut m = FakeMemory::default();
        let mut c = Curve {
            lanes: [10., 12., 2., 1.],
            limits: [1., 5., 1., 1.],
            radius: 1.,
            bits: 0x10000,
            count: 34,
        };
        m.put_u32(c.bits + 4, 2)?;
        m.put_u32(0x2003c, 0x4400)?;
        let mut p = Placement {
            ordinal: 33,
            rows: [[0.; 4]; 3],
        };
        p.rows[0][3] = 3.;
        assert!(!c.visible(&m, &p, 0x20000, 1.)?);
        c.count = 33;
        assert!(c.visible(&m, &p, 0, 1.)?);
        Ok(())
    }
}
