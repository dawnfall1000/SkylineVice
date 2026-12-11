//! Native compute dispatch owner for the projected-decal hit-detection, trail and vbuffer passes
//! (effects `vfx_proj_decal_hit_detection`, `vfx_proj_decal_trail`, `vfx_proj_decal_vbuffer`).
//!
//! # Contract (static, retail ELF; see `target/wk-r65-decal/handoff.md`)
//!
//! Each reader of the three null legacy roots (`0CD80628/30/38`) selects a pass row through `+C68`
//! and `+C70`, loads the compute stage object `+C60[row+5]`, stores it at `ctx+0x10`
//! (`03183847..03183957`), publishes the pass row at `ctx+0x12198`, binds engine tables and constants
//! through the ctx user-data setters (`0023F890`, `001537B0`, ...) and finally calls the shared
//! compute dispatch `00920B80(ctx, groups, 1, 1)`.
//!
//! * **Root.** The legacy cells stay null (the existing null-cell guards depend on it). A reader
//!   thunk instead receives the address of the native effect object the row-180 pass-table owner
//!   publishes for the mounted declaration (`retain_effect_stubbed`): `+C68` technique words, `+C70`
//!   24-byte pass rows, `+C60` zeroed stage shells, `+C80` hashes, `+CF8` count. Stock code then runs
//!   unmodified up to the dispatch; no console stage object exists.
//! * **Dispatch.** `skylinevice_menu_emit(DISPATCH)` asks the generic scheduled compute-item owner
//!   ([`crate::startup_compute_items::dispatch`]) before replaying stock. The shell at `ctx+0x10`
//!   names the exact mounted compute stage; that owner lowers it, joins its FXDB slot link and
//!   records it natively. This file only keeps the decal reader table and the reader gate.
//! * **Refusals.** A reader whose program does not lower, whose bindings the binder cannot serve, or
//!   that needs a graphics bind (`011DE090`) stays the named refusal it was. The check runs when the
//!   reader is reached ([`reader_root`]), so a refused program stops at its first instruction exactly
//!   as before.

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_output::startup_row180_effect_hooks::retain_effect_stubbed;
use anyhow::{Context, Result, bail, ensure};

/// Registry names, indexed like `startup_projected_decals::EFFECTS`.
const NAMES: [&str; 3] = [
    "vfx_proj_decal_hit_detection",
    "vfx_proj_decal_trail",
    "vfx_proj_decal_vbuffer",
];
const HIT: usize = 0;
const TRAIL: usize = 1;
const VBUFFER: usize = 2;

const HIT_DETECTION: u32 = 0x70a0_e26e;
const TRAIL_UPDATE: u32 = 0x354e_aa70;
const TRAIL_MESH_INDICES: u32 = 0x1db0_c60c;
const TRAIL_REMOVAL: u32 = 0xdc0a_9e82;
const VBUFFER_CLASSIFY: u32 = 0xfadf_e20f;
const VBUFFER_RESOLVE: u32 = 0xe3a5_891e;

/// What a deep reader needs before it may see a native root: the compute passes (technique pass
/// indices) it can dispatch. `None` passes = the reader binds a graphics technique (`011DE090`).
struct Reader {
    site: u32,
    effect: usize,
    technique: u32,
    passes: Option<&'static [u16]>,
}

const fn reader(site: u32, effect: usize, technique: u32, passes: &'static [u16]) -> Reader {
    Reader { site, effect, technique, passes: Some(passes) }
}

/// The 28 readers of `startup_projected_decals::DEEP_READERS` (same sites, same order).
#[rustfmt::skip]
static READERS: std::sync::LazyLock<[Reader; 28]> = std::sync::LazyLock::new(|| [
    reader(sv_core::sym!("Row188189Row188189Anchor58") as u32, HIT, HIT_DETECTION, &[0]),
    reader(sv_core::sym!("Row188189Row188189Anchor59") as u32, HIT, HIT_DETECTION, &[1]),
    reader(sv_core::sym!("Row188189Row188189Anchor60") as u32, HIT, HIT_DETECTION, &[5]),
    reader(sv_core::sym!("Row188189Row188189Anchor61") as u32, HIT, HIT_DETECTION, &[6]),
    reader(sv_core::sym!("Row188189Row188189Anchor62") as u32, TRAIL, TRAIL_MESH_INDICES, &[21]),
    reader(sv_core::sym!("Row188189Row188189Anchor63") as u32, TRAIL, TRAIL_REMOVAL, &[22]),
    reader(sv_core::sym!("Row188189Row188189Anchor64") as u32, TRAIL, TRAIL_REMOVAL, &[23]),
    reader(sv_core::sym!("Row188189Row188189Anchor65") as u32, TRAIL, TRAIL_UPDATE, &[4]),
    // `10 + [rbp-0x68]`: the selected variation is a stack value, so all four must be servable.
    reader(sv_core::sym!("Row188189Row188189Anchor66") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor67") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor68") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor69") as u32, TRAIL, TRAIL_UPDATE, &[13]),
    reader(sv_core::sym!("Row188189Row188189Anchor70") as u32, TRAIL, TRAIL_UPDATE, &[15]),
    reader(sv_core::sym!("Row188189Row188189Anchor71") as u32, TRAIL, TRAIL_UPDATE, &[16]),
    reader(sv_core::sym!("Row188189Row188189Anchor72") as u32, TRAIL, TRAIL_UPDATE, &[19]),
    reader(sv_core::sym!("Row188189Row188189Anchor73") as u32, TRAIL, TRAIL_UPDATE, &[20]),
    reader(sv_core::sym!("Row188189Row188189Anchor74") as u32, TRAIL, TRAIL_UPDATE, &[18]),
    reader(sv_core::sym!("Row188189Row188189Anchor75") as u32, TRAIL, TRAIL_UPDATE, &[17]),
    // RenderProjDecalResolve through the technique binder 011DE090: a graphics bind, not served here.
    Reader { site: sv_core::sym!("Row188189Row188189Anchor76") as u32, effect: VBUFFER, technique: 0xec3b_22c2, passes: None },
    Reader { site: sv_core::sym!("Row188189Row188189Anchor77") as u32, effect: VBUFFER, technique: 0xec3b_22c2, passes: None },
    reader(sv_core::sym!("Row188189Row188189Anchor78") as u32, VBUFFER, VBUFFER_CLASSIFY, &[1]),
    reader(sv_core::sym!("Row188189Row188189Anchor79") as u32, VBUFFER, VBUFFER_CLASSIFY, &[2]),
    reader(sv_core::sym!("Row188189Row188189Anchor80") as u32, VBUFFER, VBUFFER_CLASSIFY, &[3]),
    reader(sv_core::sym!("Row188189Row188189Anchor81") as u32, VBUFFER, VBUFFER_CLASSIFY, &[4]),
    reader(sv_core::sym!("Row188189Row188189Anchor82") as u32, VBUFFER, VBUFFER_CLASSIFY, &[4]),
    reader(sv_core::sym!("Row188189Row188189Anchor83") as u32, VBUFFER, VBUFFER_RESOLVE, &[7]),
    reader(sv_core::sym!("Row188189Row188189Anchor84") as u32, VBUFFER, VBUFFER_RESOLVE, &[8]),
    reader(sv_core::sym!("Row188189Row188189Anchor85") as u32, VBUFFER, VBUFFER_RESOLVE, &[8]),
]);

/// The compute stage of `pass` of `technique` in the mounted effect.
fn pass_stage(ready: &EffectReadiness, effect: usize, technique: u32, pass: u16) -> Result<StageId> {
    let name = NAMES[effect];
    let entry = ready.effect(name).context("missing mounted decal effect")?;
    let bytes = ready.catalog().bytes();
    let row = entry
        .techniques
        .iter()
        .find(|row| crate::startup_effect_db::name_hash(&bytes[row.name.clone()]) == technique)
        .with_context(|| format!("{name}: technique {technique:#010x} absent"))?;
    let index = row.passes.start + usize::from(pass);
    ensure!(index < row.passes.end, "{name}: technique {technique:#010x} has no pass {pass}");
    match entry.passes.get(index).map(|p| &p.stages) {
        Some(PassStages::Compute(id)) => Ok(*id),
        Some(PassStages::Unlowered(reason)) => bail!("{name} pass {pass} is unlowered: {reason}"),
        _ => bail!("{name} pass {pass} is not a compute pass"),
    }
}

/// Reader gate. Returns the native root object for the reader at ELF `site`, or an error naming
/// the program that keeps it refused. Callers have already checked the native owner is active.
pub(crate) fn reader_root(image: usize, site: u32) -> Result<usize> {
    let reader = READERS
        .iter()
        .find(|r| r.site == site)
        .with_context(|| format!("unknown projected-decal reader at ELF {site:#010x}"))?;
    let name = NAMES[reader.effect];
    let Some(passes) = reader.passes else {
        bail!(
            "ELF {site:#010x} binds the graphics technique {:#010x} of {name} through 011DE090; \
             needs a native graphics pass route (VS 6741 / PS 6792)",
            reader.technique
        );
    };
    let ready = crate::startup_projected_decals::projected_decal_effect(image, name)
        .with_context(|| format!("{name}: no native declaration"))?;
    for &pass in passes {
        let id = pass_stage(&ready, reader.effect, reader.technique, pass)
            .with_context(|| format!("ELF {site:#010x}"))?;
        crate::startup_compute_items::check_route(image, name, &ready, id)
            .with_context(|| format!("ELF {site:#010x} {name} pass {pass} refused"))?;
    }
    retain_effect_stubbed(image, name)
        .with_context(|| format!("ELF {site:#010x}: native {name} effect object"))
}

/// Device teardown (kept for the composition's retire list): the routes live in the generic owner.
pub(crate) fn retire_device() -> bool {
    crate::startup_compute_items::retire_device()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_match_the_guard_table() {
        // The decal owner's refusal table and this owner's pass table list the same 28 sites in the same order.
        let sites: Vec<u32> = READERS.iter().map(|r| r.site).collect();
        assert_eq!(sites, crate::startup_projected_decals::deep_reader_sites());
        let mut sorted = sites.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 28);
    }

    #[test]
    fn only_the_two_resolve_binds_are_graphics() {
        let graphics: Vec<u32> = READERS
            .iter()
            .filter(|r| r.passes.is_none())
            .map(|r| r.site)
            .collect();
        assert_eq!(
            graphics,
            [
                sv_core::sym!("Row188189Row188189Anchor76") as u32,
                sv_core::sym!("Row188189Row188189Anchor77") as u32
            ]
        );
    }
}
