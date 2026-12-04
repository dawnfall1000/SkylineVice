//! Engine defaults borrowed by the billboard initializer. AGC descriptor
//! numbers and GPU addresses never escape into the native recipe.

use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_archive_mount::DefaultViewId;
use crate::startup_default_textures::DefaultTexture;
use super::SAMPLED_DEFAULTS;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{collections::BTreeSet, sync::Arc};

#[path = "startup_default_slots.rs"]
pub(crate) mod slots;

const PE_SHIFT: usize = 0x10000;
const TRANSPARENT_BLACK: usize = 0x0e77_d1f8;
const TRANSPARENT_BLACK_VIEW: u32 = 0x0e3d_1cc4;
const C28_RECORDS: usize = 0x0bf2_afa0;
const C28_ACTIVE_BILLBOARDS: usize = 0x0bf2_af94;
const C28_COLD_WORDS: usize = 2 * 0x1400;
const C28_RETIRE: u32 = 0x0699_ec2b;

pub(crate) struct DefaultReaderState {
    image: usize,
    // CPU records can move when the title grows the bank. Use its ordinal,
    // never the initial storage address, to identify the three sampled lanes.
    billboard_records: BTreeSet<u32>,
    billboard_defaults: Option<DefaultViewId>,
}

impl DefaultReaderState {
    pub(super) fn new(image: usize) -> Self {
        Self {
            image,
            billboard_records: BTreeSet::new(),
            billboard_defaults: None,
        }
    }
}

#[allow(dead_code)] // The remaining renderer owners still need their slot readers lowered.
#[derive(Clone, Copy)]
pub(crate) enum SampledDefaultSource {
    Backing(u32),
    TailView(u32),
}

/// Resolve all 21 sampled defaults and the seven registered tail aliases by
/// ELF identity, not a console pointer or descriptor index. Attachment views
/// remain with the separate auxiliary-target owner.
#[allow(dead_code)]
pub(crate) fn acquire_sampled_default(
    image: usize,
    source: SampledDefaultSource,
) -> Option<Arc<DefaultTexture>> {
    let guard = ARCHIVE_STARTUP.lock().ok()?;
    let archive = guard.as_ref()?;
    let tail = archive.composition.default_tail.as_ref()?;
    if tail.reader_state.image != image {
        return None;
    }
    let renderer = archive.composition.effects.as_ref()?.renderer;
    let slot = match source {
        SampledDefaultSource::Backing(elf) => SAMPLED_DEFAULTS
            .iter()
            .position(|spec| spec.guest_slot == PE_SHIFT + elf as usize)?,
        SampledDefaultSource::TailView(elf) => {
            let id = tail.prepared.textures.view(elf)?;
            if id.renderer != renderer {
                return None;
            }
            id.slot
        }
    };
    archive.composition.default_textures.get(slot).cloned()
}

#[allow(dead_code)] // Recording still needs to lower C28's nonempty draw/compute.
#[derive(Clone, Copy)]
pub(crate) enum BillboardDefault {
    Record { ordinal: u32, lane: u8 },
    ColdWord { index: usize },
    FallbackTexture { lane: u8 },
}

/// Acquire the exact uploaded sampled backing. Future nonempty command owners
/// must retain this Arc through GPU last use. No guest handle is synthesized.
#[allow(dead_code)]
pub(crate) fn acquire_billboard_default(
    image: usize,
    request: BillboardDefault,
) -> Option<Arc<DefaultTexture>> {
    let guard = ARCHIVE_STARTUP.lock().ok()?;
    let archive = guard.as_ref()?;
    let tail = archive.composition.default_tail.as_ref()?;
    let state = &tail.reader_state;
    if state.image != image {
        return None;
    }
    let id = match request {
        BillboardDefault::Record { ordinal, lane }
            if lane < 3 && state.billboard_records.contains(&ordinal) =>
        {
            tail.prepared
                .textures
                .view(TRANSPARENT_BLACK_VIEW)
                .copied()?
        }
        BillboardDefault::ColdWord { index } if index < C28_COLD_WORDS => {
            state.billboard_defaults?
        }
        BillboardDefault::FallbackTexture { lane } if lane < 3 => state.billboard_defaults?,
        _ => return None,
    };
    if id.renderer != archive.composition.effects.as_ref()?.renderer {
        return None;
    }
    archive.composition.default_textures.get(id.slot).cloned()
}

unsafe fn guest<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { ((image + PE_SHIFT + elf) as *const T).read_unaligned() }
}

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;

/// 0: replay stock; 1: native CPU recipe or unchanged empty refresh;
/// 2: invalid owner/input, or a separately gated, unported nonempty reader.
/// `site` is the original ELF VA. `record`/`ordinal` are live RCX/EAX only
/// at the row-180 per-record seeding edge.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_apply_default_reader(
    image: usize,
    site: u32,
    record: usize,
    ordinal: u32,
) -> u32 {
    let apply = || -> Result<u32> {
        ensure!(image != 0, "missing image");
        let stock = unsafe { guest::<usize>(image, TRANSPARENT_BLACK) };
        // r53-z1: the slot now holds this owner's stock-shaped object, not a stock backing.
        let stock = if slots::is_default_backing(image, TRANSPARENT_BLACK as u32, stock) {
            0
        } else {
            stock
        };
        let mut guard = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("poisoned default owner"))?;
        if site == C28_RETIRE {
            if let Some(tail) = guard
                .as_mut()
                .and_then(|archive| archive.composition.default_tail.as_mut())
            {
                let state = &mut tail.reader_state;
                if state.image == image {
                    ensure!(stock == 0, "mixed stock/native billboard retirement");
                    state.billboard_records.clear();
                    state.billboard_defaults = None;
                }
            }
            return Ok(STOCK); // Keep the CPU record releases and free.
        }
        let Some(archive) = guard.as_mut() else {
            ensure!(stock != 0, "default texture has no owner");
            return Ok(STOCK);
        };
        let Some(tail) = archive.composition.default_tail.as_mut() else {
            ensure!(stock != 0, "default tail has not published");
            return Ok(STOCK);
        };
        if tail.reader_state.image != image {
            ensure!(stock != 0, "foreign image has no stock default");
            return Ok(STOCK);
        }
        ensure!(stock == 0, "mixed stock/native transparent-black ownership");
        let id = tail
            .prepared
            .textures
            .view(TRANSPARENT_BLACK_VIEW)
            .copied()
            .context("missing transparent-black native identity")?;
        ensure!(
            archive
                .composition.effects
                .as_ref()
                .is_some_and(|effects| effects.renderer == id.renderer)
                && SAMPLED_DEFAULTS
                    .get(id.slot)
                    .is_some_and(|spec| spec.guest_slot == PE_SHIFT + TRANSPARENT_BLACK)
                && archive
                    .composition.default_textures
                    .get(id.slot)
                    .is_some_and(|texture| texture.sampled_view() != vk::ImageView::null()),
            "stale transparent-black identity"
        );
        let state = &mut tail.reader_state;
        match site {
            0x0350_8fde => {
                let capacity = unsafe { guest::<u32>(image, C28_RECORDS) };
                let count = unsafe { guest::<u32>(image, C28_RECORDS + 4) };
                let base = unsafe { guest::<usize>(image, C28_RECORDS + 8) };
                ensure!(
                    base != 0
                        && ordinal < capacity
                        && ordinal.checked_add(1) == Some(count)
                        && base.checked_add(ordinal as usize * 0x38) == Some(record),
                    "billboard record does not match the engine bank"
                );
                state.billboard_records.insert(ordinal);
            }
            0x0350_9a7b => state.billboard_defaults = Some(id),
            0x011f_5fab => {
                ensure!(
                    state.billboard_defaults == Some(id),
                    "missing billboard cold fallback"
                );
                // 061ACF55 gates the only identified writer of the rotating
                // legacy arrays. No live entries => no descriptor-index copy.
                ensure!(
                    unsafe { guest::<u32>(image, C28_ACTIVE_BILLBOARDS) } == 0,
                    "nonempty billboard refresh is not lowered"
                );
            }
            0x061a_cd13 | 0x061a_cf6b | 0x0323_4651 => {
                anyhow::bail!("nonempty billboard descriptor consumer is not lowered")
            }
            _ => anyhow::bail!("unrecognized default reader"),
        }
        Ok(NATIVE)
    };
    match apply() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice default reader {site:08x}: {error:#}");
            REJECT
        }
    }
}
