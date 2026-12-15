//! Arena side of the UI host: lends the worker TLS and the mounted effects to
//! the UI recorders as borrowed projections. Registered from the arena
//! composition (`register_prim_root_resolvers`); the UI never names these owners.

use crate::startup_output::startup_regular_ui::startup_ui_host::{
    UiCamera, UiContext, UiContextMut, UiEffectView, UiEffects, UiFrame, UiFrameMut, UiHost, UiIm,
    UiImPresent,
};
use crate::startup_output_state::SharedOutput;
use crate::startup_frame_commands::FrameCommands;
use crate::startup_regular_pass::{RecordedRegularPass, startup_regular_blit::{
    RecordedRegularBlit, RegularBlitDraw, RegularBlitShaders,
}};
use crate::startup_output::startup_regular_ui::startup_ui_host::RegularOutputLender;
use anyhow::Context;
use crate::startup_regular_pass::startup_regular_blit::resolve_regular_blit;
use crate::startup_worker_context::{StartupCameraBindings, WORKER_CONTEXT};
use std::sync::Arc;

/// Holds the primary output's owner; the output mutex is taken per recording.
struct OutputLender(SharedOutput);

impl RegularOutputLender for OutputLender {
    unsafe fn record_regular_blit(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &ash::vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
    ) -> anyhow::Result<Option<RecordedRegularBlit>> {
        let renderer = self.0.lock().ok().context("regular output lock poisoned")?;
        unsafe {
            renderer
                .regular_target_view()
                .record_regular_blit(commands, pass, memory, shaders, draw)
        }
    }

    unsafe fn record_regular_blit_with(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        memory: &ash::vk::PhysicalDeviceMemoryProperties,
        shaders: Option<RegularBlitShaders<'_>>,
        draw: &RegularBlitDraw<'_>,
        recorder: Option<&mut crate::startup_regular_pass::startup_regular_blit::BlitRecorder<'_>>,
    ) -> anyhow::Result<Option<RecordedRegularBlit>> {
        let renderer = self.0.lock().ok().context("regular output lock poisoned")?;
        unsafe {
            renderer
                .regular_target_view()
                .record_regular_blit_with(commands, pass, memory, shaders, draw, recorder)
        }
    }
}

fn camera(camera: &Option<StartupCameraBindings>) -> Option<UiCamera> {
    camera.as_ref().map(|camera| UiCamera { step: camera.step })
}

/// AD5d: while job 30's ordered-UI scope is open the UI owners see its attachment pair as the
/// selected pass; the frame's own `regular_pass` is never touched by the job.
fn job30_scope_open(frame: &crate::startup_worker_context::StartupFirstFrame) -> bool {
    frame.regular_ui.as_ref().is_some_and(|ui| ui.is_job30())
}

fn with_context(work: &mut dyn FnMut(&UiContext<'_>)) {
    WORKER_CONTEXT.with_borrow(|context| {
        let first_frame = context.first_frame.as_ref().map(|frame| { let job30 = job30_scope_open(frame); UiFrame {
            owner: frame.owner,
            mode: frame.mode,
            early_job_recording: frame.commands.active().map(|active| active.key()),
            next_frame: frame.next_frame_cursor(),
            output_slot: frame.output_slot,
            pending_scissor: frame.pending_scissor,
            regular_snapshot: frame.regular_snapshot,
            commands: &frame.commands,
            regular_ui: &frame.regular_ui,
            regular_pass: if job30 { &frame.job30_ui_pass } else { &frame.regular_pass },
            camera: camera(&frame.camera),
        } });
        work(&UiContext {
            binding: context.binding,
            slot: &context.slot,
            depth_only_defaults: context.depth_only_defaults.as_ref(),
            first_frame,
        });
    });
}

fn with_context_mut(work: &mut dyn FnMut(&mut UiContextMut<'_>)) {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let lender = context
            .first_frame
            .as_ref()
            .and_then(|frame| frame.primary.as_ref())
            .map(|(output, _)| OutputLender(Arc::clone(output)));
        let first_frame = context.first_frame.as_mut().map(|frame| { let job30 = job30_scope_open(frame); UiFrameMut {
            owner: frame.owner,
            mode: frame.mode,
            early_job_recording: frame.commands.active().map(|active| active.key()),
            next_frame: frame.next_frame_cursor(),
            output_slot: frame.output_slot,
            pending_scissor: frame.pending_scissor,
            regular_snapshot: frame.regular_snapshot,
            commands: &mut frame.commands,
            regular_ui: &mut frame.regular_ui,
            regular_pass: if job30 { &mut frame.job30_ui_pass } else { &mut frame.regular_pass },
            regular_inherited_defaults: &mut frame.regular_inherited_defaults,
            primary: lender.as_ref().map(|lender| lender as &dyn RegularOutputLender),
            camera: camera(&frame.camera),
        } });
        work(&mut UiContextMut {
            binding: context.binding,
            slot: &context.slot,
            depth_only_defaults: context.depth_only_defaults.as_ref(),
            first_frame,
        });
    });
}

fn effect_view(want_blit: bool) -> anyhow::Result<UiEffectView> {
    crate::startup_output::with_effect_owner(|archive, owner| {
        let composition = &archive.composition;
        let effects = composition.effects.as_ref();
        Ok(UiEffectView {
            owner,
            effects: effects.map(|effects| UiEffects {
                renderer: effects.renderer,
                readiness: Arc::clone(&effects.readiness),
            }),
            im: composition.im.as_ref().map(|im| UiIm {
                semantic: im.semantic,
                post_present: im.post_present.as_ref().map(|bindings| UiImPresent {
                    techniques: std::array::from_fn(|index| bindings.techniques[index]),
                    semantics: [bindings.semantics[0], bindings.semantics[1]],
                }),
            }),
            // r209: the engine's White2d default (cell 0E769EE8), a stock record resolved through
            // the texture-family registry.
            white: sv_core::startup_core_win32::title_image().and_then(|(image, _)| {
                crate::startup_output::default_cells::resolve_default(
                    image,
                    crate::startup_output::default_cells::DefaultKind::White2d,
                )
                .map(|default| default.sampled_view())
            }),
            blit: effects
                .filter(|_| want_blit)
                .map(|effects| resolve_regular_blit(&effects.readiness, &effects.semantics)),
        })
    })
}

/// r66 ordered UI B8/B9 range switch (moved from `startup_ui_composite`, r72):
/// the worker frame must be the context-free ordered recording of `key`.
fn ordered_range_barrier(
    image: usize,
    tls: usize,
    key: crate::startup_frame_commands::FrameGeneration,
    close_b8: bool,
) -> anyhow::Result<()> {
    use anyhow::ensure;
    use ash::vk;
    // Render scopes are synchronous under the worker's mutable borrow;
    // a nested call must not emit a barrier into one of those scopes.
    WORKER_CONTEXT.with(|cell| {
        let worker = cell.try_borrow_mut().context("ordered range inside a native recorder")?;
        let frame = worker.first_frame.as_ref().context("missing ordered range frame")?;
        let (frame_image, identity) = frame.deferred_identity.context("unbound ordered range frame")?;
        let active = frame.commands.active().context("inactive ordered range frame")?;
        ensure!(
            active.key() == key && frame_image == image
                && identity.matches_context_free(image, tls, key),
            "foreign/stale ordered range image, TLS or recording"
        );
        if close_b8 {
            crate::vk_device::with_startup_device(|_, _, device| {
                // Specific image layouts/ranges and ownership still come
                // from the native passes; this only orders the two ranges.
                let barriers = [vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
                unsafe { device.cmd_pipeline_barrier2(active.command_buffer(),
                    &vk::DependencyInfo::default().memory_barriers(&barriers)); }
                Ok(())
            })?;
        }
        Ok(())
    })
}

pub(crate) fn register() {
    crate::startup_output::startup_regular_ui::startup_ui_host::register(UiHost {
        with_context,
        with_context_mut,
        effect_view,
        ordered_range_barrier,
    });
}
