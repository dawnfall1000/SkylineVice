//! Arena bridge for regular UI output composition.

use super::{
    CameraStep, StartupCameraBindings, WORKER_CONTEXT, effect_bridge, read_camera_float,
    regular_frame_admitted, with_effect_owner,
};
use crate::startup_composition::CompositionInput;
use crate::startup_frame_projection::NATIVE_PARAMETER_DIRTY;
use crate::startup_ui_draw::ui_rectangles;
use anyhow::{Context, ensure};
use ash::vk;
use std::num::NonZeroUsize;

/// # Safety
/// The byte-checked D213 bridge supplies the original color token and null
/// destination, plus the active title TLS on this renderer thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_compose_regular_ui(
    image: *const u8,
    color: usize,
    destination: usize,
    tls: *const u8,
) -> bool {
    effect_bridge("regular UI composition", || {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        ensure!(
            unsafe { regular_frame_admitted(image) }
                && destination == 0
                && byte(0x0e7c_bbb4) == 0
                && byte(0x0e7c_baac) == 0
                && qword(0x0e7c_bb58) == 0
                && [0x0a3f_9cc0, 0x0a3f_9cc8, 0x0a3f_9cd0, 0x0a3f_9cd8]
                    .into_iter()
                    .all(|rva| qword(rva) == 0),
            "regular composition is outside the native ordinary output route"
        );
        let (camera, index) = unsafe {
            ensure!(
                tls.sub(0x28).cast::<usize>().read_unaligned() == 0,
                "regular composition has a live legacy context"
            );
            let camera = NonZeroUsize::new(tls.sub(0x20).cast::<usize>().read_unaligned())
                .context("stock UI return did not select a camera")?;
            let index = 1 + usize::from(tls.sub(0x144).read()) + usize::from(tls.sub(0x3f8).read());
            (camera, index)
        };
        ensure!(
            index < 6 && qword(0x0e3e_0370 + index * 8) == camera.get(),
            "composition would switch cameras on the stock path"
        );
        with_effect_owner(|archive, owner| {
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing mounted effects")?;
            let tail = archive
                .composition.default_tail
                .as_ref()
                .context("missing early immediate owner")?;
            let auxiliary = archive
                .composition.auxiliary
                .as_ref()
                .context("missing camera semantics")?;
            ensure!(
                effects.renderer == owner && tail.early_im_published,
                "composition immediate effect belongs to a different owner"
            );
            let semantics = [
                effects
                    .semantics
                    .lookup(0, 0x1d97_0b17)
                    .context("missing camera transform semantic")?,
                effects
                    .semantics
                    .lookup(3, 0x0748_7391)
                    .context("missing camera projection semantic")?,
                effects
                    .semantics
                    .lookup(3, 0x0afc_9dfb)
                    .context("missing default camera semantic")?,
            ];
            ensure!(
                semantics
                    == [
                        auxiliary.semantics[0],
                        auxiliary.semantics[1],
                        auxiliary.semantics[3]
                    ],
                "composition camera bindings changed"
            );
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
                let cameras = context
                    .camera_preparation
                    .as_mut()
                    .context("missing native camera owner")?;
                ensure!(
                    cameras.prepared[index] == Some(camera),
                    "stock composition selected an unprepared camera"
                );
                let camera_input = camera.get() as *const u8;
                let camera_viewport = cameras.viewport;
                let viewport_bits = [
                    camera_viewport.origin[0],
                    camera_viewport.origin[1],
                    camera_viewport.extent[0],
                    camera_viewport.extent[1],
                    camera_viewport.depth_range[0],
                    camera_viewport.depth_range[1],
                ]
                .map(f32::to_bits);
                // The camera retains its logical viewport and matrix data.
                // The primary rebind at ELF 0x02F5F2A2 sets the raster
                // viewport to the actual bound attachment dimensions.
                let projection_mode = unsafe { camera_input.add(0x716).read() };
                let camera_bits =
                    unsafe { camera_input.add(0x718).cast::<[u32; 6]>().read_unaligned() };
                ensure!(
                    projection_mode == 1 && camera_bits == viewport_bits,
                    "stock composition camera {index} changed ({projection_mode}, {:?})",
                    camera_bits.map(f32::from_bits),
                );
                let default = cameras
                    .constants
                    .as_ref()
                    .context("missing native camera defaults")?;
                let camera_input = unsafe {
                    camera_input
                        .add(0x240)
                        .cast::<[u8; 0x1d0]>()
                        .read_unaligned()
                };
                let mut bindings = StartupCameraBindings::new(
                    CameraStep::Restored,
                    &camera_input,
                    semantics,
                    default.handle(),
                );
                let matrix = |bytes: &[u8], base: usize| {
                    std::array::from_fn(|row| {
                        std::array::from_fn(|column| {
                            read_camera_float(bytes, base + row * 16 + column * 4)
                        })
                    })
                };
                let frame = context
                    .first_frame
                    .as_mut()
                    .context("missing regular composition recording")?;
                let state = frame
                    .regular_ui
                    .as_mut()
                    .context("missing regular UI state")?;
                let recording = frame
                    .commands
                    .active()
                    .context("regular recording is inactive")?;
                let pass = frame
                    .regular_pass
                    .as_mut()
                    .context("missing regular attachment record")?;
                let (output, primary) = frame
                    .primary
                    .as_mut()
                    .context("missing primary image lease")?;
                ensure!(
                    frame.owner == owner
                        && state.restored
                        && state.frame == recording.key()
                        && state.primary_write.is_none()
                        && frame.output_slot == word(0x0e7c_b968),
                    "composition does not match the restored UI frame"
                );
                if let Some(activation) = state.projection_activation.take() {
                    let parameters = unsafe { activation.capture(image, tls) }?;
                    if super::trace_renderer_frame(state.frame.epoch()) {
                        eprintln!(
                            "SkylineVice retained regular camera parameters {:?}, {} bytes and phase 11 mask {:#x}",
                            state.frame, parameters.bytes.len(), parameters.phase_masks[11],
                        );
                    }
                    bindings.regular_projection = Some(parameters);
                    bindings.dirty_lanes |= NATIVE_PARAMETER_DIRTY;
                }
                let mut renderer = output.lock().ok().context("regular output lock poisoned")?;
                let (extent, _, _) = renderer.settings();
                let area = vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent,
                };
                let scissor = frame.pending_scissor;
                let (viewport, scissor) = ui_rectangles(
                    [
                        viewport.origin[0],
                        viewport.origin[1],
                        viewport.extent[0],
                        viewport.extent[1],
                        viewport.depth_range[0],
                        viewport.depth_range[1],
                    ],
                    [
                        scissor.offset.x,
                        scissor.offset.y,
                        i32::try_from(scissor.extent.width)?,
                        i32::try_from(scissor.extent.height)?,
                    ],
                    extent,
                    area,
                )?;
                let pipeline =
                    renderer.composition_pipeline(&effects.readiness, &tail.prepared.early_im)?;
                let sample = unsafe {
                    renderer.regular_target_view().prepare_regular_color_sampling(&frame.commands, pass, color)?
                };
                let input = CompositionInput {
                    alternate_path: false,
                    explicit_destination: false,
                    variation: 0,
                    destination_mip: 0,
                    destination_layer: 0,
                    destination_extent: extent,
                    a: matrix(&bindings.transforms.1, 0),
                    b: matrix(&bindings.projection.1, 0x160),
                    color_mask: vk::ColorComponentFlags::RGBA,
                    viewport,
                    scissor,
                };
                let write =
                    unsafe { pipeline.record(recording, primary, extent, pass, sample, input)? };
                state.primary_write = Some(write);
                cameras.active = Some(camera);
                frame.camera = Some(bindings);
                if super::trace_renderer_frame(state.frame.epoch()) {
                    eprintln!(
                        "SkylineVice composited regular color {color:#x} into primary slot {} for {:?}",
                        frame.output_slot, state.frame
                    );
                }
                Ok(())
            })
        })
    })
}
