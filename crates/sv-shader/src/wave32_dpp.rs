//! Exact Wave32 DPP16 row operand selection. A native subgroup of 32 is
//! necessary but does not establish a title fragment wave: Vulkan does not
//! specify which rasterization quads are assigned to a subgroup or its rows.
use crate::api::{Stage, WaveModel};
use crate::ctx::{Ctx, EXEC};
use crate::decode::Inst;
use crate::sem::{self, Be};
use anyhow::{Result, ensure};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dpp16 {
    Quad,
    RowShiftRight,
    RowShare,
}

pub(crate) fn shape(tag: u32, ext: u32) -> Option<Dpp16> {
    if tag != 250 {
        return None;
    }
    match (ext >> 8) & 511 {
        0..=0xff if ext >> 24 == 0xff => Some(Dpp16::Quad),
        0x111..=0x11f => Some(Dpp16::RowShiftRight),
        // gfx10.3 row_share:N broadcasts N *within its own row*. It is not
        // gfx9 row_bcast15/31 (0x142/0x143, different and not present here).
        0x150..=0x15f => Some(Dpp16::RowShare),
        _ => None,
    }
}

pub(crate) fn is_quad(i: &Inst) -> bool {
    i.dpp_sdwa()
        .is_some_and(|(tag, ext)| shape(tag, ext) == Some(Dpp16::Quad))
}

pub(crate) fn is_row(tag: u32, ext: u32) -> bool {
    matches!(
        shape(tag, ext),
        Some(Dpp16::RowShiftRight | Dpp16::RowShare)
    )
}

pub(crate) const PIXEL_ROW_REFUSAL: &str = "Wave32 fragment DPP row exchange needs an engine-proven 32-lane fragment cohort (including helpers and WWM lanes); requiredSubgroupSize=32 only fixes width";

/// The exact-subgroup compute model already admits 32 as a required pipeline
/// size (`Lowered::required_subgroup_size`). Do not reuse this proof for raster
/// cohorts, or for projected EXEC (its SGPR words contain lane-local bits).
pub(crate) fn allows_native_rows(cx: &Ctx<'_>) -> bool {
    cx.input.stage == Stage::Compute
        && cx.wave == WaveModel::Subgroup
        && cx.wave32
        && !cx.projects_wave()
}

/// Return the DPP source operand and the destination-write permission. Keep
/// operation order and every intermediate prefix value. A clustered reduction
/// cannot replace individual instructions with live intermediate VGPR uses.
pub(crate) fn transfer(cx: &mut Ctx<'_>, i: &Inst, raw: u32) -> Result<(u32, u32)> {
    ensure!(allows_native_rows(cx), "{PIXEL_ROW_REFUSAL}");
    let (tag, ext) = i
        .dpp_sdwa()
        .ok_or_else(|| anyhow::anyhow!("missing DPP16 extension"))?;
    ensure!(is_row(tag, ext), "not a gfx10.3 DPP16 within-row transfer");
    let lane = cx.lane_id();
    let (lo, hi) = cx.s64(EXEC);
    let bound = ext & (1 << 19) != 0;
    let fi = ext & (1 << 18) != 0;
    let x = sem::dpp_resolve(
        &mut cx.b,
        (ext >> 8) & 511,
        bound,
        fi,
        (ext >> 28) & 15,
        (ext >> 24) & 15,
        lane,
        32,
        [lo, hi],
    )?;
    let one = cx.b.k(1);
    let (present, _) = cx.ballot(one);
    let z = cx.b.k(0);
    let present = sem::exec_bit(&mut cx.b, [present, z], x.src);
    // Never issue a shuffle outside the row or to an absent lane. Fallback
    // only addresses this invocation; selection applies architectural BOUND_CTRL.
    let valid = cx.b.and(x.valid, present);
    let safe = cx.b.sel(valid, x.src, lane);
    let candidate = cx.read_lane(raw, safe);
    let source = cx.b.sel(valid, candidate, z);
    let write = if bound {
        x.wen
    } else {
        cx.b.and(x.wen, present)
    };
    Ok((source, write))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_quad_shift_and_within_row_broadcast() {
        assert_eq!(shape(250, 0xff01_1108), Some(Dpp16::RowShiftRight));
        assert_eq!(shape(250, 0xff01_5f08), Some(Dpp16::RowShare));
        assert_eq!(shape(250, 0xff08_5508), Some(Dpp16::Quad));
        assert_eq!(shape(250, 0xee08_5508), None);
        assert_eq!(shape(250, 0xff01_4208), None);
        assert_eq!(shape(249, 0xff01_1108), None);
    }

    #[test]
    fn row_sources_and_write_masks_match_isa_at_every_lane() {
        use crate::cpu::Cpu;
        let masks: [(u32, u32); 3] = [(15, 15), (1, 5), (2, 10)];
        for (row, bank) in masks {
            for exec in [0x5555_5555, 0xffff_ffff, 0xf000_0080, 0] {
                for lane in 0..32u32 {
                    for n in 0..16u32 {
                        for (control, source) in [
                            (0x110 + n, (lane % 16 >= n).then(|| lane - n)),
                            (0x150 + n, Some(lane / 16 * 16 + n)),
                        ] {
                            if control == 0x110 {
                                continue;
                            }
                            for fi in [false, true] {
                                for bound in [false, true] {
                                    let x = sem::dpp_resolve(
                                        &mut Cpu,
                                        control,
                                        bound,
                                        fi,
                                        row,
                                        bank,
                                        lane,
                                        32,
                                        [exec, 0],
                                    )
                                    .unwrap();
                                    let valid = source.is_some_and(|s| fi || exec & (1 << s) != 0);
                                    assert_eq!(x.valid != 0, valid);
                                    if valid {
                                        assert_eq!(x.src, source.unwrap());
                                        assert_eq!(x.src / 16, lane / 16);
                                    }
                                    let enabled = row & (1 << (lane / 16)) != 0
                                        && bank & (1 << ((lane % 16) / 4)) != 0;
                                    assert_eq!(x.wen != 0, enabled && (bound || valid));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
