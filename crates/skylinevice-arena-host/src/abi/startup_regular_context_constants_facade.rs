pub(crate) use sv_frame::startup_regular_context_constants::*;
use crate::startup_guard_log::effect_bridge;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::regular_frame_admitted;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, ensure};

// Borrow the semantic view from the same mounted catalog while retaining it.
struct MountedSemantics(std::sync::Arc<super::startup_full_effect_mount::FullEffectCatalog>);
impl AsRef<sv_effects::startup_effect_semantics::EffectSemantics> for MountedSemantics {
    fn as_ref(&self) -> &sv_effects::startup_effect_semantics::EffectSemantics { self.0.semantics() }
}

/// # Safety
/// At ELF 0x02BDAC15 the shim passes the mapped image, the first selector from
/// ESI, RBP-0xC0 and the second selector from the title table with RBP-0x130.
/// The pointers must denote the live stack records of the retained CPU producer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_regular_context_constants(
    image: *const u8,
    first_selector: u32,
    first: *const u8,
    second_selector: u32,
    second: *const u8,
) -> bool {
    effect_bridge("regular context constants", || {
        ensure!(
            unsafe { regular_frame_admitted(image) },
            "regular callback has no admission"
        );
        let publication = unsafe {
            prepare_constants(first_selector, first, second_selector, second, || full_effects().map(MountedSemantics))?
        };
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context
                .binding
                .context("missing regular renderer context")?;
            context.slot.cpu_state(owner)?;
            let frame = context
                .first_frame
                .as_mut()
                .context("missing regular frame owner")?;
            let recording = frame
                .commands
                .active()
                .context("missing active regular recording")?;
            validate_constants_phase(frame.recording_snapshot(owner, recording.key()))?;
            let constants = frame
                .constants
                .as_mut()
                .context("missing frame shader inputs")?;
            constants.dirty_lanes |= publication.dirty_lanes();
            constants.regular_context = Some(publication);
            Ok(())
        })
    })
}
