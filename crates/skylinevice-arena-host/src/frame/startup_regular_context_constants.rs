//! Transient shader inputs from the regular frame's CPU producer at ELF
//! 0x02BDA8A0. The renderer consumes the two records in separate binding tables.
//! The mounted `im` declarations name both keys. The full catalog additionally
//! declares the 0xA0 record for `postfx`, `postfx_lut` and the LUT bake compute stage.

use crate::startup_guard_log::effect_bridge;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_title_memory::regular_frame_admitted;
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::ops::Range;

pub(super) const FIRST_KEY: (u8, u32) = (3, 0xC153_FE56);
const SECOND_KEY: (u8, u32) = (0, 0x9A48_9633);

#[derive(Debug)]
pub(super) struct TransientConstant<const N: usize> {
    pub(super) semantic: SemanticId,
    #[allow(dead_code)] // A matching shader pass owns the eventual Vulkan upload.
    pub(super) bytes: [u8; N],
}

#[derive(Debug)]
pub(crate) struct RegularContextConstants {
    // Alternate table: 0x00090520 / 0x009308D0. Sixteen-byte elements.
    pub(super) alternate: Option<TransientConstant<0xA0>>,
    // Ordinary table: 0x00090C10 / 0x0092E0D0. One 0x68-byte element.
    pub(super) ordinary: Option<TransientConstant<0x68>>,
}

impl RegularContextConstants {
    pub(super) fn dirty_lanes(&self) -> u64 {
        let alternate = self
            .alternate
            .as_ref()
            .map_or(0, |binding| 0x1000 << (binding.semantic.value() & 3));
        let ordinary = self
            .ordinary
            .as_ref()
            .map_or(0, |binding| 1 << (binding.semantic.value() & 3));
        alternate | ordinary
    }
}

fn resolve(effects: &EffectSemantics, key: (u8, u32), selector: u16) -> Result<SemanticId> {
    let semantic = effects
        .lookup(key.0, key.1)
        .context("missing regular context semantic")?;
    ensure!(
        semantic.value() == selector,
        "regular semantic {key:?} has title selector {selector:#06x} and native ID {:#06x}",
        semantic.value()
    );
    Ok(semantic)
}

/// Copy fields written by the CPU producer. Initialize its stack padding to
/// zero for the native payload.
unsafe fn copy_written<const N: usize>(source: *const u8, fields: &[Range<usize>]) -> [u8; N] {
    let mut bytes = [0; N];
    for field in fields {
        let output = &mut bytes[field.clone()];
        unsafe {
            std::ptr::copy_nonoverlapping(
                source.add(field.start),
                output.as_mut_ptr(),
                output.len(),
            );
        }
    }
    bytes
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
        let first_id = u16::try_from(first_selector).context("invalid alternate selector width")?;
        let second_id =
            u16::try_from(second_selector).context("invalid ordinary selector width")?;
        ensure!(
            (first_id == 0 || !first.is_null()) && (second_id == 0 || !second.is_null()),
            "regular context producer did not supply its selected payload"
        );

        let full = full_effects()?;
        let effects = full.semantics();
        let alternate = if first_id == 0 {
            None
        } else {
            Some(TransientConstant {
                semantic: resolve(effects, FIRST_KEY, first_id)?,
                bytes: unsafe { copy_written(first, &[0..0x48, 0x50..0x88, 0x8C..0x98]) },
            })
        };
        let ordinary = if second_id == 0 {
            None
        } else {
            Some(TransientConstant {
                semantic: resolve(effects, SECOND_KEY, second_id)?,
                bytes: unsafe { copy_written(second, &[0..0x60]) },
            })
        };
        let publication = RegularContextConstants {
            alternate,
            ordinary,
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
            ensure!(
                frame.owner == owner
                    && frame.next_frame == Some((recording.key().epoch(), frame.output_slot))
                    && frame.mode == Some(0xBB)
                    && frame.regular_pass.is_none(),
                "regular context constants are outside their pre-attachment recording phase"
            );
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
