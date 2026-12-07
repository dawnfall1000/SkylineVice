//! C08 (`063263F0`) bank lane cells. Supersedes `startup_row180_ph_g3::lane_cell`
//! for `scale == 1` sites; every other scale keeps its previous rule.
//!
//! ELF proof (`test_ps5_row180_c08fix.py`): the C08 builder runs one loop over
//! `R15 = 0, 8, 16` (`06328174 xor r15d,r15d`, `06328F4F add r15,8`,
//! `06328F5E cmp r15,18h`, `06328F62 jne 0632818B`). R15 is the **byte offset**
//! of the lane cell: the four typed-grid/alias sites `06328CE0`, `06328D17`,
//! `06328DD4`, `06328E0F` address `[r15 + r14]` with `R14 = rip-relative cell
//! base` (`0B3F4370/4390/4420/4440`). The thunk passes R15 unchanged as the
//! lane, so the old rule `lane * scale < 4 * scale` (= `lane < 4` for scale 1)
//! rejected lanes 8 and 16.

use anyhow::{Result, ensure};

/// Byte offsets R15 takes in the C08 loop (`0632818B..06328F62`).
pub(crate) const C08_LANE_BYTES: [usize; 3] = [0, 8, 16];

/// Cell address for a bank call. `scale == 0`: fixed cell. `scale == 1`: the
/// lane register is already a byte offset and must be one of
/// [`C08_LANE_BYTES`]. Other scales: lane is an index `< 4`, offset
/// `lane * scale` (unchanged).
pub(crate) fn lane_cell(base: u32, scale: u8, lane: usize) -> Result<usize> {
    let offset = match scale {
        0 => return Ok(base as usize),
        1 => {
            ensure!(
                C08_LANE_BYTES.contains(&lane),
                "C08 byte lane {lane:#x} out of range"
            );
            lane
        }
        scale => {
            ensure!(lane < 4, "bank lane out of range");
            lane * usize::from(scale)
        }
    };
    Ok(base as usize + offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_row180_ph_g3::BANK_SITES;
    use std::collections::BTreeMap;

    // The rule this module supersedes (verbatim from startup_row180_ph_g3.rs).
    fn old_lane_cell(base: u32, scale: u8, lane: usize) -> Result<usize> {
        if scale == 0 {
            return Ok(base as usize);
        }
        let offset = lane
            .checked_mul(usize::from(scale))
            .filter(|o| *o < 4 * usize::from(scale))
            .ok_or_else(|| anyhow::anyhow!("bank lane out of range"))?;
        Ok(base as usize + offset)
    }

    #[test]
    fn c08_byte_lanes_accepted_and_garbage_rejected() {
        for lane in C08_LANE_BYTES {
            assert_eq!(lane_cell(0x0B3F_4370, 1, lane).unwrap(), 0x0B3F_4370 + lane);
        }
        for lane in [1, 2, 3, 4, 7, 9, 15, 17, 24, 0x18, 0x100] {
            assert!(lane_cell(0x0B3F_4370, 1, lane).is_err(), "lane {lane:#x}");
        }
    }

    #[test]
    fn other_scales_unchanged() {
        for scale in [0u8, 2, 4, 8] {
            for lane in 0..8usize {
                let (a, b) = (
                    lane_cell(0x0B3F_2480, scale, lane),
                    old_lane_cell(0x0B3F_2480, scale, lane),
                );
                assert_eq!(a.is_ok(), b.is_ok(), "scale {scale} lane {lane}");
                if let (Ok(a), Ok(b)) = (a, b) {
                    assert_eq!(a, b);
                }
            }
        }
        // Only scale 1 changed: the old rule wrongly rejected lanes 8 and 16.
        assert!(old_lane_cell(0x0B3F_4370, 1, 8).is_err());
        assert!(old_lane_cell(0x0B3F_4370, 1, 16).is_err());
        assert_eq!(old_lane_cell(0x0B3F_4370, 1, 0).unwrap(), 0x0B3F_4370);
    }

    #[test]
    fn bank_cells_stay_disjoint_with_all_lanes() {
        let mut used: BTreeMap<usize, (u32, usize)> = BTreeMap::new();
        for s in BANK_SITES {
            // Lane-indexed families walk every lane the builder does; C08 byte
            // lanes are {0, 8, 16}; scale 8 families only reach lane 0 in these
            // sites' unrolled bodies but are checked for lanes 0..4.
            let lanes: Vec<usize> = match s.scale {
                0 => vec![0],
                1 => C08_LANE_BYTES.to_vec(),
                _ => (0..4).collect(),
            };
            for lane in lanes {
                let cell = lane_cell(s.cell, s.scale, lane).unwrap();
                if s.scale == 1 {
                    assert!((sv_core::sym!("Row180C07c08ReadersGlobal34")..sv_core::sym!("Row180C07c08ReadersBankEnd")).contains(&cell), "{:#x}", cell);
                    let root =
                        lane_cell(if s.alias { s.root } else { s.cell }, s.scale, lane).unwrap();
                    assert_ne!(cell == root, s.alias, "alias must not share its root cell");
                }
                // A cell may legitimately be shared only between 8-byte scale-8
                // lanes of different families that the builder never overlaps; the
                // four scale-1 families must be pairwise disjoint.
                if s.scale == 1 {
                    assert!(
                        used.insert(cell, (s.site, lane)).is_none(),
                        "overlap at {cell:#x}"
                    );
                }
            }
        }
        assert_eq!(used.len(), 4 * 3, "four scale-1 sites x three lanes");
    }
}
