//! Archive-side lock and sampled-default backing adapter for sv-prim.
use super::SAMPLED_DEFAULTS;
use crate::startup_archive_mount::{ARCHIVE_STARTUP, DefaultViewId, StartupDefaultTail};
use crate::startup_default_textures::DefaultTexture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::renderer_context::WorkerContextKey;
pub(crate) use sv_prim::startup_default_readers::DefaultReaderState;
pub(crate) use sv_prim::startup_default_readers::slots;
use sv_prim::startup_default_readers::{
    C28_COLD_WORDS, DefaultSampledViews, PE_SHIFT, TRANSPARENT_BLACK, TRANSPARENT_BLACK_VIEW,
};

struct SampledViews<'a> {
    tail: &'a mut StartupDefaultTail,
    renderer: Option<WorkerContextKey>,
    textures: &'a [Arc<DefaultTexture>],
}

impl DefaultSampledViews for SampledViews<'_> {
    fn reader_state(&mut self) -> &mut DefaultReaderState {
        &mut self.tail.reader_state
    }

    fn transparent_black(&self) -> Result<DefaultViewId> {
        let id = self
            .tail
            .prepared
            .textures
            .view(TRANSPARENT_BLACK_VIEW)
            .copied()
            .context("missing transparent-black native identity")?;
        ensure!(
            self.renderer == Some(id.renderer)
                && SAMPLED_DEFAULTS
                    .get(id.slot)
                    .is_some_and(|spec| spec.guest_slot == PE_SHIFT + TRANSPARENT_BLACK)
                && self
                    .textures
                    .get(id.slot)
                    .is_some_and(|texture| texture.sampled_view() != vk::ImageView::null()),
            "stale transparent-black identity"
        );
        Ok(id)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_apply_default_reader(
    image: usize,
    site: u32,
    record: usize,
    ordinal: u32,
) -> u32 {
    unsafe {
        sv_prim::startup_default_readers::apply_default_reader(
            image,
            site,
            record,
            ordinal,
            |apply| {
                let mut guard = ARCHIVE_STARTUP
                    .lock()
                    .map_err(|_| anyhow::anyhow!("poisoned default owner"))?;
                let Some(archive) = guard.as_mut() else {
                    return apply(false, None);
                };
                let composition = &mut archive.composition;
                let Some(tail) = composition.default_tail.as_mut() else {
                    return apply(true, None);
                };
                apply(
                    true,
                    Some(&mut SampledViews {
                        tail,
                        renderer: composition.effects.as_ref().map(|effects| effects.renderer),
                        textures: &composition.default_textures,
                    }),
                )
            },
        )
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
pub fn acquire_sampled_default(
    image: usize,
    source: SampledDefaultSource,
) -> Option<Arc<DefaultTexture>> {
    let guard = ARCHIVE_STARTUP.lock().ok()?;
    let archive = guard.as_ref()?;
    let tail = archive.composition.default_tail.as_ref()?;
    if !tail.reader_state.matches_image(image) {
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
pub fn acquire_billboard_default(
    image: usize,
    request: BillboardDefault,
) -> Option<Arc<DefaultTexture>> {
    let guard = ARCHIVE_STARTUP.lock().ok()?;
    let archive = guard.as_ref()?;
    let tail = archive.composition.default_tail.as_ref()?;
    let state = &tail.reader_state;
    if !state.matches_image(image) {
        return None;
    }
    let id = match request {
        BillboardDefault::Record { ordinal, lane }
            if lane < 3 && state.contains_record(ordinal) =>
        {
            tail.prepared
                .textures
                .view(TRANSPARENT_BLACK_VIEW)
                .copied()?
        }
        BillboardDefault::ColdWord { index } if index < C28_COLD_WORDS => {
            state.billboard_defaults()?
        }
        BillboardDefault::FallbackTexture { lane } if lane < 3 => state.billboard_defaults()?,
        _ => return None,
    };
    if id.renderer != archive.composition.effects.as_ref()?.renderer {
        return None;
    }
    archive.composition.default_textures.get(id.slot).cloned()
}
