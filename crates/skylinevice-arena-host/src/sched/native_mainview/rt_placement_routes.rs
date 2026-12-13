//! Tagged placement prepass in UpdateRetailRtSceneInstances.
//! The expanded producer receives the original ordinal before exclusions.
use super::super::rt_queue::Item;
use super::{ORIGIN, field, reciprocal, rotation};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::Result;

#[derive(Debug, PartialEq)]
pub(in super::super) struct Expanded {
    pub(in super::super) ordinal: u32,
    pub(in super::super) level: u8,
    pub(in super::super) rotated: bool,
    pub(in super::super) alternate: bool,
}

#[derive(Default)]
pub(in super::super) struct Routes {
    bitmap: Option<[u32; 8]>,
    pub(in super::super) expanded: Vec<Expanded>,
}

impl Routes {
    pub(in super::super) fn tagged(&self) -> bool {
        self.bitmap.is_some()
    }

    pub(super) fn empty(&self) -> bool {
        self.bitmap == Some([0; 8])
    }

    pub(super) fn direct(&self, n: u32) -> bool {
        // 063FD9F5 rejects a completely empty group first. 063FF026
        // bypasses the mask above ordinal 255 only for surviving groups.
        self.bitmap
            .as_ref()
            .is_none_or(|bits| n >= 256 || bits[n as usize / 32] & (1 << (n % 32)) != 0)
    }

    pub(super) fn read(
        m: &dyn TitleMemory,
        scene: usize,
        item: &Item,
        tls: usize,
        level: u8,
        tangent2: f32,
    ) -> Result<Self> {
        let o = item.object;
        if m.u16_at(field(o, 0x14, 2)?)? & 0x8000 == 0
            || m.u32_at(field(o, 0x334, 4)?)? & 0x400 == 0
        {
            return Ok(Self::default());
        }
        let count = m.u32_at(field(o, 0x228, 4)?)?;
        let mut bits = [0u32; 8];
        let mut expanded = Vec::new();
        if m.u8_at(field(scene, 0x313, 1)?)? != 1 {
            for n in 0..count.min(256) {
                bits[n as usize / 32] |= 1 << (n % 32);
            }
            return Ok(Self {
                bitmap: Some(bits),
                expanded,
            });
        }
        let rotated = rotation::selected(m, o, tls)?;
        let flags = m.u64_at(field(o, 0x123, 8)?)?;
        let alternate = flags & (1 << 60) != 0;
        let enabled = m.u32_at(field(o, 0x358, 4)?)? as i32 >= 0 || rotated || alternate;
        let force = item.flags & 0x4007 == 0x4000
            || flags >> 63 != 0
            || (rotated && item.flags & (1 << 52) != 0);
        let levels = m.u64_at(field(o, 0x348, 8)?)? as usize;
        let records = m.u64_at(field(o, 0x298, 8)?)? as usize;
        let radius = m.f32_at(field(o, 0x25c, 4)?)?;
        let at = field(m.global(ORIGIN), 0, 12)?;
        let origin = [m.f32_at(at)?, m.f32_at(at + 4)?, m.f32_at(at + 8)?];
        for n in 0..count {
            let at = field(records, n as usize * 64, 64)?;
            let [x, y, z] = [
                origin[0] - m.f32_at(at + 12)?,
                origin[1] - m.f32_at(at + 28)?,
                origin[2] - m.f32_at(at + 44)?,
            ];
            let d2 = (x * x + y * y) + z * z;
            let scaled = radius * reciprocal([m.f32_at(at + 48)?, m.f32_at(at + 56)?]);
            let entry = if levels == 0 {
                255
            } else {
                m.u8_at(field(levels, n as usize, 1)?)?
            };
            let mut expand = force || entry != 255;
            if !expand && enabled {
                let reach = scaled + m.f32_at(field(scene, 0x318, 4)?)?;
                expand = reach * reach >= d2;
            }
            if enabled && expand {
                if !(d2 * tangent2 > scaled * scaled) {
                    expanded.push(Expanded {
                        ordinal: n,
                        level: if entry == 255 { level } else { entry },
                        rotated,
                        alternate,
                    });
                }
            } else if n < 256 {
                bits[n as usize / 32] |= 1 << (n % 32);
            }
        }
        Ok(Self {
            bitmap: Some(bits),
            expanded,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const SCENE: usize = 0x10000;
    const OBJECT: usize = 0x20000;
    const RECORDS: usize = 0x30000;
    const ITEM: Item = Item {
        object: OBJECT,
        kind: 6,
        ordinal: 12,
        field_28: 0,
        flags: 0,
        token: 0,
    };

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x14, 0x8000)?;
        m.put_u32(OBJECT + 0x334, 0x1400)?;
        m.put_u32(OBJECT + 0x228, 3)?;
        m.put_u64(OBJECT + 0x123, 0)?;
        m.put_u32(OBJECT + 0x358, 0)?;
        m.put_u32(OBJECT + 0xe4, 0)?;
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        m.put_u64(OBJECT + 0x348, 0x40000)?;
        m.put_f32(OBJECT + 0x25c, 1.)?;
        m.put_u8(SCENE + 0x313, 1)?;
        m.put_f32(SCENE + 0x318, 2.)?;
        for (i, d) in [3., 4., 5.].into_iter().enumerate() {
            m.put_f32(m.g(ORIGIN) + 4 * i, 0.)?;
            m.put_u8(0x40000 + i, if i == 2 { 1 } else { 255 })?;
            let at = RECORDS + i * 64;
            for (off, v) in [(12, d), (28, 0.), (44, 0.), (48, 1.), (56, 1.)] {
                m.put_f32(at + off, v)?;
            }
        }
        Ok(m)
    }

    #[test]
    fn prepass_preserves_ordinals_and_separates_expansion_from_rejection() -> Result<()> {
        let m = fixture()?;
        let r = Routes::read(&m, SCENE, &ITEM, 0, 3, 0.)?;
        assert!(!r.direct(0) && r.direct(1) && !r.direct(2));
        assert_eq!(
            r.expanded
                .iter()
                .map(|e| (e.ordinal, e.level))
                .collect::<Vec<_>>(),
            [(0, 3), (2, 1)]
        );
        let r = Routes::read(&m, SCENE, &ITEM, 0, 3, 0.0625)?;
        assert_eq!(r.expanded.len(), 1);
        assert!(r.direct(1) && !r.direct(2));
        Ok(())
    }

    #[test]
    fn forced_expansion_can_empty_the_direct_group() -> Result<()> {
        let mut m = fixture()?;
        let item = Item {
            flags: 0x4000,
            ..ITEM
        };
        let r = Routes::read(&m, SCENE, &item, 0, 3, 0.)?;
        assert!(r.empty());
        assert_eq!(r.expanded.len(), 3);
        m.put_u32(OBJECT + 0x358, 0x8000_0000)?;
        let r = Routes::read(&m, SCENE, &item, 0, 3, 0.)?;
        assert!(r.expanded.is_empty() && r.direct(0));
        m.put_u8(SCENE + 0x313, 0)?;
        m.put_u32(OBJECT + 0x228, 257)?;
        let r = Routes::read(&m, SCENE, &item, 0, 3, 0.)?;
        assert!(r.direct(255) && r.direct(256));
        Ok(())
    }
}
