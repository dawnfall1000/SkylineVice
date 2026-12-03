//! The ordinary regular callback's immediate rectangle and UI output prepare.

use super::startup_regular_camera::{NATIVE_PARAMETER_DIRTY, RegularProjectionActivation};
use super::startup_regular_finish::RegularPrimaryWrite;
use crate::renderer_memory::with_startup_device;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge;
use crate::startup_fixed_state_presets::ChannelWrites;
use crate::startup_worker_context::CameraStep;
use crate::startup_worker_context::StartupCameraBindings;
use crate::startup_worker_context::StartupWorkerBlend;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::read_camera_float;
use crate::startup_title_memory::regular_frame_admitted;
use super::with_effect_owner;
use crate::renderer_memory::startup_regular_pass::startup_regular_blit::{
    RecordedRegularBlit, RegularBlitDraw, resolve_regular_blit, stock_regular_blit_inputs,
};
use crate::startup_composition::CompositionInput;
use crate::startup_frame_commands::FrameGeneration;
use crate::startup_ui_draw::{UiRetailBlend, UiRetailRaster, ui_rectangles};
use crate::startup_ui_prepass_shader::lower_blit_colour;
use anyhow::{Context, ensure};
use ash::vk;
use std::num::NonZeroUsize;

#[path = "startup_ordered_ui_viewport.rs"]
pub(crate) mod startup_ordered_ui_viewport;
#[path = "startup_ui_context.rs"]
pub(crate) mod startup_ui_context;

pub(crate) struct RegularUiState {
    frame: FrameGeneration,
    stack: usize,
    _blit: Option<RecordedRegularBlit>,
    output: Option<(SemanticId, vk::ImageView)>,
    ordered_viewports: [Option<startup_ordered_ui_viewport::OrderedUiViewport>; 2],
    ordered_content: startup_ui_context::OrderedUiContent,
    restored: bool,
    projection_activation: Option<RegularProjectionActivation>,
    primary_write: Option<RegularPrimaryWrite>,
}

impl RegularUiState {
    pub(super) fn take_primary_write(&mut self) -> Option<RegularPrimaryWrite> {
        self.primary_write.take()
    }
}

/// # Safety
/// The byte-checked bridge passes the image, the original 0x60-byte local,
/// and the two attachment tokens passed to the stock rebind on this callback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_record_regular_ui_prepass(
    image: *const u8,
    stack: *mut [u8; 0x60],
    color: usize,
    depth: usize,
    legacy_context: usize,
) -> bool {
    effect_bridge("regular UI prepass", || {
        ensure!(
            unsafe { regular_frame_admitted(image) }
                && legacy_context == 0
                && unsafe { image.add(0x0a3f_9cc0).cast::<usize>().read_unaligned() } == 0,
            "regular UI prepass has a legacy or weak renderer override"
        );
        let (selection, shaders) = with_effect_owner(|archive, owner| {
            let effects = archive
                .effects
                .as_ref()
                .context("missing mounted effects")?;
            let im = archive
                .im
                .as_ref()
                .context("missing mounted immediate effect")?;
            let bindings = im
                .post_present
                .as_ref()
                .context("missing regular immediate bindings")?;
            let selected = resolve_regular_blit(&effects.readiness, &effects.semantics)?;
            ensure!(
                effects.renderer == owner
                    && bindings.techniques[15] == Some(38)
                    && bindings.semantics[0].map(SemanticId::value) == selected.texture_semantic
                    && bindings.semantics[1].map(SemanticId::value) == selected.constant_semantic,
                "mode-15 selection changed from original startup registration"
            );
            let shaders = selected
                .draw_enabled()
                .then(|| lower_blit_colour(&effects.readiness))
                .transpose()?;
            Ok((selected, shaders))
        })?;
        let (constants, vertices) = stock_regular_blit_inputs();
        let memory = with_startup_device(|instance, physical, _| {
            Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
        })?;

        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular renderer")?;
            let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
            let depth_disabled = context.depth_only_defaults.as_ref().context("missing depth presets")?[6];
            let frame = context.first_frame.as_mut().context("missing regular frame")?;
            let pass = frame.regular_pass.as_mut().context("missing selected UI attachments")?;
            ensure!(frame.owner == owner && frame.mode == Some(0xbb)
                && frame.regular_ui.is_none() && frame.regular_snapshot == Some(viewport),
                "regular UI prepass did not follow its original attachment rebind");
            let inherited = frame.regular_inherited_defaults.as_mut().context("missing inherited graphics defaults")?;
            let StartupWorkerBlend::ColorMask(mask) = inherited.blend else {
                anyhow::bail!("regular UI inherited an unhandled blend recipe");
            };
            ensure!(
                inherited.raster == super::RETAIL_RASTER_DEFAULTS[0]
                    && mask.shared_writes == ChannelWrites::Rgba
                    && mask.requested[0] == ChannelWrites::Rgba,
                "regular UI inherited a different raster or color recipe"
            );
            let scissor = frame.pending_scissor;
            let draw = RegularBlitDraw {
                selection,
                constants: selection.constant_semantic.map(|_| &constants),
                vertices: &vertices,
                title_color: color,
                title_depth: depth,
                viewport: [
                    viewport.origin[0], viewport.origin[1],
                    viewport.extent[0], viewport.extent[1],
                    viewport.depth_range[0], viewport.depth_range[1],
                ],
                scissor: [
                    scissor.offset.x, scissor.offset.y,
                    i32::try_from(scissor.extent.width)?, i32::try_from(scissor.extent.height)?,
                ],
                blend: UiRetailBlend { slot: [0, 0, 0, 0, 0, 0, 0, 15], context_mask: 15 },
                blend_constants: inherited.blend_constants,
                raster: UiRetailRaster([3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
                sample_mask: inherited.sample_mask as u32,
            };
            let (output, _) = frame.primary.as_ref().context("missing regular output owner")?;
            let renderer = output.lock().ok().context("regular output lock poisoned")?;
            let blit = unsafe {
                renderer.record_regular_blit(&frame.commands, pass, &memory, shaders.as_ref(), &draw)?
            };
            ensure!(blit.as_ref().is_none_or(|recorded| recorded.frame == pass.frame),
                "rectangle belongs to a different recording");
            // CF60..CF6D initialize the entire stock immediate local. The
            // native upload replaces the guest immediate ring, leaving no
            // outstanding primitive or stage-side binding after the draw.
            unsafe { stack.write(constants) };
            inherited.depth = depth_disabled;
            frame.regular_ui = Some(RegularUiState {
                frame: pass.frame,
                stack: stack.addr(),
                _blit: blit,
                output: None,
                ordered_viewports: [None; 2],
                ordered_content: startup_ui_context::OrderedUiContent::default(),
                restored: false,
                primary_write: None,
                projection_activation: None,
            });
            if super::trace_renderer_frame(pass.frame.epoch()) {
                eprintln!("SkylineVice regular UI prepass {:?}: mode 15, pass 0x26, draw {}, modifier {:#x}, viewport {:?}, scissor {:?}",
                    pass.frame, selection.draw_enabled(), selection.draw_modifier(), draw.viewport, draw.scissor);
            }
            Ok(())
        })
    })
}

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
                .effects
                .as_ref()
                .context("missing mounted effects")?;
            let tail = archive
                .default_tail
                .as_ref()
                .context("missing early immediate owner")?;
            let auxiliary = archive
                .auxiliary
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
                    renderer.prepare_regular_color_sampling(&frame.commands, pass, color)?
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

/// # Safety
/// Called at the original final mode transition from the ordinary wrapper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_set_regular_finish_mode(
    image: *const u8,
    mode: u32,
) -> bool {
    effect_bridge("regular finish mode", || {
        ensure!(
            mode == 0xc0 && unsafe { regular_frame_admitted(image) },
            "unexpected regular finish mode"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular renderer")?;
            context.slot.cpu_state(owner)?;
            let frame = context
                .first_frame
                .as_mut()
                .context("missing regular frame")?;
            let state = frame
                .regular_ui
                .as_ref()
                .context("missing regular UI state")?;
            ensure!(
                frame.owner == owner
                    && frame.mode == Some(0xbb)
                    && state.primary_write.is_some()
                    && state.restored
                    && frame
                        .commands
                        .active()
                        .is_some_and(|active| active.key() == state.frame)
                    && frame
                        .camera
                        .as_ref()
                        .is_some_and(|camera| camera.step == CameraStep::Restored),
                "regular finish mode preceded its original UI or camera completion"
            );
            frame.mode = Some(mode);
            Ok(())
        })
    })
}

/// # Safety
/// The byte-checked D122 bridge calls this after the title UI traversal and
/// its conditional fade helper both returned on the ordinary path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_restore_regular_ui_attachments(
    image: *const u8,
    tls: *const u8,
) -> bool {
    effect_bridge("regular UI attachment restore", || {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            unsafe { regular_frame_admitted(image) }
                && [
                    0x0a3f_9cc0,
                    0x0a3f_9cc8,
                    0x0a3f_9cd0,
                    0x0a3f_9cd8
                ]
                .into_iter()
                .all(|rva| qword(rva) == 0),
            "regular UI restore has an active weak renderer override"
        );
        let projection_activation = unsafe { RegularProjectionActivation::prepare(image, tls) }?;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular renderer")?;
            let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
            let frame = context
                .first_frame
                .as_mut()
                .context("missing regular UI recording")?;
            let state = frame
                .regular_ui
                .as_mut()
                .context("missing ready UI state")?;
            let pass = frame
                .regular_pass
                .as_ref()
                .context("missing saved regular attachments")?;
            ensure!(
                frame.owner == owner
                    && state.output.is_some()
                    && !state.restored
                    && frame.regular_snapshot == Some(viewport)
                    && state.frame == pass.frame
                    && frame
                        .commands
                        .active()
                        .is_some_and(|active| active.key() == state.frame),
                "regular UI attachment restore does not match the saved state"
            );
            // Both the saved bindings and their verified UI rebind select
            // this same color/depth pair. Pop the logical attachment scope.
            frame.regular_snapshot = None;
            state.projection_activation = projection_activation;
            state.restored = true;
            if super::trace_renderer_frame(state.frame.epoch()) {
                eprintln!(
                    "SkylineVice restored regular UI attachment and viewport state {:?}",
                    state.frame
                );
            }
            Ok(())
        })
    })
}

/// # Safety
/// D113 supplies the same CFC7 local written by the preceding bridge.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_regular_ui_output(
    image: *const u8,
    stack: *mut [u8; 0x60],
) -> bool {
    effect_bridge("regular UI output state", || {
        ensure!(
            unsafe { regular_frame_admitted(image) }
                && unsafe { image.add(0x0a3f_9cc0).cast::<usize>().read_unaligned() } == 0,
            "regular UI output has an unhandled renderer callback"
        );
        // The original first UI consumer indexes these two rotating records.
        let auxiliary_index = unsafe { image.add(0x0bf1_2f8c).cast::<u32>().read_unaligned() };
        ensure!(auxiliary_index <= 1, "invalid rotating UI auxiliary index");
        let one = unsafe { image.add(0x09c8_a2dc).cast::<u32>().read_unaligned() };
        ensure!(one == 1.0_f32.to_bits(), "unexpected UI output constants");
        let (semantic, white) = with_effect_owner(|archive, owner| {
            let effects = archive
                .effects
                .as_ref()
                .context("missing mounted effects")?;
            let im = archive.im.as_ref().context("missing immediate effect")?;
            let prepared = im
                .post_present
                .as_ref()
                .context("missing immediate output semantics")?;
            let semantic = prepared.semantics[0].context("missing UI default image semantic")?;
            let white = archive
                .default_textures
                .first()
                .context("missing default white texture")?
                .sampled_view();
            ensure!(
                effects.renderer == owner
                    && semantic == im.semantic
                    && white != vk::ImageView::null(),
                "regular UI default image semantic or backing changed"
            );
            Ok((semantic, white))
        })?;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context.first_frame.as_mut().context("missing regular UI recording")?;
            let state = frame.regular_ui.as_mut().context("missing rectangle completion")?;
            ensure!(frame.commands.active().is_some_and(|active| active.key() == state.frame)
                && state.stack == stack.addr() && state.output.is_none(),
                "regular UI output did not follow its immediate rectangle");
            // Pass 0x26 has no fixed-state restore flags. Its rendering scope
            // has ended; publish the default image binding and stock CPU tuple.
            let stack = unsafe { &mut *stack };
            for entry in stack[0x20..0x2c].chunks_exact_mut(4) {
                entry.copy_from_slice(&one.to_le_bytes());
            }
            stack[0x2c..0x40].fill(0);
            state.output = Some((semantic, white));
            if super::trace_renderer_frame(state.frame.epoch()) {
                eprintln!("SkylineVice regular UI output {:?}: white semantic {:#06x}, view {:?}, auxiliary row {}",
                    state.frame, semantic.value(), white, 1 - auxiliary_index);
            }
            Ok(())
        })
    })
}
