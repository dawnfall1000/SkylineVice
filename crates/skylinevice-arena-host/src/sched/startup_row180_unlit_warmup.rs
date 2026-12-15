//! Native publication and CPU configuration warmup for the row-180 unlit `im` lane.
use super::{
    effect_bridge_result,
    startup_row180_passtables::selected_pass,
};
use crate::startup_fixed_state_presets::{DepthOnlyState, RasterPreset, StartupColorState};
use crate::sched::effect_services::{effect_readiness, retain_effect};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex, MutexGuard};

const SHIFT: usize = 0x10000;
fn publish_return() -> usize {
    SHIFT + sv_core::sym!("Row180UnlitWarmupPublishReturn")
}
fn worker_return() -> usize {
    SHIFT + sv_core::sym!("Row180PhG1AncestrySite93")
}
fn cell() -> usize {
    SHIFT + sv_core::sym!("WitnessR51S11ProbesG97")
}
fn selector_rva() -> usize {
    SHIFT + sv_core::sym!("WitnessR51S11ProbesG98")
}
fn layout_rva() -> usize {
    SHIFT + sv_core::sym!("Row180UnlitWarmupLayout")
}
fn layout_vtable() -> usize {
    SHIFT + sv_core::sym!("MenuVertexDeclDeclarationVtable")
}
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
pub(crate) struct Fixed {
    pub(crate) color: StartupColorState,
    pub(crate) depth: DepthOnlyState,
    pub(crate) raster: RasterPreset,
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

/// The original publication guard spans the one direct arena bind and the final stores.
/// Dropping an uncommitted value never publishes the selector or cell.
pub(crate) struct PendingUnlit {
    owner: MutexGuard<'static, Option<Publication>>,
    image: usize,
    cell: *mut usize,
    selector: u8,
    effect: usize,
    readiness: Arc<EffectReadiness>,
    passes: Vec<Pass>,
}

/// # Safety
/// Only the inline replacement at ELF 02F36BFC passes the title mapping and return.
pub(crate) unsafe fn prepare_unlit(image: usize, ret: usize) -> Result<PendingUnlit> {
    ensure!(
        exact_return(image, ret, publish_return()),
        "foreign unlit writer"
    );
    let owner = OWNER.lock().ok().context("unlit owner lock poisoned")?;
    let cell = (image + cell()) as *mut usize;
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
    Ok(PendingUnlit { owner, image, cell, selector, effect, readiness, passes })
}

impl PendingUnlit {
    pub(crate) fn selector(&self) -> u8 {
        self.selector
    }

    /// # Safety
    /// The mapped guest spans passed to `prepare_unlit` must still be writable.
    pub(crate) unsafe fn publish(self, fixed: Fixed) {
        let Self { mut owner, image, cell, selector, effect, readiness, passes } = self;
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
            ((image + selector_rva()) as *mut u8).write(selector);
            cell.write(effect);
        }
        eprintln!(
            "ENGINE_ROW180_UNLIT_EFFECT cell={cell:p} object={effect:#x} selector={selector:02x}"
        );
    }
}

/// Words the guarded static initializer at 02C1EBB5 stores at 0E3D1ED8 before
/// 02C1EBFD interns them: stream-0 position (format 6) and one stream-0 attribute.
const AUTHORED_WORDS: [u32; 2] = [0x0000_0300, 0x1001_8301];

/// The `Row180UnlitWarmupLayout` declaration words (`0252B410` packing), for the native consumers
/// of the `im` pass-93 draws (MV-15 im records).
pub(crate) const fn unlit_layout_words() -> [u32; 2] {
    AUTHORED_WORDS
}
fn authored_words_cell() -> usize {
    SHIFT + sv_core::sym!("Row180UnlitWarmupAuthoredWordsCell")
}
/// 0252B590 stores the word-array pointer at +118, aimed at its own +20F0 tail.
const WORD_COPY: usize = 0x20f0;
const RECORD_HEAD: usize = 0x120;

/// Header 0252B590 writes for an accepted declaration: +54 = word count (0252B863),
/// +55 = (ECX flag << 7) + highest stream index + 1 (0252BA83..0252BA9B; stream is
/// word bits 20..23, BEXTR 0x414), +58 = used-stream bit mask (0252BA89).
fn interned_header(words: &[u32], flag: bool) -> Option<(u8, u8, u32)> {
    let count = u8::try_from(words.len()).ok().filter(|&n| n != 0)?;
    let highest = words.iter().map(|w| (w >> 20) & 0xf).max()?;
    let mask = words.iter().fold(0u32, |m, w| m | 1 << ((w >> 20) & 0xf));
    Some((
        count,
        (u8::from(flag) << 7).wrapping_add(highest as u8 + 1),
        mask,
    ))
}

/// `copy` reads the record's own word array once its pointer is proven internal.
fn layout_identity(
    image: usize,
    layout: usize,
    record: &[u8; RECORD_HEAD],
    authored: [u32; 2],
    copy: impl FnOnce(usize) -> [u32; 2],
) -> Result<u64> {
    ensure!(
        usize::from_le_bytes(record[..8].try_into()?) == image + layout_vtable(),
        "unlit layout has a foreign vtable"
    );
    ensure!(
        authored == AUTHORED_WORDS,
        "unlit declaration words at 0E3D1ED8 are not the authored pair"
    );
    // 02C1EBFD interns those words with count=2 and EDX=ECX=0.
    let (count, streams, mask) =
        interned_header(&authored, false).context("empty unlit declaration")?;
    ensure!(
        record[0x54] == count
            && record[0x55] == streams
            && u32::from_le_bytes(record[0x58..0x5c].try_into()?) == mask,
        "unlit layout is not the authored two-word record"
    );
    let words = usize::from_le_bytes(record[0x118..0x120].try_into()?);
    ensure!(
        words == layout + WORD_COPY && copy(words) == authored,
        "unlit layout word copy differs from the authored declaration"
    );
    Ok(u64::from_le_bytes(record[0x60..0x68].try_into()?))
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
                && exact_return(image, ret, worker_return()),
            "unlit warmup owner/input mismatch"
        );
        ensure!(
            layout == unsafe { ((image + layout_rva()) as *const usize).read() },
            "unlit layout changed"
        );
        let layout = if layout == 0 {
            None
        } else {
            ensure!(layout.is_multiple_of(16), "unaligned unlit layout");
            let authored = unsafe { ((image + authored_words_cell()) as *const [u32; 2]).read() };
            Some(layout_identity(
                image,
                layout,
                unsafe { &*(layout as *const [u8; RECORD_HEAD]) },
                authored,
                |words| unsafe { (words as *const [u32; 2]).read() },
            )?)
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
        let file = sv_core::dump::ui_fixture_fxdb_path();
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
        let layout = 0x7000usize;
        assert!(exact_return(image, image + publish_return(), publish_return()));
        assert!(!exact_return(image, image + worker_return(), publish_return()));
        // 0252B590 for {300, 10018301}, ECX=0: count 2, both stream 0 -> +55 = 1, mask 1.
        assert_eq!(interned_header(&AUTHORED_WORDS, false), Some((2, 1, 1)));
        assert_eq!(interned_header(&[0x300, 0x0020_0000], true), Some((2, 0x83, 5)));
        let mut record = [0; RECORD_HEAD];
        record[..8].copy_from_slice(&(image + layout_vtable()).to_le_bytes());
        record[0x54..0x56].copy_from_slice(&[2, 1]);
        record[0x58..0x5c].copy_from_slice(&1u32.to_le_bytes());
        record[0x60..0x68].copy_from_slice(&0x1234u64.to_le_bytes());
        record[0x118..].copy_from_slice(&(layout + WORD_COPY).to_le_bytes());
        let copy = |_| AUTHORED_WORDS;
        assert_eq!(layout_identity(image, layout, &record, AUTHORED_WORDS, copy)?, 0x1234);
        assert!(layout_identity(image + 8, layout, &record, AUTHORED_WORDS, copy).is_err());
        assert!(layout_identity(image, layout + 16, &record, AUTHORED_WORDS, copy).is_err());
        assert!(layout_identity(image, layout, &record, [0x300, 0], copy).is_err());
        assert!(layout_identity(image, layout, &record, AUTHORED_WORDS, |_| [0x300, 0]).is_err());
        let mut stale = record;
        stale[0x55] = 3; // the r30 refusal: old count+1 expectation
        assert!(layout_identity(image, layout, &stale, AUTHORED_WORDS, copy).is_err());
        Ok(())
    }
}
