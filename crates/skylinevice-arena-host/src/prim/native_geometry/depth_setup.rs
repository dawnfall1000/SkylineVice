//! Job 65 mode 4 at 003129A4 and 0031CD7E -> 00312A10. Observe the
//! execution and reservation decisions without modifying TLS or issuing draws.

use super::Item;
use crate::native_geometry::title_mem::{self, TitleMemory};
use crate::native_geometry::world_select::ProfileId;
use crate::startup_output::startup_row180_passtables::owned_world_profiles;
use anyhow::{Context, Result, ensure};
use std::fmt::Write;

enum Probe {
    NoWrapper,
    Miss,
    Hit { word: u32, reserved: u32 },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    NoWrapper(u32),
    Miss(u32),
    ExecutionRequired(u32),
    ReservationRequired(u32),
    Suppressed(u32),
}

fn decide(probe: Probe, flag: u8) -> Decision {
    match probe {
        // 00312DEA and 00312E22 have different return values for a clear flag.
        Probe::NoWrapper => Decision::NoWrapper(if flag == 0 { 4 } else { 16 }),
        Probe::Miss => Decision::Miss(16 * u32::from(flag)),
        Probe::Hit { word, reserved } => {
            let blocks = ((word & 0x7fff) + 31) >> 5;
            if flag == 0 {
                Decision::ExecutionRequired(blocks) // 00312E39
            } else if reserved.wrapping_add(blocks) > 0x1000 {
                Decision::Suppressed(blocks)
            } else {
                Decision::ReservationRequired(blocks) // 00312ADD
            }
        }
    }
}

fn classify(
    mem: &dyn TitleMemory,
    image: usize,
    profile: u8,
    material: usize,
    geometry: usize,
) -> Result<Decision> {
    let tls = title_mem::guest_tls().context("missing depth job TLS")?;
    ensure!(tls >= 0x10d8, "invalid depth job TLS");
    let callback = mem.u64_at(tls - 2744)?;
    ensure!(callback == 0, "mode 4 callback {callback:#x} unresolved");
    let flag = mem.u8_at(tls - 0x10d3)?;
    let wrapper = mem.u64_at(
        geometry
            .checked_add(0x40)
            .context("geometry field overflow")?,
    )? as usize;
    if wrapper == 0 {
        return Ok(decide(Probe::NoWrapper, flag));
    }

    // 00312A90 selects column 16 of the current material profile, without fallback.
    let effect = mem.u64_at(material)? as usize;
    let keys = owned_world_profiles(image, effect)?;
    if !keys.probe_setup(keys.effect(), ProfileId(profile), false)? {
        return Ok(decide(Probe::Miss, flag));
    }
    let word = mem.u32_at(wrapper.checked_add(8).context("meshlet wrapper overflow")?)?;
    let reserved = if flag == 0 {
        0
    } else {
        mem.u32_at(tls - 0x10d8)?
    };
    Ok(decide(Probe::Hit { word, reserved }, flag))
}

#[derive(Default)]
pub(super) struct Setup {
    mode4: usize,
    no_wrapper_suppressed: usize,
    miss_zero: usize,
    miss_sixteen: usize,
    miss_other: usize,
    pub(super) execution: Vec<(Item, u32)>,
    reservation: usize,
    over_limit: usize,
    blocks: u64,
    unresolved: usize,
    first_error: Option<String>,
}

impl Setup {
    pub(super) fn resolved_for_capture(&self) -> bool {
        self.unresolved == 0 && self.reservation == 0 && self.over_limit == 0
    }

    pub(super) fn capture(
        &mut self,
        mem: &dyn TitleMemory,
        image: usize,
        profile: u8,
        item: Item,
    ) -> Option<Decision> {
        let material = item.material;
        let geometry = item.source_geometry;
        let decision = match classify(mem, image, profile, material, geometry) {
            Ok(decision) => decision,
            Err(error) => {
                self.unresolved += 1;
                self.first_error.get_or_insert_with(|| {
                    format!(
                        "profile={profile} material={material:#x} geometry={geometry:#x} {error:#}"
                    )
                });
                return None;
            }
        };
        self.observe(item, &decision);
        Some(decision)
    }

    pub(super) fn observe(&mut self, item: Item, decision: &Decision) {
        match *decision {
            Decision::NoWrapper(4) => self.mode4 += 1,
            Decision::NoWrapper(_) => self.no_wrapper_suppressed += 1,
            Decision::Miss(0) => self.miss_zero += 1,
            Decision::Miss(16) => self.miss_sixteen += 1,
            Decision::Miss(_) => self.miss_other += 1,
            Decision::ExecutionRequired(blocks) => {
                self.execution.push((item, blocks));
                self.blocks += u64::from(blocks);
            }
            Decision::ReservationRequired(blocks) => {
                self.reservation += 1;
                self.blocks += u64::from(blocks);
            }
            Decision::Suppressed(blocks) => {
                self.over_limit += 1;
                self.blocks += u64::from(blocks);
            }
        }
    }

    pub(super) fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " mode4_setup no_wrapper_4/16={}/{} miss_0/16/other={}/{}/{} execution_required={} reservation_required={} over_limit={} total_blocks={} unresolved={}",
            self.mode4,
            self.no_wrapper_suppressed,
            self.miss_zero,
            self.miss_sixteen,
            self.miss_other,
            self.execution.len(),
            self.reservation,
            self.over_limit,
            self.blocks,
            self.unresolved,
        );
        if let Some(error) = &self.first_error {
            let _ = write!(line, " first_setup_error={error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapper_and_selector_misses_keep_their_distinct_returns() {
        assert_eq!(decide(Probe::NoWrapper, 0), Decision::NoWrapper(4));
        assert_eq!(decide(Probe::NoWrapper, 2), Decision::NoWrapper(16));
        assert_eq!(decide(Probe::Miss, 0), Decision::Miss(0));
        assert_eq!(decide(Probe::Miss, 1), Decision::Miss(16));
        assert_eq!(decide(Probe::Miss, 2), Decision::Miss(32));
    }

    #[test]
    fn execution_masks_the_count_and_rounds_up_by_32() {
        for (word, blocks) in [(0, 0), (1, 1), (32, 1), (0xffff_8021, 2), (0x7fff, 1024)] {
            let probe = Probe::Hit {
                word,
                reserved: 0x2000,
            };
            assert_eq!(decide(probe, 0), Decision::ExecutionRequired(blocks));
        }
    }

    #[test]
    fn reservation_is_a_wrapping_unsigned_limit_check() {
        let hit = |reserved| decide(Probe::Hit { word: 33, reserved }, 1);
        assert_eq!(hit(0xffe), Decision::ReservationRequired(2));
        assert_eq!(hit(0xfff), Decision::Suppressed(2));
        assert_eq!(hit(u32::MAX), Decision::ReservationRequired(2));
    }
}
