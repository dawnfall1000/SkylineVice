//! The ordinary regular callback's immediate rectangle and UI output prepare.

use crate::startup_frame_projection::RegularProjectionActivation;
use sv_frame::startup_regular_finish::RegularPrimaryWrite;
use crate::vk_device::with_startup_device;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge;
use crate::startup_fixed_state_presets::ChannelWrites;
use sv_frame::worker_defaults::{CameraStep, StartupWorkerBlend};
use startup_ui_host::{WORKER_CONTEXT, with_effect_view};
use crate::startup_title_memory::regular_frame_admitted;
use crate::startup_guard_log::trace_renderer_frame;
use crate::startup_regular_pass::startup_regular_blit::{
    RecordedRegularBlit, RegularBlitDraw, stock_regular_blit_inputs,
};
use crate::startup_frame_commands::FrameGeneration;
use crate::startup_ui_draw::{UiRetailBlend, UiRetailRaster};
use crate::startup_ui_prepass_shader::lower_blit_colour;
use anyhow::{Context, ensure};
use ash::vk;

#[path = "startup_ui_host.rs"]
pub(crate) mod startup_ui_host;
#[path = "startup_ordered_ui_viewport.rs"]
pub(crate) mod startup_ordered_ui_viewport;
#[path = "startup_ui_context.rs"]
pub(crate) mod startup_ui_context;

/// AD5d: which owner opened the ordered-UI scope. `Regular` and `AlternateOutput` are scopes of
/// a regular-frame callback (`frame.mode == 0xbb`); `Job30` is the scope of the native job 30
/// (`02DA4F70` steps 4..9) inside the early job recording, with no primary and no clear: its
/// attachment pair is the job's own (scene attachments 7 and 3/5), served to the UI owners in
/// place of the regular pass while it is open (`startup_ui_host_provider`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiScopeKind {
    Regular,
    AlternateOutput,
    Job30,
}

pub(crate) struct RegularUiState {
    kind: UiScopeKind,
    pub(super) frame: FrameGeneration,
    stack: usize,
    _blit: Option<RecordedRegularBlit>,
    output: Option<(SemanticId, vk::ImageView)>,
    ordered_viewports: [Option<startup_ordered_ui_viewport::OrderedUiViewport>; 2],
    ordered_content: startup_ui_context::OrderedUiContent,
    pub(super) restored: bool,
    pub(super) projection_activation: Option<RegularProjectionActivation>,
    pub(super) primary_write: Option<RegularPrimaryWrite>,
}

impl RegularUiState {
    pub(crate) fn accepts_movie_draw(&self, key: FrameGeneration) -> bool {
        self.frame == key && !self.restored && self.output.is_some()
    }

    pub(super) fn take_primary_write(&mut self) -> Option<RegularPrimaryWrite> {
        self.primary_write.take()
    }

    pub(crate) fn kind(&self) -> UiScopeKind {
        self.kind
    }

    pub(crate) fn is_job30(&self) -> bool {
        self.kind == UiScopeKind::Job30
    }

    /// The recording this scope belongs to.
    pub(crate) fn recording(&self) -> FrameGeneration {
        self.frame
    }

    /// AD5d admission of the scope owners: a regular-frame scope needs the regular mode
    /// (`0xbb`, unchanged); a job-30 scope needs its recording to be the active early job
    /// recording (the regular begin has not adopted it yet, so `mode` is not this frame's).
    pub(crate) fn admits(&self, mode: Option<u32>, early_job_recording: Option<FrameGeneration>) -> bool {
        match self.kind {
            UiScopeKind::Regular | UiScopeKind::AlternateOutput => mode == Some(0xbb),
            UiScopeKind::Job30 => early_job_recording == Some(self.frame),
        }
    }

    /// `(record scope still open, failed)` of the ordered content (job-30 close diagnostics).
    pub(crate) fn ordered_content_state(&self) -> (bool, bool) {
        self.ordered_content.open_or_failed()
    }

    /// AD5d: the UI scope of the native job 30 (`02DA4F70` step 4: colour `v509`, depth arm,
    /// `ctx+74284 = 1`, `PrepareSelectedRenderTargets(ctx, 0xFF, 0, 1)`: no clear, no primary).
    /// Like the alternate output it opens directly in the output state (default image binding
    /// published, not restored); `frame` is the early job recording.
    pub(crate) fn job30(frame: FrameGeneration, output: (SemanticId, vk::ImageView)) -> Self {
        Self { kind: UiScopeKind::Job30, ..Self::alternate_output(frame, output) }
    }

    /// r436: the UI scope of the alternate-output callback 05308C40 (cut K2 at 05308F72). Stock
    /// draws no mode-15 rectangle there (no 0113CF44 prepass): the scope opens directly in the
    /// output state the regular route reaches after `skylinevice_prepare_regular_ui_output`
    /// (default image binding published, not restored, no terminal write yet).
    pub(crate) fn alternate_output(frame: FrameGeneration, output: (SemanticId, vk::ImageView)) -> Self {
        Self {
            kind: UiScopeKind::AlternateOutput,
            frame,
            stack: 0,
            _blit: None,
            output: Some(output),
            ordered_viewports: [None; 2],
            ordered_content: startup_ui_context::OrderedUiContent::default(),
            restored: false,
            projection_activation: None,
            primary_write: None,
        }
    }
}

/// The UI default image binding (white texture under the immediate effect's semantic 0)
/// published by the UI output state of both output callbacks.
pub(crate) fn ui_default_output() -> anyhow::Result<(SemanticId, vk::ImageView)> {
    with_effect_view(false, |view| {
        let owner = view.owner;
        let effects = view
            .effects
            .as_ref()
            .context("missing mounted effects")?;
        let im = view.im.as_ref().context("missing immediate effect")?;
        let prepared = im
            .post_present
            .as_ref()
            .context("missing immediate output semantics")?;
        let semantic = prepared.semantics[0].context("missing UI default image semantic")?;
        let white = view
            .white
            .context("missing default white texture")?;
        ensure!(
            effects.renderer == owner
                && semantic == im.semantic
                && white != vk::ImageView::null(),
            "regular UI default image semantic or backing changed"
        );
        Ok((semantic, white))
    })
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
                && unsafe { image.add((sv_core::sym!("ThirdFinishWeakCell") + 0x10000)).cast::<usize>().read_unaligned() } == 0,
            "regular UI prepass has a legacy or weak renderer override"
        );
        let use_sv = crate::startup_ui_menu_graphics::mode15_uses_sv_binder();
        let (selection, shaders) = with_effect_view(true, |view| {
            let owner = view.owner;
            let effects = view
                .effects
                .as_ref()
                .context("missing mounted effects")?;
            let im = view
                .im
                .as_ref()
                .context("missing mounted immediate effect")?;
            let bindings = im
                .post_present
                .as_ref()
                .context("missing regular immediate bindings")?;
            let selected = view.blit.context("missing regular blit selection")??;
            ensure!(
                effects.renderer == owner
                    && bindings.techniques[15] == Some(38)
                    && bindings.semantics[0].map(SemanticId::value) == selected.texture_semantic
                    && bindings.semantics[1].map(SemanticId::value) == selected.constant_semantic,
                "mode-15 selection changed from original startup registration"
            );
            let shaders = (selected.draw_enabled() && !use_sv)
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
                inherited.raster == crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS[0]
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
            let output = frame.primary.context("missing regular output owner")?;
            let blit = if pass.color_is_primary {
                // r33-z1: after a selected-primary tail the rebind at ELF 0x0113D4B7
                // (`11EBD40`, ESI 0) leaves no color bound and CF82 disabled depth, so
                // the mode-15 rectangle writes no attachment. Record nothing.
                pass.validate_rebind(frame.commands, color, depth)?;
                None
            } else {
                unsafe {
                    if use_sv {
                        output.record_regular_blit_with(frame.commands, pass, &memory,
                            None, &draw, Some(&mut |device, memory, frame, format, viewport, scissor, draw, vertices, source| {
                                crate::startup_ui_menu_graphics::record_mode15_binder(device, memory, frame, format,
                                    viewport, scissor, draw, vertices, source)
                            }))?
                    } else {
                        output.record_regular_blit(frame.commands, pass, &memory, shaders.as_ref(), &draw)?
                    }
                }
            };
            ensure!(blit.as_ref().is_none_or(|recorded| recorded.frame == pass.frame),
                "rectangle belongs to a different recording");
            // The bridge at BeginRegularUiPrepassState resumes at
            // PrepareRegularUiOutputLocalsAfterPrepass, skipping the stock mode-15
            // im blit call at DrawRegularUiBlitTriangle (5 bytes before it).
            let recorded = blit.is_some();
            sv_core::svtrace::emit(if recorded { "native.draw" } else { "native.skip" }, |e| {
                e.site(sv_core::sym!("BeginRegularUiPrepassState") as u64)
                    .replaces(sv_core::sym!("PrepareRegularUiOutputLocalsAfterPrepass") as u64 - 5)
                    .owner("ui.regular_blit")
                    .u("count", 3)
                    .u("mode", 15)
                    .generation(u64::from(pass.frame.epoch()));
                if let Some((output, _)) = pass.color.as_ref() {
                    let binding = output.binding();
                    e.target(color as u64, binding.format.as_raw(), binding.extent.width, binding.extent.height);
                } else {
                    e.x("title_color", color as u64);
                }
                if !recorded {
                    e.s("reason", "selected primary: no colour bound, stock writes nothing");
                }
            });
            // CF60..CF6D initialize the entire stock immediate local. The
            // native upload replaces the guest immediate ring, leaving no
            // outstanding primitive or stage-side binding after the draw.
            unsafe { stack.write(constants) };
            inherited.depth = depth_disabled;
            *frame.regular_ui = Some(RegularUiState {
                kind: UiScopeKind::Regular,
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
            if trace_renderer_frame(pass.frame.epoch()) {
                eprintln!("SkylineVice regular UI prepass {:?}: mode 15, pass 0x26, draw {}, modifier {:#x}, viewport {:?}, scissor {:?}",
                    pass.frame, selection.draw_enabled(), selection.draw_modifier(), draw.viewport, draw.scissor);
            }
            Ok(())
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
        // r436: per-frame native marker (regular admitted or alternate output 05308C40).
        ensure!(
            mode == 0xc0 && unsafe { crate::startup_frame_admission::output_frame_admitted(image) },
            "unexpected regular finish mode {mode:#x}: frame admission marker {:?}, title admission word {}",
            crate::startup_frame_admission::current(),
            unsafe { sv_core::startup_title_memory::regular_frame_admitted(image) }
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
    effect_bridge("regular UI attachment restore", || unsafe { restore_regular_ui_attachments(image, tls) })
}

/// Close the UI scope (regular D122 bridge; alternate output K7 cut 053093BE).
///
/// # Safety
/// `image` is the mapped title and `tls` this worker's title TLS pointer (`TLS + 0x1340`).
pub(crate) unsafe fn restore_regular_ui_attachments(
    image: *const u8,
    tls: *const u8,
) -> anyhow::Result<()> {
    {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
                && [
                    (sv_core::sym!("ThirdFinishWeakCell") + 0x10000),
                    (sv_core::sym!("ArenaAttachGlobal1411") + 0x10000),
                    (sv_core::sym!("RegularUiGlobal0A3E9CD0") + 0x10000),
                    (sv_core::sym!("RegularUiGlobal0A3E9CD8") + 0x10000)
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
            if trace_renderer_frame(state.frame.epoch()) {
                eprintln!(
                    "SkylineVice restored regular UI attachment and viewport state {:?}",
                    state.frame
                );
            }
            Ok(())
        })
    }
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
                && unsafe { image.add((sv_core::sym!("ThirdFinishWeakCell") + 0x10000)).cast::<usize>().read_unaligned() } == 0,
            "regular UI output has an unhandled renderer callback"
        );
        // The original first UI consumer indexes these two rotating records.
        let auxiliary_index = unsafe { image.add((sv_core::sym!("QrResourcesRequestSelectorRva") + 0x10000)).cast::<u32>().read_unaligned() };
        ensure!(auxiliary_index <= 1, "invalid rotating UI auxiliary index");
        let one = unsafe { image.add((sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2") + 0x10000)).cast::<u32>().read_unaligned() };
        ensure!(one == 1.0_f32.to_bits(), "unexpected UI output constants");
        let (semantic, white) = ui_default_output()?;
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
            if trace_renderer_frame(state.frame.epoch()) {
                eprintln!("SkylineVice regular UI output {:?}: white semantic {:#06x}, view {:?}, auxiliary row {}",
                    state.frame, semantic.value(), white, 1 - auxiliary_index);
            }
            Ok(())
        })
    })
}
