//! Opt-in debug view (`SKYLINEVICE_DEBUG_VIEW`): blit one scene target onto the
//! frame's primary right before it is handed to presentation, so the window and
//! the title PNG show it. Unset (the default) the frame is untouched.
//! `scene` shows the raw scene colour at presentation, without tone mapping.
//!
//! Vulkan rules relied on: `vkCmdBlitImage` needs BLIT_SRC on the source and
//! BLIT_DST on the destination format features (optimal tiling), TRANSFER_SRC /
//! TRANSFER_DST usage on the images, TRANSFER_SRC_OPTIMAL / TRANSFER_DST_OPTIMAL
//! layouts, identical sample count 1, colour aspects only, and no blit between a
//! signed/unsigned integer format and a different numeric class. Both sides use
//! synchronization2 barriers; the blit executes in the BLIT stage.
use crate::frame_primary::RecordedPrimary;
use crate::startup_frame_commands::{FrameCommands, RecordingFrame};
use crate::startup_reader_chokes::{ImageUse, NativeBinding, Recording};
use anyhow::{Context, Result, bail};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const ENV: &str = "SKYLINEVICE_DEBUG_VIEW";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DebugView {
    Scene,
    GBuffer0,
    GBuffer1,
    GBuffer2,
    GBuffer3,
    Motion0,
    Motion1,
}

impl DebugView {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::GBuffer0 => "gbuffer0",
            Self::GBuffer1 => "gbuffer1",
            Self::GBuffer2 => "gbuffer2",
            Self::GBuffer3 => "gbuffer3",
            Self::Motion0 => "motion0",
            Self::Motion1 => "motion1",
        }
    }

    /// Title cell (ELF VA) holding the live view identity.
    pub(super) fn cell(self) -> usize {
        match self {
            Self::Scene => 0x0BF1_A3A0,
            Self::GBuffer0 => 0x0D6F_ABC0,
            Self::GBuffer1 => 0x0D6F_ABC8,
            Self::GBuffer2 => 0x0D6F_ABD0,
            Self::GBuffer3 => 0x0D6F_ABD8,
            Self::Motion0 => 0x0D6F_ABE0,
            Self::Motion1 => 0x0D6F_ABE8,
        }
    }
}

/// `Ok(None)` for unset, `Err(value)` for an unknown value.
pub(super) fn parse(value: Option<&str>) -> Result<Option<DebugView>, String> {
    Ok(Some(match value {
        None => return Ok(None),
        Some("scene") => DebugView::Scene,
        Some("gbuffer0") => DebugView::GBuffer0,
        Some("gbuffer1") => DebugView::GBuffer1,
        Some("gbuffer2") => DebugView::GBuffer2,
        Some("gbuffer3") => DebugView::GBuffer3,
        Some("motion0") => DebugView::Motion0,
        Some("motion1") => DebugView::Motion1,
        Some(other) => return Err(other.to_owned()),
    }))
}

/// The selected view, read once. An unknown value is logged and treated as unset.
pub(super) fn selected() -> Option<DebugView> {
    static SELECTED: OnceLock<Option<DebugView>> = OnceLock::new();
    *SELECTED.get_or_init(|| {
        let raw = std::env::var(ENV).ok();
        match parse(raw.as_deref()) {
            Ok(view) => view,
            Err(value) => {
                eprintln!(
                    "SkylineVice debug view ignored {ENV}={value:?}. Choose scene, gbuffer0..gbuffer3, motion0 or motion1."
                );
                None
            }
        }
    })
}

/// Extra primary image usage the blit needs (empty when the view is off).
pub(super) fn primary_usage() -> vk::ImageUsageFlags {
    if selected().is_some() { vk::ImageUsageFlags::TRANSFER_DST } else { vk::ImageUsageFlags::empty() }
}

/// Extra primary format features the blit needs (empty when the view is off).
pub(super) fn primary_features() -> vk::FormatFeatureFlags {
    if selected().is_some() {
        vk::FormatFeatureFlags::TRANSFER_DST | vk::FormatFeatureFlags::BLIT_DST
    } else {
        vk::FormatFeatureFlags::empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Float,
    Uint,
    Sint,
}

fn class(format: vk::Format) -> Class {
    let name = format!("{format:?}");
    if name.contains("UINT") {
        Class::Uint
    } else if name.contains("SINT") {
        Class::Sint
    } else {
        Class::Float
    }
}

/// Whether `vkCmdBlitImage` may blit `src` onto `dst` given their optimal-tiling
/// features: BLIT_SRC/BLIT_DST present, and signed/unsigned integer formats only
/// with the same class (the filter is NEAREST, which integer blits require).
pub(super) fn blit_pair_admitted(
    src: vk::Format,
    src_features: vk::FormatFeatureFlags,
    dst: vk::Format,
    dst_features: vk::FormatFeatureFlags,
) -> Result<(), &'static str> {
    if !src_features.contains(vk::FormatFeatureFlags::BLIT_SRC) {
        return Err("source format lacks BLIT_SRC");
    }
    if !dst_features.contains(vk::FormatFeatureFlags::BLIT_DST) {
        return Err("destination format lacks BLIT_DST");
    }
    if class(src) != class(dst) {
        return Err("blit between integer and non-integer (or signed and unsigned) formats");
    }
    Ok(())
}

/// Extent of mip `level` of an image with base extent `base` (never below 1).
pub(super) fn mip_extent(base: vk::Extent3D, level: u32) -> vk::Extent2D {
    vk::Extent2D {
        width: base.width.checked_shr(level).unwrap_or(0).max(1),
        height: base.height.checked_shr(level).unwrap_or(0).max(1),
    }
}

fn log_once(key: String, line: impl FnOnce() -> String) {
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    drop(seen);
    eprintln!("{}", line());
}

/// Cached per (source, destination) format pair.
fn pair_admission(src: vk::Format, dst: vk::Format) -> Result<(), String> {
    static CACHE: Mutex<Option<HashMap<(i32, i32), Result<(), String>>>> = Mutex::new(None);
    let key = (src.as_raw(), dst.as_raw());
    if let Some(known) = CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|m| m.get(&key).cloned())) {
        return known;
    }
    let verdict = crate::vk_device::with_startup_device(|instance, physical, _| unsafe {
        let features = |format| instance.get_physical_device_format_properties(physical, format).optimal_tiling_features;
        Ok(blit_pair_admitted(src, features(src), dst, features(dst)).map_err(str::to_owned))
    })
    .unwrap_or_else(|error| Err(format!("format query failed: {error:#}")));
    if let Ok(mut cache) = CACHE.lock() {
        cache.get_or_insert_with(HashMap::new).insert(key, verdict.clone());
    }
    verdict
}

/// Record the blit of the selected target onto the primary, which is in
/// `primary.layout` with last access `primary.access` (colour attachment write)
/// and is left in exactly that state for the code that follows. Any problem is
/// logged once and leaves the frame unchanged.
///
/// # Safety
/// `title_image` is the mapped title image base. Call outside any rendering scope
/// with `frame` the active recording of `commands`, before the primary's final
/// present transition.
pub(super) unsafe fn record(
    device: &Device,
    commands: &mut FrameCommands,
    frame: RecordingFrame,
    primary: &RecordedPrimary,
    primary_format: vk::Format,
    primary_extent: vk::Extent2D,
    title_image: *mut u8,
) {
    let Some(view) = selected() else { return };
    if let Err(error) = unsafe { record_inner(device, commands, frame, primary, primary_format, primary_extent, title_image, view) } {
        log_once(format!("{}:err:{error:#}", view.name()), || {
            format!("SkylineVice debug view {}: {error:#}; frame left unchanged", view.name())
        });
    }
}

// SceneColorTarget exposes only mip 0 of layer 0. Check the tracker before
// use_image can transition the source from an undefined first-use layout.
fn scene_tracked(runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)]) -> bool {
    runs.iter().any(|&(mip, levels, layer, layers, layout)| {
        mip == 0 && levels > 0 && layer == 0 && layers > 0
            && layout.is_some_and(|l| l != vk::ImageLayout::UNDEFINED)
    })
}

#[allow(clippy::too_many_arguments)]
unsafe fn record_inner(
    device: &Device,
    commands: &mut FrameCommands,
    frame: RecordingFrame,
    primary: &RecordedPrimary,
    primary_format: vk::Format,
    primary_extent: vk::Extent2D,
    title_image: *mut u8,
    view: DebugView,
) -> Result<()> {
    let base = title_image.addr();
    let cell = base + 0x10000 + view.cell();
    // SAFETY: the cell is inside the mapped title image (a fixed data VA).
    let record = unsafe { (cell as *const u64).read_unaligned() } as usize;
    if record == 0 {
        bail!("title cell {:#x} is null", view.cell());
    }
    // BF1A3A0 is an opaque native token. Never probe it as a guest wrapper.
    let resolved = match view {
        DebugView::Scene => crate::native_mainview::range81_targets::scene_color_binding(record),
        _ => crate::startup_reader_chokes::resolve_attachment(base, record),
    };
    let Some(binding) = resolved else {
        bail!("view record {record:#x} (cell {:#x}) does not resolve to a native attachment", view.cell());
    };
    let NativeBinding::Image { image, format, extent, range, usage, .. } = &binding else {
        bail!("view record {record:#x} resolved to a buffer");
    };
    let (src_image, src_format, src_extent, src_range) = (*image, *format, *extent, *range);
    if src_image == primary.image {
        bail!("debug source aliases the primary image");
    }
    if !usage.contains(vk::ImageUsageFlags::TRANSFER_SRC) {
        bail!("debug source lacks TRANSFER_SRC");
    }
    if view == DebugView::Scene && !scene_tracked(&crate::startup_reader_chokes::tracked_runs(base, src_image)?) {
        bail!("scene colour has no defined layout at mip 0 layer 0");
    }
    if src_range.aspect_mask != vk::ImageAspectFlags::COLOR {
        bail!("view record {record:#x} is not a colour view ({:?})", src_range.aspect_mask);
    }
    if let Err(why) = pair_admission(src_format, primary_format) {
        bail!("{src_format:?} -> {primary_format:?}: {why}");
    }
    let mip = mip_extent(src_extent, src_range.base_mip_level);
    let key = frame.key();
    let mut rec = Recording {
        device,
        command: frame.command_buffer(),
        frame: key.generation(),
        key: Some(key),
        dynamic_rendering: false,
        retain: &mut |lease| commands.retain(key, lease),
    };
    // The tracker owns the source layout: it leaves the image in
    // TRANSFER_SRC_OPTIMAL (tracked), so later users transition from there and
    // the lease is retained through the recording's fence.
    crate::startup_reader_chokes::use_image(&mut rec, base, &binding, ImageUse::TransferSrc)
        .context("prepare the source for TRANSFER_SRC")?;

    let color = primary.range;
    let image_barrier = |old, new, src_stage, src_access, dst_stage, dst_access| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(src_stage)
            .src_access_mask(src_access)
            .dst_stage_mask(dst_stage)
            .dst_access_mask(dst_access)
            .old_layout(old)
            .new_layout(new)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(primary.image)
            .subresource_range(color)
    };
    // use_image makes the source visible to the COPY stage; the blit runs in BLIT.
    let to_blit = [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COPY)
        .dst_stage_mask(vk::PipelineStageFlags2::BLIT)
        .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)];
    let before = [image_barrier(
        primary.layout,
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        primary.access,
        vk::PipelineStageFlags2::BLIT,
        vk::AccessFlags2::TRANSFER_WRITE,
    )];
    let after = [image_barrier(
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        primary.layout,
        vk::PipelineStageFlags2::BLIT,
        vk::AccessFlags2::TRANSFER_WRITE,
        vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        primary.access | vk::AccessFlags2::COLOR_ATTACHMENT_READ,
    )];
    let sub = |mip_level, layer| {
        vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .mip_level(mip_level)
            .base_array_layer(layer)
            .layer_count(1)
    };
    let corner = |w: u32, h: u32| [vk::Offset3D { x: 0, y: 0, z: 0 }, vk::Offset3D { x: w as i32, y: h as i32, z: 1 }];
    let region = [vk::ImageBlit2::default()
        .src_subresource(sub(src_range.base_mip_level, src_range.base_array_layer))
        .src_offsets(corner(mip.width, mip.height))
        .dst_subresource(sub(0, 0))
        .dst_offsets(corner(primary_extent.width, primary_extent.height))];
    let blit = vk::BlitImageInfo2::default()
        .src_image(src_image)
        .src_image_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
        .dst_image(primary.image)
        .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
        .regions(&region)
        .filter(vk::Filter::NEAREST);
    // SAFETY: all fallible work is done; the command buffer is recording outside a scope.
    unsafe {
        device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(&to_blit).image_memory_barriers(&before),
        );
        device.cmd_blit_image2(rec.command, &blit);
        device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().image_memory_barriers(&after));
    }
    log_once(format!("{}:shown", view.name()), || {
        format!(
            "SkylineVice debug view {}: record {record:#x} {src_format:?} {}x{} (mip {}) -> primary {}x{}",
            view.name(), mip.width, mip.height, src_range.base_mip_level, primary_extent.width, primary_extent.height
        )
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vk::FormatFeatureFlags as F;

    #[test]
    fn parse_unset_names_and_unknown() {
        assert_eq!(parse(None), Ok(None));
        for (name, view) in [
            ("scene", DebugView::Scene),
            ("gbuffer0", DebugView::GBuffer0),
            ("gbuffer1", DebugView::GBuffer1),
            ("gbuffer2", DebugView::GBuffer2),
            ("gbuffer3", DebugView::GBuffer3),
            ("motion0", DebugView::Motion0),
            ("motion1", DebugView::Motion1),
        ] {
            assert_eq!(parse(Some(name)), Ok(Some(view)));
            assert_eq!(view.name(), name);
        }
        assert_eq!(parse(Some("gbuffer4")), Err("gbuffer4".to_owned()));
        assert_eq!(parse(Some("")), Err(String::new()));
        assert_eq!(parse(Some("GBUFFER0")), Err("GBUFFER0".to_owned()));
    }

    #[test]
    fn cell_addresses() {
        assert_eq!(DebugView::Scene.cell(), 0x0BF1A3A0);
        assert_eq!(DebugView::GBuffer0.cell(), 0x0D6FABC0);
        assert_eq!(DebugView::GBuffer1.cell(), 0x0D6FABC8);
        assert_eq!(DebugView::GBuffer2.cell(), 0x0D6FABD0);
        assert_eq!(DebugView::GBuffer3.cell(), 0x0D6FABD8);
        assert_eq!(DebugView::Motion0.cell(), 0x0D6FABE0);
        assert_eq!(DebugView::Motion1.cell(), 0x0D6FABE8);
    }

    #[test]
    fn scene_requires_defined_base_subresource() {
        let ready = Some(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        assert!(!scene_tracked(&[]));
        assert!(!scene_tracked(&[(0, 1, 0, 1, None), (1, 1, 0, 1, ready), (0, 1, 1, 1, ready)]));
        assert!(!scene_tracked(&[(0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))]));
        assert!(!scene_tracked(&[(0, 0, 0, 1, ready), (0, 1, 0, 0, ready)]));
        assert!(scene_tracked(&[(0, 1, 0, 1, ready)]));
    }

    #[test]
    fn mip_extent_shifts_and_clamps() {
        let base = vk::Extent3D { width: 1920, height: 1080, depth: 1 };
        assert_eq!(mip_extent(base, 0), vk::Extent2D { width: 1920, height: 1080 });
        assert_eq!(mip_extent(base, 1), vk::Extent2D { width: 960, height: 540 });
        assert_eq!(mip_extent(base, 3), vk::Extent2D { width: 240, height: 135 });
        assert_eq!(mip_extent(base, 11), vk::Extent2D { width: 1, height: 1 });
        assert_eq!(mip_extent(base, 40), vk::Extent2D { width: 1, height: 1 });
    }

    #[test]
    fn format_pair_admission() {
        let both = F::BLIT_SRC | F::BLIT_DST;
        let rgba = vk::Format::R8G8B8A8_UNORM;
        assert_eq!(blit_pair_admitted(vk::Format::R16G16B16A16_SFLOAT, both, rgba, both), Ok(()));
        assert_eq!(blit_pair_admitted(vk::Format::R8G8B8A8_SRGB, both, vk::Format::B8G8R8A8_UNORM, both), Ok(()));
        assert!(blit_pair_admitted(vk::Format::R32_UINT, both, rgba, both).is_err());
        assert!(blit_pair_admitted(vk::Format::R32_SINT, both, rgba, both).is_err());
        assert!(blit_pair_admitted(rgba, both, vk::Format::R32_UINT, both).is_err());
        assert!(blit_pair_admitted(vk::Format::R32_UINT, both, vk::Format::R16_SINT, both).is_err());
        assert_eq!(blit_pair_admitted(vk::Format::R32_UINT, both, vk::Format::R16_UINT, both), Ok(()));
        assert!(blit_pair_admitted(rgba, F::BLIT_DST, rgba, both).is_err());
        assert!(blit_pair_admitted(rgba, both, rgba, F::BLIT_SRC).is_err());
    }
}
