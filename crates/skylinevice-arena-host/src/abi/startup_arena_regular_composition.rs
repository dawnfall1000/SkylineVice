//! Arena bridge for regular UI output composition.

use super::{
    CameraStep, StartupCameraBindings, WORKER_CONTEXT, effect_bridge, read_camera_float,
    with_effect_owner,
};
use super::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};
use crate::startup_composition::CompositionInput;
use crate::startup_frame_projection::NATIVE_PARAMETER_DIRTY;
use crate::startup_ui_draw::ui_rectangles;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::num::NonZeroUsize;

/// Native title identity of the selected primary output (r33-z1).
///
/// Stock `064AA3C0(0)` (called at ELF 0x0113D77D when the tail selected no
/// color: only the post-drain mode-0 arm, where `[AFAEDF8]` is gone and RBX is zero;
/// r40-g3: mode 1 selects the nonnull published scene color `[0BF1A5C0]` instead, see
/// `skylinevice_record_regular_attachments`) returns `E7BBB58[E7BB968]`, the current output slot's
/// console target. That table stays null natively, so the fallback returns the
/// address of this cell instead. No stock reader dereferences the token on the
/// SDR path: CB41..CCD9, CD34..CD8B and D4B7..D4C3 are native cuts and D20A
/// (composition) is skipped while RBX is zero. Identity only, never read.
static REGULAR_PRIMARY_TOKEN: u64 = 0x5052_494d_4152_5900; // "PRIMARY"

pub(crate) fn regular_primary_token() -> usize {
    std::ptr::from_ref(&REGULAR_PRIMARY_TOKEN).addr()
}

/// Selected-color fallback at ELF 0x0113D77B (`xor edi,edi; call 064AA3C0`).
/// Returns the native primary token, or 0 when the stock selector would not
/// return the SDR primary (HDR mode-1 `[0BF1A5B0]` arm, instrumentation hook).
///
/// # Safety
/// The byte-checked thunk passes the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_regular_primary_color_token(image: *const u8) -> usize {
    let mut token = 0;
    let admitted = effect_bridge("regular selected-color fallback", || {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        // 064AA3C6: `[E7BBBB4]==1 && [E384158]==1` selects [0BF1A5B0] (HDR);
        // 064AA3CF: `[A3E9CC0]!=0` calls the instrumentation hook.
        // r436: per-frame native marker; the alternate-output K2a cut 05308F15 reaches the
        // same SDR arm (inlined copy of 064AA3C0 at 05308F15..05308F2E).
        ensure!(
            unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
                && byte(sv_core::sym!("ArenaRegularCompositionCell_0E7BBBB4") + 0x10000) == 0
                && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
                && qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0
                && qword(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000) == 0,
            "selected-color fallback outside the SDR primary arm: E7BBBB4={:#x}, E7BBAAC={:#x}, \
             A3E9CC0={:#x}, E7BBB58={:#x}",
            byte(sv_core::sym!("ArenaRegularCompositionCell_0E7BBBB4") + 0x10000), byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000), qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000), qword(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000)
        );
        WORKER_CONTEXT.with_borrow(|context| {
            let (owner, _) = context.binding.context("missing regular renderer")?;
            let frame = context.first_frame.as_ref().context("missing regular frame")?;
            ensure!(
                frame.owner == owner && frame.mode == Some(0xbb) && frame.regular_pass.is_none(),
                "selected-color fallback outside the admitted regular tail"
            );
            Ok(())
        })
    });
    if admitted {
        token = regular_primary_token();
    }
    token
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
    let served = effect_bridge("regular UI composition", || {
        ensure!(destination == 0, "regular composition has an explicit destination");
        unsafe { regular_output(image, Some(color), tls, CameraRoute::Regular) }
    });
    // The D213 bridge replaces the call into the composite function whose
    // stock triangle is RecordRetailRegularCompositeTriangle (02F5F902).
    sv_core::svtrace::emit(if served { "native.draw" } else { "native.skip" }, |e| {
        e.site(sv_core::sym!("CompositeRetailRegularColorToCurrentPrimary") as u64)
            .owner("ui.regular_composite")
            .u("count", 3)
            .x("source_color", color as u64)
            .u("flip", sv_core::svtrace::flips());
        if !served {
            e.s("reason", "composition bridge refused");
        }
    });
    served
}

/// Stock D1FC..D1FF skips `02F5F0C0` while RBX (the tail's own color owner) is
/// zero: transient mode 1 and the post-drain mode 0 render straight into the
/// primary (`[rbp-0xA0]` is the fallback primary). The D1EE camera activation
/// still ran; publish the same restored camera and a direct primary write.
///
/// # Safety
/// The byte-checked D1FC bridge passes the image and the active title TLS.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_record_regular_direct_primary(
    image: *const u8,
    tls: *const u8,
) -> bool {
    effect_bridge("regular direct primary output", || unsafe {
        regular_output(image, None, tls, CameraRoute::Regular)
    })
}

#[derive(Clone, Copy)]
pub(super) enum CameraRoute {
    Regular,
    Alternate,
}

fn camera_slot(
    route: CameraRoute,
    camera: NonZeroUsize,
    regular_index: usize,
    prepared: &[Option<NonZeroUsize>; 6],
    title_slot: impl Fn(usize) -> usize,
) -> Result<usize> {
    match route {
        CameraRoute::Regular => {
            ensure!(
                regular_index < prepared.len() && title_slot(regular_index) == camera.get(),
                "composition would switch cameras on the stock path"
            );
            ensure!(
                prepared[regular_index] == Some(camera),
                "stock composition selected an unprepared camera"
            );
            Ok(regular_index)
        }
        // 05308D65 indexed the table using the *prior* active pointer. K7
        // composites a native offscreen target without another stock selection.
        CameraRoute::Alternate => prepared
            .iter()
            .enumerate()
            .position(|(i, slot)| *slot == Some(camera) && title_slot(i) == camera.get())
            .with_context(|| format!(
                "alternate K7 camera {camera:#x} has no matching prepared title slot (regular index {regular_index})"
            )),
    }
}

/// `color` is the composed source token (regular D213 or alternate K7),
/// or None on the regular direct primary arm D1FC.
pub(super) unsafe fn regular_output(
    image: *const u8,
    color: Option<usize>,
    tls: *const u8,
    route: CameraRoute,
) -> Result<()> {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        ensure!(
            unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
                && byte(sv_core::sym!("ArenaRegularCompositionCell_0E7BBBB4") + 0x10000) == 0
                && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
                && qword(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000) == 0
                && [sv_core::sym!("ThirdFinishWeakCell") + 0x10000, sv_core::sym!("ArenaAttachGlobal1411") + 0x10000, sv_core::sym!("ArenaRegularCompositionCell_0A3E9CD0") + 0x10000, sv_core::sym!("ArenaRegularCompositionCell_0A3E9CD8") + 0x10000]
                    .into_iter()
                    .all(|rva| qword(rva) == 0),
            "regular composition is outside the native ordinary output route"
        );
        let (camera, regular_index) = unsafe {
            ensure!(
                tls.sub(0x28).cast::<usize>().read_unaligned() == 0,
                "regular composition has a live legacy context"
            );
            let camera = NonZeroUsize::new(tls.sub(0x20).cast::<usize>().read_unaligned())
                .context("stock UI return did not select a camera")?;
            let index = super::stock_camera_index(tls.sub(0x3f8).read(), camera.get(), tls.sub(0x144).read());
            (camera, index)
        };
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
                let index = camera_slot(route, camera, regular_index, &cameras.prepared, |i| {
                    qword(sv_core::sym!("RendererStartupContextArray") + 0x10000 + i * 8)
                })?;
                if matches!(route, CameraRoute::Alternate) {
                    sv_core::startup_guard_log::observe_once(
                        "alternate K7 camera",
                        ((index as u64) << 32) | regular_index as u64,
                        || format!("053093D5 retained TLS camera {camera:#x} slot {index}, regular index {regular_index}"),
                    );
                }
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
                        && frame.output_slot == word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000),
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
                let renderer = output.lock().ok().context("regular output lock poisoned")?;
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
                let Some(color) = color else {
                    // Direct arm: the tail's selected clear and every later
                    // attachment write already target the acquired primary.
                    ensure!(
                        pass.color_is_primary && pass.color.is_none()
                            && pass.frame == state.frame
                            && primary.frame == state.frame
                            && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                            && primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                        "direct regular output has no recorded primary write"
                    );
                    drop(renderer);
                    state.primary_write = Some(RegularPrimaryWrite {
                        frame: state.frame,
                        destination: primary.image,
                        source: RegularPrimarySource::Direct,
                    });
                    cameras.active = Some(camera);
                    frame.camera = Some(bindings);
                    if super::trace_renderer_frame(state.frame.epoch()) {
                        eprintln!(
                            "SkylineVice regular tail wrote primary slot {} directly for {:?}",
                            frame.output_slot, state.frame
                        );
                    }
                    return Ok(());
                };
                let pipeline = renderer.composition_pipeline()?;
                // r94: while an svtrace capture runs, dump the regular colour as the
                // composite will sample it (after every UI writer) and the primary
                // after the composite (native.trace_image events, images/native-*.png).
                use crate::renderer_output::startup_trace_image::{DumpState, dump};
                let memory = renderer.memory_properties();
                let primary_format = renderer.settings().1;
                if sv_core::svtrace::on() {
                    let (target, access) = pass.color.as_ref().context("missing regular color lease")?;
                    let binding = target.binding();
                    unsafe {
                        dump(&renderer.device, &memory, &mut frame.commands, recording, *binding.image, binding.range,
                            binding.extent, binding.format,
                            DumpState { layout: access.layout, stage: access.stage, access: access.access },
                            color as u64, "regular-colour-before-composite")
                    }?;
                }
                let sample = unsafe {
                    renderer.regular_target_view().prepare_regular_color_sampling(&frame.commands, pass, color)?
                };
                // r96: the source exactly as the composite samples it (after its transition).
                if sv_core::svtrace::on() {
                    unsafe {
                        dump(&renderer.device, &memory, &mut frame.commands, recording, sample.image,
                            vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
                            sample.extent, vk::Format::R8G8B8A8_UNORM,
                            DumpState { layout: sample.access.layout, stage: sample.access.stage, access: sample.access.access },
                            color as u64, "source-at-sample")
                    }?;
                }
                let probe_source = pass.color.as_ref().map(|(target, _)| target.clone());
                let probe_sample = sv_core::svtrace::on().then(|| sample.clone());
                // r95: the destination the title derives (stock 0x02F5F775..7A0 reads the
                // output target, null natively) is the camera viewport the engine
                // prepared and the check above proved equal to the camera's own bits.
                ensure!(
                    camera_viewport.origin == [0.0, 0.0]
                        && camera_viewport.extent.iter().all(|v| *v >= 1.0 && v.fract() == 0.0 && *v <= 16384.0),
                    "regular composition camera viewport {:?} is not a whole title destination",
                    camera_viewport
                );
                let title_extent = vk::Extent2D {
                    width: camera_viewport.extent[0] as u32,
                    height: camera_viewport.extent[1] as u32,
                };
                let input = CompositionInput {
                    alternate_path: false,
                    explicit_destination: false,
                    variation: 0,
                    destination_mip: 0,
                    destination_layer: 0,
                    destination_extent: extent,
                    title_extent,
                    a: matrix(&bindings.transforms.1, 0),
                    b: matrix(&bindings.projection.1, 0x160),
                    color_mask: vk::ColorComponentFlags::RGBA,
                    viewport,
                    scissor,
                };
                let clip_viewport = (input.viewport, input.scissor);
                let clip_rows = pipeline.clip_rows(&input).ok();
                let (a_rows, b_rows) = (input.a, input.b);
                let backend = pipeline.backend();
                let (sample_view, sample_image, sample_layout) = (sample.view, sample.image, sample.access.layout);
                let write =
                    unsafe { pipeline.record(recording, primary, extent, pass, sample, input)? };
                sv_core::svtrace::emit("native.composite_state", |e| {
                    e.site(sv_core::sym!("CompositeRetailRegularColorToCurrentPrimary") as u64)
                        .x("source_color", color as u64)
                        .x("primary_image", ash::vk::Handle::as_raw(primary.image))
                        .f("vp_x", f64::from(clip_viewport.0.x)).f("vp_y", f64::from(clip_viewport.0.y))
                        .f("vp_w", f64::from(clip_viewport.0.width)).f("vp_h", f64::from(clip_viewport.0.height))
                        .i("sc_x", i64::from(clip_viewport.1.offset.x)).i("sc_y", i64::from(clip_viewport.1.offset.y))
                        .u("sc_w", u64::from(clip_viewport.1.extent.width)).u("sc_h", u64::from(clip_viewport.1.extent.height))
                        .u("w", u64::from(extent.width)).u("h", u64::from(extent.height));
                    e.s("backend", backend)
                        .u("title_w", u64::from(title_extent.width)).u("title_h", u64::from(title_extent.height))
                        .x("source_view", ash::vk::Handle::as_raw(sample_view))
                        .x("source_image", ash::vk::Handle::as_raw(sample_image))
                        .i("source_layout", i64::from(sample_layout.as_raw()))
                        .s("blend", "ONE/ONE_MINUS_SRC_ALPHA rgb+a, mask RGBA")
                        .s("sampler", "linear/linear/linear, repeat, aniso 4, maxLod 4095/256")
                        .s("uv", "BL(0,1) BR(1,1) TL(0,0) TR(1,0)")
                        .raw("a", &format!("{a_rows:?}"))
                        .raw("b", &format!("{b_rows:?}"));
                    if let Some(rows) = clip_rows {
                        // BL, BR, TL, TR clip positions of the composite rectangle.
                        e.raw("clip", &format!("{rows:?}"));
                    }
                });
                if let (Some(source), Some(sample)) = (probe_source.as_ref(), probe_sample.as_ref()) {
                    unsafe { pipeline.trace_sample_probe(&mut frame.commands, recording, source, sample) }?;
                }
                if sv_core::svtrace::on() {
                    unsafe {
                        dump(&renderer.device, &memory, &mut frame.commands, recording, primary.image, primary.range,
                            extent, primary_format,
                            DumpState {
                                layout: primary.layout,
                                stage: ash::vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                                access: primary.access,
                            },
                            ash::vk::Handle::as_raw(primary.image), "primary-after-composite")
                    }?;
                }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::stock_camera_index;

    #[test]
    fn alternate_keeps_slot_zero_after_first_activation() {
        let camera = NonZeroUsize::new(0x1000).unwrap();
        let prior = stock_camera_index(0, 0, 0);
        let regular = stock_camera_index(0, camera.get(), 0);
        assert_eq!((prior, regular), (0, 1));
        let mut prepared = [None; 6];
        prepared[prior] = Some(camera);
        let title = |i| if i == prior { camera.get() } else { 0 };
        assert_eq!(camera_slot(CameraRoute::Alternate, camera, regular, &prepared, title).unwrap(), prior);
        assert!(camera_slot(CameraRoute::Regular, camera, regular, &prepared, title).is_err());
    }

    #[test]
    fn alternate_requires_the_same_prepared_and_title_slot() {
        let camera = NonZeroUsize::new(0x2000).unwrap();
        let mut prepared = [None; 6];
        prepared[4] = Some(camera);
        let title = |i| if i == 5 { camera.get() } else { 0 };
        assert!(camera_slot(CameraRoute::Alternate, camera, 1, &prepared, title).is_err());
        assert!(camera_slot(CameraRoute::Regular, camera, 5, &prepared, title).is_err());
        prepared[5] = Some(camera);
        assert_eq!(camera_slot(CameraRoute::Alternate, camera, 1, &prepared, title).unwrap(), 5);
        assert_eq!(camera_slot(CameraRoute::Regular, camera, 5, &prepared, title).unwrap(), 5);
        assert!(camera_slot(CameraRoute::Regular, camera, 6, &prepared, |_| panic!()).is_err());
    }
}
