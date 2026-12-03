//! Native publication and CPU configuration warmup for the row-180 unlit `im` lane.
use super::{
    DepthOnlyState, RasterPreset, StartupColorState, WORKER_CONTEXT, effect_bridge_result,
    skylinevice_bind_startup_unlit_draw,
    startup_row180_effect_hooks::retain_effect,
    startup_row180_passtables::selected_pass,
};
use crate::sched::effect_services::effect_readiness;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const PUBLISH_RETURN: usize = SHIFT + 0x06f6_53b8;
const WORKER_RETURN: usize = SHIFT + 0x064e_8d2d;
const CELL: usize = SHIFT + 0x0bda_f828;
const SELECTOR: usize = SHIFT + 0x0bda_f830;
const LAYOUT: usize = SHIFT + 0x0e3d_1ed0;
const LAYOUT_VTABLE: usize = SHIFT + 0x0a29_5d80;
const TECHNIQUE: u32 = 0x8e1e_ca88;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pass {
    ordinal: usize,
    vertex: StageId,
    fragment: Option<StageId>,
    sides: [Option<u8>; 4],
}

fn mounted_passes(ready: &EffectReadiness) -> Result<(u8, Vec<Pass>)> {
    let effect = ready.effect("im").context("missing mounted im effect")?;
    let bytes = ready.catalog().bytes();
    let tech = effect
        .techniques
        .iter()
        .find(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == TECHNIQUE)
        .context("missing unlit technique")?;
    let selector = u8::try_from(tech.ordinal)?;
    ensure!(
        selector != 0xff && !tech.passes.is_empty(),
        "invalid unlit technique range"
    );
    let mut passes = Vec::new();
    for pass in effect
        .passes
        .get(tech.passes.clone())
        .context("unlit pass range outside effect")?
    {
        let PassStages::Graphics {
            vertex, fragment, ..
        } = pass.stages
        else {
            continue; // Stock +C78 is null for compute rows.
        };
        let valid = |id| ready.stage(id).is_some_and(|s| s.program.is_some());
        ensure!(
            valid(vertex) && fragment.is_none_or(valid),
            "unlit graphics stage not ready"
        );
        ensure!(
            bytes[pass.record.start + 0x0a] & 7 == 0,
            "unlit pass needs a fixed-state override"
        );
        passes.push(Pass {
            ordinal: pass.ordinal,
            vertex,
            fragment,
            sides: pass.side_indices,
        });
    }
    ensure!(
        !passes.is_empty(),
        "no graphics passes for mounted unlit technique"
    );
    Ok((selector, passes))
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Fixed {
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Configuration {
    pass: Pass,
    layout: Option<u64>,
    topology: u8,
    attachments: [u8; 10],
    fixed: Fixed,
}

struct Publication {
    image: usize,
    effect: usize,
    selector: u8,
    _readiness: Arc<EffectReadiness>,
    passes: Vec<Pass>,
    fixed: Fixed,
    configurations: Vec<Configuration>,
}

// Title-lifetime CPU lease, matching the passtables owner. The original cell has no clear xref.
static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

fn exact_return(image: usize, actual: usize, expected: usize) -> bool {
    image != 0 && actual.checked_sub(image) == Some(expected)
}

/// # Safety
/// Only the inline replacement at ELF 02F36BFC passes the title mapping and return.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_unlit_publish(image: usize, ret: usize) -> bool {
    effect_bridge_result("row180 unlit publication", || {
        ensure!(
            exact_return(image, ret, PUBLISH_RETURN),
            "foreign unlit writer"
        );
        let mut owner = OWNER.lock().ok().context("unlit owner lock poisoned")?;
        let cell = (image + CELL) as *mut usize;
        ensure!(
            owner.is_none() && unsafe { cell.read() } == 0,
            "unlit effect already published"
        );
        let readiness = effect_readiness("im")?;
        let (selector, passes) = mounted_passes(&readiness)?;
        let effect = retain_effect(image, "im", &[(TECHNIQUE, 1)])?;
        let (retained, _, _) = selected_pass(image, effect, selector.into(), 0)
            .context("unlit effect table did not retain the selected technique")?;
        ensure!(
            Arc::ptr_eq(&readiness, &retained),
            "unlit table belongs to another mount"
        );
        ensure!(
            skylinevice_bind_startup_unlit_draw(),
            "original native unlit owner refused"
        );
        let fixed = WORKER_CONTEXT.with_borrow(|ctx| -> Result<_> {
            let states = ctx
                .sampler_and_blend
                .as_ref()
                .context("missing unlit state owner")?;
            let draw = states
                .unlit_draw
                .as_ref()
                .context("unlit state was not bound")?;
            ensure!(
                draw.technique == Some(usize::from(selector)),
                "unlit FXDB selector mismatch"
            );
            Ok(Fixed {
                color: *states
                    .default_colors
                    .get(draw.color)
                    .context("missing unlit color state")?,
                depth: draw.depth,
                raster: draw.raster,
            })
        })?;
        *owner = Some(Publication {
            image,
            effect,
            selector,
            _readiness: readiness,
            passes,
            fixed,
            configurations: Vec::new(),
        });
        // Publish the exact selector and mounted table object, never guest state IDs.
        // The native warm reader takes OWNER after the stock scheduler initializes the writer.
        unsafe {
            ((image + SELECTOR) as *mut u8).write(selector);
            cell.write(effect);
        }
        eprintln!(
            "ENGINE_ROW180_UNLIT_EFFECT cell={cell:p} object={effect:#x} selector={selector:02x}"
        );
        Ok(())
    })
    .is_some()
}

fn layout_identity(image: usize, record: &[u8; 0x68]) -> Result<u64> {
    ensure!(
        usize::from_le_bytes(record[..8].try_into()?) == image + LAYOUT_VTABLE,
        "unlit layout has a foreign vtable"
    );
    // 02C1EBFD uses count=2 and EDX=ECX=0; 0252B590 stores count and count+1.
    ensure!(
        record[0x54..0x56] == [2, 3],
        "unlit layout is not the authored two-word record"
    );
    Ok(u64::from_le_bytes(record[0x60..].try_into()?))
}

fn configurations(
    passes: &[Pass],
    fixed: Fixed,
    layout: Option<u64>,
) -> Result<Vec<Configuration>> {
    let mut out = Vec::new();
    out.try_reserve_exact(passes.len())?;
    for &pass in passes {
        ensure!(
            layout.is_some() || pass.fragment.is_none(),
            "unlit fragment pass lacks the authored layout; automatic remap not lowered"
        );
        // 064D8A09 / 064D8A10: one attachment row; 064D89E7..89F4: one state row.
        let key = Configuration {
            pass,
            layout,
            topology: 4,
            attachments: [0x0a, 0, 0, 0, 0, 0, 0, 0, 0x14, 0],
            fixed,
        };
        if !out.contains(&key) {
            out.push(key);
        }
    }
    Ok(out)
}

/// 0: exact stock replay; 1: native CPU configurations ready; 2: focused failure.
/// # Safety
/// Called from the checked 064D8A69 cut with the original effect and layout loads.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_unlit_warm(
    image: usize,
    effect: usize,
    selector: u32,
    topology: u32,
    layout: usize,
    ret: usize,
) -> u32 {
    effect_bridge_result("row180 unlit warmup", || {
        let mut owner = OWNER.lock().ok().context("unlit owner lock poisoned")?;
        let Some(active) = owner.as_mut().filter(|o| o.image == image) else {
            return Ok(0);
        };
        ensure!(
            effect == active.effect
                && selector == u32::from(active.selector)
                && topology == 4
                && exact_return(image, ret, WORKER_RETURN),
            "unlit warmup owner/input mismatch"
        );
        ensure!(
            layout == unsafe { ((image + LAYOUT) as *const usize).read() },
            "unlit layout changed"
        );
        let layout = if layout == 0 {
            None
        } else {
            ensure!(layout.is_multiple_of(16), "unaligned unlit layout");
            Some(layout_identity(image, unsafe {
                &*(layout as *const [u8; 0x68])
            })?)
        };
        let keys = configurations(&active.passes, active.fixed, layout)?;
        ensure!(
            active.configurations.is_empty() || active.configurations == keys,
            "unlit configuration changed after warmup"
        );
        eprintln!(
            "ENGINE_ROW180_UNLIT_WARM selector={selector:02x} configurations={}",
            keys.len()
        );
        active.configurations = keys;
        Ok(1)
    })
    .unwrap_or(2)
}

/// The exact later frame bind must not read the native table as a console pair.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_unlit_is_native(image: usize, effect: usize) -> u32 {
    let owner = OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    u32::from(
        owner
            .as_ref()
            .is_some_and(|o| o.image == image && o.effect == effect),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};

    #[test]
    fn mounted_unlit_resolves_to_real_graphics_configurations() -> Result<()> {
        let file = std::env::var("SKYLINEVICE_UI_FIXTURE_FXDB")
            .unwrap_or_else(|_| "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin".into());
        let bytes = std::fs::read(file)?;
        let member = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let readiness = EffectReadiness::build_for_effect(catalog, false, "im")?;
        let (selector, passes) = mounted_passes(&readiness)?;
        assert_eq!(selector, 0x5c);
        let fixed = Fixed {
            color: StartupColorState {
                independent_targets: false,
                blends: [None; 8],
                masks: [0, 15, 15, 15, 15, 15, 15, 15],
            },
            depth: super::super::RETAIL_DEPTH_ONLY_DEFAULTS[2],
            raster: super::super::RETAIL_RASTER_DEFAULTS[1],
        };
        let keys = configurations(&passes, fixed, Some(0x1234))?;
        eprintln!("unlit selector {selector:02x}, mounts {passes:?}");
        assert_eq!(keys.len(), passes.len());
        for (key, pass) in keys.iter().zip(passes) {
            assert_eq!(key.pass, pass);
            assert_eq!(key.layout, Some(0x1234));
            assert_eq!(key.topology, 4);
            assert_eq!(key.attachments, [0x0a, 0, 0, 0, 0, 0, 0, 0, 0x14, 0]);
        }
        Ok(())
    }

    #[test]
    fn layout_and_caller_reject_foreign_inputs() -> Result<()> {
        let image = 0x1000usize;
        assert!(exact_return(image, image + PUBLISH_RETURN, PUBLISH_RETURN));
        assert!(!exact_return(image, image + WORKER_RETURN, PUBLISH_RETURN));
        let mut record = [0; 0x68];
        record[..8].copy_from_slice(&(image + LAYOUT_VTABLE).to_le_bytes());
        record[0x54..0x56].copy_from_slice(&[2, 3]);
        record[0x60..].copy_from_slice(&0x1234u64.to_le_bytes());
        assert_eq!(layout_identity(image, &record)?, 0x1234);
        assert!(layout_identity(image + 8, &record).is_err());
        record[0x55] |= 0x80;
        assert!(layout_identity(image, &record).is_err());
        Ok(())
    }
}
