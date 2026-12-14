//! Real avgLuminanceCompute recipes15/16/18, on the mounted compute owner.
//! No recipe17/PSSR; title mode policy is not rewritten.
#![allow(dead_code)]
use super::compute::{ComputeAccess, DispatchReceipt};
use super::exposure_owner::ExposureOwner;
use super::frame_contract::{EventReceipt, PostFrame, SelectedCompute};
use super::producer_state::{ExposureBranch, exposure_branch};
use crate::startup_reader_chokes::{NativeBinding, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::ResourcePath;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExposureWriteEvent {
    Late,
    Phase36 { raw_bed2284: u8 },
}
pub(crate) enum ExposureRecord {
    NoWorkPhase36AlreadyEncoded,
    Encoded {
        receipt: DispatchReceipt,
        phase36_sets_bed2284: bool,
    },
}

/// Record only after actual frame inputs/constants and the selected mounted program exist.
/// Parent must route all common-SRT pair binds/direct read declarations through ExposureOwner;
/// ordinary world readers are conservatively retained, not guessed away from shader declarations.
///
/// # Safety
/// Same queue and owner-minted dependency invariants as ComputeProgram::record. Any accepted
/// prefix remains committed in the existing native access tracker. No caller may reuse a
/// snapshot after another command changed its dependency state or after its mount was withdrawn.
pub(crate) unsafe fn record_exposure(
    frame: &mut PostFrame,
    owner: &mut ExposureOwner,
    rec: &mut Recording<'_>,
    selected: SelectedCompute,
    view_210: f32,
    event: ExposureWriteEvent,
) -> Result<ExposureRecord> {
    frame.check_recording(rec)?;
    if matches!(event, ExposureWriteEvent::Phase36 { raw_bed2284 } if raw_bed2284 != 0) {
        return Ok(ExposureRecord::NoWorkPhase36AlreadyEncoded);
    }
    let phase36 = matches!(event, ExposureWriteEvent::Phase36 { .. });
    ensure!(
        !phase36 || view_210 > 0.0,
        "MissingPublication: phase36 explicit exposure predicate"
    );
    let native_mode = frame.temporal()?.native_mode;
    let branch = exposure_branch(view_210, native_mode, phase36);
    ensure!(
        !matches!(branch, ExposureBranch::Automatic { .. }) || native_mode != 5,
        "SelectedShaderUnavailable: automatic native mode5 must be mapped to engine mode6"
    );
    let expected = match branch {
        ExposureBranch::Automatic { recipe } => recipe,
        ExposureBranch::ExplicitLate | ExposureBranch::ExplicitPhase36 => 18,
    };
    let id = selected.program.identity();
    ensure!(
        id.effect == "avgLuminanceCompute"
            && id.technique_hash == 0xb71584aa
            && id.relative_pass == expected,
        "SelectedShaderUnavailable: selected exposure program/recipe"
    );
    ensure!(
        selected.input.groups == [1, 1, 1],
        "exposure dispatch must be 1x1x1"
    );
    ensure!(
        selected.input.frame == frame.frame.segment.recording
            && selected.input.device_epoch == frame.frame.device_epoch,
        "GenerationChanged: exposure dispatch recording/device"
    );
    let exposure = frame
        .state
        .exposure
        .as_ref()
        .context("MissingPublication: exposure frame state")?;
    exposure.bank.validate()?;
    exposure.constants.validate()?;
    owner.require_current(exposure.bank.key)?;
    ensure!(
        std::sync::Arc::ptr_eq(&owner.bank, &exposure.bank),
        "GenerationChanged: exposure bank owner lease"
    );
    let j = exposure.index_j;
    exposure.current()?;
    let destination = if phase36 { j } else { j ^ 1 };
    let destination_path = ResourcePath::user(2, if expected == 18 { 0 } else { 0x50 });
    let old_path = ResourcePath::user(2, 0);
    let constants_path = ResourcePath {
        user_sgpr: 2,
        chain: vec![(if expected == 18 { 0x10 } else { 0x80 }, false)],
        byte: 0,
        dynamic: false,
    };
    let mut input = selected.input;
    let mut saw_destination = false;
    let mut saw_constants = false;
    let mut saw_current = false;
    let mut saw_summary = false;
    for required in selected.program.requirements() {
        let paths = selected
            .program
            .reflected_paths()
            .get(&required.planned.binding)
            .context("SelectedShaderUnavailable: exposure resource path")?;
        let (_, snapshot) = input
            .resources
            .iter_mut()
            .find(|(k, _)| *k == required.key)
            .context("MissingPublication: exposure selected slot")?;
        if paths.as_slice() == std::slice::from_ref(&destination_path) {
            // The common compute service conservatively admits writable STORAGE_BUFFER as
            // read-modify-write. Initial16B fill makes this safe; the actual selected exposure
            // shader's write-only data access is separately reported below.
            *snapshot = owner.snapshot(
                input.frame,
                destination,
                input.batch,
                ComputeAccess::StorageReadWrite,
            )?;
            saw_destination = true;
        } else if expected == 16 && paths.as_slice() == std::slice::from_ref(&old_path) {
            let access = if required.planned.ty == vk::DescriptorType::UNIFORM_BUFFER {
                ComputeAccess::UniformRead
            } else {
                ComputeAccess::StorageRead
            };
            *snapshot = owner.snapshot(input.frame, j, input.batch, access)?;
            saw_current = true;
        } else if paths.as_slice() == std::slice::from_ref(&constants_path) {
            let NativeBinding::Buffer {
                buffer,
                offset,
                range,
                ..
            } = &snapshot.binding
            else {
                anyhow::bail!("MissingPublication: exposure constants native buffer");
            };
            let c = &exposure.constants.slice;
            ensure!(
                *buffer == c.buffer
                    && *offset == c.offset
                    && *range == 240
                    && c.range == 240
                    && snapshot.access.reads()
                    && !snapshot.access.writes(),
                "GenerationChanged: distinct exposure240 constant slice"
            );
            saw_constants = true;
        } else if expected != 18 && paths.as_slice() == [ResourcePath::user(2, 0x10)] {
            let summary = exposure
                .summary
                .as_ref()
                .context("MissingPublication: actual exposure bank+28 summary")?;
            summary.validate(frame.frame.device_epoch)?;
            let f = summary.facts.fact();
            let NativeBinding::Image { image, view, .. } = &snapshot.binding else {
                anyhow::bail!("MissingPublication: exposure summary image binding");
            };
            ensure!(
                *image == f.image
                    && *view == f.view
                    && f.extent.width == 5
                    && f.extent.height == 1
                    && f.view_format == vk::Format::R32G32B32A32_SFLOAT,
                "GenerationChanged: exposure summary owner/view/extent/format"
            );
            ensure!(
                snapshot.access == ComputeAccess::SampledRead,
                "MissingPublication: exposure summary sampled access"
            );
            saw_summary = true;
        } else {
            anyhow::bail!("SelectedShaderUnavailable: unjoined exposure resource paths {paths:?}");
        }
    }
    ensure!(
        saw_destination
            && saw_constants
            && (expected != 16 || saw_current)
            && (expected == 18 || saw_summary),
        "SelectedShaderUnavailable: required exposure paths missing from mounted stage"
    );
    // Pair leases are transferred BEFORE any command can refer to them. Old banks survive CPU
    // withdrawal until FrameCommands releases the accepted recording's references at its fence.
    exposure.bank.retain(rec)?;
    (rec.retain)(exposure.constants.slice.lease.clone())?;
    let mut selected = SelectedCompute::from_mounted(selected.program, input)?;
    // SAFETY: caller supplies exclusive recording/owner proofs; actual exposure pair snapshots
    // above are minted from the serialized native owner's complete reader/writer aggregates.
    let receipt = unsafe { selected.program.record(rec, &selected.input)? };
    for access in &mut selected.accesses {
        if access.original_path.as_ref() == Some(&destination_path) {
            access.role = super::frame_contract::AccessRole::StorageWrite;
            access.requires_initialized = false;
        }
    }
    for (slot, state) in receipt.dispatch_accesses() {
        let (_, snapshot) = selected
            .input
            .resources
            .iter()
            .find(|(k, _)| k == slot)
            .context("recorded exposure access lacks input snapshot")?;
        if let NativeBinding::Buffer { buffer, .. } = snapshot.binding {
            for i in 0..2 {
                if buffer == owner.bank.pair[i].facts.fact().buffer {
                    owner.encoded_access(i as u8, *state)?;
                }
            }
        }
    }
    // This is an ENCODED event, not an accepted submission/completion. Keep the segment key
    // when an accepted prefix is committed; do not erase it on a later suffix failure.
    frame.state.committed_events.push(EventReceipt {
        segment: frame.frame.segment,
        site: if phase36 { 0x03180380 } else { 0x03857016 },
        program: Some(id),
        selected_shader: Some(selected.program.clone()),
        raster_shader: None,
        accesses: selected.accesses,
        retained: vec![owner.bank.clone(), exposure.constants.slice.lease.clone()],
    });
    Ok(ExposureRecord::Encoded {
        receipt,
        phase36_sets_bed2284: phase36,
    })
}
