use sv_frame::startup_regular_pass::RegularTargetView;
use crate::startup_callback_render::{
    PROGRESS_VERTEX_BYTES, ProgressPipeline, ProgressTransforms, ProgressVertices,
    record_color_clear,
};
use crate::startup_clear::{
    ClearAttachment, ClearRecording, record_full_attachment_clear,
};
use crate::startup_composition::CompositionPipeline;
use crate::startup_default_tail::EarlyImUse;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_frame_capture::{TitleFrameCapture, TitleFrameCaptureWindow};
use crate::startup_frame_commands::{FrameCommands, RecordingFrame};
use crate::startup_frame_output::{
    AcquireResult, AcquiredOutput, FrameOutput, OutputGeneration, PresentCompletion, PresentResult,
    present_timing,
};
use crate::startup_targets::{PrimaryOutputTarget, StartupClear};
use anyhow::{Context, Result, ensure};
use ash::{Device, ext, khr, vk};
use sdl3::video::Window;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::frame_primary::{PrimarySubmission, RecordedPrimary};
use crate::vk_device::lock_renderer_pool;
use sv_quality::overlay::{OutputDesc, Overlay, Target, VulkanContext};
#[path = "startup_overlay_mount.rs"]
mod startup_overlay_mount;
use startup_overlay_mount::MountedOverlay;
#[path = "startup_debug_view.rs"]
mod startup_debug_view;
#[path = "startup_title_png.rs"]
mod startup_title_png;
#[path = "startup_trace_image.rs"]
pub(crate) mod startup_trace_image;
#[path = "startup_window_present.rs"]
mod startup_window_present;
pub(crate) use startup_window_present::{
    WindowStyle, centered_position, default_window_size, publish_window_pixels,
    window_request,
};
use startup_window_present::{WindowPresent, WindowPresenter};
use crate::startup_frame_output::OFFSCREEN_PRESENTED_LAYOUT;

static NEXT_OUTPUT_GENERATION: AtomicU64 = AtomicU64::new(1);

pub(crate) type StartupCallbackDraw<'a> = crate::frame_primary::StartupCallbackDraw<
    'a,
    ProgressPipeline,
    ProgressVertices,
    ProgressTransforms,
    PROGRESS_VERTEX_BYTES,
>;

pub(crate) struct RendererOutput {
    _primary: PrimaryOutputTarget,
    color_space: vk::ColorSpaceKHR,
    pub(crate) device: Device,
    loader: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    swapchains: khr::swapchain::Device,
    maintenance1: Option<ext::swapchain_maintenance1::Device>,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    companion_views: Vec<vk::ImageView>,
    generation: u64,
    queue: vk::Queue,
    queue_family: u32,
    frame_output: Option<FrameOutput>,
    capture_window: Option<TitleFrameCaptureWindow>,
    title_png: Option<startup_title_png::Capture>,
    composition: Option<Arc<CompositionPipeline>>,
    overlay: Option<MountedOverlay>,
    sampler_anisotropy_enabled: bool,
    max_sampler_anisotropy: f32,
    memory_properties: vk::PhysicalDeviceMemoryProperties,
    relative_present_timing: std::result::Result<vk::Flags, &'static str>,
    /// Windowed mode: `images` are title-owned offscreen primaries backed by
    /// `offscreen_memory`, scaled into the window by `presenter`. Borderless
    /// (legacy) mode: `images` are the swapchain images themselves.
    windowed: bool,
    offscreen_memory: Vec<vk::DeviceMemory>,
    presenter: Option<WindowPresenter>,
    /// Usage every image in `images` was created with (offscreen `VkImageCreateInfo::usage` or
    /// swapchain `imageUsage`, including the title-PNG TRANSFER_SRC chain). The colour views in
    /// `views` carry no usage restriction, so this is also their effective view usage.
    image_usage: vk::ImageUsageFlags,
}

impl RendererOutput {
    pub(crate) fn overlay_input(&mut self) -> Option<&mut Overlay> {
        self.overlay.as_mut()?.input()
    }

    /// Fetch the existing HWND and instance only for the selected diagnostic epoch.
    pub(crate) fn begin_frame_capture(
        output: &Mutex<Self>,
        epoch: u32,
    ) -> Option<TitleFrameCapture> {
        TitleFrameCapture::begin(epoch, |template| {
            let output = output
                .lock()
                .map_err(|_| anyhow::anyhow!("renderer output lock poisoned"))?;
            let window = output
                .capture_window
                .as_ref()
                .context("missing title frame capture window")?;
            // This scope lives on the renderer worker, whose output/window owners
            // outlive the recording and discard it before teardown.
            unsafe { window.begin(output.loader.instance(), template) }
        })
    }

    /// Compile the mounted im selection before the early-im producer publishes.
    /// A frame receipt retains the pipeline independently of this output.
    pub(crate) fn prebuild_composition(
        &mut self,
        readiness: &EffectReadiness,
        early_im: &EarlyImUse,
    ) -> Result<()> {
        ensure!(self.composition.is_none(), "composition pipeline already prebuilt");
        let pipeline = unsafe {
            CompositionPipeline::new(
                &self.device,
                readiness,
                early_im,
                self.sampler_anisotropy_enabled,
                self.max_sampler_anisotropy,
                self.memory_properties,
            )?
        };
        self.composition = Some(pipeline);
        self.prebuild_menu_pipelines(readiness);
        Ok(())
    }

    /// Pipelines the menu frame otherwise compiles inside its first recording.
    /// Both are static: the fade target is the RGBA8 scene colour (the recorder
    /// refuses any other) and the mode-15 blit state is the literal retail recipe
    /// at 0x0113CF82.. with the frame-default sample mask. Best effort: a failure is
    /// logged and the recorder builds lazily exactly as before.
    fn prebuild_menu_pipelines(&self, readiness: &EffectReadiness) {
        use crate::startup_output::startup_regular_ui::startup_ui_context::prebuild_fade_pipeline;
        use sv_frame::startup_regular_pass::startup_regular_blit::{RegularBlitState, prebuild_regular_blit};
        if let Err(error) = prebuild_fade_pipeline(&self.device, readiness) {
            eprintln!("SkylineVice fade pipeline prebuild skipped: {error:#}");
        } else {
            eprintln!("SkylineVice prebuilt the fade pipeline (R8G8B8A8_UNORM)");
        }
        let blit = crate::startup_ui_prepass_shader::lower_blit_colour(readiness).and_then(|shaders| unsafe {
            prebuild_regular_blit(
                &self.device,
                vk::Format::R8G8B8A8_UNORM,
                &shaders,
                &RegularBlitState::retail(u32::MAX),
            )
        });
        match blit {
            Ok(()) => eprintln!("SkylineVice prebuilt the mode-15 blit pipeline (R8G8B8A8_UNORM, sample mask 0xFFFFFFFF)"),
            Err(error) => eprintln!("SkylineVice mode-15 blit prebuild skipped: {error:#}"),
        }
    }

    pub(crate) fn composition_pipeline(&self) -> Result<Arc<CompositionPipeline>> {
        self.composition.as_ref().cloned().context("missing prebuilt composition pipeline")
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn memory_properties(&self) -> vk::PhysicalDeviceMemoryProperties {
        self.memory_properties
    }

    pub(crate) fn settings(&self) -> (vk::Extent2D, vk::Format, vk::ColorSpaceKHR) {
        (
            self._primary.extent(),
            self._primary.image_format(),
            self.color_space,
        )
    }

    /// Retail 0x0852232E takes effect after the current flip is queued.
    /// The logical 60 Hz basis selects the rate and remains separate from
    /// SDL's observed host mode and the compositor's physical cadence.
    pub(crate) fn set_flip_rate(
        &mut self,
        generation: u64,
        rate: u32,
        interval_us: u32,
        logical_hz: u32,
    ) -> Result<()> {
        ensure!(
            generation == self.generation,
            "flip-rate output generation changed"
        );
        // r28-u9: the stock arm (0852221C..0852235A) takes the title's own
        // period and request for every steady change, so the host honours
        // any decoded rate 0..=4 (VideoOut rate-1, floored) whose period lies
        // in 7.1..120 Hz instead of only the first pinned 30 Hz tuple. The
        // period, not the request, drives the relative-timing interval.
        ensure!(
            logical_hz == 60 && rate <= 4 && (8_000..=140_000).contains(&interval_us),
            "unverified retail flip rate {rate}, interval {interval_us} us, logical basis {logical_hz} Hz"
        );
        if let Some(presenter) = self.presenter.as_mut() {
            // Windowed: the title's flip period paces the window swapchain.
            presenter.set_flip_interval(u64::from(interval_us) * 1_000)?;
            eprintln!(
                "SkylineVice armed window {} for generation {generation}: rate {rate}, interval {interval_us} us, logical basis {logical_hz} Hz",
                presenter.pacing_label()
            );
            return Ok(());
        }
        let stages = self
            .relative_present_timing
            .map_err(|reason| anyhow::anyhow!("native flip pacing unavailable: {reason}"))?;
        let output = self
            .frame_output
            .as_mut()
            .context("missing primary output synchronization")?;
        let pool = lock_renderer_pool()?;
        let pool = pool
            .as_ref()
            .context("Vulkan renderer device is unavailable")?;
        let clock = unsafe {
            present_timing::relative_timing(
                &pool.owner.instance,
                &self.device,
                self.swapchain,
                stages,
            )?
        };
        output.set_flip_interval(clock, u64::from(interval_us) * 1_000)?;
        eprintln!(
            "SkylineVice armed Vulkan FIFO relative presentation timing for generation {generation}: rate {rate}, interval {interval_us} us, logical basis {logical_hz} Hz"
        );
        Ok(())
    }

    pub(crate) fn record_primary_clear(
        &mut self,
        commands: &mut FrameCommands,
        generation: u64,
        title_slot: u32,
        area: vk::Rect2D,
    ) -> Result<RecordedPrimary> {
        ensure!(
            area == self.primary_area(),
            "primary clear is outside the verified full RGBA8 view"
        );
        let mut primary = self.acquire_primary(commands, generation, title_slot)?;
        let cleared = self.primary_frame(commands, &primary).and_then(|frame| {
            let target = self.primary_attachment(&primary);
            unsafe {
                record_full_attachment_clear(
                    &ClearRecording {
                        device: &self.device,
                        command_buffer: frame.command_buffer(),
                        dynamic_rendering_enabled: true,
                    },
                    Some(&target),
                    None,
                )?;
            }
            Ok(())
        });
        if let Err(error) = cleared {
            self.abandon_primary_after_error(commands, primary.lease);
            return Err(error);
        }
        primary.access = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
        let acquired = primary.lease;
        eprintln!(
            "SkylineVice recorded title primary color clear generation {}, title slot {}, acquired image {} ({:?}, color view {:?}): {:?} to {:?}, mip/layer 0+1, full RGBA and sample 0, pending bits [0, 0, 0, 0]",
            acquired.generation(),
            acquired.title_slot(),
            acquired.image_index(),
            primary.image,
            primary.view,
            acquired.old_layout(),
            primary.layout,
        );
        Ok(primary)
    }

    /// Begin color attachment use for the active recording. The acquired
    /// image starts in the layout tracked by the swapchain owner.
    /// Record a color write before submission, or abandon the lease on failure.
    pub(crate) fn acquire_primary(
        &mut self,
        commands: &mut FrameCommands,
        generation: u64,
        title_slot: u32,
    ) -> Result<RecordedPrimary> {
        let frame = commands
            .active()
            .context("missing live primary recording")?;
        ensure!(
            generation == self.generation,
            "primary output generation changed"
        );
        ensure!(
            self._primary.image_format() == vk::Format::R8G8B8A8_UNORM,
            "primary output requires the verified RGBA8 view"
        );
        if self.frame_output.is_none() {
            self.frame_output = Some(unsafe {
                FrameOutput::new(
                    &self.device,
                    &self.swapchains,
                    self.queue,
                    self.queue_family,
                    // Recycle refused frames with a WSI-only present. The
                    // VK_EXT_swapchain_maintenance1 release path left the next
                    // submission on the recycled slot waiting forever in the WSI
                    // probe (startup_frame_output tests), so it stays off.
                    None,
                    OutputGeneration {
                        // Null selects offscreen leases over the title-owned primaries.
                        swapchain: if self.windowed { vk::SwapchainKHR::null() } else { self.swapchain },
                        image_count: self.images.len(),
                        title_slot_count: self._primary.title_slot_count(),
                        generation,
                        // Keep steady-state per-image semaphore reuse unchanged.
                        present_completion: PresentCompletion::Reacquire,
                    },
                )?
            });
        }
        let output = self
            .frame_output
            .as_mut()
            .context("missing primary output synchronization")?;
        let result = output.acquire(commands, frame.key(), title_slot, 1_000_000_000)?;
        let AcquireResult::Acquired(acquired) = result else {
            anyhow::bail!("primary acquisition did not provide an image: {result:?}");
        };
        let recorded = (|| -> Result<RecordedPrimary> {
            ensure!(
                !acquired.suboptimal(),
                "primary output requires recreation after suboptimal acquire"
            );
            let info = vk::SwapchainCreateInfoKHR::default()
                .image_format(self._primary.image_format())
                .image_color_space(self.color_space)
                .image_extent(self._primary.extent())
                .image_array_layers(1)
                .image_usage(self._primary.image_usage());
            let binding = unsafe {
                self._primary.bind_acquired(
                    &info,
                    &self.images,
                    &self.views,
                    acquired.title_slot(),
                    acquired.image_index(),
                )?
            };
            let StartupClear::Color(rgba) = binding.clear else {
                anyhow::bail!("primary resource does not own a color clear");
            };
            ensure!(
                rgba.map(f32::to_bits) == [0; 4]
                    && binding.samples == vk::SampleCountFlags::TYPE_1
                    && binding.range.base_mip_level == 0
                    && binding.range.level_count == 1
                    && binding.range.base_array_layer == 0
                    && binding.range.layer_count == 1
                    && binding.range.aspect_mask == vk::ImageAspectFlags::COLOR,
                "primary pending value, sample mode or acquired range changed"
            );
            let layout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
            let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
            // Offscreen primaries were last read by the window blit (or an
            // abandoned prefix) earlier on this queue rather than released by WSI.
            let src_stage = if self.windowed { vk::PipelineStageFlags2::ALL_COMMANDS } else { stage };
            let barrier = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(src_stage)
                .dst_stage_mask(stage)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .old_layout(acquired.old_layout())
                .new_layout(layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(*binding.image)
                .subresource_range(binding.range);
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    frame.command_buffer(),
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
            }
            Ok(RecordedPrimary {
                frame: frame.key(),
                lease: acquired,
                image: *binding.image,
                view: *binding.view,
                range: binding.range,
                layout,
                access: vk::AccessFlags2::NONE,
                first_access_stage: stage,
            })
        })();
        if recorded.is_err() {
            self.abandon_primary_after_error(commands, acquired);
        }
        recorded
    }

    fn primary_area(&self) -> vk::Rect2D {
        vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: self._primary.extent(),
        }
    }

    pub(crate) fn regular_target_view(&self) -> RegularTargetView<'_> {
        RegularTargetView {
            device: &self.device,
            generation: self.generation,
            images: &self.images,
            views: &self.views,
            format: self._primary.image_format(),
            extent: self._primary.extent(),
            area: self.primary_area(),
        }
    }

    fn primary_attachment(&self, primary: &RecordedPrimary) -> ClearAttachment {
        self.regular_target_view().primary_attachment(primary)
    }

    /// W0 (U3 section 4): the creation parameters of the primary image and colour view a recorded
    /// lease of this output names, minted by this owner for the native post frame record
    /// (`native_post::frame_contract::TargetRef`). `allocation_generation` is the output
    /// generation: the images and views live exactly as long as this output generation.
    pub(crate) fn primary_image_facts(
        &self,
        primary: &RecordedPrimary,
    ) -> Result<crate::native_post::compute::Attested<crate::native_post::compute::ImageFacts>> {
        let index = primary.lease.image_index() as usize;
        ensure!(
            primary.lease.generation() == self.generation,
            "primary lease of output generation {} is not this output's generation {}",
            primary.lease.generation(),
            self.generation
        );
        ensure!(
            self.images.get(index) == Some(&primary.image) && self.views.get(index) == Some(&primary.view),
            "primary lease image {index} ({:?}, {:?}) is not this output's image/view",
            primary.image,
            primary.view
        );
        let color = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        ensure!(
            (
                primary.range.aspect_mask,
                primary.range.base_mip_level,
                primary.range.level_count,
                primary.range.base_array_layer,
                primary.range.layer_count,
            ) == (color.aspect_mask, 0, 1, 0, 1),
            "primary lease range {:?} is not the created colour view range",
            primary.range
        );
        ensure!(!self.image_usage.is_empty(), "primary output usage was not recorded at creation");
        let extent = self._primary.extent();
        let facts = crate::native_post::compute::ImageFacts {
            image: primary.image,
            view: primary.view,
            image_type: vk::ImageType::TYPE_2D,
            view_type: vk::ImageViewType::TYPE_2D,
            view_format: self._primary.image_format(),
            extent: vk::Extent3D { width: extent.width, height: extent.height, depth: 1 },
            mips: 1,
            layers: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            tiling: vk::ImageTiling::OPTIMAL,
            usage: self.image_usage,
            view_usage: self.image_usage,
            components: vk::ComponentMapping::default(),
            view_range: color,
            allocation_generation: self.generation,
        };
        // SAFETY: this owner created `images[index]` (2D, `extent`, 1 mip, 1 layer, 1 sample,
        // optimal tiling, `image_usage`: offscreen create info or swapchain imageUsage) and
        // `views[index]` (2D, the primary format, identity swizzle, colour mip 0 / layer 0, no
        // usage restriction) in `create_output`; both live until this output generation retires,
        // which the caller's lease on the shared output prevents.
        Ok(unsafe { facts.attest() })
    }

    /// Identity of this output's logical device (the `VkDevice` handle): the device epoch of the
    /// native post frame record.
    pub(crate) fn device_identity(&self) -> u64 {
        use ash::vk::Handle;
        self.device.handle().as_raw()
    }

    fn primary_frame(&self, commands: &FrameCommands, primary: &RecordedPrimary) -> Result<RecordingFrame> {
        self.regular_target_view().primary_frame(commands, primary)
    }

    /// Record the callback's full RGBA8 clear and progress draw on the
    /// existing primary lease, after acquisition or the first-frame clear.
    ///
    /// # Safety
    /// Pass the unchanged lease and its active recording outside any rendering
    /// scope. The only previous image accesses may be the acquired layout
    /// transition and primary color attachment accesses on this recording.
    /// Supply a compatible single-sample RGBA8 pipeline and valid dynamic state
    /// and vertex slice on this device. The slice must be safe to update and
    /// have TRANSFER_DST and VERTEX_BUFFER usage. Retain the pipeline and
    /// buffer through the submission receipt. Abandon the lease on error.
    pub(crate) unsafe fn record_startup_callback(
        &self,
        commands: &FrameCommands,
        primary: &mut RecordedPrimary,
        draw: StartupCallbackDraw<'_>,
    ) -> Result<()> {
        let frame = self.primary_frame(commands, primary)?;
        let command = frame.command_buffer();
        let target = self.primary_attachment(primary);
        let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
        let write = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
        ensure!(
            primary.access.is_empty() || primary.access == write,
            "unexpected primary access before startup callback"
        );
        let color_dependency = |dst_access| {
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(stage)
                .src_access_mask(write)
                .dst_stage_mask(stage)
                .dst_access_mask(dst_access)
                .old_layout(primary.layout)
                .new_layout(primary.layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(primary.image)
                .subresource_range(primary.range)
        };
        unsafe {
            draw.vertices
                .record_upload(&self.device, frame, draw.vertex_bytes)?;
            if primary.access == write {
                // Order the callback clear after any earlier attachment store.
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default()
                        .image_memory_barriers(&[color_dependency(write)]),
                );
            }
            record_color_clear(&self.device, frame, &target, draw.packed_rgba)?;
            // Preserve the clear for the progress scope's attachment load.
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[color_dependency(
                    vk::AccessFlags2::COLOR_ATTACHMENT_READ | write,
                )]),
            );
            let color = vk::RenderingAttachmentInfo::default()
                .image_view(target.view)
                .image_layout(target.layout)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE);
            self.device.cmd_begin_rendering(
                command,
                &vk::RenderingInfo::default()
                    .render_area(target.area)
                    .layer_count(1)
                    .color_attachments(&[color]),
            );
            let recorded = draw.pipeline.record(
                frame,
                draw.vertices,
                draw.transforms,
                draw.viewport,
                draw.scissor,
            );
            self.device.cmd_end_rendering(command);
            recorded?;
        }
        primary.access = write;
        Ok(())
    }

    /// Submit and retire the current prefix without presenting. The accepted
    /// prefix consumes the acquire once; the next segment owns the same lease.
    pub(crate) unsafe fn rollover_primary(
        &mut self, commands: &mut FrameCommands, primary: &RecordedPrimary,
        title_image: *mut u8,
    ) -> Result<u64> {
        self.primary_frame(commands, primary)?;
        let output = self.frame_output.as_mut().context("missing primary output synchronization")?;
        let stamp = {
            let _queue = lock_renderer_pool()?;
            unsafe { output.submit_prefix(commands, primary.lease, primary.layout, title_image)? }
        };
        // Bounded only by the hang watchdog, not the normal frame budget.
        commands.resume_segment(primary.lease.frame(), 120_000_000_000)?;
        sv_frame::startup_sync_owner::pump_labels();
        Ok(stamp)
    }

    /// An outer error abandons the unsubmitted lease. An accepted submission
    /// retains its receipt even when WSI rejects the presentation.
    ///
    /// # Safety
    /// Supply the unchanged primary record with its originating output and
    /// command owner. End all rendering scopes and synchronize other use of
    /// the command buffer. The primary color write must be its last image
    /// access. Retain all recorded resources through submission completion.
    pub(crate) unsafe fn submit_and_present_primary(
        &mut self,
        commands: &mut FrameCommands,
        primary: RecordedPrimary,
        title_image: *mut u8,
        regular_frame: bool,
    ) -> Result<PrimarySubmission> {
        let lease = primary.lease;
        let result = (|| {
            let frame = self.primary_frame(commands, &primary)?;
            ensure!(
                primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                "recorded primary does not have the expected color attachment access"
            );
            let (extent, primary_format, _) = self.settings();
            // Opt-in SKYLINEVICE_DEBUG_VIEW: replace the primary by one scene target
            // (before the overlay, which composites on top; before PNG and window).
            if regular_frame {
                unsafe {
                    startup_debug_view::record(&self.device, commands, frame, &primary,
                        primary_format, extent, title_image)
                };
            }
            // The final title store is already recorded; LOAD composites onto this
            // exact acquired image and leaves its attachment layout unchanged.
            let overlay_recorded = if let Some(overlay) = self.overlay.as_mut() {
                unsafe { overlay.record(commands, frame.command_buffer(), &Target {
                    image: primary.image, view: primary.view, extent, layout: primary.layout,
                })? }
            } else { false };
            // r95: the primary as it is handed to present (after every later writer).
            if regular_frame && sv_core::svtrace::on() {
                let format = self.settings().1;
                unsafe {
                    startup_trace_image::dump(&self.device, &self.memory_properties, commands, frame, primary.image,
                        primary.range, extent, format,
                        startup_trace_image::DumpState {
                            layout: primary.layout,
                            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                            access: primary.access,
                        },
                        vk::Handle::as_raw(primary.image), "primary-at-present")
                }?;
            }
            let output = self
                .frame_output
                .as_mut()
                .context("missing primary output synchronization")?;
            // Windowed primaries end readable by the window blit instead of WSI.
            let (final_layout, final_stage, final_access) = if self.windowed {
                (OFFSCREEN_PRESENTED_LAYOUT, vk::PipelineStageFlags2::ALL_TRANSFER,
                    vk::AccessFlags2::TRANSFER_READ)
            } else {
                (vk::ImageLayout::PRESENT_SRC_KHR, vk::PipelineStageFlags2::NONE,
                    vk::AccessFlags2::NONE)
            };
            let png = if regular_frame {
                self.title_png.as_ref().and_then(|capture| unsafe {
                    capture.record(&self.device, commands, frame, &primary,
                        (final_layout, final_stage, final_access))
                })
            } else { None };
            // Other renderer submissions serialize on this same queue lock.
            let queue = lock_renderer_pool()?;
            let barrier = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(primary.access)
                .dst_stage_mask(final_stage)
                .dst_access_mask(final_access)
                .old_layout(primary.layout)
                .new_layout(final_layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(primary.image)
                .subresource_range(primary.range);
            unsafe {
                if png.is_none() {
                    self.device.cmd_pipeline_barrier2(
                        frame.command_buffer(),
                        &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                    );
                }
                let accepted = output.submit(
                    commands,
                    lease,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                    Some(title_image),
                );
                if let Err(error) = &accepted && png.is_some() {
                    eprintln!("SkylineVice title PNG submit failed for {lease:?}: {error:#}");
                }
                let submitted = accepted?;
                if overlay_recorded && let Some(overlay) = self.overlay.as_mut() {
                    overlay.submitted(submitted);
                }
                let present = output.present(lease);
                drop(queue);
                if matches!(present, Ok(PresentResult::Presented)) && let Some(presenter) = self.presenter.as_mut() {
                    // The title flip is complete; window trouble (resize,
                    // minimize, out-of-date) never reaches the title receipt.
                    match presenter.present(primary.image, extent) {
                        Ok(WindowPresent::Presented | WindowPresent::Skipped(_)) => {}
                        Err(error) => eprintln!("SkylineVice window present failed for {lease:?}: {error:#}"),
                    }
                }
                let receipt = PrimarySubmission::new(submitted, present);
                if let Some(png) = png {
                    png.finish(commands, lease, &receipt);
                }
                Ok(receipt)
            }
        })();
        if result.is_err() {
            if let Some(overlay) = self.overlay.as_mut() { overlay.fail(); }
            self.abandon_primary_after_error(commands, lease);
        }
        result
    }

    pub(crate) fn abandon_primary(
        &mut self,
        commands: &mut FrameCommands,
        lease: AcquiredOutput,
    ) -> Result<()> {
        let output = self
            .frame_output
            .as_mut()
            .context("missing primary output synchronization")?;
        let image = *self.images.get(lease.image_index() as usize)
            .context("abandoned image is outside the swapchain")?;
        output.validate_unsubmitted(lease)?;
        ensure!(!commands.segment_pending(lease.frame()),
            "cannot recycle while an accepted graphics prefix is still pending");
        if let Some(frame) = commands.active() {
            ensure!(frame.key() == lease.frame(), "abandoned lease belongs to another recording");
            // Discard only the unsubmitted suffix. WSI uses the layout of
            // the last accepted prefix (or the acquire-time layout).
            unsafe { commands.abort(lease.frame()) }?;
        }
        sv_frame::startup_sync_owner::on_primary_aborted();
        let _queue = lock_renderer_pool()?;
        unsafe { output.recycle_unsubmitted(lease, image) }
    }

    pub(crate) fn poll_abandoned_primary(&mut self) -> Result<bool> {
        self.frame_output.as_mut().map_or(Ok(true), FrameOutput::poll_abandoned)
    }

    pub(crate) fn abandon_primary_after_error(
        &mut self,
        commands: &mut FrameCommands,
        lease: AcquiredOutput,
    ) {
        if let Err(error) = self.abandon_primary(commands, lease) {
            eprintln!("SkylineVice failed to abandon primary: {error:#}");
        }
    }
}

impl Drop for RendererOutput {
    fn drop(&mut self) {
        if self
            .frame_output
            .as_ref()
            .is_some_and(|output| !output.can_destroy())
        {
            eprintln!("SkylineVice retained primary swapchain resources pending WSI retirement");
            return;
        }
        let used = self.frame_output.is_some();
        drop(self.frame_output.take());
        unsafe {
            if self.windowed && used {
                // Window blits and title work may still reference the offscreen
                // primaries. (Never taken during create_output, which holds the lock.)
                match lock_renderer_pool() {
                    Ok(_queue) => { let _ = self.device.queue_wait_idle(self.queue); }
                    Err(error) => {
                        eprintln!("SkylineVice retained windowed output resources: {error:#}");
                        return;
                    }
                }
            }
            if let Some(mut presenter) = self.presenter.take() { presenter.destroy(); }
            if let Some(mut overlay) = self.overlay.take() { overlay.destroy(); }
            for view in self.views.drain(..).chain(self.companion_views.drain(..)) {
                self.device.destroy_image_view(view, None);
            }
            if self.windowed {
                for image in self.images.drain(..) {
                    self.device.destroy_image(image, None);
                }
            }
            for memory in self.offscreen_memory.drain(..) {
                self.device.free_memory(memory, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swapchains.destroy_swapchain(self.swapchain, None);
            }
            self.loader.destroy_surface(self.surface, None);
        }
    }
}

pub(crate) fn create_output(
    window: &Window,
    primary: PrimaryOutputTarget,
    style: WindowStyle,
) -> Result<RendererOutput> {
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("Vulkan renderer device is unavailable")?;
    let instance = &pool.owner.instance;
    for extension in window.vulkan_instance_extensions()? {
        ensure!(
            extension.as_bytes() == khr::surface::NAME.to_bytes()
                || extension.as_bytes() == khr::win32_surface::NAME.to_bytes(),
            "Vulkan instance lacks SDL extension {extension:?}"
        );
    }
    unsafe {
        let mut output = RendererOutput {
            _primary: primary,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            device: pool.device.clone(),
            loader: khr::surface::Instance::new(&pool.owner.entry, instance),
            surface: window.vulkan_create_surface(instance.handle())?,
            swapchains: khr::swapchain::Device::new(instance, &pool.device),
            maintenance1: pool.swapchain_maintenance1
                .then(|| ext::swapchain_maintenance1::Device::new(instance, &pool.device)),
            swapchain: vk::SwapchainKHR::null(),
            images: Vec::new(),
            views: Vec::new(),
            companion_views: Vec::new(),
            generation: NEXT_OUTPUT_GENERATION
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .map_err(|_| anyhow::anyhow!("output generations exhausted"))?,
            queue: pool.device.get_device_queue(pool.family, 0),
            queue_family: pool.family,
            frame_output: None,
            capture_window: TitleFrameCaptureWindow::from_window(window),
            title_png: None,
            composition: None,
            overlay: None,
            sampler_anisotropy_enabled: pool.core_features.sampler_anisotropy == vk::TRUE,
            max_sampler_anisotropy: pool.max_sampler_anisotropy,
            memory_properties: pool.owner.instance.get_physical_device_memory_properties(pool.physical),
            relative_present_timing: Err("swapchain timing has not been queried"),
            windowed: style == WindowStyle::Windowed,
            offscreen_memory: Vec::new(),
            presenter: None,
            image_usage: vk::ImageUsageFlags::empty(),
        };
        ensure!(
            output.loader.get_physical_device_surface_support(
                pool.physical,
                pool.family,
                output.surface
            )?,
            "the renderer queue cannot present to the SDL window"
        );
        let caps = output
            .loader
            .get_physical_device_surface_capabilities(pool.physical, output.surface)?;
        let timing_stages = match pool.relative_present_timing {
            Ok(()) => {
                let mut timing = present_timing::SurfaceCapabilities::default();
                khr::get_surface_capabilities2::Instance::new(&pool.owner.entry, instance)
                    .get_physical_device_surface_capabilities2(
                        pool.physical,
                        &vk::PhysicalDeviceSurfaceInfo2KHR::default().surface(output.surface),
                        &mut vk::SurfaceCapabilities2KHR::default().push_next(&mut timing),
                    )
                    .context("query SDL surface timing capabilities")?;
                let stages = timing.stages;
                eprintln!(
                    "SkylineVice SDL surface timing: relative={}, absolute={}, timestamps={}, stages={stages:#x}",
                    timing.relative_time != vk::FALSE,
                    timing.absolute_time != vk::FALSE,
                    timing.present_timing != vk::FALSE,
                );
                if timing.relative_time == vk::FALSE {
                    Err("SDL Vulkan surface does not support relative presentation timing")
                } else {
                    Ok(stages)
                }
            }
            Err(reason) => Err(reason),
        };
        use sdl3::sys::video::{SDL_GetCurrentDisplayMode, SDL_GetDisplayForWindow};
        let display = SDL_GetDisplayForWindow(window.raw());
        if let Some(mode) = SDL_GetCurrentDisplayMode(display).as_ref() {
            eprintln!(
                "SkylineVice SDL host display mode: {}x{} at {} Hz ({}/{})",
                mode.w,
                mode.h,
                mode.refresh_rate,
                mode.refresh_rate_numerator,
                mode.refresh_rate_denominator,
            );
        } else {
            eprintln!(
                "SkylineVice SDL host display mode unavailable: {}",
                sdl3::get_error()
            );
        }
        let formats = output
            .loader
            .get_physical_device_surface_formats(pool.physical, output.surface)?;
        let format = output._primary.image_format();
        let color_space = output.color_space;
        ensure!(
            output.windowed || formats.iter().any(|available| {
                available.format == format && available.color_space == color_space
            }),
            "the SDL surface cannot present logical {format:?} in {color_space:?}"
        );
        // Windowed primaries are also the window blit and title PNG source.
        let usage = if output.windowed {
            output._primary.image_usage() | vk::ImageUsageFlags::TRANSFER_SRC
        } else {
            output._primary.image_usage()
        } | startup_debug_view::primary_usage();
        let storage_companion = usage.contains(vk::ImageUsageFlags::STORAGE);
        output.image_usage = usage;
        let mut features = vk::FormatFeatureFlags::COLOR_ATTACHMENT;
        if storage_companion {
            features |= vk::FormatFeatureFlags::STORAGE_IMAGE;
        }
        if output.windowed {
            features |= vk::FormatFeatureFlags::TRANSFER_SRC | vk::FormatFeatureFlags::BLIT_SRC;
        }
        features |= startup_debug_view::primary_features();
        ensure!(
            instance
                .get_physical_device_format_properties(pool.physical, format)
                .optimal_tiling_features
                .contains(features),
            "the Vulkan device cannot use {format:?} with {features:?}"
        );
        let image_limits = instance
            .get_physical_device_image_format_properties(
                pool.physical,
                format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
            .context("query Vulkan output image format and usage")?;
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|flags| caps.supported_composite_alpha.contains(*flags))
        .context("the SDL surface has no supported alpha mode")?;
        let extent = output._primary.extent();
        let vk::Extent2D { width, height } = extent;
        if output.windowed {
            ensure!(
                width <= image_limits.max_extent.width && height <= image_limits.max_extent.height,
                "the Vulkan device cannot create {width}x{height} offscreen title primaries"
            );
            // Same slot count rule as the legacy swapchain, on title-owned images.
            let count = output._primary.swapchain_image_request(&caps)?;
            for _ in 0..count {
                let image = pool.device.create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(vk::Extent3D { width, height, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                ).context("create offscreen title primary")?;
                output.images.push(image);
                let requirements = pool.device.get_image_memory_requirements(image);
                let memory_type = output
                    .memory_properties
                    .memory_types_as_slice()
                    .iter()
                    .enumerate()
                    .find(|(index, memory)| {
                        requirements.memory_type_bits & (1 << index) != 0
                            && memory.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    })
                    .map(|(index, _)| index as u32)
                    .context("no device-local memory for offscreen title primaries")?;
                let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
                let memory = pool.device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(memory_type)
                        .push_next(&mut dedicated),
                    None,
                ).context("allocate offscreen title primary")?;
                output.offscreen_memory.push(memory);
                pool.device.bind_image_memory(image, memory, 0)
                    .context("bind offscreen title primary")?;
            }
            if let Some(request) = startup_title_png::request() {
                match startup_title_png::Capture::new(request, output.memory_properties, extent, format) {
                    Ok(capture) => output.title_png = Some(capture),
                    Err(error) => eprintln!("SkylineVice title PNG unavailable: {error:#}"),
                }
            }
            let (pixel_width, pixel_height) = window.size_in_pixels();
            publish_window_pixels(pixel_width, pixel_height, window.is_minimized());
            output.presenter = Some(WindowPresenter::new(
                instance,
                pool.physical,
                &pool.device,
                output.queue,
                pool.family,
                &output.loader,
                &output.swapchains,
                output.surface,
                format,
                timing_stages,
                vk::Extent2D { width: pixel_width, height: pixel_height },
                {
                    use sdl3::sys::video::{SDL_GetCurrentDisplayMode, SDL_GetDisplayForWindow};
                    // SAFETY: live SDL window on the main thread; the mode pointer is read at once.
                    unsafe {
                        SDL_GetCurrentDisplayMode(SDL_GetDisplayForWindow(window.raw()))
                            .as_ref()
                            .map(|mode| mode.refresh_rate)
                            .filter(|hz| *hz > 0.0)
                    }
                },
            ).context("create the window presenter (SKYLINEVICE_WINDOW=borderless restores direct presentation)")?);
            output.relative_present_timing = timing_stages;
        } else {
            ensure!(
                window.size_in_pixels() == (width, height)
                    && width <= image_limits.max_extent.width
                    && height <= image_limits.max_extent.height
                    && (caps.current_extent.width == u32::MAX || caps.current_extent == extent)
                    && (caps.min_image_extent.width..=caps.max_image_extent.width).contains(&width)
                    && (caps.min_image_extent.height..=caps.max_image_extent.height).contains(&height),
                "the SDL surface cannot provide the requested {width}x{height} pixel extent"
            );
            ensure!(
                caps.supported_usage_flags.contains(usage),
                "the SDL surface does not support requested {usage:?} usage"
            );
            let count = output._primary.swapchain_image_request(&caps)?;
            let timing_flag = timing_stages.map_or_else(
                |_| vk::SwapchainCreateFlagsKHR::empty(),
                |_| present_timing::SWAPCHAIN_FLAG,
            );
            let info = vk::SwapchainCreateInfoKHR::default()
                .flags(timing_flag)
                .surface(output.surface)
                .min_image_count(count)
                .image_format(format)
                .image_color_space(color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(usage)
                .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                .pre_transform(caps.current_transform)
                .composite_alpha(alpha)
                .present_mode(vk::PresentModeKHR::FIFO)
                .clipped(true);
            output._primary.check_swapchain(&info)?;
            if let Some(request) = startup_title_png::request() {
                let transfer_src = vk::ImageUsageFlags::TRANSFER_SRC;
                let capture_usage = usage | transfer_src;
                let capture = (|| -> Result<_> {
                    ensure!(caps.supported_usage_flags.contains(capture_usage), "surface does not support TRANSFER_SRC");
                    ensure!(instance.get_physical_device_format_properties(pool.physical, format)
                        .optimal_tiling_features.contains(vk::FormatFeatureFlags::TRANSFER_SRC),
                        "surface format {format:?} does not support TRANSFER_SRC");
                    let limits = instance.get_physical_device_image_format_properties(pool.physical, format,
                        vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL, capture_usage, vk::ImageCreateFlags::empty())
                        .context("query title PNG swapchain usage")?;
                    ensure!(width <= limits.max_extent.width && height <= limits.max_extent.height,
                        "title PNG swapchain extent exceeds TRANSFER_SRC limits");
                    let capture = startup_title_png::Capture::new(request,
                        instance.get_physical_device_memory_properties(pool.physical), extent, format)?;
                    let chain = output.swapchains.create_swapchain(&info.image_usage(capture_usage), None)
                        .context("create TRANSFER_SRC title swapchain")?;
                    Ok((capture, chain))
                })();
                match capture {
                    Ok((capture, chain)) => {
                        output.title_png = Some(capture);
                        output.swapchain = chain;
                        output.image_usage = capture_usage;
                    }
                    Err(error) => eprintln!("SkylineVice title PNG unavailable: {error:#}"),
                }
            }
            if output.swapchain == vk::SwapchainKHR::null() {
                output.swapchain = output.swapchains.create_swapchain(&info, None)?;
            }
            output.relative_present_timing = timing_stages;
            output.images = output.swapchains.get_swapchain_images(output.swapchain)?;
            ensure!(
                output.images.len() >= count as usize,
                "the Vulkan swapchain returned too few images"
            );
        }
        let color = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        for &image in &output.images {
            let view = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(color);
            output
                .views
                .push(pool.device.create_image_view(&view, None)?);
            if storage_companion {
                let mut companion_usage =
                    vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
                output.companion_views.push(
                    pool.device
                        .create_image_view(&view.push_next(&mut companion_usage), None)?,
                );
            }
        }
        eprintln!(
            "SkylineVice Vulkan output: {}x{}, {format:?} views, {color_space:?} presentation, {} images and {} storage companion views on renderer queue family {}",
            extent.width,
            extent.height,
            output.images.len(),
            output.companion_views.len(),
            pool.family
        );
        let desc = OutputDesc { format: output.settings().1, color_space: output.color_space, paper_white_nits: 203.0 };
        match MountedOverlay::new(VulkanContext {
            instance, physical_device: pool.physical, device: &pool.device, queue_family: pool.family,
        }, desc) {
            Ok(mount) => output.overlay = Some(mount),
            Err(error) => eprintln!("SkylineVice overlay unavailable: {error:#}"),
        }
        if let Some(capture) = &output.title_png {
            capture.armed(output.generation);
        }
        Ok(output)
    }
}
