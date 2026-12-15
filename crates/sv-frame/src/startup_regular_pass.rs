//! Engine attachment operations on the ordinary retail regular callback arm.

use crate::frame_primary::RecordedPrimary;
use crate::startup_clear::{ClearAttachment, ClearCoverage, ClearRecording, ClearValue, record_full_attachment_clear};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, RecordingFrame};
use crate::startup_regular_targets::RegularTarget;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

#[path = "startup_regular_blit.rs"]
pub mod startup_regular_blit;

/// State from the actual previous native use of the image. An undefined layout
/// is valid only for a new image or when the engine permits discarding contents.
#[derive(Clone, Copy)]
pub struct AttachmentAccess {
    pub layout: vk::ImageLayout,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

pub struct SelectedRegularTarget {
    pub title_view: usize,
    pub target: RegularTarget,
    pub previous: AttachmentAccess,
}

#[derive(Clone, Copy)]
pub struct RegularColorClear {
    pub area: vk::Rect2D,
    pub range: vk::ImageSubresourceRange,
    pub coverage: ClearCoverage,
    pub rgba: [f32; 4],
}

/// Resolve the final stock color choice (including its original fallback)
/// before constructing this input. Capture the ordinary branch's actual
/// clear selection and coverage after its context/attachment predicates.
pub struct RegularPassSelection {
    pub current_primary: usize,
    pub selected_color: usize,
    pub selected_depth: usize,
    pub color: Option<SelectedRegularTarget>,
    pub depth: Option<SelectedRegularTarget>,
    pub primary_clear: Option<RegularColorClear>, // 0x0113CC07
    pub selected_clear: Option<RegularColorClear>, // 0x0113CCD4, slot 0
    pub color_mask: u32,                          // ESI at 0x0113CCD4
    pub depth_selectors: [u32; 3],                // ECX, R8D, R9D at 0x0113CCD4
}

/// Keep with the live recording and then the submitted frame until its fence
/// signals. The title's epoch stamp cannot release these Vulkan references.
#[must_use = "retain the regular attachment leases until the recording aborts or its submission completes"]
pub struct RecordedRegularPass {
    pub frame: FrameGeneration,
    pub color_is_primary: bool,
    pub color: Option<(RegularTarget, AttachmentAccess)>,
    pub depth: Option<(RegularTarget, AttachmentAccess)>,
    title_views: [usize; 2],
}

/// Native descriptor inputs for the selected composition source. The pass
/// retains the attachment lease through the submission's fence.
#[derive(Clone)]
pub struct RegularColorSample {
    frame: FrameGeneration,
    pub title_view: usize,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub extent: vk::Extent2D,
    pub access: AttachmentAccess,
}

impl RegularColorSample {
    pub fn frame(&self) -> FrameGeneration {
        self.frame
    }
}

impl RecordedRegularPass {
    /// AD5d: the attachment pair of a native job scope (job 30 ordered UI): an offscreen colour
    /// and optional depth over published targets, no primary and no clear. The caller recorded
    /// the transitions into `color.1` / `depth.1` on recording `frame` and keeps the pass
    /// (and its leases) through that recording's fence. AG: every access change of the pair is
    /// recorded in the reader image tracker at record time, like the regular pass's.
    pub fn job_scope(
        frame: FrameGeneration,
        color: (RegularTarget, AttachmentAccess),
        depth: Option<(RegularTarget, AttachmentAccess)>,
    ) -> Self {
        let title_views = [color.0.title_identity(), depth.as_ref().map_or(0, |(target, _)| target.title_identity())];
        Self { frame, color_is_primary: false, color: Some(color), depth, title_views }
    }

    /// AG: refresh the local accesses of both attachments from the reader image tracker
    /// before a site plans barriers from them (the tracker's recording-order state wins).
    pub fn sync_tracked_accesses(&mut self) -> Result<()> {
        for (target, access) in self.color.iter_mut().chain(self.depth.iter_mut()) {
            target.sync_access(access)?;
        }
        Ok(())
    }

    /// Validate the later 0x0113CF1E/0x0113CF37 selection before a subsequent
    /// draw reuses these attachment bindings. Other selected owners require
    /// their own bindings, transitions and leases.
    pub fn validate_rebind(
        &self,
        commands: &FrameCommands,
        color: usize,
        depth: usize,
    ) -> Result<()> {
        ensure!(
            commands
                .active()
                .is_some_and(|frame| frame.key() == self.frame)
                && [color, depth] == self.title_views,
            "regular callback reselected attachments or changed recording"
        );
        Ok(())
    }

    /// Validate the rebind that binds no color and keeps the selected depth:
    /// ELF 0x0113D4B7..D4BE (`11EBD40` with ESI 0) when the tail rendered
    /// into the primary (RBX zero: only after the handoff drain in transient mode 0;
    /// r40-g3: mode 1 selects the nonnull scene color `[0BF1A5C0]` and rebinds it).
    /// The following draws until the restore have no color attachment.
    pub fn validate_colorless_rebind(&self, commands: &FrameCommands, depth: usize) -> Result<()> {
        ensure!(
            commands
                .active()
                .is_some_and(|frame| frame.key() == self.frame)
                && self.color_is_primary
                && self.color.is_none()
                && depth == self.title_views[1],
            "colorless regular rebind outside the primary-selected tail"
        );
        Ok(())
    }
}

const COLOR: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
const COLOR_WRITE: vk::AccessFlags2 = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
const DEPTH: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::from_raw(
    vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS.as_raw()
        | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS.as_raw(),
);

/// Borrowed backing view for recording. Neither owns nor manages the WSI lease.
pub struct RegularTargetView<'a> {
    pub device: &'a ash::Device,
    pub generation: u64,
    pub images: &'a [vk::Image],
    pub views: &'a [vk::ImageView],
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub area: vk::Rect2D,
}

impl RegularTargetView<'_> {
    pub fn primary_attachment(&self, primary: &RecordedPrimary) -> ClearAttachment {
        ClearAttachment {
            image: primary.image,
            view: primary.view,
            format: self.format,
            samples: vk::SampleCountFlags::TYPE_1,
            layout: primary.layout,
            extent: self.extent,
            view_range: primary.range,
            clear_range: primary.range,
            area: self.area,
            coverage: ClearCoverage::FullPixelsAndSamples,
            value: ClearValue::Color([0.0; 4]),
        }
    }

    pub fn primary_frame(
        &self,
        commands: &FrameCommands,
        primary: &RecordedPrimary,
    ) -> Result<RecordingFrame> {
        let frame = commands
            .active()
            .context("missing live primary recording")?;
        let index = primary.lease.image_index() as usize;
        ensure!(
            primary.frame == frame.key()
                && primary.lease.generation() == self.generation
                && self.images.get(index) == Some(&primary.image)
                && self.views.get(index) == Some(&primary.view),
            "recorded primary does not match the live acquired backing"
        );
        ensure!(
            primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && primary.first_access_stage == vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            "recorded primary does not have the expected color attachment layout and stage"
        );
        Ok(frame)
    }


    /// Transition the independent color selected by ELF 0x02F5F6F5 from
    /// its last attachment writes to the compositor's fragment sample.
    ///
    /// # Safety
    /// Call on the same live device and recording, outside rendering after
    /// all color writers, immediately before the registered composition use.
    /// Keep the pass lease through fence completion. AG: the updated access is
    /// recorded in the reader image tracker now; an abort of the recording restores it.
    pub unsafe fn prepare_regular_color_sampling(
        &self,
        commands: &FrameCommands,
        pass: &mut RecordedRegularPass,
        title_view: usize,
    ) -> Result<RegularColorSample> {
        let frame = commands
            .active()
            .context("missing regular composition recording")?;
        ensure!(
            frame.key() == pass.frame
                && !pass.color_is_primary
                && title_view == pass.title_views[0],
            "regular composition source changed"
        );
        let (target, previous) = pass.color.as_mut().context("missing regular color lease")?;
        target.sync_access(previous)?;
        let binding = target.sampled_color_binding()?;
        ensure!(
            binding.title == title_view
                && previous.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && previous.stage == COLOR
                && previous.access.contains(COLOR_WRITE),
            "regular composition has no tracked color attachment writer"
        );
        let access = AttachmentAccess {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        };
        unsafe {
            image_dependency(
                self.device,
                frame.command_buffer(),
                *binding.image,
                binding.range,
                *previous,
                access,
            );
        }
        target.record_access(previous, access)?;
        Ok(RegularColorSample {
            frame: frame.key(),
            title_view,
            image: *binding.image,
            view: *binding.view,
            extent: binding.extent,
            access,
        })
    }

    /// Record the ordinary primary preclear followed by the logical color/depth
    /// bind and selected-color clear. The caller supplies one acquired lease
    /// for the whole recording when the title actually uses primary.
    ///
    /// # Safety
    /// The caller resolves the verified stock selections and coverage, holds the
    /// recording owner exclusively, and calls outside a rendering scope. Prior
    /// image uses belong to the same graphics queue or have been synchronized
    /// and ownership transferred. Keep the returned leases across submit and
    /// retirement. AG: the resulting attachment states are recorded in the reader
    /// image tracker at record time (restored if the recording aborts).
    pub unsafe fn record_regular_pass(
        &self,
        commands: &FrameCommands,
        primary: Option<&mut RecordedPrimary>,
        selection: RegularPassSelection,
    ) -> Result<RecordedRegularPass> {
        let frame = commands
            .active()
            .context("missing admitted regular recording")?;
        let color_is_primary = selection.selected_color == selection.current_primary;
        ensure!(
            selection.selected_color != 0,
            "regular color fallback is unresolved"
        );
        ensure!(
            color_is_primary == selection.color.is_none(),
            "regular color owner mismatch"
        );
        ensure!(
            (selection.selected_depth == 0) == selection.depth.is_none(),
            "regular depth owner mismatch"
        );
        ensure!(
            selection.primary_clear.is_none()
                || (!color_is_primary && selection.current_primary != 0),
            "unexpected preliminary regular primary clear"
        );
        // Stock 0x022EDC36 routes zero ECX/R8D around depth/stencil clear.
        // The depth bind survives and supplies the next graphics operation.
        ensure!(
            selection.depth_selectors == [0; 3],
            "unsupported regular depth clear selectors"
        );
        ensure!(
            selection.color_mask == 0xff,
            "unsupported regular color mask"
        );
        let needs_primary = color_is_primary || selection.primary_clear.is_some();
        let mut primary = if needs_primary {
            let primary = primary.context("missing primary lease for regular callback")?;
            self.primary_frame(commands, primary)?;
            ensure!(
                (primary.access & !color_access()).is_empty(),
                "unexpected prior primary access"
            );
            Some(primary)
        } else {
            None
        };
        let primary_target = primary
            .as_deref()
            .map(|primary| self.primary_attachment(primary));
        let color = selection
            .color
            .as_ref()
            .map(|selected| {
                resolve_regular(
                    selected,
                    selection.selected_color,
                    vk::ImageAspectFlags::COLOR,
                )
            })
            .transpose()?;
        if let (Some(primary), Some(color)) = (&primary_target, &color) {
            ensure!(
                primary.image != color.image,
                "independent regular color aliases primary"
            );
        }
        let depth = selection
            .depth
            .as_ref()
            .map(|selected| {
                resolve_regular(
                    selected,
                    selection.selected_depth,
                    vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
                )
            })
            .transpose()?;
        let selected_color = if color_is_primary {
            primary_target
                .as_ref()
                .context("missing regular primary color binding")?
        } else {
            color
                .as_ref()
                .context("missing independent regular color binding")?
        };
        if let Some(depth) = &depth {
            ensure!(
                selected_color.image != depth.image
                    && selected_color.extent == depth.extent
                    && selected_color.samples == depth.samples,
                "incompatible regular color/depth binding"
            );
        }
        let prepare_clear = |target: &ClearAttachment, clear: RegularColorClear| -> Result<_> {
            let range = clear.range;
            let view = target.view_range;
            ensure!(
                clear.coverage == ClearCoverage::FullPixelsAndSamples
                    && clear.area == target.area
                    && range.aspect_mask == view.aspect_mask
                    && range.base_mip_level == view.base_mip_level
                    && range.level_count == view.level_count
                    && range.base_array_layer == view.base_array_layer
                    && range.layer_count == view.layer_count
                    && clear
                        .rgba
                        .iter()
                        .all(|&channel| matches!(channel, 0.0 | 1.0)),
                "regular color clear requires verified full view coverage and literal RGBA"
            );
            Ok(ClearAttachment {
                value: ClearValue::Color(clear.rgba),
                ..*target
            })
        };
        let prelim = selection
            .primary_clear
            .map(|clear| {
                prepare_clear(
                    primary_target
                        .as_ref()
                        .context("missing preliminary primary binding")?,
                    clear,
                )
            })
            .transpose()?;
        let clear = selection
            .selected_clear
            .map(|clear| prepare_clear(selected_color, clear))
            .transpose()?;
        let command = frame.command_buffer();
        let recording = ClearRecording {
            device: self.device,
            command_buffer: command,
            dynamic_rendering_enabled: true,
        };

        if let Some(target) = &prelim {
            let primary = primary
                .as_deref_mut()
                .context("missing preliminary primary lease")?;
            unsafe { clear_primary(&recording, primary, target)? };
        }
        let depth_state = if let (Some(target), Some(selected)) = (&depth, &selection.depth) {
            let access = AttachmentAccess {
                layout: target.layout,
                stage: DEPTH,
                access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            };
            if selected.previous.layout != access.layout || !selected.previous.access.is_empty() {
                unsafe {
                    attachment_dependency(self.device, command, target, selected.previous, access)
                };
            }
            // Neither the ordinary clear nor the lowered UI/composition
            // uses depth. Only its layout is established for this binding.
            Some(AttachmentAccess {
                access: vk::AccessFlags2::NONE,
                ..access
            })
        } else {
            None
        };
        let color_state = if let (Some(target), Some(selected)) = (&color, &selection.color) {
            let access = color_state(target.layout);
            unsafe {
                attachment_dependency(self.device, command, target, selected.previous, access)
            };
            if let Some(clear) = &clear {
                unsafe { record_full_attachment_clear(&recording, Some(clear), None)? };
                let written = AttachmentAccess {
                    access: COLOR_WRITE,
                    ..access
                };
                unsafe { attachment_dependency(self.device, command, target, written, access) };
            }
            // The clear establishes the first writer. A later draw to this
            // view shares its attachment stage and write access.
            Some(AttachmentAccess {
                access: if clear.is_some() {
                    COLOR_WRITE
                } else {
                    vk::AccessFlags2::NONE
                },
                ..access
            })
        } else {
            let primary = primary
                .as_deref_mut()
                .context("missing selected primary lease")?;
            if let Some(clear) = &clear {
                unsafe { clear_primary(&recording, primary, clear)? };
            } else if !primary.access.is_empty() {
                let ready = color_state(primary.layout);
                let previous = AttachmentAccess {
                    access: primary.access,
                    ..ready
                };
                unsafe {
                    attachment_dependency(self.device, command, selected_color, previous, ready)
                };
            }
            None
        };
        // AG: the tracker follows the barriers just recorded (recording order on one queue).
        for (selected, state) in selection.color.iter().zip(color_state.iter()).chain(selection.depth.iter().zip(depth_state.iter())) {
            selected.target.commit_access(*state)?;
        }
        Ok(RecordedRegularPass {
            frame: frame.key(),
            color_is_primary,
            color: selection
                .color
                .zip(color_state)
                .map(|(selected, access)| (selected.target, access)),
            depth: selection
                .depth
                .zip(depth_state)
                .map(|(selected, access)| (selected.target, access)),
            title_views: [selection.selected_color, selection.selected_depth],
        })
    }
}

fn resolve_regular(
    selected: &SelectedRegularTarget,
    expected: usize,
    aspect: vk::ImageAspectFlags,
) -> Result<ClearAttachment> {
    let binding = selected.target.binding();
    ensure!(
        selected.title_view != 0
            && expected == selected.title_view
            && binding.title == selected.title_view,
        "selected title view does not identify this regular backing"
    );
    let color = aspect == vk::ImageAspectFlags::COLOR;
    let (format, layout, value) = if color {
        (
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            ClearValue::Color([0.0; 4]),
        )
    } else {
        // r86: the engine 0x14 depth class is D32 + S8; the selected depth carries both
        // planes (the caller passes DEPTH | STENCIL).
        (
            vk::Format::D32_SFLOAT_S8_UINT,
            vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            ClearValue::Depth(0.0),
        )
    };
    ensure!(
        binding.format == format
            && binding.samples == vk::SampleCountFlags::TYPE_1
            && binding.range.aspect_mask == aspect
            && binding.range.base_mip_level == 0
            && binding.range.level_count == 1
            && binding.range.base_array_layer == 0
            && binding.range.layer_count == 1
            && (1..=i32::MAX as u32).contains(&binding.extent.width)
            && (1..=i32::MAX as u32).contains(&binding.extent.height),
        "unverified regular attachment shape"
    );
    ensure!(
        selected.previous.layout != vk::ImageLayout::UNDEFINED
            || (selected.previous.stage.is_empty() && selected.previous.access.is_empty()),
        "undefined regular attachment has a preceding access"
    );
    Ok(ClearAttachment {
        image: *binding.image,
        view: *binding.view,
        format,
        samples: binding.samples,
        layout,
        extent: binding.extent,
        view_range: binding.range,
        clear_range: binding.range,
        area: vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: binding.extent,
        },
        coverage: ClearCoverage::FullPixelsAndSamples,
        value,
    })
}

fn color_access() -> vk::AccessFlags2 {
    COLOR_WRITE | vk::AccessFlags2::COLOR_ATTACHMENT_READ
}

fn color_state(layout: vk::ImageLayout) -> AttachmentAccess {
    AttachmentAccess {
        layout,
        stage: COLOR,
        access: color_access(),
    }
}

unsafe fn clear_primary(
    recording: &ClearRecording<'_>,
    primary: &mut RecordedPrimary,
    target: &ClearAttachment,
) -> Result<()> {
    let ready = color_state(primary.layout);
    unsafe {
        if !primary.access.is_empty() {
            let previous = AttachmentAccess {
                access: primary.access,
                ..ready
            };
            attachment_dependency(
                recording.device,
                recording.command_buffer,
                target,
                previous,
                ready,
            );
        }
        record_full_attachment_clear(recording, Some(target), None)?;
        let written = AttachmentAccess {
            access: COLOR_WRITE,
            ..ready
        };
        attachment_dependency(
            recording.device,
            recording.command_buffer,
            target,
            written,
            ready,
        );
    }
    primary.access = COLOR_WRITE;
    Ok(())
}

unsafe fn attachment_dependency(
    device: &Device,
    command: vk::CommandBuffer,
    target: &ClearAttachment,
    previous: AttachmentAccess,
    next: AttachmentAccess,
) {
    unsafe {
        image_dependency(
            device,
            command,
            target.image,
            target.view_range,
            previous,
            next,
        )
    };
}

unsafe fn image_dependency(
    device: &Device,
    command: vk::CommandBuffer,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    previous: AttachmentAccess,
    next: AttachmentAccess,
) {
    let barrier = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(previous.stage)
        .src_access_mask(previous.access)
        .dst_stage_mask(next.stage)
        .dst_access_mask(next.access)
        .old_layout(previous.layout)
        .new_layout(next.layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(range);
    unsafe {
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().image_memory_barriers(std::slice::from_ref(&barrier)),
        )
    };
}
