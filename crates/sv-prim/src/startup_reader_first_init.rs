//! r306: pending first initialisation of native target images.
//!
//! A console render target has defined contents from the moment it is created; a native
//! `VkImage` stays `UNDEFINED` until a native pass writes it. r304 initialised a never-written
//! image at its first read, which cannot be recorded inside an already open rendering scope
//! (`vkCmdClear*Image` is a transfer command, only legal outside a render pass instance). The
//! owners that create a native target without initial data therefore register it here at
//! creation ([`register_fresh_target`], any thread, no Vulkan call), and the frame owner drains
//! the queue at the start of every frame's primary recording, before any rendering scope is
//! begun ([`drain_pending_first_init`]). Each entry that is still alive and still never written
//! is cleared to the owner's clear value (zero when none) and recorded in the tracker as the
//! image's first write, so later uses transition from a defined state. An entry whose image a
//! real producer wrote (or uploaded) in the meantime is dropped without touching the image.
//!
//! Spec points relied on: `vkCmdClearColorImage` / `vkCmdClearDepthStencilImage` need
//! `TRANSFER_DST` usage and format feature and `TRANSFER_DST_OPTIMAL`/`GENERAL` layout, outside any
//! render pass instance; `UNDEFINED` as `oldLayout` discards (fine for a first write); without
//! `separateDepthStencilLayouts` a depth-stencil image transitions both aspects together. An image
//! without `TRANSFER_DST` usage but with an attachment usage is initialised by one empty dynamic
//! rendering instance per mip/layer with `loadOp CLEAR`, `storeOp STORE`.

use super::*;
use std::sync::Weak;

/// A native target image created without initial data, as its creating owner describes it.
#[derive(Clone, Copy, Debug)]
pub struct FreshTarget {
    pub owner: &'static str,
    /// Tracker key half: the title image base the owner's bindings use.
    pub image_base: usize,
    pub image: vk::Image,
    pub image_type: vk::ImageType,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    /// Full subresource range of the image (every mip and layer).
    pub range: vk::ImageSubresourceRange,
    pub usage: vk::ImageUsageFlags,
    /// Owner's creation clear (colour RGBA; depth-stencil `[depth, stencil, _, _]`).
    pub clear: Option<[f32; 4]>,
}

impl FreshTarget {
    fn key(&self) -> (usize, u64) {
        (self.image_base, vk::Handle::as_raw(self.image))
    }
}

/// Exact first transfer recorded for a still-untouched image. Cross-frame
/// users must separately check completion on the issuing frame owner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InitialTransfer {
    pub key: sv_frame::FrameGeneration,
    pub command: vk::CommandBuffer,
    pub format: vk::Format,
    pub zero_uint: bool,
}

pub fn initial_transfer(base: usize, image: vk::Image) -> Result<Option<InitialTransfer>> {
    let key = (base, vk::Handle::as_raw(image));
    with_state(|s| {
        if s.partial_uploads.contains(&key) { return None; }
        s.images.get(&key)?.initial
    })
}

struct Pending {
    target: FreshTarget,
    /// Weak: the queue never keeps an image alive; a retired image is skipped.
    lease: Weak<dyn Send + Sync>,
}

static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

/// AG2: queue entries a recording consumed with a recorded first-init clear, re-queued if that
/// recording aborts (its clear never executes and the tracker entry is restored to untracked).
static CONSUMED: Mutex<Vec<(sv_frame::FrameGeneration, Pending)>> = Mutex::new(Vec::new());

/// AG2: abort of `frame`: put its consumed entries back (unless re-registered meanwhile).
/// Returns the number re-queued.
pub(super) fn journal_abort(frame: sv_frame::FrameGeneration) -> usize {
    let consumed: Vec<Pending> = {
        let mut consumed = CONSUMED.lock().unwrap_or_else(|e| e.into_inner());
        let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *consumed).into_iter().partition(|(key, _)| *key == frame);
        *consumed = kept;
        taken.into_iter().map(|(_, pending)| pending).collect()
    };
    let mut queue = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let mut requeued = 0;
    for pending in consumed {
        // A dead lease is skipped by the next drain anyway; keep the queue free of it.
        if pending.lease.strong_count() != 0 && !queue.iter().any(|p| p.target.key() == pending.target.key()) {
            queue.push(pending);
            requeued += 1;
        }
    }
    requeued
}

/// AG2: acceptance of `frame`'s submission: its consumed entries are final.
pub(super) fn journal_accepted(frame: sv_frame::FrameGeneration) {
    CONSUMED.lock().unwrap_or_else(|e| e.into_inner()).retain(|(key, _)| *key != frame);
}

/// Registers a freshly created native target that receives no initial data. Thread-safe and
/// Vulkan-free: the image is initialised by the next frame-begin drain (or by its first read
/// outside a scope, whichever comes first). A re-registered handle replaces the stale entry.
pub fn register_fresh_target(target: FreshTarget, lease: &Lease) -> Result<()> {
    ensure!(target.image != vk::Image::null(), "{}: null fresh target image", target.owner);
    ensure!(
        target.range.level_count != 0 && target.range.layer_count != 0,
        "{}: empty fresh target range {:?}",
        target.owner,
        target.range
    );
    let key = target.key();
    let mut queue = PENDING.lock().ok().context("pending first-init queue poisoned")?;
    queue.retain(|p| p.target.key() != key);
    queue.push(Pending { target, lease: Arc::downgrade(lease) });
    Ok(())
}

/// S1 LP 1.3.1: a retired object leaves the first-init queue at its release call.
/// Returns the number of entries removed.
pub fn purge_first_init(image_base: usize, image: vk::Image) -> usize {
    let key = (image_base, vk::Handle::as_raw(image));
    let mut queue = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    let before = queue.len();
    queue.retain(|p| p.target.key() != key);
    before - queue.len()
}

/// Read creation metadata without draining the whole image. Ranged compute
/// initialization keeps this description in the image tracker until retirement.
pub(super) fn pending_target(key: (usize, u64)) -> Result<Option<(FreshTarget, Lease)>> {
    let queue = PENDING.lock().ok().context("pending first-init queue poisoned")?;
    Ok(queue.iter().find(|p| p.target.key() == key)
        .and_then(|p| p.lease.upgrade().map(|lease| (p.target, lease))))
}

pub(super) fn pending_contains(key: (usize, u64)) -> bool {
    PENDING.lock().map(|q| q.iter().any(|p| p.target.key() == key)).unwrap_or(false)
}

/// Number of queued entries for `image_base` (diagnostics and tests).
pub fn pending_count(image_base: usize) -> usize {
    PENDING.lock().map(|q| q.iter().filter(|p| p.target.image_base == image_base).count()).unwrap_or(0)
}

/// How a fresh target is initialised (GPU-free decision).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitMethod {
    /// `vkCmdClearColorImage` / `vkCmdClearDepthStencilImage` in `TRANSFER_DST_OPTIMAL`.
    Transfer,
    /// No `TRANSFER_DST` usage (format feature missing at creation): one empty dynamic
    /// rendering instance per mip/layer with `loadOp CLEAR`.
    RenderPass,
}

pub fn init_method(format: vk::Format, usage: vk::ImageUsageFlags) -> Result<InitMethod> {
    if usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
        return Ok(InitMethod::Transfer);
    }
    let needed = if aspect_of(format).contains(vk::ImageAspectFlags::COLOR) {
        vk::ImageUsageFlags::COLOR_ATTACHMENT
    } else {
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
    };
    ensure!(
        usage.contains(needed),
        "{format:?} with usage {usage:?} has neither TRANSFER_DST nor {needed:?}: no first-init clear is recordable"
    );
    Ok(InitMethod::RenderPass)
}

/// The owner's clear mapped to the image format: colour = clear or zeros (integer formats:
/// zero), depth = clear[0] or 0.0, stencil = clear[1] as an integer or 0.
pub fn fresh_clear_value(format: vk::Format, clear: Option<[f32; 4]>) -> Result<InitClear> {
    let value = clear.unwrap_or([0.0; 4]);
    let aspect = aspect_of(format);
    if aspect.contains(vk::ImageAspectFlags::COLOR) {
        let name = format!("{format:?}");
        if name.contains("UINT") || name.contains("SINT") {
            return Ok(InitClear::ColorZeroUint);
        }
        return Ok(InitClear::ColorFloat(value));
    }
    let depth = if aspect.contains(vk::ImageAspectFlags::DEPTH) { value[0] } else { 0.0 };
    ensure!((0.0..=1.0).contains(&depth), "invalid first-init depth clear {depth} for {format:?}");
    ensure!(
        value[1] >= 0.0 && value[1] <= 255.0 && value[1].fract() == 0.0,
        "invalid first-init stencil clear {} for {format:?}",
        value[1]
    );
    Ok(InitClear::DepthStencil { depth, stencil: value[1] as u32 })
}

/// Why a queued entry was dropped without touching its image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// The image's last lease is gone (retired before any frame drained it).
    DeadLease,
    /// A tracked producer (pass, upload, earlier first read) wrote it first.
    Written,
}

/// Records one first-init clear. The real recorder is [`VkInit`]; tests use a fake that only
/// registers the tracker state, as the real one does through `transition`.
pub trait InitRecorder {
    fn clear(&mut self, target: &FreshTarget, method: InitMethod, value: InitClear, lease: Lease) -> Result<()>;
}

#[derive(Debug, Default)]
pub struct DrainReport {
    pub initialised: Vec<(usize, u64)>,
    pub dropped: Vec<((usize, u64), Dropped)>,
    pub failed: Vec<((usize, u64), String)>,
}

/// Takes the selected entries out of the queue; the rest stay queued. Lock order: the queue
/// lock is released before the tracker state is consulted.
fn take_due(select: &dyn Fn((usize, u64)) -> bool) -> Result<(Vec<(Pending, Lease)>, Vec<((usize, u64), Dropped)>)> {
    let taken: Vec<Pending> = {
        let mut queue = PENDING.lock().ok().context("pending first-init queue poisoned")?;
        let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *queue).into_iter().partition(|p| select(p.target.key()));
        *queue = kept;
        taken
    };
    let mut due = Vec::new();
    let mut dropped = Vec::new();
    for pending in taken {
        let key = pending.target.key();
        let Some(lease) = pending.lease.upgrade() else {
            dropped.push((key, Dropped::DeadLease));
            continue;
        };
        if with_state(|s| s.images.contains_key(&key) || s.partial_uploads.contains(&key))? {
            dropped.push((key, Dropped::Written));
            continue;
        }
        due.push((pending, lease));
    }
    Ok((due, dropped))
}

/// Drains the selected entries through `recorder`. `scope_open` must be false: the clears are
/// transfer commands or their own rendering instances, never recorded inside an open scope; an
/// open scope leaves the queue untouched.
pub fn drain_pending_with(
    recorder: &mut dyn InitRecorder,
    scope_open: bool,
    select: &dyn Fn((usize, u64)) -> bool,
) -> Result<DrainReport> {
    ensure!(
        !scope_open,
        "pending first-init drain inside an open rendering scope: clears must be recorded before any scope begins"
    );
    let (due, dropped) = take_due(select)?;
    let mut report = DrainReport { dropped, ..DrainReport::default() };
    for (pending, lease) in due {
        let target = pending.target;
        let key = target.key();
        let planned = fresh_clear_value(target.format, target.clear)
            .and_then(|value| Ok((init_method(target.format, target.usage)?, value)));
        let result = planned.and_then(|(method, value)| {
            recorder.clear(&target, method, value, lease)?;
            Ok((method, value))
        });
        match result {
            Ok((method, value)) => {
                // AG2: the clear belongs to the recording it was recorded on.
                if let Some(frame) = journal_key() {
                    CONSUMED.lock().unwrap_or_else(|e| e.into_inner()).push((frame, pending));
                }
                let FreshTarget { owner, image, format, extent: e, range, clear, .. } = target;
                sv_core::startup_guard_log::observe_once("native-image-first-init", key.1, || {
                    format!(
                        "{owner} image {image:?} {format:?} {}x{}x{} mips {} layers {}: initialised before any rendering scope \
                         to {value:?} via {method:?} (owner clear {clear:?})",
                        e.width, e.height, e.depth, range.level_count, range.layer_count
                    )
                });
                report.initialised.push(key);
            }
            Err(error) => {
                let FreshTarget { owner, image, format, .. } = target;
                let message = format!("{error:#}");
                sv_core::startup_guard_log::observe_once("native-image-first-init refused", key.1, || {
                    format!("{owner} image {image:?} {format:?}: first-init clear not recorded ({message}); a read before a producer stays refused by name")
                });
                report.failed.push((key, format!("{error:#}")));
            }
        }
    }
    Ok(report)
}

/// Frame-begin drain on the frame's primary recording. Call it after the recording began and
/// before any rendering scope (the frame owner's begin point), after the CPU-lock upload flush.
pub fn drain_pending_first_init(rec: &mut Recording<'_>) -> Result<DrainReport> {
    drain_pending_with(&mut VkInit { rec }, false, &|_| true)
}

/// First read of an unwritten image outside any scope (r304 path): initialise it from its queue
/// entry when it has one. Ok(false) = not queued (caller keeps its own initialisation).
pub(super) fn drain_one(rec: &mut Recording<'_>, key: (usize, u64)) -> Result<bool> {
    if !pending_contains(key) {
        return Ok(false);
    }
    let report = drain_pending_with(&mut VkInit { rec }, false, &|k| k == key)?;
    if let Some((_, why)) = report.failed.first() {
        bail!("first-init clear of queued image {:#x}: {why}", key.1);
    }
    Ok(!report.initialised.is_empty())
}

/// The Vulkan recorder of a first-init clear on the active recording.
pub struct VkInit<'r, 'a> {
    pub rec: &'r mut Recording<'a>,
}

struct InitViews {
    device: Device,
    views: Vec<vk::ImageView>,
}

impl Drop for InitViews {
    fn drop(&mut self) {
        for view in self.views.drain(..) {
            unsafe { self.device.destroy_image_view(view, None) };
        }
    }
}

impl InitRecorder for VkInit<'_, '_> {
    fn clear(&mut self, t: &FreshTarget, method: InitMethod, value: InitClear, lease: Lease) -> Result<()> {
        let rec = &mut *self.rec;
        let key = t.key();
        let aspect = aspect_of(t.format);
        (rec.retain)(lease)?;
        match method {
            InitMethod::Transfer => {
                let dst = Tracked {
                    layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    stage: vk::PipelineStageFlags2::CLEAR,
                    access: vk::AccessFlags2::TRANSFER_WRITE,
                };
                // UNDEFINED -> TRANSFER_DST (discard), both aspects of a depth-stencil image.
                transition(rec, key, t.image, aspect, true, dst)?;
                let range = vk::ImageSubresourceRange { aspect_mask: aspect, ..t.range };
                unsafe {
                    match value {
                        InitClear::ColorFloat(c) => rec.device.cmd_clear_color_image(
                            rec.command, t.image, dst.layout, &vk::ClearColorValue { float32: c }, &[range]),
                        InitClear::ColorZeroUint => rec.device.cmd_clear_color_image(
                            rec.command, t.image, dst.layout, &vk::ClearColorValue { uint32: [0; 4] }, &[range]),
                        InitClear::DepthStencil { depth, stencil } => rec.device.cmd_clear_depth_stencil_image(
                            rec.command, t.image, dst.layout, &vk::ClearDepthStencilValue { depth, stencil }, &[range]),
                    }
                }
                if let Some(frame) = rec.key {
                    let receipt = InitialTransfer {
                        key: frame,
                        command: rec.command,
                        format: t.format,
                        zero_uint: value == InitClear::ColorZeroUint,
                    };
                    with_state(|s| -> Result<()> {
                        let tracker = s.images.get_mut(&key).context("first clear lost image tracker")?;
                        ensure!(tracker.uniform() == Some(dst), "first clear lost transfer state");
                        tracker.initial = Some(receipt);
                        Ok(())
                    })??;
                }
                Ok(())
            }
            InitMethod::RenderPass => {
                ensure!(rec.dynamic_rendering, "render-pass first init needs dynamic rendering");
                let view_type = match t.image_type {
                    vk::ImageType::TYPE_1D => vk::ImageViewType::TYPE_1D,
                    vk::ImageType::TYPE_2D => vk::ImageViewType::TYPE_2D,
                    other => bail!("render-pass first init of a {other:?} image is not lowered (needs 2D_ARRAY_COMPATIBLE slices)"),
                };
                let color = aspect.contains(vk::ImageAspectFlags::COLOR);
                let role = if color { ImageRole::Color } else { ImageRole::Depth };
                let view_usage = if color {
                    vk::ImageUsageFlags::COLOR_ATTACHMENT
                } else {
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                };
                let mut owned = InitViews { device: rec.device.clone(), views: Vec::new() };
                let mut slices = Vec::new();
                for mip in t.range.base_mip_level..t.range.base_mip_level + t.range.level_count {
                    for layer in t.range.base_array_layer..t.range.base_array_layer + t.range.layer_count {
                        let mut usage_info = vk::ImageViewUsageCreateInfo::default().usage(view_usage);
                        let info = vk::ImageViewCreateInfo::default()
                            .image(t.image)
                            .view_type(view_type)
                            .format(t.format)
                            .subresource_range(vk::ImageSubresourceRange {
                                aspect_mask: aspect,
                                base_mip_level: mip,
                                level_count: 1,
                                base_array_layer: layer,
                                layer_count: 1,
                            })
                            .push_next(&mut usage_info);
                        let view = unsafe { rec.device.create_image_view(&info, None) }
                            .context("create first-init attachment view")?;
                        owned.views.push(view);
                        let extent = vk::Extent2D {
                            width: (t.extent.width >> mip).max(1),
                            height: (t.extent.height >> mip).max(1),
                        };
                        slices.push((view, extent));
                    }
                }
                // The views live until this recording's fence.
                (rec.retain)(Arc::new(owned))?;
                transition(rec, key, t.image, aspect, true, attachment_state(role))?;
                let clear_value = match value {
                    InitClear::ColorFloat(c) => vk::ClearValue { color: vk::ClearColorValue { float32: c } },
                    InitClear::ColorZeroUint => vk::ClearValue { color: vk::ClearColorValue { uint32: [0; 4] } },
                    InitClear::DepthStencil { depth, stencil } => {
                        vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth, stencil } }
                    }
                };
                for (view, extent) in slices {
                    let attachment = vk::RenderingAttachmentInfo::default()
                        .image_view(view)
                        .image_layout(attachment_state(role).layout)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .store_op(vk::AttachmentStoreOp::STORE)
                        .clear_value(clear_value);
                    let colors = [attachment];
                    let mut info = vk::RenderingInfo::default()
                        .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent })
                        .layer_count(1);
                    if color {
                        info = info.color_attachments(&colors);
                    } else {
                        if aspect.contains(vk::ImageAspectFlags::DEPTH) {
                            info = info.depth_attachment(&colors[0]);
                        }
                        if aspect.contains(vk::ImageAspectFlags::STENCIL) {
                            info = info.stencil_attachment(&colors[0]);
                        }
                    }
                    unsafe {
                        rec.device.cmd_begin_rendering(rec.command, &info);
                        rec.device.cmd_end_rendering(rec.command);
                    }
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod first_init_tests {
    use super::*;

    /// Fake recorder: records what would be cleared and registers the tracker state exactly as
    /// `transition` does for the real recorder (the first tracked write).
    #[derive(Default)]
    struct Fake {
        cleared: Vec<((usize, u64), InitMethod, InitClear)>,
        leases: Vec<Lease>,
    }

    impl InitRecorder for Fake {
        fn clear(&mut self, t: &FreshTarget, method: InitMethod, value: InitClear, lease: Lease) -> Result<()> {
            self.cleared.push((t.key(), method, value));
            self.leases.push(lease);
            let layout = match method {
                InitMethod::Transfer => vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                InitMethod::RenderPass => vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            };
            adopt_layout(t.image_base, t.image, layout, vk::PipelineStageFlags2::CLEAR, vk::AccessFlags2::TRANSFER_WRITE)
        }
    }

    fn target(base: usize, raw: u64, format: vk::Format, usage: vk::ImageUsageFlags, clear: Option<[f32; 4]>) -> FreshTarget {
        FreshTarget {
            owner: "test",
            image_base: base,
            image: vk::Handle::from_raw(raw),
            image_type: vk::ImageType::TYPE_2D,
            format,
            extent: vk::Extent3D { width: 1280, height: 720, depth: 1 },
            range: vk::ImageSubresourceRange {
                aspect_mask: aspect_of(format),
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            usage,
            clear,
        }
    }

    fn only(base: usize) -> impl Fn((usize, u64)) -> bool {
        move |k| k.0 == base
    }

    const DST: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
        vk::ImageUsageFlags::TRANSFER_DST.as_raw() | vk::ImageUsageFlags::SAMPLED.as_raw(),
    );

    #[test]
    fn compute_images_pending_metadata_does_not_drain_whole_image() {
        let base = 0x3060_5095;
        let image = vk::Handle::from_raw(0x5095);
        let lease: Lease = Arc::new(());
        let clear = Some([0.25, 0.5, 0.75, 1.0]);
        let mut t = target(base, 0x5095, vk::Format::R8G8B8A8_UNORM, DST, clear);
        t.range.level_count = 3;
        t.range.layer_count = 2;
        register_fresh_target(t, &lease).unwrap();
        let (snapshot, kept) = pending_target((base, 0x5095)).unwrap().unwrap();
        assert_eq!(snapshot.clear, clear);
        assert_eq!((snapshot.range.level_count, snapshot.range.layer_count), (3, 2));
        assert!(Arc::ptr_eq(&lease, &kept));
        assert_eq!(pending_count(base), 1);
        assert!(!image_tracked(base, image).unwrap());
        assert_eq!(purge_first_init(base, image), 1);
        assert!(pending_target((base, 0x5095)).unwrap().is_none());
    }

    #[test]
    fn aborted_recording_requeues_its_first_init_clear() {
        let base = 0x3060_0a62;
        let raw = 0xa62_5001;
        let lease: Lease = Arc::new(());
        let frame = sv_frame::FrameGeneration::synthetic(0xa625, 1);
        register_fresh_target(target(base, raw, vk::Format::R8G8B8A8_UNORM, DST, None), &lease).unwrap();
        let mut fake = Fake::default();
        let report = with_test_recording(Some(frame), || drain_pending_with(&mut fake, false, &only(base))).unwrap();
        assert_eq!(report.initialised, vec![(base, raw)]);
        assert_eq!(pending_count(base), 0);
        // The clear never executes: the tracker is untracked again and the entry is queued again.
        super::super::journal_abort(frame);
        assert_eq!(tracked_upload_layout(base, vk::Handle::from_raw(raw)).unwrap(), None);
        assert_eq!(pending_count(base), 1);
        // Drained in an accepted recording, it stays consumed.
        let next = sv_frame::FrameGeneration::synthetic(0xa625, 2);
        with_test_recording(Some(next), || drain_pending_with(&mut fake, false, &only(base))).unwrap();
        super::super::journal_accepted(next);
        super::super::journal_abort(next);
        assert_eq!(pending_count(base), 0);
        assert_eq!(fake.cleared.len(), 2);
    }

    #[test]
    fn registered_then_drained_once() {
        let base = 0x3060_0001;
        let lease: Lease = Arc::new(());
        register_fresh_target(target(base, 0x11, vk::Format::R8G8B8A8_UNORM, DST, Some([1.0, 0.5, 0.0, 1.0])), &lease).unwrap();
        assert_eq!(pending_count(base), 1);
        let mut fake = Fake::default();
        let report = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(report.initialised, vec![(base, 0x11)]);
        assert_eq!(fake.cleared, vec![((base, 0x11), InitMethod::Transfer, InitClear::ColorFloat([1.0, 0.5, 0.0, 1.0]))]);
        assert_eq!(tracked_upload_layout(base, vk::Handle::from_raw(0x11)).unwrap(), Some(vk::ImageLayout::TRANSFER_DST_OPTIMAL));
        assert_eq!(pending_count(base), 0);
        let again = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert!(again.initialised.is_empty() && again.dropped.is_empty());
        assert_eq!(fake.cleared.len(), 1, "drained exactly once");
    }

    #[test]
    fn dropped_when_a_producer_wrote_first() {
        let base = 0x3060_0002;
        let lease: Lease = Arc::new(());
        register_fresh_target(target(base, 0x22, vk::Format::R8G8B8A8_UNORM, DST, None), &lease).unwrap();
        // A tracked producer (upload, pass, earlier first read) wrote the image first.
        adopt_layout(base, vk::Handle::from_raw(0x22), vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::ALL_TRANSFER, vk::AccessFlags2::TRANSFER_WRITE).unwrap();
        let mut fake = Fake::default();
        let report = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(report.dropped, vec![((base, 0x22), Dropped::Written)]);
        assert!(fake.cleared.is_empty(), "the image is not touched");
        assert_eq!(tracked_upload_layout(base, vk::Handle::from_raw(0x22)).unwrap(), Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL));
        // A partial upload counts as a producer too.
        register_fresh_target(target(base, 0x23, vk::Format::R8G8B8A8_UNORM, DST, None), &lease).unwrap();
        adopt_partial_upload(base, vk::Handle::from_raw(0x23)).unwrap();
        let report = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(report.dropped, vec![((base, 0x23), Dropped::Written)]);
        assert!(fake.cleared.is_empty());
    }

    #[test]
    fn dead_lease_is_skipped() {
        let base = 0x3060_0003;
        let lease: Lease = Arc::new(());
        register_fresh_target(target(base, 0x33, vk::Format::R8G8B8A8_UNORM, DST, None), &lease).unwrap();
        drop(lease);
        let mut fake = Fake::default();
        let report = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(report.dropped, vec![((base, 0x33), Dropped::DeadLease)]);
        assert!(fake.cleared.is_empty());
        assert_eq!(pending_count(base), 0);
    }

    #[test]
    fn depth_stencil_clear_mapping() {
        assert_eq!(
            fresh_clear_value(vk::Format::D32_SFLOAT_S8_UINT, Some([1.0, 7.0, 0.0, 0.0])).unwrap(),
            InitClear::DepthStencil { depth: 1.0, stencil: 7 }
        );
        assert_eq!(
            fresh_clear_value(vk::Format::D32_SFLOAT_S8_UINT, None).unwrap(),
            InitClear::DepthStencil { depth: 0.0, stencil: 0 }
        );
        assert_eq!(fresh_clear_value(vk::Format::D16_UNORM, Some([0.25, 0.0, 0.0, 0.0])).unwrap(),
            InitClear::DepthStencil { depth: 0.25, stencil: 0 });
        assert!(fresh_clear_value(vk::Format::D32_SFLOAT, Some([2.0, 0.0, 0.0, 0.0])).is_err());
        assert!(fresh_clear_value(vk::Format::D32_SFLOAT_S8_UINT, Some([0.0, 256.0, 0.0, 0.0])).is_err());
        // Integer colour formats: zero whatever the float clear; float formats keep the clear.
        assert_eq!(fresh_clear_value(vk::Format::R32_UINT, Some([1.0, 0.0, 0.0, 0.0])).unwrap(), InitClear::ColorZeroUint);
        assert_eq!(fresh_clear_value(vk::Format::R16G16_SINT, None).unwrap(), InitClear::ColorZeroUint);
        assert_eq!(fresh_clear_value(vk::Format::R8G8_UNORM, None).unwrap(), InitClear::ColorFloat([0.0; 4]));
        // A queued depth-stencil target drains to its owner's depth/stencil clear.
        let base = 0x3060_0004;
        let lease: Lease = Arc::new(());
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        register_fresh_target(target(base, 0x44, vk::Format::D32_SFLOAT_S8_UINT, usage, Some([0.0, 3.0, 0.0, 0.0])), &lease).unwrap();
        let mut fake = Fake::default();
        drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(fake.cleared, vec![((base, 0x44), InitMethod::Transfer, InitClear::DepthStencil { depth: 0.0, stencil: 3 })]);
    }

    #[test]
    fn init_method_falls_back_to_a_render_pass_clear() {
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        assert_eq!(init_method(vk::Format::R8_UNORM, color | vk::ImageUsageFlags::TRANSFER_DST).unwrap(), InitMethod::Transfer);
        assert_eq!(init_method(vk::Format::R8_UNORM, color).unwrap(), InitMethod::RenderPass);
        assert_eq!(init_method(vk::Format::D32_SFLOAT_S8_UINT, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT).unwrap(), InitMethod::RenderPass);
        assert!(init_method(vk::Format::R8_UNORM, vk::ImageUsageFlags::SAMPLED).is_err());
        assert!(init_method(vk::Format::D32_SFLOAT, color).is_err(), "a colour attachment usage cannot clear depth");
    }

    #[test]
    fn drain_runs_before_any_scope_so_a_read_inside_one_is_tracked() {
        let base = 0x3060_0005;
        let raw = 0x55;
        let lease: Lease = Arc::new(());
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        register_fresh_target(target(base, raw, vk::Format::D32_SFLOAT_S8_UINT, usage, None), &lease).unwrap();
        // Without the drain, a read inside an open scope is the named missing piece.
        let tracked = |b: usize| tracked_upload_layout(b, vk::Handle::from_raw(raw)).unwrap().is_some();
        assert_eq!(first_read_decision(tracked(base), true, true, false), FirstRead::ScopeOpen);
        let refusal = scope_open_refusal(base, &vk::Handle::from_raw(raw));
        assert!(refusal.contains("created after this frame's pre-pass first-init drain"), "{refusal}");
        // A drain attempted inside a scope refuses and leaves the entry queued.
        let mut fake = Fake::default();
        assert!(drain_pending_with(&mut fake, true, &only(base)).is_err());
        assert!(fake.cleared.is_empty());
        assert_eq!(pending_count(base), 1);
        // Frame begin (no scope): drained and tracked as the first write.
        let report = drain_pending_with(&mut fake, false, &only(base)).unwrap();
        assert_eq!(report.initialised, vec![(base, raw)]);
        // The later read inside the UI scope takes the normal tracked transition.
        assert_eq!(first_read_decision(tracked(base), true, true, false), FirstRead::Tracked);
        // An unregistered image keeps the last-resort refusal, naming the missing registration.
        let refusal = scope_open_refusal(base, &vk::Handle::from_raw(0x56));
        assert!(refusal.contains("did not register it"), "{refusal}");
    }
}
