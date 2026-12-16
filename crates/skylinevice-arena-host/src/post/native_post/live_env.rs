//! AL2: the live recording environment of `native_post`'s raster recorders (`rec_postfx`,
//! `rec_postfx_ops`, the `rec_blur` raster backend, `ordered_hdr`), built from the frame-graph
//! services the other native passes (MV-xx, job 65/69/82, cascade) already run on. No parallel
//! owners (brief `docs/engine/boundary-coverage/batch-live1/AL2-post-live-services.md`):
//!
//! | input | owner |
//! |---|---|
//! | readiness / mount | [`live_mount`] attests the [`TemporalMount`] from the BlurFilters receiver, the row-179 main postfx owner or the row-180 effect registry |
//! | device | the renderer pool (`vk_device::lock_renderer_pool`); one [`ComputeDevice`] per device generation ([`live_device`]) |
//! | constant ring | the running job's `ContextServices.ring` (`ArenaConstantRing`), entered with the recording's frame generation and retired by it, as for the mainview passes |
//! | semantic lookup | `startup_native_pass_slots::engine_semantic_id(image, class, hash)` |
//! | image proofs | the registry that owns each image, by record identity ([`attest_target`]): the frame-contract primary lease, the `0386A690` keyed-target registry, the texfamily registry; `Contents` from the reader image tracker ([`contents_of`]); barriers through `startup_reader_chokes` inside `native_raster::record` |
//!
//! Two live callers: the job-30 post chain (site recorders get the job's `JobCtx`; the
//! [`PostfxBlurRaster`] backend builds the environment from it) and the ordered-UI composite
//! body `018E4F80` (`ordered_hdr`), which runs inside the stock `DrawOrderedUiRecordBanks` call
//! of job 30's step 8 and reaches the job's ring and post frame record through [`JobPostScope`].
#![allow(dead_code)]

use super::compute::{BufferOrdered, ComputeDevice, Contents, ImageFacts, ImageReadiness, TemporalMount};
use super::chain::FrameRecord;
use super::frame_contract::{AccessRange, AccessRole, FrameKey, PostFrame, PublicationKey, TargetRef};
use super::rec_blur::{BlurDrawRequest, BlurFixedState, BlurRaster};
use super::rec_postfx::{self, PositionStream, PostfxReadiness, PostfxReceipt, PrepareEnv, PreparedPostfx, RasterStateFacts, StockStateIds};
use crate::native_mainview::services::{self as job_services, ArenaConstantRing};
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use ash::vk::Handle;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};
use sv_frame::frame_graph::JobCtx;
use sv_prim::startup_reader_chokes::{Lease, Recording};

const PE_SHIFT: usize = rec_postfx::PE_SHIFT;

// ---------------------------------------------------------------- readiness / mount

/// The registry readiness of one effect and the mount attested from the same snapshot.
#[derive(Clone)]
pub(crate) struct LiveMount {
    pub readiness: Arc<EffectReadiness>,
    pub mount: TemporalMount,
}

/// `TemporalMount::attest` over the effect's original registration.
pub(crate) fn live_mount(image: usize, name: &str) -> Result<LiveMount> {
    let m = if name == "BlurFilters" {
        crate::startup_output::startup_blur_effect::effect_mount(image).with_context(|| {
            format!("MissingPublication: no active BlurFilters receiver for image {image:#x}")
        })?
    } else if name == "postfx" {
        crate::startup_row179_postfx::effect_mount(image).with_context(|| {
            format!("MissingPublication: no active row-179 main postfx owner for image {image:#x}")
        })?
    } else {
        crate::startup_output::startup_row180_passtables::effect_mount(image, name).with_context(|| {
            format!(
                "MissingPublication: effect {name} is not retained by the row-180 effect registry (startup_row180_passtables) \
                 for image {image:#x}: no readiness publication to record its passes against"
            )
        })?
    };
    // SAFETY: archive, member, mount generation, publication and readiness come from one
    // `effect_mount` snapshot under the registry owner lock (the mount owner of this effect).
    let mount = unsafe { TemporalMount::attest(m.archive, m.member, m.mount_generation, m.publication, Arc::clone(&m.readiness)) }?;
    Ok(LiveMount { readiness: m.readiness, mount })
}

// ---------------------------------------------------------------- device

/// Lease of the renderer pool's logical device. The pool owns the device for the process
/// (`RENDERER_POOL`, destroyed after `device_wait_idle` at teardown); the lease names it.
struct RendererDeviceLease {
    _epoch: u64,
}

static DEVICE: Mutex<Option<Arc<ComputeDevice>>> = Mutex::new(None);

/// The renderer pool's device as a [`ComputeDevice`], built once per device generation
/// (`epoch` = the raw `VkDevice` handle, the `device_identity` the frame contract carries).
pub(crate) fn live_device() -> Result<Arc<ComputeDevice>> {
    let pool = crate::vk_device::lock_renderer_pool()?;
    let pool = pool.as_ref().context("MissingPublication: renderer device (the renderer pool is empty)")?;
    let epoch = pool.device.handle().as_raw();
    let mut cached = DEVICE.lock().map_err(|_| anyhow::anyhow!("native post device cache poisoned"))?;
    if let Some(device) = cached.as_ref().filter(|d| d.epoch == epoch) {
        return Ok(Arc::clone(device));
    }
    // SAFETY: a plain physical-device query on the live renderer instance.
    let limits = unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) }.limits;
    let device = Arc::new(ComputeDevice {
        device: pool.device.clone(),
        instance: pool.owner.instance.clone(),
        physical: pool.physical,
        core_features: pool.core_features,
        compute_derivative_group_linear: pool.enabled_shader_features.compute_derivative_group_linear(),
        enabled: pool.enabled_shader_features,
        limits,
        epoch,
        owner: Arc::new(RendererDeviceLease { _epoch: epoch }),
    });
    *cached = Some(Arc::clone(&device));
    Ok(device)
}

// ---------------------------------------------------------------- image proofs

/// The registry that owns one image the recorders bind, by record identity.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TargetOwner {
    /// The frame contract's primary-output lease (`PostFrame.state.selected_primary`).
    Primary,
    /// A `0386A690` factory root: engine cell -> wrapper -> backing `wrapper+8` -> the keyed
    /// registry generation. `creator` names the stock producer (for the refusal).
    Keyed { cell: u32, name: &'static str, creator: &'static str },
    /// A default texture cell holds the texfamily backing. Its sampled record is at +0x28.
    Texfamily { cell: u32, name: &'static str },
    /// 0299374F creates the luminance root. 038487FC reads its backing's sampled record.
    LuminanceBank { backing: usize },
}

/// `NestedDisplayFullSizeSlot` 0BF0E1D0, the 018E4F80 working image.
pub(crate) const WORKING_SLOT: TargetOwner = TargetOwner::Keyed {
    cell: 0x0BF0_E1D0,
    name: "NestedDisplayFullSizeSlot",
    creator: "CreateKeyedRenderTargetAndView 0386A690 (key 12124323) at 03868D90 in CreatePostFxOutputTarget 03868D10 \
              <- CreatePostFxSceneTargets 03868C30 (03864E2E / 038651DA) <- 03864D90 <- AllocateRetailRow179PostFxImageBank \
              03FCFED0 (03FCFF27); released by 03865290",
};

/// `RetailDefaultBlackOpaque2dSlot` (texfamily default texture).
pub(crate) fn black_slot() -> TargetOwner {
    TargetOwner::Texfamily { cell: sv_core::sym!("RetailDefaultBlackOpaque2dSlot") as u32, name: "RetailDefaultBlackOpaque2dSlot" }
}

/// One owner-attested image: the view a recorder samples and the view it renders to (either
/// may be absent: a sampled-only texture, an attachment view restricted to attachment usage).
#[derive(Clone)]
pub(crate) struct AttestedTarget {
    pub sampled: Option<TargetRef>,
    pub attachment: Option<TargetRef>,
}

impl AttestedTarget {
    pub(crate) fn sampled(&self, what: &str) -> Result<&TargetRef> {
        self.sampled.as_ref().with_context(|| format!("MissingPublication: {what} has no sampled view"))
    }
    pub(crate) fn attachment(&self, what: &str) -> Result<&TargetRef> {
        self.attachment.as_ref().with_context(|| format!("MissingPublication: {what} has no colour attachment view"))
    }
}

/// Owner id of the keyed and texfamily publications (`PublicationKey::owner_instance`).
const KEYED_OWNER: u64 = 0x0386_A690;
const TEXFAMILY_OWNER: u64 = 0x0133_FEE0;

/// Mint both views from one locked factory snapshot. The caller supplies its exact lookup keys.
pub(super) fn keyed_views(epoch: u64, wrapper: usize, backing: usize, k: sv_prim::startup_prim_keyedtarget::KeyedViewFacts) -> AttestedTarget {
    let publication = PublicationKey { device_epoch: epoch, owner_instance: KEYED_OWNER, generation: k.generation };
    let base = ImageFacts {
        image: k.image,
        view: k.sampled,
        image_type: k.creation.image_type,
        view_type: k.creation.view_type,
        view_format: k.creation.sampled.0,
        extent: k.info.extent,
        mips: k.info.mips,
        layers: k.info.layers,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::OPTIMAL,
        usage: k.info.usage,
        view_usage: k.creation.sampled.1,
        components: k.info.sampled_swizzle,
        view_range: vk::ImageSubresourceRange {
            aspect_mask: k.info.sampled_aspect,
            base_mip_level: 0,
            level_count: k.info.mips,
            base_array_layer: 0,
            layer_count: k.info.layers,
        },
        allocation_generation: k.generation,
    };
    let target = |facts: ImageFacts| TargetRef {
        engine_view_identity: wrapper,
        backing_identity: backing,
        publication,
        // SAFETY: `factory_view_facts` returns the keyed owner's exact create-info of this
        // image generation and of the view (`create_texture`: OPTIMAL, one sample,
        // `VkImageViewUsageCreateInfo`), with a strong lease held by the TargetRef.
        facts: unsafe { facts.attest() },
        lease: k.lease.clone(),
    };
    let sampled = k.creation.sampled.1.contains(vk::ImageUsageFlags::SAMPLED).then(|| target(base));
    let attachment = match (k.attachment, k.creation.attachment) {
        (Some(view), Some((format, usage, aspect))) => Some(target(ImageFacts {
            view,
            view_format: format,
            view_usage: usage,
            components: vk::ComponentMapping::default(),
            view_range: vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: k.info.layers,
            },
            ..base
        })),
        _ => None,
    };
    AttestedTarget { sampled, attachment }
}

/// # Safety
/// The caller holds the title's publication borrow for the mapped backing.
unsafe fn default_sampled_record(backing: usize) -> Result<usize> {
    let slot = backing.checked_add(0x28).context("default texture sampled record overflow")?;
    // SAFETY: the live default backing publishes its sampled record at +0x28.
    let record = unsafe { (slot as *const usize).read_unaligned() };
    ensure!(record != 0, "default texture backing {backing:#x} has no sampled record at +0x28");
    Ok(record)
}

/// The image of `owner`, minted by the registry that owns it, or a named refusal naming the
/// cell, the record and the stock creator when that registry has no native image for it.
/// # Safety
/// `image` is the live mapped title image; the engine cells are read as the stock code does.
pub(crate) unsafe fn attest_target(image: usize, epoch: u64, owner: TargetOwner, frame: &PostFrame) -> Result<AttestedTarget> {
    match owner {
        TargetOwner::Primary => {
            let primary = &frame.state.selected_primary;
            let f = primary.facts.fact();
            Ok(AttestedTarget {
                sampled: f.view_usage.contains(vk::ImageUsageFlags::SAMPLED).then(|| primary.clone()),
                attachment: f.view_usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT).then(|| primary.clone()),
            })
        }
        TargetOwner::Keyed { cell, name, creator } => {
            // SAFETY: engine cell of the mapped image and the stock wrapper it holds (`+8` backing).
            let wrapper = unsafe { ((image + PE_SHIFT + cell as usize) as *const usize).read_unaligned() };
            let backing = if wrapper == 0 { 0 } else { unsafe { ((wrapper + 8) as *const usize).read_unaligned() } };
            let facts = if backing == 0 { None } else { sv_prim::startup_prim_keyedtarget::factory_view_facts(image, backing, wrapper)? };
            let Some(k) = facts else {
                bail!(
                    "MissingPublication: {name} [{cell:08X}] = wrapper {wrapper:#x} (backing {backing:#x}) has no native image in \
                     the keyed-target registry; created by {creator}"
                );
            };
            Ok(keyed_views(epoch, wrapper, backing, k))
        }
        TargetOwner::Texfamily { cell, name } => {
            use sv_prim::startup_prim_texfamily as tex;
            // SAFETY: the mapped default cell holds a backing, as in row 181's default_is_native.
            let backing = unsafe { ((image + PE_SHIFT + cell as usize) as *const usize).read_unaligned() };
            ensure!(backing != 0, "MissingPublication: {name} [{cell:08X}] is null (no default texture backing)");
            let owner = tex::resolve_backing(image, backing).with_context(|| {
                format!("MissingPublication: {name} [{cell:08X}] = backing {backing:#x} has no native texfamily owner")
            })?;
            // SAFETY: this job reads the published default backing while the engine owns it.
            let record = unsafe { default_sampled_record(backing) }
                .with_context(|| format!("MissingPublication: {name} [{cell:08X}] backing {backing:#x}"))?;
            let view = tex::acquire_sampled_view(image, record, Some(backing)).with_context(|| {
                format!("MissingPublication: {name} [{cell:08X}] backing {backing:#x} record {record:#x} has no native view in the texfamily registry")
            })?;
            ensure!(view.backing_generation() == owner.generation && Arc::ptr_eq(view.image(), &owner.image),
                "MissingPublication: {name} [{cell:08X}] backing {backing:#x} changed while acquiring record {record:#x}");
            texfamily_target(epoch, record, view)
        }
        TargetOwner::LuminanceBank { backing } => {
            ensure!(backing >= 0x10000, "missing luminance backing");
            let slot = backing.checked_add(0x28).context("luminance record overflow")?;
            // SAFETY: PO-16 captured the mapped root's backing on this job.
            let record = unsafe { (slot as *const usize).read_unaligned() };
            let view = sv_prim::startup_prim_texfamily::acquire_sampled_view(image, record, Some(backing))?;
            texfamily_target(epoch, record, view)
        }
    }
}

fn texfamily_target(epoch: u64, record: usize, view: sv_prim::startup_prim_texfamily::OwnedSampledView) -> Result<AttestedTarget> {
    let native = view.image();
    // texfamily creates 1D, 2D (cube-compatible or not) and 3D images without 2D_ARRAY
    // compatibility, so the view type determines the image type exactly.
    let image_type = match view.view_type() {
        vk::ImageViewType::TYPE_1D | vk::ImageViewType::TYPE_1D_ARRAY => vk::ImageType::TYPE_1D,
        vk::ImageViewType::TYPE_3D => vk::ImageType::TYPE_3D,
        _ => vk::ImageType::TYPE_2D,
    };
    let facts = ImageFacts {
        image: native.image,
        view: view.view(),
        image_type,
        view_type: view.view_type(),
        view_format: view.format(),
        extent: native.extent,
        mips: native.mips,
        layers: native.layers,
        samples: vk::SampleCountFlags::TYPE_1,
        tiling: vk::ImageTiling::OPTIMAL,
        usage: native.usage,
        // texfamily views carry no VkImageViewUsageCreateInfo: the image usage.
        view_usage: native.usage,
        components: native.swizzle,
        view_range: view.range(),
        allocation_generation: view.backing_generation(),
    };
    let backing = view.backing_key();
    let target = TargetRef {
        engine_view_identity: record,
        backing_identity: backing,
        publication: PublicationKey { device_epoch: epoch, owner_instance: TEXFAMILY_OWNER, generation: view.view_generation() },
        // SAFETY: the texfamily owner's sampled view of this backing generation (OPTIMAL,
        // one sample, sampled mapping `swizzle`), leased by the acquired view itself.
        facts: unsafe { facts.attest() },
        lease: Arc::new(view),
    };
    Ok(AttestedTarget { sampled: Some(target), attachment: None })
}

/// `Contents` of `range` from the reader image tracker's runs `(mip0, mips, layer0, layers,
/// layout)`: written in this or an earlier accepted recording (every subresource tracked with a
/// defined layout) -> `Initialized`; any subresource never written (first use) -> `Undefined`.
pub(crate) fn contents_of(runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)], range: &vk::ImageSubresourceRange) -> Contents {
    let covered = |mip: u32, layer: u32| {
        runs.iter().any(|&(m0, m, l0, l, layout)| {
            (m0..m0.saturating_add(m)).contains(&mip)
                && (l0..l0.saturating_add(l)).contains(&layer)
                && layout.is_some_and(|layout| layout != vk::ImageLayout::UNDEFINED)
        })
    };
    let mips = range.base_mip_level..range.base_mip_level.saturating_add(range.level_count);
    let all = !runs.is_empty()
        && range.level_count != 0
        && range.layer_count != 0
        && mips.clone().all(|mip| {
            (range.base_array_layer..range.base_array_layer.saturating_add(range.layer_count)).all(|layer| covered(mip, layer))
        });
    if all { Contents::Initialized } else { Contents::Undefined }
}

/// The dependency receipts of one prepared draw, minted from the owners' state for the exact
/// recording of `frame`:
/// - images: the reader image tracker under `image_key` (the shared tracker every producer and
///   consumer of these images uses). `native_raster::record` records their barriers through the
///   same tracker (`prepare_reads` for sampled views, `apply_image_access` for the attachment)
///   in this command segment before the draw, so the stated layout/scope holds at the draw;
/// - buffers: the job's constant ring slices (and uploaded rectangle vertices), host-written and
///   flushed ([`ArenaConstantRing::flush`]) before this recording is submitted, which makes the
///   host writes available to the device (host write ordering of `vkQueueSubmit`).
pub(crate) fn proofs(image_key: usize, prepared: &PreparedPostfx, frame: FrameKey) -> Result<PostfxReadiness> {
    let mut images = Vec::new();
    let mut destination = None;
    for access in prepared.accesses() {
        let AccessRange::Image { image, allocation_generation, range } = &access.range else { continue };
        let (layout, flags) = match access.role {
            AccessRole::SampledRead => (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags2::SHADER_SAMPLED_READ),
            AccessRole::AttachmentLoad => (
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            ),
            _ => continue,
        };
        let contents = contents_of(&sv_prim::startup_reader_chokes::tracked_runs(image_key, *image)?, range);
        // SAFETY: see the function doc (tracker-owned state of this image on this recording).
        let proof = unsafe {
            ImageReadiness {
                frame: frame.segment.recording,
                image: *image,
                allocation_generation: *allocation_generation,
                range: *range,
                layout,
                stage: access.stage,
                access: flags,
                contents,
            }
            .attest()
        };
        if access.role == AccessRole::AttachmentLoad {
            destination = Some(proof);
        } else {
            images.push(proof);
        }
    }
    let buffers = prepared
        .ordered_buffers()
        .iter()
        .map(|&(buffer, allocation_generation, offset, size, stage, access)| {
            // SAFETY: see the function doc (ring-owned host writes before submission).
            unsafe {
                BufferOrdered { frame: frame.segment.recording, buffer, allocation_generation, offset, size, stage, access }.attest()
            }
        })
        .collect();
    Ok(PostfxReadiness { frame, images, destination, buffers })
}

// ---------------------------------------------------------------- the environment

/// The live environment of one recorder call: device, frame and the mounts it joined.
pub(crate) struct PostRecordEnv {
    pub image: usize,
    pub device: Arc<ComputeDevice>,
    pub frame: FrameKey,
    mounts: BTreeMap<&'static str, LiveMount>,
}

impl PostRecordEnv {
    /// The device generation must be the one the frame record's leases were minted on.
    pub(crate) fn new(image: usize, frame: &PostFrame) -> Result<Self> {
        ensure!(image != 0, "MissingPublication: postfx image tracker key (title image)");
        let device = live_device()?;
        ensure!(
            device.epoch == frame.frame.device_epoch,
            "GenerationChanged: renderer device {:#x} is not the device {:#x} of the post frame record",
            device.epoch,
            frame.frame.device_epoch
        );
        Ok(Self { image, device, frame: frame.frame, mounts: BTreeMap::new() })
    }

    pub(crate) fn mount(&mut self, effect: &'static str) -> Result<LiveMount> {
        if let Some(mount) = self.mounts.get(effect) {
            return Ok(mount.clone());
        }
        let mount = live_mount(self.image, effect)?;
        self.mounts.insert(effect, mount.clone());
        Ok(mount)
    }

    /// Runs `work` with the `PrepareEnv` of `effect` on the job's ring (entered with this
    /// recording's frame generation), then flushes the ring's written ranges.
    pub(crate) fn prepare<T>(
        &mut self,
        effect: &'static str,
        ring: &mut ArenaConstantRing,
        work: impl FnOnce(PrepareEnv<'_>) -> Result<T>,
    ) -> Result<T> {
        let mount = self.mount(effect)?;
        ring.enter_frame(self.frame.segment.recording);
        let image = self.image;
        let mut semantic = |class: u8, hash: u32| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash);
        let scalar = |_: vk::ShaderStageFlags, _: u16| None;
        let result = work(PrepareEnv {
            readiness: &mount.readiness,
            mount: &mount.mount,
            frame: self.frame,
            image_key: self.image,
            device: &self.device,
            ring: &mut ring.ring,
            semantic: &mut semantic,
            scalar: &scalar,
        });
        ring.flush()?;
        result
    }

    /// Records `prepared` on the job's frame recording with the owner proofs.
    pub(crate) fn record(&self, prepared: PreparedPostfx, frame: &mut PostFrame) -> Result<PostfxReceipt> {
        let proofs = proofs(self.image, &prepared, self.frame)?;
        let prepared = Arc::new(prepared);
        let mut receipt = None;
        job_services::with_job_recording(&mut |rec| {
            // Between native passes no rendering scope is open on the frame recording (every
            // native/UI owner begins and ends its own scope inside one call); the recorder's flag
            // is the capability flag (startup_output's frame recorder always sets it), so reborrow
            // with the known scope state, as `native_raster::record` does.
            let mut rec = Recording {
                device: rec.device,
                command: rec.command,
                frame: rec.frame,
                key: rec.key,
                dynamic_rendering: false,
                retain: &mut *rec.retain,
            };
            // SAFETY: same queue and segment as prepare (frame key checked by `record`); the
            // proofs are the owners' state of exactly this recording (see `proofs`).
            receipt = Some(unsafe { Arc::clone(&prepared).record(&mut rec, frame, &proofs) }?);
            Ok(())
        })?;
        receipt.context("postfx draw was not recorded")
    }
}

/// The cold IM position stream from its owner (`archive.composition.im`).
pub(crate) fn position_stream() -> Result<PositionStream> {
    crate::startup_output::with_effect_owner(|archive, _| {
        let im = archive.composition.im.as_ref().context("MissingPublication: im resource owner (cold IM position stream)")?;
        let resources = Arc::clone(&im.resources);
        let s = resources.position_stream();
        let (buffer, offset, size, count, stride, format) = (s.buffer, s.offset, s.size, s.count, s.stride, s.format);
        Ok(PositionStream { buffer, offset, size, count, stride, format, lease: resources as Lease })
    })
}

// ---------------------------------------------------------------- job scope (018E4F80)

/// Job 30's ring and post frame record for the stock `DrawOrderedUiRecordBanks` call of step 8
/// (the `018E4F80` body cut runs inside it, with no `JobCtx` of its own).
pub(crate) struct JobPostScope {
    previous: Option<ScopeCell>,
}

#[derive(Clone, Copy)]
struct ScopeCell {
    image: usize,
    ring: Option<NonNull<ArenaConstantRing>>,
    record: NonNull<FrameRecord>,
}

thread_local! {
    static SCOPE: Cell<Option<ScopeCell>> = const { Cell::new(None) };
}

impl JobPostScope {
    /// # Safety
    /// `ring` (the running job's ring, `None` when the job context has no services) and
    /// `record` outlive the guard and are not accessed by the caller while it is alive; the
    /// guard is dropped on this thread.
    pub(crate) unsafe fn enter(image: usize, ring: Option<&mut ArenaConstantRing>, record: &mut FrameRecord) -> Self {
        let cell = ScopeCell { image, ring: ring.map(NonNull::from), record: NonNull::from(record) };
        Self { previous: SCOPE.replace(Some(cell)) }
    }
}

impl Drop for JobPostScope {
    fn drop(&mut self) {
        SCOPE.set(self.previous);
    }
}

/// Runs `work` with the open job scope's image, ring and post frame, or names what is missing.
/// The scope is taken for the duration of `work` (a nested call sees none).
pub(crate) fn with_job_scope<T>(work: impl FnOnce(usize, &mut ArenaConstantRing, &mut PostFrame) -> Result<T>) -> Result<T> {
    let Some(cell) = SCOPE.take() else {
        bail!("MissingPublication: no job-30 post recording scope is open on this thread (018E4F80 outside job 30 step 8)");
    };
    struct Restore(ScopeCell);
    impl Drop for Restore {
        fn drop(&mut self) {
            SCOPE.set(Some(self.0));
        }
    }
    let _restore = Restore(cell);
    // SAFETY: `JobPostScope::enter` contract; the cell is taken, so no second &mut exists.
    let record = unsafe { &mut *cell.record.as_ptr() };
    let mut misses = Vec::new();
    if cell.ring.is_none() {
        misses.push("MissingPublication: job 30's context has no constant ring (ContextServices.ring)".to_owned());
    }
    if let Err(why) = record {
        misses.push(format!("MissingPublication: job 30 post frame record: {why}"));
    }
    ensure!(misses.is_empty(), "{}", misses.join("; "));
    let (Some(ring), Ok(frame)) = (cell.ring, record) else { unreachable!("checked above") };
    // SAFETY: as above.
    work(cell.image, unsafe { &mut *ring.as_ptr() }, frame)
}

// ---------------------------------------------------------------- BlurFilters raster backend

/// `DrawBlurFiltersQuad 062A0980` on the `rec_postfx` raster core (AB3 sections 1, 8).
pub(crate) struct PostfxBlurRaster;

/// `RetailBlurFiltersOwner` (`[CD4E258]`); `RecordBlurFiltersPass` selects its blend word `+8`.
const BLUR_OWNER_CELL: usize = super::rec_blur::RETAIL_BLUR_FILTERS_OWNER_CELL as usize;

/// 062A0E40 inherits all three IDs. 062A120F changes only the HDR copy's blend word.
fn blur_copy_ids(
    fixed: BlurFixedState,
    inherited: Option<StockStateIds>,
    hdr_blend: impl FnOnce() -> u16,
) -> Result<StockStateIds> {
    let name = match fixed {
        BlurFixedState::Copy => "RecordBlurFiltersCopy 062A0E40",
        BlurFixedState::HdrCopy => "RecordBlurFiltersHdrCopy 062A0F50",
        _ => bail!("expected a blur copy, got {fixed:?}"),
    };
    let mut ids = inherited.with_context(|| format!("MissingPublication: {name} has no active render state block"))?;
    if fixed == BlurFixedState::HdrCopy {
        ids.color = hdr_blend();
    }
    Ok(ids)
}

/// Fixed state of one blur draw. Passes select presets and the owner blend word.
/// Copies inherit the executing job's current render state.
/// # Safety
/// `image` is the live mapped title image.
pub(crate) unsafe fn blur_state_ids(image: usize, fixed: BlurFixedState) -> Result<StockStateIds> {
    use super::rec_postfx_ops::cells;
    match fixed {
        BlurFixedState::Pass => {
            // SAFETY: engine cells of the mapped image; the owner heap record as stock reads it.
            let owner = unsafe { ((image + PE_SHIFT + BLUR_OWNER_CELL) as *const usize).read_unaligned() };
            ensure!(owner != 0, "MissingPublication: RetailBlurFiltersOwner [CD4E258] is null (blend word owner+8)");
            let color = unsafe { ((owner + 8) as *const u16).read_unaligned() };
            let base = unsafe { StockStateIds::configuration_preset2(image, cells::COLOR_MASK_ALL) };
            Ok(StockStateIds { color, ..base })
        }
        BlurFixedState::PassAlternateBlend => bail!(
            "SelectedShaderUnavailable: BlurFilters kernel-5 RGBA alternative blend word (RetailBlurFiltersOwner) has no \
             transcribed offset"
        ),
        BlurFixedState::Copy | BlurFixedState::HdrCopy => {
            use sv_frame::thread_render_state as state;
            let inherited = state::current().filter(|&ctx| state::is_state_block(ctx)).map(|ctx| {
                // SAFETY: the live scope on this thread owns the validated block.
                unsafe {
                    StockStateIds {
                        raster: ((ctx + state::RASTER_STATE_ID) as *const u8).read(),
                        depth: ((ctx + state::DEPTH_STENCIL_STATE_ID) as *const u16).read_unaligned(),
                        color: ((ctx + state::BLEND_STATE_ID) as *const u16).read_unaligned(),
                    }
                }
            });
            blur_copy_ids(fixed, inherited, || {
                // SAFETY: StartupBlendPreset2StateId in the job's mapped title image.
                unsafe { ((image + PE_SHIFT + cells::BLEND_PRESET_2) as *const u16).read_unaligned() }
            })
        }
    }
}

// 062A2879/062A2954 pass the saved depth wrapper, zero from 062B3912.
// The family-2 GaussianSeparable shaders (AB3 §1) read only the source,
// taps and constants even though these draws carry the depth flag.
fn gaussian_without_depth(config: u8, family: u8, depth_wrapper_absent: bool, taps_present: bool) -> bool {
    matches!(config, 30 | 31) && family == 2 && depth_wrapper_absent && taps_present
}

// 062A360A publishes the synthesis level. The final config 26 draw carries
// the depth flag, but PS41 and PS48 consume only the level record and colour source.
fn blur_without_depth(config: u8, family: u8, depth_wrapper_absent: bool, taps_present: bool, level_present: bool) -> bool {
    if level_present {
        matches!(config, 19 | 26) && family == 0 && depth_wrapper_absent && !taps_present
    } else {
        gaussian_without_depth(config, family, depth_wrapper_absent, taps_present)
    }
}

impl BlurRaster for PostfxBlurRaster {
    fn draw(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, request: &BlurDrawRequest<'_>) -> Result<()> {
        let mut misses = Vec::new();
        let image = match job_services::job_env() {
            Ok(env) => env.image,
            Err(error) => bail!("MissingPublication: BlurFilters draw at {:08X} outside a native render job: {error:#}", request.site),
        };
        if request.depth_flag
            && !blur_without_depth(
                request.config.config, request.family, request.depth_wrapper_absent, request.taps.is_some(), request.level.is_some(),
            )
        {
            misses.push(format!(
                "SelectedShaderUnavailable: BlurFilters config {} depth-aware draw (entity/depth B91F838F) has no native source",
                request.config.config
            ));
        }
        // SAFETY: the job's mapped title image.
        let ids = unsafe { blur_state_ids(image, request.fixed) }.map_err(|e| misses.push(format!("{e:#}"))).ok();
        let env = PostRecordEnv::new(image, frame).map_err(|e| misses.push(format!("{e:#}"))).ok();
        let ring = crate::native_mainview::job::services(ctx).map(|(_, ring)| ring);
        if ring.is_none() {
            misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".to_owned());
        }
        let (Some(ids), Some(mut env), Some(ring), true) = (ids, env, ring, misses.is_empty()) else {
            bail!("BlurFilters draw at {:08X} (config {}): {}", request.site, request.config.config, misses.join("; "));
        };
        // SAFETY: as above; the ids are this draw's effective state (no variation-row override:
        // 062A0980 binds variation 0 of the selected configuration).
        let state = unsafe { RasterStateFacts::resolve(image, ids, None, request.destination) }?;
        let source = request.sampled_alias.unwrap_or(request.source);
        let joined = request.program;
        let prepared = env.prepare("BlurFilters", ring, |penv| {
            // SAFETY: live env of this job and recording.
            unsafe {
                rec_postfx::blur_draw(
                    rec_postfx::BlurDrawCall {
                        site: request.site,
                        technique: request.config.technique_hash,
                        taps: request.taps.clone(),
                        level: request.level,
                        source,
                        constants: request.constants,
                        destination: request.destination,
                    },
                    state,
                    penv,
                )
            }
        })?;
        let program = prepared.identity().program;
        ensure!(
            program.vertex == joined.vertex && program.pixel == joined.pixel && program.absolute_pass == joined.pass_ordinal,
            "GenerationChanged: BlurFilters config {} joined {:?}/{:?} pass {} on the blur registration but {:?}/{:?} pass {} \
             on the row-180 registry mount",
            request.config.config,
            joined.vertex,
            joined.pixel,
            joined.pass_ordinal,
            program.vertex,
            program.pixel,
            program.absolute_pass
        );
        env.record(prepared, frame)?;
        Ok(())
    }
}

/// Installs [`PostfxBlurRaster`] as the `rec_blur` raster backend (once).
pub(crate) fn install_blur_raster() -> Result<()> {
    super::rec_blur::blur_ops().install_raster(Arc::new(PostfxBlurRaster))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesis_depth_exception_requires_only_the_fast_level_and_an_absent_wrapper() {
        assert!(blur_without_depth(19, 0, true, false, true));
        assert!(blur_without_depth(26, 0, true, false, true));
        assert!(!blur_without_depth(25, 0, true, false, true));
        assert!(!blur_without_depth(26, 2, true, false, true));
        assert!(!blur_without_depth(26, 0, false, false, true));
        assert!(!blur_without_depth(26, 0, true, true, true));
        assert!(!blur_without_depth(26, 0, true, false, false));
        for config in [30, 31] {
            assert!(blur_without_depth(config, 2, true, true, false));
            assert!(!blur_without_depth(config, 2, true, true, true));
        }
    }

    #[test]
    fn gaussian_depth_exception_requires_verified_config_family_absent_wrapper_and_taps() {
        for config in [30, 31] {
            assert!(gaussian_without_depth(config, 2, true, true));
            assert!(!gaussian_without_depth(config, 1, true, true));
            assert!(!gaussian_without_depth(config, 2, false, true));
            assert!(!gaussian_without_depth(config, 2, true, false));
        }
        for config in [29, 32, 48, 49] {
            assert!(!gaussian_without_depth(config, 2, true, true));
        }
    }

    #[test]
    fn default_texture_reads_the_sampled_record_from_the_backing() -> Result<()> {
        let mut backing = [0u8; 0x30];
        backing[..8].copy_from_slice(&0x1234usize.to_ne_bytes());
        backing[0x28..].copy_from_slice(&0x5678usize.to_ne_bytes());
        // SAFETY: the fixture contains a full pointer at +0x28 for both reads.
        assert_eq!(unsafe { default_sampled_record(backing.as_ptr() as usize) }?, 0x5678);
        backing[0x28..].fill(0);
        let error = unsafe { default_sampled_record(backing.as_ptr() as usize) }.unwrap_err();
        assert!(error.to_string().contains("no sampled record at +0x28"));
        Ok(())
    }

    fn range(mip0: u32, mips: u32, layer0: u32, layers: u32) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: mip0,
            level_count: mips,
            base_array_layer: layer0,
            layer_count: layers,
        }
    }

    #[test]
    fn contents_follow_the_tracker_runs() {
        let shader = Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
        // First use: never tracked.
        assert_eq!(contents_of(&[], &range(0, 1, 0, 1)), Contents::Undefined);
        // Written whole image.
        assert_eq!(contents_of(&[(0, 1, 0, 1, shader)], &range(0, 1, 0, 1)), Contents::Initialized);
        // A discarded (UNDEFINED) or untracked subresource of the range is not written.
        assert_eq!(contents_of(&[(0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))], &range(0, 1, 0, 1)), Contents::Undefined);
        assert_eq!(contents_of(&[(0, 1, 0, 1, None)], &range(0, 1, 0, 1)), Contents::Undefined);
        let mixed = [(0, 1, 0, 2, shader), (1, 1, 0, 2, None)];
        assert_eq!(contents_of(&mixed, &range(0, 1, 0, 2)), Contents::Initialized);
        assert_eq!(contents_of(&mixed, &range(0, 2, 0, 2)), Contents::Undefined);
        // A range outside every run.
        assert_eq!(contents_of(&[(0, 1, 0, 1, shader)], &range(0, 1, 1, 1)), Contents::Undefined);
        assert_eq!(contents_of(&[(0, 1, 0, 1, shader)], &range(0, 0, 0, 1)), Contents::Undefined);
    }

    #[test]
    fn job_scope_absent_is_a_named_refusal() {
        let error = with_job_scope(|_, _, _| Ok(())).unwrap_err();
        assert!(format!("{error:#}").contains("no job-30 post recording scope"), "{error:#}");
    }

    #[test]
    fn job_scope_reports_every_missing_input_together_and_restores() {
        let mut record: FrameRecord = Err("recording R has no primary lease yet".into());
        {
            // SAFETY: `record` outlives the guard and is not touched while it is alive.
            let _scope = unsafe { JobPostScope::enter(0x1000, None, &mut record) };
            let error = with_job_scope(|_, _, _| Ok(())).unwrap_err();
            let text = format!("{error:#}");
            assert!(text.contains("no constant ring") && text.contains("no primary lease yet"), "{text}");
            // The scope is restored after the failed use.
            assert!(with_job_scope(|_, _, _| Ok(())).is_err_and(|e| !format!("{e:#}").contains("no job-30 post")));
        }
        assert!(with_job_scope(|_, _, _| Ok(())).is_err_and(|e| format!("{e:#}").contains("no job-30 post")));
    }

    #[test]
    fn blur_copy_keeps_caller_ids_and_hdr_changes_only_blend() -> Result<()> {
        let caller = StockStateIds { raster: 7, depth: 0x1234, color: 0x5678 };
        assert_eq!(blur_copy_ids(BlurFixedState::Copy, Some(caller), || panic!("ordinary copy read HDR blend"))?, caller);
        assert_eq!(
            blur_copy_ids(BlurFixedState::HdrCopy, Some(caller), || 0x9abc)?,
            StockStateIds { color: 0x9abc, ..caller }
        );
        Ok(())
    }

    #[test]
    fn blur_copies_require_active_state_before_reading_any_preset() {
        for (fixed, name) in [
            (BlurFixedState::Copy, "062A0E40"),
            (BlurFixedState::HdrCopy, "062A0F50"),
        ] {
            let error = blur_copy_ids(fixed, None, || panic!("missing context read HDR blend")).unwrap_err();
            assert!(format!("{error:#}").contains(name), "{error:#}");
            assert!(error.to_string().contains("no active render state block"));
        }
    }

    #[test]
    fn blur_alternate_blend_still_refuses_by_name() {
        // SAFETY: the alternate blend arm reads no title memory.
        let error = unsafe { blur_state_ids(0, BlurFixedState::PassAlternateBlend) }.unwrap_err();
        assert!(format!("{error:#}").contains("kernel-5"), "{error:#}");
    }

    #[test]
    fn env_without_a_renderer_device_names_it() {
        // No renderer pool in unit tests: the device service names its absence.
        if let Err(error) = live_device() {
            assert!(format!("{error:#}").contains("renderer device"), "{error:#}");
        }
    }

    #[test]
    fn only_exact_blur_name_uses_the_registered_receiver() {
        let image = 0x7777_0000;
        let error = live_mount(image, "BlurFilters").err().expect("no registered receiver");
        assert!(format!("{error:#}").contains("active BlurFilters receiver"));
        let error = live_mount(image, "blurfilters").err().expect("no registry entry");
        assert!(format!("{error:#}").contains("row-180 effect registry"));
    }

    #[test]
    fn only_exact_postfx_uses_the_row179_owner() {
        let image = 0x7777_0000;
        let error = live_mount(image, "postfx").err().expect("no main postfx owner for this image");
        assert!(format!("{error:#}").contains("active row-179 main postfx owner"), "{error:#}");
        for name in ["PostFX", "postfx_footage", "postfx ", "Autofocus"] {
            let error = live_mount(image, name).err().expect("no registry entry in tests");
            assert!(format!("{error:#}").contains("row-180 effect registry"), "{name}: {error:#}");
        }
    }
}
