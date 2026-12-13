//! General material selection in RegisterRetailRtGeometrySet (06407155..064071EE).
//! The caller handles the engine's override modes separately.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug)]
pub(super) struct Masks([u32; 4]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Selection {
    pub(super) mode: u8,
    pub(super) primary_only: bool,
}

impl Masks {
    pub(super) fn read(m: &dyn TitleMemory, scene: usize) -> Result<Self> {
        ensure!(scene != 0, "null RT mask scene");
        scene.checked_add(0x310).context("RT mask scene overflow")?;
        let mut lanes = [
            m.u32_at(scene + 0xf4)?,
            m.u32_at(scene + 0xf8)?,
            m.u32_at(scene + 0xfc)?,
            m.u32_at(scene + 0x100)?,
        ];
        if m.u8_at(scene + 0x310)? & 1 == 0 {
            lanes[2] = 0;
        }
        Ok(Self(lanes))
    }

    // 063F6350 calls the mode-zero geometry producer only with both
    // scene masks present. Other modes have independent entry conditions.
    pub(super) fn primary_enabled(&self) -> bool {
        self.0[0] != 0 && self.0[1] != 0
    }

    pub(super) fn select(&self, material_word: u32) -> Option<Selection> {
        // Both portions of the material +3C word must overlap the same lane.
        let active = self.0.map(|mask| {
            let overlap = mask & material_word;
            overlap >= 256 && overlap & 0xff != 0
        });
        if !active.contains(&true) {
            return None;
        }
        Some(Selection {
            mode: if active[2] {
                1
            } else if active[3] {
                2
            } else {
                0
            },
            primary_only: active == [true, false, false, false],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn unsigned_high_and_low_bits_must_overlap_in_one_lane() {
        let masks = Masks([0x8000_0001, 0x102, 0, 0]);
        assert_eq!(masks.select(0xff), None);
        assert_eq!(masks.select(0x100), None);
        assert_eq!(masks.select(0x101), None);
        assert_eq!(
            masks.select(0x8000_0001),
            Some(Selection {
                mode: 0,
                primary_only: true
            })
        );
        assert_eq!(
            masks.select(0x102),
            Some(Selection {
                mode: 0,
                primary_only: false
            })
        );
    }

    #[test]
    fn scene_bit_gates_only_lane_two_and_it_precedes_lane_three() -> Result<()> {
        let mut m = FakeMemory::default();
        let scene = 0x10000;
        for i in 0..4 {
            m.put_u32(scene + 0xf4 + 4 * i, 0x100 | (1 << i))?;
        }
        m.put_u8(scene + 0x310, 0xfe)?;
        let disabled = Masks::read(&m, scene)?;
        assert_eq!(disabled.select(0x104), None);
        assert!(disabled.select(0x105).unwrap().primary_only);
        assert!(!disabled.select(0x103).unwrap().primary_only);
        assert_eq!(
            disabled.select(0x10f),
            Some(Selection {
                mode: 2,
                primary_only: false
            })
        );
        m.put_u8(scene + 0x310, 1)?;
        let enabled = Masks::read(&m, scene)?;
        assert_eq!(
            enabled.select(0x10f),
            Some(Selection {
                mode: 1,
                primary_only: false
            })
        );
        assert_eq!(enabled.select(0x108).unwrap().mode, 2);
        Ok(())
    }

    #[test]
    fn rejects_null_or_wrapping_scene() {
        let m = FakeMemory::default();
        assert!(Masks::read(&m, 0).is_err());
        assert!(Masks::read(&m, usize::MAX - 0x30f).is_err());
    }
}
