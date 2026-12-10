//! Row 252: native transient placement for one planner slot.
//!
//! Replaces the stock per-slot body of the drain `0852FE10` from its planner
//! call `0852FEF2 -> 08530C20` up to the slot loop continuation `08530BC3`.
//! All addresses are retail ELF VAs; constants below are PE RVAs (+0x10000).
//!
//! Stock slot body (static, `0852FE10`):
//! 1. `0852FEB4..FEE3` copies node+0x10 pointers of physical pool `0E3D1F00`
//!    into 0x18-stride scratch under the pool lock and calls the planner with
//!    `RDI=slot, RSI=scratch, RDX=count` (nonempty only, `0852FE83`).
//! 2. `08530C20` sizes each row (`03819340` for textures; count*stride
//!    rounded to 16/32 for buffers), checks the peak live size against
//!    `[0E3D1F20] << 16`, reserves one VA range (`08F669E0`, stored in
//!    `[0E3D1F38][slot]`, size in `[0E3D1F40][slot]`), and sweeps the
//!    inclusive pass intervals (node+0x20/+0x24): each row maps 64 KiB pages
//!    from the physical page table `0E3D1F50` on its first pass and returns
//!    them after its last (`0853101A..08531499`). Textures bind through
//!    `01BCC4E0`, buffers publish backing+0x18. It marks the backing's tag-2
//!    entry materialized (+0x10 = 1, `0853130C`) and records the alias set
//!    (backings sharing pages) in a replacement tag-2 entry (`085314C6..`).
//!    Returns the peak; NULL asserts at `0852FEFC`.
//! 3. `0852FEFE..0853012F` reads backing+0x12 at `0852FF57`, indexes the
//!    legacy descriptor table `0E7BBC58`, and invalidates its records.
//! 4. `08530137..0853073E` drains deferred views in `0E3D1F08` (texture
//!    `01BCADB0` edx=0, typed buffer V# from pool `0E3BEC80`, other
//!    `014CA270`); `08530747..08530B34` drains `0E3D1F10` (texture
//!    `01BCADB0` edx=1, typed `025D1FC0/025D21D0`, raw `0135E150`).
//! 5. `08530B3C..08530BBE` rebuilds final views in `0E3D1F18`
//!    (`08517A80`, `08517340`, `01BC9F70`).
//!
//! Native contract: decode the same rows and queued views, create native
//! Vulkan resources, place them with lifetime-aware aliasing on shared
//! `VkDeviceMemory` (`plan_aliasing`), bind, create every queued view, then
//! publish one placement generation to the native registry. No guest write:
//! no VA reservation, page map, backing data, tag-2 flag/alias entry, legacy
//! descriptor table record, or view descriptor. Existing native leases
//! (`TEXTURES`) are carried as prebound and never re-bound. Unsupported
//! rows or views reject before anything is published.
//!
//! Lookup API for later native consumers: `resolve_transient` by
//! `TransientKey` (guest backing or native owner cell), `resolve_transient_wrapper`
//! for a guest wrapper (`wrapper+8` backing), and `resolve_transient_view`
//! for a queued view record (node+0x10). Each result carries the native
//! handle, view, descriptor identity, alias set and a lease to retain per
//! recording. Native owners without a guest backing (row 189 visibility
//! attachment, hair tail A keyed roots) enroll with `enroll_native_transient`
//! before the slot drain and resolve by their owner cell.

use crate::startup_output::startup_transient_transition::placement_plan::{AliasRequest, PlanError, Request, plan_aliasing};
use sv_frame::startup_frame_ring_lock::frame_ring_lock;
use crate::startup_output::startup_transient_transition::{
    PlannerPool, TEXTURES, TransientTexture, backing_id, read, resolve_transient_color_rebuild,
};
use crate::startup_title_memory::TitleLockOperation;
use crate::vk_device::with_startup_device;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_guard_log::effect_bridge_result;
use crate::vk_formats::{
    EngineVkFormat, alternate_recipe_format_to_vk, engine_bgra_attachment_to_vk,
    engine_depth_attachment_to_vk, widen_d16_stencil,
    engine_format_to_vk, engine_view_type_to_vk, recipe_view_formats_compatible,
    sampled_recipe_format_to_vk,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static PHYSICAL_POOLS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG181") + 0x10000);
static SAMPLED_VIEWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F08") + 0x10000);
static STORAGE_VIEWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F10") + 0x10000);
const FINAL_VIEWS: usize = 0x0e3e_1f18;
const ACTIVE_POOLS: usize = 0x0e3e_1f28;
const ALLOCATED_POOLS: usize = 0x0e3e_1f30;
const PHYSICAL_CAPACITIES: usize = 0x0e7c_bb30;
const VIEW_CAPACITIES: usize = 0x0e7c_bb38;
// Node strides from the pool initializers 03E0FAA0 (0x30), 03E0FD90 (0x40,
// shared by 1F08/1F10) and 03E0FEA0 (0x28).
const PHYSICAL_STRIDE: usize = 0x30;
const DEFERRED_STRIDE: usize = 0x40;
const FINAL_STRIDE: usize = 0x28;
const KIND_MASK: u16 = 0x1f80;
const TEXTURE_KIND: u16 = 0x0980;
const TYPED_BUFFER_KIND: u16 = 0x1600;

pub(crate) const STATUS_NATIVE: u32 = 1;
pub(crate) const STATUS_REJECT: u32 = 2;
pub(crate) const STATUS_ALLOCATION: u32 = 3;

/// Native allocation or device-limit failure. Takes the stock planner's
/// NULL-result assertion class (`0852FEFC`), never a fabricated success.
#[derive(Debug)]
struct AllocationFailure(String);

impl std::fmt::Display for AllocationFailure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "native transient allocation failed: {}", self.0)
    }
}

impl std::error::Error for AllocationFailure {}

fn allocation(message: String) -> anyhow::Error {
    anyhow::Error::new(AllocationFailure(message))
}

/// Identity of a placed transient resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TransientKey {
    /// Guest backing descriptor (node+0x10 value, kind/ID at +0x10/+0x12).
    Guest { backing: usize },
    /// Native owner without a guest backing: owner ELF cell plus ordinal.
    Native { cell: usize, ordinal: u16 },
}

/// Native replacement of the legacy `0E7BBC58` descriptor identity.
/// Valid only for its placement generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NativeDescriptorId {
    pub(crate) generation: u64,
    pub(crate) ordinal: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacedHandle {
    Image {
        image: vk::Image,
        format: vk::Format,
        extent: vk::Extent2D,
        /// Depth of a volume; 1 for a 2D image. `layers` is the Vulkan array size.
        depth: u32,
        layers: u32,
        mip_levels: u32,
        usage: vk::ImageUsageFlags,
    },
    Buffer {
        buffer: vk::Buffer,
        size: vk::DeviceSize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Residence {
    /// Bound into placement block `block` at `offset`; may alias others.
    Placed {
        memory: vk::DeviceMemory,
        block: usize,
        offset: vk::DeviceSize,
        size: vk::DeviceSize,
    },
    /// Existing native lease from an earlier producer; never re-bound.
    Prebound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ViewRole {
    /// `0E3D1F08` texture/typed views (stock `01BCADB0` edx=0, V#).
    Sampled,
    /// `0E3D1F10` views (stock `01BCADB0` edx=1, `025D1FC0/21D0`, `0135E150`).
    Storage,
    /// `0E3D1F18` color or depth attachment rebuild (`08517340`/`08517A80`).
    Attachment,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PlacedView {
    Image {
        view: vk::ImageView,
        format: vk::Format,
        range: vk::ImageSubresourceRange,
        components: vk::ComponentMapping,
    },
    /// A C16 storage record, possibly the stock whole-chain companion.
    /// A Vulkan storage image descriptor binds exactly one chosen level.
    G4StorageMips {
        bank: crate::startup_output::startup_transient_transition::G4MipViews,
        format: vk::Format,
        base_mip: u32,
        mips: u32,
    },
    /// Raw/structured alias as a storage-buffer range, not a texel view.
    Buffer {
        buffer: vk::Buffer,
        offset: vk::DeviceSize,
        range: vk::DeviceSize,
    },
    /// Typed texel-format alias (`VkBufferView`, uniform-texel role) over the placed buffer.
    /// Owned by the placement generation; the byte range stays valid as a storage fallback
    /// for consumers that bind the buffer directly.
    Texel {
        buffer: vk::Buffer,
        view: vk::BufferView,
        format: vk::Format,
        offset: vk::DeviceSize,
        range: vk::DeviceSize,
    },
}

/// Clone per consumer; retain `lease` in each recording until its fence.
#[derive(Clone)]
pub(crate) struct PlacedTransient {
    pub(crate) key: TransientKey,
    pub(crate) slot: usize,
    pub(crate) generation: u64,
    pub(crate) descriptor: NativeDescriptorId,
    pub(crate) first_pass: u32,
    pub(crate) last_pass: u32,
    pub(crate) handle: PlacedHandle,
    pub(crate) residence: Residence,
    /// Resources sharing memory with disjoint pass intervals.
    pub(crate) aliases: Vec<TransientKey>,
    lease: Arc<dyn Send + Sync>,
}

impl std::fmt::Debug for PlacedTransient {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("PlacedTransient")
            .field("key", &self.key)
            .field("slot", &self.slot)
            .field("generation", &self.generation)
            .field("descriptor", &self.descriptor)
            .field("passes", &(self.first_pass, self.last_pass))
            .field("handle", &self.handle)
            .field("residence", &self.residence)
            .field("aliases", &self.aliases)
            .finish()
    }
}

impl PlacedTransient {
    /// True if another resource shares this memory. Its contents are then
    /// undefined at every first use in a frame (resources.md 11956–11976).
    pub(crate) fn must_discard(&self) -> bool {
        !self.aliases.is_empty()
    }

    /// Call before the first recorded use in `pass`; the lease outlives the
    /// recording's fence, so memory and aliases retire on the frame timeline.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
        pass: u32,
    ) -> Result<()> {
        ensure!(
            (self.first_pass..=self.last_pass).contains(&pass),
            "transient {:?} recorded in pass {pass:#x} outside {:#x}..={:#x}",
            self.key,
            self.first_pass,
            self.last_pass
        );
        commands.retain(frame, Arc::clone(&self.lease))
    }

    /// First-use barrier for this frame. An aliased image starts from
    /// UNDEFINED; the source scope is every earlier command on the queue
    /// (synchronization.md: first scope includes prior submission order),
    /// covering the previous alias in this frame and the previous frame's
    /// later aliases. Single graphics queue only; cross-queue use needs a
    /// semaphore instead.
    pub(crate) fn first_use_image_barrier(
        &self,
        dst_stage: vk::PipelineStageFlags2,
        dst_access: vk::AccessFlags2,
        new_layout: vk::ImageLayout,
        current_layout: vk::ImageLayout,
    ) -> Result<vk::ImageMemoryBarrier2<'static>> {
        let PlacedHandle::Image {
            image,
            format,
            mip_levels,
            layers,
            ..
        } = self.handle
        else {
            bail!("transient {:?} is not an image", self.key);
        };
        let format_aspect = image_aspects(format);
        Ok(vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(dst_stage)
            .dst_access_mask(dst_access)
            .old_layout(if self.must_discard() {
                vk::ImageLayout::UNDEFINED
            } else {
                current_layout
            })
            .new_layout(new_layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(format_aspect)
                    .level_count(mip_levels)
                    .layer_count(layers),
            ))
    }

    /// First-use buffer barrier; the whole buffer overlaps the aliased range.
    pub(crate) fn first_use_buffer_barrier(
        &self,
        dst_stage: vk::PipelineStageFlags2,
        dst_access: vk::AccessFlags2,
    ) -> Result<vk::BufferMemoryBarrier2<'static>> {
        let PlacedHandle::Buffer { buffer, size } = self.handle else {
            bail!("transient {:?} is not a buffer", self.key);
        };
        Ok(vk::BufferMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(dst_stage)
            .dst_access_mask(dst_access)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(buffer)
            .offset(0)
            .size(size))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DepthPlanes {
    pub(crate) depth: PlacedView,
    pub(crate) stencil: Option<PlacedView>,
    /// F18 recipe +0xd/+0xe suppress the respective write addresses.
    pub(crate) depth_read_only: bool,
    pub(crate) stencil_read_only: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PlacedTransientView {
    pub(crate) view_record: usize,
    pub(crate) role: ViewRole,
    pub(crate) view: PlacedView,
    pub(crate) depth_planes: Option<DepthPlanes>,
    pub(crate) descriptor: NativeDescriptorId,
    pub(crate) backing: PlacedTransient,
}

impl PlacedView {
    fn g4_storage_level(self, relative_mip: u32) -> Result<(vk::ImageView, vk::ImageSubresourceRange)> {
        let Self::G4StorageMips { bank, base_mip, mips, .. } = self else {
            bail!("not a C16 G4 storage record");
        };
        let mip = base_mip.checked_add(relative_mip).context("G4 storage mip overflow")?;
        ensure!(relative_mip < mips && mip < bank.count, "C16 G4 storage mip outside view range");
        let view = *bank.levels.get(mip as usize).context("G4 storage bank bounds")?;
        ensure!(view != vk::ImageView::null(), "missing C16 G4 storage level");
        Ok((view, single_color_range().base_mip_level(mip)))
    }
}

impl PlacedTransientView {
    /// Lower an engine write to an explicitly selected level of its storage view.
    /// Return the exact subresource for the pass recorder's transition to GENERAL;
    /// retain the placement (and its root/view bank) through the recording fence.
    pub(crate) fn g4_storage_write(
        &self,
        title_image: *const u8,
        relative_mip: u32,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
        pass: u32,
    ) -> Result<(vk::Image, vk::ImageSubresourceRange, vk::DescriptorImageInfo)> {
        ensure!(self.role == ViewRole::Storage, "G4 write requires a storage record");
        let (view, range) = self.view.g4_storage_level(relative_mip)?;
        let PlacedHandle::Image { image, usage, .. } = self.backing.handle else {
            bail!("G4 write requires an image backing");
        };
        ensure!(usage.contains(vk::ImageUsageFlags::STORAGE), "G4 backing is not writable");
        let TransientKey::Guest { backing } = self.backing.key else {
            bail!("G4 write has no stock backing identity");
        };
        let PlacedView::G4StorageMips { bank, .. } = self.view else {
            bail!("not a C16 G4 storage record");
        };
        let current = resolve_transient_view(title_image, self.view_record, pass)?;
        ensure!(current.descriptor == self.descriptor && current.backing.key == self.backing.key,
            "stale G4 placement generation");
        let live = TEXTURES.lock().ok().context("transient texture owner lock poisoned")?
            .get(&(title_image.addr(), backing))
            .is_some_and(|texture| texture.image == image && texture.g4_mips == Some(bank));
        ensure!(live, "retired G4 mip backing");
        self.backing.retain_for_recording(commands, frame, pass)?;
        Ok((image, range, vk::DescriptorImageInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::GENERAL)))
    }
}

/// Native owners without a guest backing describe their resource here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeTransientDesc {
    Image {
        format: vk::Format,
        extent: vk::Extent2D,
        layers: u32,
        mip_levels: u32,
    },
    Buffer {
        size: vk::DeviceSize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Enrollment {
    serial: u64,
    slot: usize,
    desc: NativeTransientDesc,
    first_pass: u32,
    last_pass: u32,
}

struct Entry {
    descriptor: NativeDescriptorId,
    first_pass: u32,
    last_pass: u32,
    handle: PlacedHandle,
    residence: Residence,
    aliases: Vec<TransientKey>,
    lease: Arc<dyn Send + Sync>,
}

struct ViewEntry {
    backing: TransientKey,
    role: ViewRole,
    view: PlacedView,
    depth_planes: Option<DepthPlanes>,
    descriptor: NativeDescriptorId,
}

struct SlotPlacement {
    generation: u64,
    native_enrollments: BTreeMap<TransientKey, Enrollment>,
    resources: BTreeMap<TransientKey, Entry>,
    views: BTreeMap<usize, ViewEntry>,
}

/// Owns every Vulkan object created by one placement generation. Dropped
/// after the registry and every recording release it: views (aliases)
/// first, then images/buffers (roots), then the shared memory.
struct OwnedResources {
    device: ash::Device,
    views: Vec<vk::ImageView>,
    buffer_views: Vec<vk::BufferView>,
    images: Vec<vk::Image>,
    buffers: Vec<vk::Buffer>,
    memory: Vec<vk::DeviceMemory>,
}

impl Drop for OwnedResources {
    fn drop(&mut self) {
        // SAFETY: every handle was created on `device` by this generation and
        // the last lease (registry or recording fence) has been released.
        unsafe {
            for &view in &self.views {
                self.device.destroy_image_view(view, None);
            }
            for &view in &self.buffer_views {
                self.device.destroy_buffer_view(view, None);
            }
            for &image in &self.images {
                self.device.destroy_image(image, None);
            }
            for &buffer in &self.buffers {
                self.device.destroy_buffer(buffer, None);
            }
            for &memory in &self.memory {
                self.device.free_memory(memory, None);
            }
        }
    }
}

// Slot maps are only accessed under PLACEMENTS; recordings retain individual
// resource leases, not the slot map.
type Placements = BTreeMap<usize, BTreeMap<usize, SlotPlacement>>;

static PLACEMENTS: Mutex<Placements> = Mutex::new(BTreeMap::new());
static ENROLLED: Mutex<BTreeMap<(usize, TransientKey), Enrollment>> = Mutex::new(BTreeMap::new());
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NEXT_ENROLLMENT: AtomicU64 = AtomicU64::new(1);

fn placements() -> Result<std::sync::MutexGuard<'static, Placements>> {
    PLACEMENTS
        .lock()
        .ok()
        .context("transient placement registry lock poisoned")
}

/// Enroll a native-only transient for the next drain of `slot`. The owner
/// must withdraw it before its own teardown.
pub(crate) fn enroll_native_transient(
    image: *const u8,
    slot: usize,
    cell: usize,
    ordinal: u16,
    desc: NativeTransientDesc,
    first_pass: u32,
    last_pass: u32,
) -> Result<()> {
    ensure!(
        !image.is_null() && first_pass <= last_pass,
        "invalid native transient enrollment"
    );
    match desc {
        NativeTransientDesc::Image {
            format,
            extent,
            layers,
            mip_levels,
        } => ensure!(
            format != vk::Format::UNDEFINED
                && extent.width != 0
                && extent.height != 0
                && layers != 0
                && mip_levels != 0,
            "invalid native transient image"
        ),
        NativeTransientDesc::Buffer { size } => ensure!(size != 0, "empty native transient"),
    }
    let key = TransientKey::Native { cell, ordinal };
    let mut enrolled = ENROLLED
        .lock()
        .ok()
        .context("transient enrollment lock poisoned")?;
    let tag = (image.addr(), key);
    let serial = if let Some(known) = enrolled.get(&tag) {
        known.serial
    } else {
        NEXT_ENROLLMENT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()
            .context("native transient enrollment serial exhausted")?
    };
    let enrollment = Enrollment {
        serial,
        slot,
        desc,
        first_pass,
        last_pass,
    };
    if let Some(known) = enrolled.get(&tag) {
        ensure!(
            *known == enrollment,
            "native transient {key:?} requires withdrawal before replacement"
        );
    } else {
        enrolled.insert(tag, enrollment);
    }
    Ok(())
}

pub(crate) fn withdraw_native_transient(image: *const u8, cell: usize, ordinal: u16) -> Result<()> {
    ENROLLED
        .lock()
        .ok()
        .context("transient enrollment lock poisoned")?
        .remove(&(image.addr(), TransientKey::Native { cell, ordinal }));
    Ok(())
}

/// Build enrollment-only slots that stock's zero-physical-row branch never
/// visits. The existing per-slot bridge owns every mixed/guest slot; this
/// path must never replace a placement that contains a guest resource.
pub(crate) fn place_native_only_slots(image: usize) -> u32 {
    match build_native_only_slots(image) {
        Ok(()) => STATUS_NATIVE,
        Err(error) => {
            eprintln!("SkylineVice transient native-only placement: {error:#}");
            if error.downcast_ref::<AllocationFailure>().is_some() {
                STATUS_ALLOCATION
            } else {
                STATUS_REJECT
            }
        }
    }
}

fn build_native_only_slots(image: usize) -> Result<()> {
    ensure!(image != 0, "missing title image");
    let snapshot = || -> Result<BTreeMap<TransientKey, Enrollment>> {
        let enrolled = ENROLLED
            .lock()
            .ok()
            .context("transient enrollment lock poisoned")?;
        Ok(enrolled
            .iter()
            .filter_map(|(&(base, key), &enrollment)| (base == image).then_some((key, enrollment)))
            .collect())
    };
    let enrolled = snapshot()?;
    let mut groups = BTreeMap::<usize, BTreeMap<TransientKey, Enrollment>>::new();
    for (&key, &enrollment) in &enrolled {
        groups
            .entry(enrollment.slot)
            .or_default()
            .insert(key, enrollment);
    }
    if groups.is_empty() {
        return Ok(());
    }
    let mut builds = Vec::new();
    {
        let registry = placements()?;
        let current = registry.get(&image);
        for (slot, group) in groups {
            let old = current.and_then(|slots| slots.get(&slot));
            if let Some(old) = old {
                if old.native_enrollments == group {
                    continue;
                }
                bail!(
                    "slot {slot}: changed enrollment requires the original reset/replan boundary"
                );
            }
            builds.push((slot, group));
        }
    }
    // Do not hold the enrollment lock while entering the renderer device.
    if builds.is_empty() {
        return Ok(());
    }
    let built = with_startup_device(|instance, physical, device| unsafe {
        builds
            .into_iter()
            .map(|(slot, group)| {
                let sources = group
                    .into_iter()
                    .map(|(key, value)| (key, Source::Native(value)))
                    .collect();
                let new = build(
                    instance,
                    physical,
                    device,
                    sources,
                    Vec::new(),
                    &BTreeMap::new(),
                    &BTreeSet::new(),
                    &BTreeMap::new(),
                    &mut ViewFailures::default(),
                )?;
                Ok((slot, new.placement))
            })
            .collect::<Result<Vec<_>>>()
    })
    .map_err(|error| {
        if error.to_string().contains("missing renderer device") {
            allocation(format!("{error:#}"))
        } else {
            error
        }
    })?;
    let enroll_lock = ENROLLED
        .lock()
        .ok()
        .context("transient enrollment lock poisoned")?;
    ensure!(
        enroll_lock
            .iter()
            .filter_map(|(&(base, key), &enrollment)| {
                (base == image).then_some((key, enrollment))
            })
            .eq(enrolled.into_iter()),
        "enrollments changed during native-only placement"
    );
    let mut registry = placements()?;
    let slots = registry.entry(image).or_default();
    ensure!(
        built.iter().all(|(slot, _)| !slots.contains_key(slot)),
        "native-only slots changed during the placement transaction"
    );
    slots.extend(built);
    Ok(())
}

fn entry_result(
    key: TransientKey,
    slot: usize,
    placement: &SlotPlacement,
    entry: &Entry,
) -> PlacedTransient {
    PlacedTransient {
        key,
        slot,
        generation: placement.generation,
        descriptor: entry.descriptor,
        first_pass: entry.first_pass,
        last_pass: entry.last_pass,
        handle: entry.handle,
        residence: entry.residence,
        aliases: entry.aliases.clone(),
        lease: Arc::clone(&entry.lease),
    }
}

/// Resolve a placed transient by key for a consumer running in `pass`.
pub(crate) fn resolve_transient(
    image: *const u8,
    key: TransientKey,
    pass: u32,
) -> Result<PlacedTransient> {
    let placed = find_placed_transient(image, key)?
        .with_context(|| format!("transient {key:?} has no native placement"))?;
    ensure!(
        (placed.first_pass..=placed.last_pass).contains(&pass),
        "transient {key:?} used in pass {pass:#x} outside {:#x}..={:#x}",
        placed.first_pass,
        placed.last_pass
    );
    Ok(placed)
}

/// Pin the exact published generation when constructing an engine alias.
/// Unlike a recording lookup, construction does not occur inside a pass.
pub(crate) fn find_placed_transient(
    image: *const u8,
    key: TransientKey,
) -> Result<Option<PlacedTransient>> {
    let enrolled = match key {
        TransientKey::Guest { .. } => None,
        TransientKey::Native { .. } => Some(
            ENROLLED
                .lock()
                .ok()
                .context("transient enrollment lock poisoned")?,
        ),
    };
    let enrollment = if let Some(enrolled) = enrolled.as_ref() {
        let Some(&known) = enrolled.get(&(image.addr(), key)) else {
            return Ok(None);
        };
        Some(known)
    } else {
        None
    };
    let registry = placements()?;
    Ok(registry.get(&image.addr()).and_then(|slots| {
        slots.iter().find_map(|(&slot, placement)| {
            let entry = placement.resources.get(&key)?;
            if enrollment
                .is_some_and(|known| placement.native_enrollments.get(&key) != Some(&known))
            {
                return None;
            }
            Some(entry_result(key, slot, placement, entry))
        })
    }))
}

/// Resolve the backing behind a guest wrapper/root record (`wrapper+8`).
///
/// # Safety
/// `wrapper` is a live title view or root record.
pub(crate) unsafe fn resolve_transient_wrapper(
    image: *const u8,
    wrapper: *const u8,
    pass: u32,
) -> Result<PlacedTransient> {
    ensure!(!wrapper.is_null(), "missing transient wrapper");
    let backing: usize = unsafe { read(wrapper, 8) };
    ensure!(backing != 0, "transient wrapper has no backing");
    resolve_transient(image, TransientKey::Guest { backing }, pass)
}

/// Resolve a deferred or final view materialized by the native drain.
/// `view_record` is the queued node's +0x10 value.
pub(crate) fn resolve_transient_view(
    image: *const u8,
    view_record: usize,
    pass: u32,
) -> Result<PlacedTransientView> {
    let registry = placements()?;
    let slots = registry
        .get(&image.addr())
        .context("no native transient placement for this title image")?;
    let (&slot, placement, view) = slots
        .iter()
        .find_map(|(slot, placement)| Some((slot, placement, placement.views.get(&view_record)?)))
        .with_context(|| {
            format!("view record {view_record:#x} was not materialized by a native drain")
        })?;
    let entry = placement
        .resources
        .get(&view.backing)
        .context("view lost its backing")?;
    ensure!(
        (entry.first_pass..=entry.last_pass).contains(&pass),
        "view {view_record:#x} outside backing pass range"
    );
    Ok(PlacedTransientView {
        view_record,
        role: view.role,
        view: view.view,
        depth_planes: view.depth_planes.clone(),
        descriptor: view.descriptor,
        backing: entry_result(view.backing, slot, placement, entry),
    })
}

/// The materialized view of `view_record` in any live placement, without a pass check: the reader
/// choke does not know the recording's pass (the first-use barrier of the backing still applies).
/// `None` for an unknown record, an unplaced registry or a poisoned lock.
pub(crate) fn find_placed_view(image: *const u8, view_record: usize) -> Option<PlacedTransientView> {
    let registry = placements().ok()?;
    let slots = registry.get(&image.addr())?;
    let (&slot, placement, view) = slots
        .iter()
        .find_map(|(slot, placement)| Some((slot, placement, placement.views.get(&view_record)?)))?;
    let entry = placement.resources.get(&view.backing)?;
    Some(PlacedTransientView {
        view_record,
        role: view.role,
        view: view.view,
        depth_planes: view.depth_planes.clone(),
        descriptor: view.descriptor,
        backing: entry_result(view.backing, slot, placement, entry),
    })
}

// w2-14: 0629EF9B reaches the common deferred view destructor at 08521AA0.
// A placed alias can outlive that guest record in an in-flight command. Remove
// the lookup before stock reuses the address, but leave the resource and its
// Vulkan handles pinned to their placement/recording leases.
fn remove_placed_view(registry: &mut Placements, image: usize, view: usize) -> bool {
    let mut removed = false;
    if let Some(slots) = registry.get_mut(&image) {
        for placement in slots.values_mut() {
            removed |= placement.views.remove(&view).is_some();
        }
    }
    removed
}

pub(crate) fn retire_placed_view(image: usize, view: usize) -> Result<bool> {
    let mut registry = placements()?;
    Ok(remove_placed_view(&mut registry, image, view))
}

/// Retire all generations of `image`. In-flight recordings keep their leases.
pub(crate) fn retire_transient_placements(image: *const u8) -> Result<bool> {
    let retired = placements()?.remove(&image.addr());
    let any = retired.as_ref().is_some_and(|slots| !slots.is_empty());
    drop(retired);
    Ok(any)
}

// ---------------------------------------------------------------- guest

#[cfg(test)]
mod w2_14 {
    use super::*;

    #[test]
    fn deferred_destroy_unpublishes_only_the_exact_view_in_this_image() {
        let slot = || SlotPlacement {
            generation: 1,
            native_enrollments: BTreeMap::new(),
            resources: BTreeMap::new(),
            views: [0x1000, 0x2000].into_iter().map(|view| (view, ViewEntry {
                backing: TransientKey::Guest { backing: 0x3000 },
                role: ViewRole::Storage,
                view: PlacedView::Buffer { buffer: vk::Buffer::null(), offset: 0, range: 16 },
                depth_planes: None,
                descriptor: NativeDescriptorId { generation: 1, ordinal: 7 },
            })).collect(),
        };
        let mut registry = BTreeMap::from([
            (1, BTreeMap::from([(0, slot())])),
            (2, BTreeMap::from([(0, slot())])),
        ]);
        assert!(remove_placed_view(&mut registry, 1, 0x1000));
        assert!(!remove_placed_view(&mut registry, 1, 0x1000));
        assert!(registry[&1][&0].views.contains_key(&0x2000));
        assert!(registry[&2][&0].views.contains_key(&0x1000));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TextureShape {
    width: u16,
    height: u16,
    layers: u16,
    dimension: u8,
    format: u8,
    samples: u8,
    mips: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BufferShape {
    elements: u32,
    stride: u32,
    size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GuestShape {
    Texture(TextureShape),
    Buffer(BufferShape),
}

#[derive(Clone, Copy, Debug)]
struct GuestRow {
    backing: usize,
    kind: u16,
    id: u16,
    usage: u16,
    first: u32,
    last: u32,
    shape: GuestShape,
}

/// Stock buffer size rule (08530CD0..08530CF1): count*stride, plus 16 when
/// usage bit 4 is set, rounded to 16 or 32 bytes.
fn stock_buffer_size(elements: u32, stride: u32, usage: u16) -> Option<u64> {
    let extra = u64::from(usage & 0x10);
    let raw = u64::from(elements).checked_mul(u64::from(stride))?;
    let mask = 0xf | extra;
    Some((raw + extra + 0xf) & !mask)
}

unsafe fn tag_two_entry(backing: usize) -> Option<usize> {
    let mut entry: usize = unsafe { read(backing as *const u8, 0x30) };
    for _ in 0..64 {
        if entry == 0 {
            return None;
        }
        let link: usize = unsafe { read(entry as *const u8, 0) };
        if link & 7 == 2 {
            return Some(entry);
        }
        entry = link & !7;
    }
    None
}

/// # Safety
/// The stock drain has collected `count` live records under its lock and
/// still owns the slot lists (`0852FEE8`).
unsafe fn decode_rows(
    image: *const u8,
    slot: usize,
    rows: *const [usize; 3],
    count: usize,
) -> Result<(Vec<GuestRow>, Option<anyhow::Error>)> {
    ensure!(
        !image.is_null() && !rows.is_null() && count != 0,
        "missing stock transient planner input (pool {slot}, count {count})"
    );
    let pool = unsafe {
        PlannerPool::read(
            image,
            slot,
            (*PHYSICAL_POOLS),
            PHYSICAL_CAPACITIES,
            PHYSICAL_STRIDE,
        )?
    };
    ensure!(
        count == unsafe { pool.count()? },
        "transient pool {slot} changed during scratch collection (count {count})"
    );
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(count);
    let mut failure = None;
    for index in 0..count {
        let decoded = (|| -> Result<GuestRow> {
            // Only the first scratch word is initialized before 08530C20.
            let record = unsafe { rows.add(index).cast::<*const u8>().read_unaligned() };
            let node = record.addr().wrapping_sub(0x10);
            let ordinal = pool
                .ordinal(node)
                .filter(|ordinal| seen.insert(*ordinal))
                .with_context(|| {
                    format!("transient pool {slot}, row {index}: invalid or repeated node {record:p}")
                })?;
            let backing: usize = unsafe { read(record, 0) };
            ensure!(
                backing != 0,
                "transient pool {slot}, row {index}, node {ordinal}: missing stock backing"
            );
            let pointer = backing as *const u8;
            let [kind, id] = unsafe { read::<[u16; 2]>(pointer, 0x10) };
            let usage: u16 = unsafe { read(pointer, 0x0e) };
            let [first, last] = unsafe { read::<[u32; 2]>(record, 0x10) };
            ensure!(
                first <= last && id != 0,
                "transient pool {slot}, row {index}: backing {backing:#x} ID {id:04x} passes {first:#x}..={last:#x}"
            );
            ensure!(
                unsafe { tag_two_entry(backing) } == Some(node + 0x18),
                "transient pool {slot}, row {index}: backing {backing:#x} tag-2 entry is not node {node:#x}+0x18"
            );
            let shape = if kind & KIND_MASK == TEXTURE_KIND {
                let [width, height, layers] = unsafe { read::<[u16; 3]>(pointer, 0x38) };
                GuestShape::Texture(TextureShape {
                    width,
                    height,
                    layers,
                    dimension: unsafe { read(pointer, 0x3e) },
                    format: unsafe { read(pointer, 0x3f) },
                    samples: unsafe { read(pointer, 0x41) },
                    mips: unsafe { read(pointer, 0x42) },
                })
            } else {
                let elements: u32 = unsafe { read(pointer, 0x08) };
                let stride = u32::from(unsafe { read::<u16>(pointer, 0x0c) } & 0xfff);
                let size = stock_buffer_size(elements, stride, usage)
                    .filter(|&size| size != 0)
                    .with_context(|| {
                        format!("transient pool {slot}, row {index}: buffer {backing:#x} {elements}x{stride} has no storage")
                    })?;
                GuestShape::Buffer(BufferShape {
                    elements,
                    stride,
                    size,
                })
            };
            Ok(GuestRow {
                backing,
                kind,
                id,
                usage,
                first,
                last,
                shape,
            })
        })();
        match decoded {
            Ok(row) => out.push(row),
            Err(error) if failure.is_none() => failure = Some(error),
            Err(_) => {}
        }
    }
    Ok((out, failure))
}

fn image_aspects(format: vk::Format) -> vk::ImageAspectFlags {
    use vk::{Format as F, ImageAspectFlags as A};
    match format {
        F::D16_UNORM | F::X8_D24_UNORM_PACK32 | F::D32_SFLOAT => A::DEPTH,
        F::S8_UINT => A::STENCIL,
        F::D16_UNORM_S8_UINT | F::D24_UNORM_S8_UINT | F::D32_SFLOAT_S8_UINT => {
            A::DEPTH | A::STENCIL
        }
        _ => A::COLOR,
    }
}

fn texture_format(code: u8, usage: u16) -> Option<EngineVkFormat> {
    if usage & 0x40 != 0 {
        // F18 chooses the depth/plane builder on this bit, regardless of
        // bit 7 (stock first drain has 14/C8, 14/1C8 and 76/C8).
        // A depth backing still cannot satisfy a color or storage-image view.
        return if usage & 0x20 == 0 {
            engine_depth_attachment_to_vk(code)
        } else {
            None
        };
    }
    // 0x14 reserves a 64-bit engine stride. Its color-table row describes
    // only the R32 plane; without the depth role the full backing is unproven.
    if code == 0x14 {
        return None;
    }
    let mapped = if usage & 0x20 != 0 && code == 0x57 {
        engine_bgra_attachment_to_vk(code)?
    } else {
        engine_format_to_vk(code, 0)?
    };
    (mapped.block_extent.width == 1 && mapped.block_extent.height == 1).then_some(mapped)
}

/// r221: whether the keyed owner listed `view_format` in the image's format list for
/// this role. Storage additionally needs the image's STORAGE usage
/// (`KeyedImageInfo::views_as_storage`); the caller checks the view format's
/// STORAGE_IMAGE feature. Unlisted formats keep the refusal.
fn prebound_owner_lists(
    keyed: Option<&crate::startup_prim_keyedtarget::KeyedImageInfo>,
    view_format: vk::Format,
    role: ViewRole,
) -> bool {
    keyed.is_some_and(|info| match role {
        ViewRole::Storage => info.views_as_storage(view_format),
        _ => info.views_as(view_format),
    })
}

fn identity(components: vk::ComponentMapping) -> bool {
    [components.r, components.g, components.b, components.a] == [vk::ComponentSwizzle::IDENTITY; 4]
}

#[derive(Clone, Copy, Debug)]
enum ViewRecipe {
    Texture {
        base_mip: u32,
        mips: u32,
        base_layer: u32,
        layers: u32,
        mode: u8,
        selector: u32,
        format_override: Option<EngineVkFormat>,
        view_type: vk::ImageViewType,
    },
    Buffer {
        first: u32,
        count: u32,
        stride: u32,
    },
    /// Typed texel-format view of a sampled buffer (the 014CA270 typed lane), byte range.
    Texel {
        format: vk::Format,
        offset: u32,
        len: u32,
        elem: u32,
    },
    Attachment {
        mip: u32,
        first_layer: u32,
        layers: u32,
        engine_format: u8,
    },
    DepthAttachment {
        mip: u32,
        first_layer: u32,
        layers: u32,
        depth_read_only: bool,
        stencil_read_only: bool,
    },
    /// Final rebuild of a prebound color target, resolved under the list
    /// lock through the existing owner (`resolve_transient_color_rebuild`)
    /// or its published attachment view.
    PreboundColor {
        view: vk::ImageView,
        format: vk::Format,
    },
    // Exact, full-range storage companion created by the native image owner.
    PreboundStorageAlias { format: vk::Format },
}

#[derive(Clone, Copy, Debug)]
struct GuestView {
    role: ViewRole,
    record: usize,
    backing: usize,
    recipe: ViewRecipe,
    origin: ViewOrigin,
}

#[derive(Clone, Copy, Debug)]
struct ViewOrigin {
    slot: usize,
    role: ViewRole,
    index: usize,
    record: usize,
    backing: usize,
    bytes: [u8; 0x28],
    len: usize,
}

impl ViewOrigin {
    fn new(slot: usize, role: ViewRole, index: usize, record: usize, backing: usize, fields: &[u8]) -> Self {
        let mut bytes = [0; 0x28];
        bytes[..fields.len()].copy_from_slice(fields);
        Self { slot, role, index, record, backing, bytes, len: fields.len() }
    }
}

#[derive(Default)]
struct ViewFailures(Vec<(ViewOrigin, anyhow::Error)>);

impl ViewFailures {
    fn add(&mut self, origin: ViewOrigin, reason: anyhow::Error) {
        self.0.push((origin, reason));
    }

    fn finish_with(mut self, mut log: impl FnMut(&str)) -> Result<()> {
        self.0.sort_by_key(|(o, _)| (o.slot, o.role as u8, o.index));
        for (o, reason) in &self.0 {
            log(&format!(
                "SkylineVice transient placement unlowered: slot {} {:?} view {} record {:#x} backing {:#x} recipe={:02x?}: {:#}",
                o.slot, o.role, o.index, o.record, o.backing, &o.bytes[..o.len], reason,
            ));
        }
        if self.0.is_empty() {
            Ok(())
        } else {
            // Return the first view error in stock list order, retaining the
            // original reject vs. allocation failure class through context.
            let count = self.0.len();
            Err(self.0.remove(0).1.context(format!("{count} unlowered transient view(s)")))
        }
    }
}

/// Owner identity for a prebound refusal: publishing module/line (or keyed producer
/// ELF VA and planner key), native format and the usage placement saw.
fn describe_prebound(
    root: &TransientTexture,
    keyed: Option<&crate::startup_prim_keyedtarget::KeyedImageInfo>,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
) -> String {
    let keyed = keyed.map_or(String::new(), |info| format!(
        " keyed_producer ELF {:08X} key {:#010x} keyed_usage {:?}", info.caller, info.key, info.usage));
    format!("{} native_format {format:?} placement_usage {usage:?}{keyed}", root.describe_owner())
}

fn attachment_layer_limit(volume: bool, layers_or_depth: u32, mip: u32) -> u32 {
    if volume { layers_or_depth.checked_shr(mip).unwrap_or(0).max(1) } else { layers_or_depth }
}

/// F18 packs one mip and an inclusive layer interval (085174C1..751E,
/// 08517B52..7C03). Do not clamp an invalid request to a different layer.
fn attachment_range(shape: TextureShape, mip: u32, first_layer: u32, layers: u32) -> Result<vk::ImageSubresourceRange> {
    let limit = attachment_layer_limit(shape.dimension == 3, u32::from(shape.layers), mip);
    ensure!(matches!(shape.dimension, 1 | 3) && mip < u32::from(shape.mips) && layers != 0
        && first_layer.checked_add(layers).is_some_and(|end| end <= limit),
        "invalid F18 range: mip {mip}, layers {first_layer}+{layers}, backing {shape:?}");
    Ok(single_color_range().base_mip_level(mip).base_array_layer(first_layer).layer_count(layers))
}

/// Clamp a texture view like `085301A1..0853021E` / `085307A8..08530826`.
/// The 3D branches (`08530656`/`08530A58`) normalize the array size to one;
/// the backing count remains the volume depth, not an array-layer count.
fn texture_recipe(fields: &[u8; 0x1c], shape: TextureShape) -> Result<ViewRecipe> {
    let word = |at: usize| u32::from_le_bytes(fields[at..at + 4].try_into().unwrap());
    let (mode, dimension, format) = (fields[0x18], fields[0x19], fields[0x1a]);
    ensure!(
        mode <= 2 && (mode == 0 || format == 0 || format == shape.format),
        "texture view mode {mode:#x} dimension {dimension:#x} format {format:#x} is not lowered (backing format {:#x})",
        shape.format
    );
    let mips = u32::from(shape.mips);
    let faces = u32::from(shape.layers);
    // 01BCAFCF / 01BCAFEB explicitly select 2D / 2D array, and
    // 08530725 divides by six for a cube recipe. The 0x0B volume
    // arm keeps stock Z bookkeeping; Vulkan selects the whole mip depth.
    let view_type = match (dimension, shape.dimension) {
        (0 | 0x0b, 3) => Some(vk::ImageViewType::TYPE_3D),
        (0 | 2 | 3, 0) | (0 | 4 | 6, 1) | (0 | 4 | 6 | 8, 2) =>
            engine_view_type_to_vk(dimension, shape.dimension, faces),
        _ => None,
    }
    .with_context(|| format!("texture view dimension {dimension:#x} over backing dimension {:#x} is not lowered", shape.dimension))?;
    let face_stride = if matches!(view_type, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
    let layers = match (dimension, shape.dimension) {
        (0x0b, 3) => faces,
        (_, 3) => 1,
        _ => faces / face_stride,
    };
    ensure!(mips != 0 && layers != 0, "view over empty texture");
    let base_mip = word(4).min(mips - 1);
    let base_layer = word(0xc).min(layers - 1);
    let end_mip = base_mip + word(8).min(mips - base_mip);
    // 01BCB05F..8F encodes first mip=max(clamped first, recipe+0x14),
    // without extending the normalized exclusive end.
    let base_mip = base_mip.max(word(0x14));
    let layers = word(0x10).min(layers - base_layer);
    ensure!(base_mip < end_mip && layers != 0, "empty normalized texture view range");
    let mips = end_mip - base_mip;
    // The AGC type-10 volume descriptor consumes mip fields but does not
    // encode an array range (01BCB096..125). Normalize the 3D view to one
    // Vulkan array layer, even when 0x0B clamped the stock range in Z units.
    if matches!(view_type, vk::ImageViewType::TYPE_1D | vk::ImageViewType::TYPE_2D | vk::ImageViewType::CUBE) {
        ensure!(layers == 1, "non-array view selects {layers} layers");
    }
    Ok(ViewRecipe::Texture {
        base_mip,
        mips,
        base_layer: if shape.dimension == 3 { 0 } else { base_layer * face_stride },
        layers: if shape.dimension == 3 { 1 } else { layers * face_stride },
        mode,
        selector: word(0),
        format_override: None,
        view_type,
    })
}

/// F08 0853021E and F10 08530826 substitute the backing format only for
/// an absent format byte. 08516D84 passes the full recipe dword on ordinary
/// roots; the usage-0x20 path at 08516DC6 calls 00256950 with selector 2.
fn color_recipe_override(
    fields: &[u8; 0x1c], shape: TextureShape, usage: u16, alternate: u8, packed_rgba8: bool,
) -> Result<Option<EngineVkFormat>> {
    if fields[0x18] != 0 {
        return Ok(None);
    }
    let requested = fields[0x1a];
    let selector = u32::from_le_bytes(fields[..4].try_into().unwrap());
    let ordinary_selector = if usage & 0x20 != 0 { 2 } else { selector };
    let use_alternate = fields[0x1b] == 1 && alternate != 0;
    let code = if use_alternate { alternate } else if requested == 0 { shape.format } else { requested };
    if !use_alternate && code == shape.format {
        if code == 0x3d && sampled_recipe_format_to_vk(code, ordinary_selector).is_none() {
            return Err(allocation(format!("0x3D recipe selector {ordinary_selector:#x} has no proven native route")));
        }
        return Ok(None);
    }
    let view = if use_alternate {
        alternate_recipe_format_to_vk(code, selector)
    } else {
        sampled_recipe_format_to_vk(code, ordinary_selector)
    }.ok_or_else(|| allocation(format!("no native view for engine format {code:#x} selector {selector:#x}")))?;
    if packed_rgba8 || !texture_format(shape.format, usage)
        .is_some_and(|root| recipe_view_formats_compatible(root, view))
    {
        return Err(allocation(format!("incompatible view format {code:#x} over backing format {:#x}", shape.format)));
    }
    Ok(Some(view))
}

fn depth_attachment_layer_count(shape: TextureShape, first_layer: u32, requested: u32) -> u32 {
    if requested == 0xfff && first_layer == 0 && shape.layers == 1 {
        // 03869ADA: the whole single layer. Stock keeps 0xFFF in the queued recipe.
        1
    } else {
        requested
    }
}

/// Lower the buffer range before the stock descriptors encode it.
fn buffer_recipe(
    role: ViewRole, kind: u16, usage: u16, first: u32, count: u32,
    typed: u32, shape: BufferShape,
) -> Result<ViewRecipe> {
    buffer_recipe_with_bits(role, kind, usage, first, count, typed, shape, &[])
}

#[allow(clippy::too_many_arguments)]
fn buffer_recipe_with_bits(
    role: ViewRole, kind: u16, usage: u16, first: u32, count: u32,
    typed: u32, shape: BufferShape, bits: &[u32],
) -> Result<ViewRecipe> {
    ensure!(role != ViewRole::Attachment, "buffer recipe cannot be an attachment");
    let structured = kind & KIND_MASK == TYPED_BUFFER_KIND;
    if !structured && role == ViewRole::Storage {
        // 0135E42D's explicit byte view precedes the format-driven arms.
        if typed == 1 {
            let desc = crate::sched::row252_bufview::BufferDesc {
                elements: shape.elements, stride: shape.stride, kind_word: u32::from(kind),
            };
            let (first, count) = crate::sched::row252_bufview::clamp_request(&desc, 1, first, count)?;
            ensure!(count != 0, "empty storage byte view");
            return Ok(ViewRecipe::Buffer { first, count, stride: 1 });
        }
    }
    let buffer_kind = (kind >> 7) & 0x3f;
    let request_stride = if typed == 0 {
        shape.stride
    } else if structured || matches!(buffer_kind, 19 | 39 | 44 | 45) {
        typed
    } else {
        let selector = typed as u8;
        ensure!((selector as i8) > 0, "invalid F10 view format word {typed:#x}");
        bits.get(usize::from(selector - 1)).context("F10 view format not in bits table")? >> 3
    };
    let desc = crate::sched::row252_bufview::BufferDesc {
        elements: shape.elements, stride: shape.stride, kind_word: u32::from(kind),
    };
    let (first, count) = crate::sched::row252_bufview::clamp_request(&desc, request_stride, first, count)?;
    if !structured && role == ViewRole::Storage {
        // 0135E21C / 0135E387: raw kind uses dword-scaled first and retains
        // the entire backing length; a nonzero start must still fit natively.
        if kind & KIND_MASK == 0x1380 {
            let start = first.checked_mul(4).context("F10 raw first overflow")?;
            let offset = start.checked_mul(request_stride).context("F10 raw offset overflow")?;
            let len = shape.elements.checked_mul(shape.stride).context("F10 raw length overflow")?;
            ensure!(len != 0 && u64::from(offset) + u64::from(len) <= shape.size,
                "F10 raw view extends past its backing");
            return Ok(ViewRecipe::Buffer { first: offset, count: len, stride: 1 });
        }
        // 0135E26D..0135E303: zero inherits the kind selector (except 0x2d);
        // explicit nonzero chooses the low byte, and routing is fixed at 2.
        let code = if typed != 0 { typed as u8 } else if buffer_kind == 0x2d { 0 } else { buffer_kind as u8 };
        // 0x2D -> zero format denotes this keyed untyped range, not a
        // numeric reinterpretation and not a zero-sized view.
        if typed == 0 && buffer_kind == 0x2d {
            ensure!(count != 0, "empty keyed F10 storage range");
            return Ok(ViewRecipe::Buffer { first, count, stride: shape.stride });
        }
        let mapped = sampled_recipe_format_to_vk(code, 2)
            .filter(|m| m.block_extent.width == 1 && m.block_extent.height == 1 && identity(m.swizzle))
            .with_context(|| format!("F10 storage buffer code {code:#x} has no exact native texel format"))?;
        let elem = mapped.bytes_per_block;
        let offset = first.checked_mul(request_stride).context("F10 texel offset overflow")?;
        let len = count.checked_mul(elem).context("F10 texel length overflow")?;
        ensure!(len != 0 && offset % elem == 0 && u64::from(offset) + u64::from(len) <= shape.size,
            "F10 texel view {offset:#x}+{len:#x} is unaligned, empty or exceeds the backing");
        return Ok(ViewRecipe::Texel { format: mapped.format, offset, len, elem });
    }
    // F08 clamps in request units but its inline builders encode in backing
    // units (085303B5/085304AF); F10 pool encoders use the request stride.
    let stride = if role == ViewRole::Sampled { shape.stride } else { request_stride };
    let offset = first.checked_mul(stride).context("buffer view byte offset overflow")?;
    let len = count.checked_mul(stride).context("buffer view byte length overflow")?;
    ensure!(len != 0 && u64::from(offset) + u64::from(len) <= shape.size,
        "{role:?} view {first}+{count} elements at stride {stride} exceeds the backing or is empty");
    // 085304B5 and 025D2218 choose UINT index descriptors only for 2/4
    // bytes. Larger/smaller strides on the same lane describe raw bytes.
    if structured && usage & 2 != 0 && matches!(stride, 2 | 4) {
        let code = if stride == 2 { 0x39 } else { 0x2a };
        let mapped = engine_format_to_vk(code, 0).context("missing stock UINT index view format")?;
        return Ok(ViewRecipe::Texel { format: mapped.format, offset, len, elem: stride });
    }
    ensure!(
        !structured || role != ViewRole::Storage || usage & 2 != 0 || typed <= 0x3fff,
        "F10 structured stride {typed:#x} exceeds its 14-bit descriptor field"
    );
    Ok(ViewRecipe::Buffer { first, count, stride })
}

// ---------------------------------------------------------------- w2-08
#[cfg(test)]
mod w2_08_tests {
    use super::*;

    #[test]
    fn keyed_rt_alias_uses_the_existing_f10_buffer_range() {
        // 063F01D7 creates a keyed root; 063F01FB queues the zero-selector
        // whole-root view. This pins allocation/binding geometry only.
        let producer = sv_core::sym!("Row180PhG1AnchorsAnchor81") as u32;
        assert_eq!(
            unsafe { crate::startup_prim_keyedtarget::route(0, crate::startup_prim_keyedtarget::BUFFER_ENTRY, crate::startup_prim_keyedtarget::PE + producer as usize, 0) },
            crate::startup_prim_keyedtarget::Caller::Title(producer),
        );
        let shape = BufferShape { elements: 0x8000, stride: 0x20, size: 0x100000 };
        let recipe = buffer_recipe(ViewRole::Storage, 0x1681, 0x88, 0, u32::MAX, 0, shape)
            .unwrap_or_else(|e| panic!("F10 alias 0x{:08X}: {e:#}", 0x063F_0200));
        assert!(matches!(recipe, ViewRecipe::Buffer { first: 0, count: 0x8000, stride: 0x20 }));
    }
    #[test]
    fn index_buffer_recipes_keep_their_distinct_stride_units() -> Result<()> {
        let shape = BufferShape { elements: 16, stride: 4, size: 64 };
        assert!(matches!(buffer_recipe(ViewRole::Sampled, 0x1600, 2, 1, 4, 8, shape)?,
            ViewRecipe::Texel { format: vk::Format::R32_UINT, offset: 4, len: 16, elem: 4 }));
        assert!(matches!(buffer_recipe(ViewRole::Storage, 0x1600, 2, 1, 12, 2, shape)?,
            ViewRecipe::Texel { format: vk::Format::R16_UINT, offset: 2, len: 24, elem: 2 }));
        assert!(matches!(buffer_recipe(ViewRole::Storage, 0x1600, 2, 1, 4, 8, shape)?,
            ViewRecipe::Buffer { first: 1, count: 4, stride: 8 }));
        assert!(matches!(buffer_recipe(ViewRole::Storage, 0x0100, 0x80, 2, 3, 1, shape)?,
            ViewRecipe::Buffer { first: 2, count: 3, stride: 1 }));
        let mut bits = [0; 0x7f];
        bits[0x39 - 1] = 16;
        assert!(matches!(buffer_recipe_with_bits(ViewRole::Storage, 0x1500, 0x80,
            1, 12, 0x39, shape, &bits)?,
            ViewRecipe::Texel { format: vk::Format::R16_UINT, offset: 2, len: 24, elem: 2 }));
        assert!(buffer_recipe(ViewRole::Sampled, 0x1600, 2, 1, 80, 2, shape).is_err());
        Ok(())
    }

}

struct ListGuard(TitleLockOperation, *mut u8);

impl Drop for ListGuard {
    fn drop(&mut self) {
        unsafe { (self.0)(self.1) }
    }
}

/// # Safety
/// Called from the drain thread at `0852FEF2`; all queued nodes are live.
unsafe fn decode_views(
    image: *const u8,
    slot: usize,
    shapes: &BTreeMap<usize, (u16, u16, GuestShape)>,
    prebound: &BTreeMap<usize, TransientTexture>,
    packed_rgba8: &BTreeSet<usize>,
) -> Result<(Vec<GuestView>, ViewFailures, Option<anyhow::Error>)> {
    let (lock, unlock, _) = unsafe { frame_ring_lock(image.cast_mut()) };
    let mut out = Vec::new();
    let mut failures = ViewFailures::default();
    let mut pool_failure = None;
    for (pool_rva, stride, role) in [
        ((*SAMPLED_VIEWS), DEFERRED_STRIDE, ViewRole::Sampled),
        ((*STORAGE_VIEWS), DEFERRED_STRIDE, ViewRole::Storage),
        (FINAL_VIEWS, FINAL_STRIDE, ViewRole::Attachment),
    ] {
        let pool_result = (|| -> Result<()> {
            let pool = unsafe { PlannerPool::read(image, slot, pool_rva, VIEW_CAPACITIES, stride)? };
            let list = pool.address;
            unsafe { lock(list) };
            let _held = ListGuard(unlock, list);
            let count = unsafe { pool.count()? };
            let sentinel = list.addr() + 0x28;
            let mut node: usize = unsafe { read(list, 0x30) };
            for index in 0..count {
                ensure!(
                    pool.ordinal(node).is_some(),
                    "view pool {pool_rva:#x} slot {slot} entry {index}: node {node:#x} outside its slab"
                );
                let current = node as *const u8;
                node = unsafe { read(current, 8) };
                let record: usize = unsafe { read(current, 0x10) };
                let backing: usize = if record == 0 { 0 } else { unsafe { read(record as *const u8, 8) } };
                // Copy initialized recipe fields only; trailing storage in the
                // union is not part of the active recipe and may be uninitialized.
                let origin = if role == ViewRole::Attachment {
                    let (flags, usage) = if backing != 0 {
                        unsafe { (read::<u8>(record as *const u8, 0x12), read::<u16>(backing as *const u8, 0x0e)) }
                    } else {
                        (0, 0)
                    };
                    if flags & 1 == 0 && usage & 0x40 != 0 {
                        if flags & 0x80 == 0 {
                            let fields = unsafe { read::<[u8; 0x0f]>(current, 0x18) };
                            ViewOrigin::new(slot, role, index, record, backing, &fields)
                        } else {
                            let flags = unsafe { read::<[u8; 2]>(current, 0x25) };
                            ViewOrigin::new(slot, role, index, record, backing, &flags)
                        }
                    } else if usage & 0x20 != 0 {
                        let fields = unsafe { read::<[u8; 0x0d]>(current, 0x18) };
                        ViewOrigin::new(slot, role, index, record, backing, &fields)
                    } else {
                        ViewOrigin::new(slot, role, index, record, backing, &[])
                    }
                } else if let Some((_, _, shape)) = shapes.get(&backing) {
                    match shape {
                        GuestShape::Texture(_) => {
                            let a = unsafe { read::<[u8; 0x1c]>(current, 0x18) };
                            ViewOrigin::new(slot, role, index, record, backing, &a)
                        }
                        GuestShape::Buffer(_) => {
                            let a = unsafe { read::<[u8; 0x0c]>(current, 0x34) };
                            ViewOrigin::new(slot, role, index, record, backing, &a)
                        }
                    }
                } else {
                    ViewOrigin::new(slot, role, index, record, backing, &[])
                };
                let decoded = (|| -> Result<Option<GuestView>> {
                    ensure!(record != 0 && backing != 0, "missing view record or backing");
                    let attachment_flags = if role == ViewRole::Attachment {
                        // The stock walk classifies by wrapper flag/backing usage,
                        // not resource kind or membership. 08530B98's no-rebuild
                        // exit never asks for a placed resource or a descriptor.
                        let flags: u8 = unsafe { read(record as *const u8, 0x12) };
                        let usage: u16 = unsafe { read(backing as *const u8, 0x0e) };
                        if usage & 0x20 == 0 && (flags & 1 != 0 || usage & 0x40 == 0) {
                            return Ok(None);
                        }
                        Some(flags)
                    } else {
                        None
                    };
                    let context = || {
                        format!("slot {slot} {role:?} view {index} record {record:#x} backing {backing:#x}")
                    };
                    let &(kind, usage, shape) = shapes.get(&backing).with_context(|| {
                        format!("{}: backing is not a placed row of this slot", context())
                    })?;
                    let mut native_role = role;
                    let recipe = match (role, shape) {
                        (ViewRole::Attachment, GuestShape::Texture(texture)) => {
                            let flags = attachment_flags.context("missing F18 classification")?;
                            if flags & 1 == 0 && usage & 0x40 != 0 {
                                ensure!(
                                    flags & 0x80 == 0,
                                    "{}: alternate F18 rebuild 01BC9F70 is not lowered",
                                    context()
                                );
                                let [mip, first_layer, requested_layers] = unsafe { read::<[u32; 3]>(current, 0x18) };
                                ensure!(texture.dimension == 1, "{}: F18 depth requires a 2D image", context());
                                let layers = depth_attachment_layer_count(texture, first_layer, requested_layers);
                                let [format, ro_depth, ro_stencil] =
                                    unsafe { read::<[u8; 3]>(current, 0x24) };
                                attachment_range(texture, mip, first_layer, layers).with_context(context)?;
                                ensure!(ro_depth <= 1 && ro_stencil <= 1, "{}: invalid F18 depth access flags", context());
                                let mapped = texture_format(texture.format, usage).ok_or_else(|| {
                                    allocation(format!(
                                        "{}: unsupported F18 depth backing format {:#x}",
                                        context(),
                                        texture.format
                                    ))
                                })?;
                                ensure!(
                                    format == 0
                                        || engine_depth_attachment_to_vk(format)
                                            .is_some_and(|explicit| explicit.format == mapped.format),
                                    "{}: F18 depth format override {format:#x} does not match the backing",
                                    context()
                                );
                                return Ok(Some(GuestView {
                                    role, record, backing, origin,
                                    recipe: ViewRecipe::DepthAttachment {
                                        mip,
                                        first_layer,
                                        layers,
                                        depth_read_only: ro_depth != 0,
                                        stencil_read_only: ro_stencil != 0,
                                    },
                                }));
                            }
                            if usage & 0x20 == 0 {
                                return Ok(None); // stock 08530B98 skips the record
                            }
                            // 085174C1..CB uses {mip, first layer, layer count};
                            // 0851762B only overrides the backing format when nonzero.
                            let [mip, first_layer, layers] = unsafe { read::<[u32; 3]>(current, 0x18) };
                            let format: u8 = unsafe { read(current, 0x18 + 0x0c) };
                            attachment_range(texture, mip, first_layer, layers).with_context(context)?;
                            match prebound.get(&backing) {
                                Some(prebound) if [mip, first_layer, layers] == [0, 0, 1]
                                    && texture.layers == 1 && texture.mips == 1
                                    && (format == 0 || format == texture.format) => {
                                    let rebuilt = unsafe {
                                        resolve_transient_color_rebuild(
                                            image,
                                            record as *const u8,
                                            current.add(0x18),
                                        )
                                    };
                                    match rebuilt {
                                        Ok(color) => {
                                            ensure!(
                                                prebound.image == color.texture.image
                                                    && Arc::ptr_eq(&prebound.lease, &color.texture.lease),
                                                "{}: F18 color lease changed after the placement snapshot",
                                                context()
                                            );
                                            ViewRecipe::PreboundColor { view: color.view, format: color.format }
                                        }
                                        Err(_) => ViewRecipe::PreboundColor {
                                            view: prebound.views.attachment.with_context(|| {
                                                format!(
                                                    "{}: prebound target has no attachment view",
                                                    context()
                                                )
                                            })?,
                                            format: if packed_rgba8.contains(&backing) {
                                                vk::Format::R8G8B8A8_UNORM
                                            } else {
                                                texture_format(texture.format, usage)
                                                    .with_context(context)?.format
                                            },
                                        },
                                    }
                                }
                                _ => ViewRecipe::Attachment { mip, first_layer, layers, engine_format: format },
                            }
                        }
                        (ViewRole::Attachment, GuestShape::Buffer(_)) => {
                            bail!("{}: final rebuild over a buffer backing", context())
                        }
                        (_, GuestShape::Texture(texture)) => {
                            let fields = unsafe { read::<[u8; 0x1c]>(current, 0x18) };
                            if role == ViewRole::Storage
                                && let Some(alias) = prebound.get(&backing).and_then(|root| root.storage_alias)
                                && alias.record == record
                            {
                                // 01BCABF0 leaves the explicit view format intact, and
                                // canonicalizes 15 mips / 0xfff layers to 1 / 1 here.
                                let word = |at: usize| u32::from_le_bytes(fields[at..at + 4].try_into().unwrap());
                                ensure!(
                                    fields[0x1a] == alias.engine_format && fields[0x18] == 0
                                        && matches!(fields[0x19], 0 | 4) && fields[0x1b] == 0
                                        && texture.dimension == 1 && texture.mips == 1 && texture.layers == 1
                                        && [word(0), word(4), word(8), word(0xc), word(0x10)] == [2, 0, 1, 0, 1],
                                    "{}: producer-owned storage alias request changed", context()
                                );
                                return Ok(Some(GuestView { role, record, backing, origin,
                                    recipe: ViewRecipe::PreboundStorageAlias { format: alias.format } }));
                            }
                            let mut recipe = texture_recipe(&fields, texture).with_context(context)?;
                            let ViewRecipe::Texture {
                                mode,
                                ref mut format_override,
                                ..
                            } = recipe
                            else {
                                unreachable!()
                            };
                            if role == ViewRole::Storage && usage & 0x40 != 0
                                && mode != 0 && texture.dimension == 1
                            {
                                // F10 08530A15/A67 whole views and 08530980's range
                                // branch preserve a read-only plane, not an image UAV.
                                native_role = ViewRole::Sampled;
                            }
                            let alternate_code: u8 = unsafe { read(backing as *const u8, 0x4b) };
                            *format_override = color_recipe_override(
                                &fields, texture, usage, alternate_code, packed_rgba8.contains(&backing),
                            ).with_context(context)?;
                            recipe
                        }
                        (_, GuestShape::Buffer(buffer)) => {
                            let typed_kind = kind & KIND_MASK == TYPED_BUFFER_KIND;
                            if role == ViewRole::Sampled && !typed_kind {
                                // Stock `call 014CA270` (08530402): validate and pop a legacy V# slot.
                                // Native: same validation, byte range over the native buffer.
                                let [first, count] = unsafe { read::<[u32; 2]>(current, 0x34) };
                                let typed: u32 = unsafe { read(current, 0x3c) };
                                let desc = crate::sched::row252_bufview::BufferDesc {
                                    elements: buffer.elements,
                                    stride: buffer.stride,
                                    kind_word: unsafe { read(backing as *const u8, 0x10) },
                                };
                                let lowered = unsafe {
                                    crate::startup_prim_misc::with_guest_tables(image, |tables| {
                                        crate::sched::row252_bufview::lower_sampled_buffer_view(
                                            &desc, first, count, typed, tables,
                                        )
                                    })
                                }
                                .with_context(context)?;
                                let recipe = match lowered {
                                    crate::sched::row252_bufview::Lowered::Bytes((first, count, stride)) => {
                                        ViewRecipe::Buffer { first, count, stride }
                                    }
                                    crate::sched::row252_bufview::Lowered::Texel { format, offset, len, elem } => {
                                        ViewRecipe::Texel { format, offset, len, elem }
                                    }
                                };
                                return Ok(Some(GuestView { role, record, backing, recipe, origin }));
                            }
                            if role == ViewRole::Storage && !typed_kind && usage & 0x80 == 0 {
                                return Ok(None); // stock 08530932 skips the record
                            }
                            let [first, count] = unsafe { read::<[u32; 2]>(current, 0x34) };
                            let typed: u32 = unsafe { read(current, 0x3c) };
                            if role == ViewRole::Storage && !typed_kind && typed > 1 {
                                unsafe { crate::startup_prim_misc::with_guest_tables(image, |tables| {
                                    buffer_recipe_with_bits(role, kind, usage, first, count, typed, buffer, tables.bits)
                                }) }.with_context(context)?
                            } else {
                                buffer_recipe(role, kind, usage, first, count, typed, buffer).with_context(context)?
                            }
                        }
                    };
                    Ok(Some(GuestView { role: native_role, record, backing, recipe, origin }))
                })();
                match decoded {
                    Ok(Some(view)) => out.push(view),
                    Ok(None) => {},
                    Err(error) => failures.add(origin, error),
                }
            }
            ensure!(
                node == sentinel,
                "view pool {pool_rva:#x} slot {slot} list exceeded its count"
            );
            Ok(())
        })();
        if let Err(error) = pool_result {
            if pool_failure.is_none() { pool_failure = Some(error.context(format!("slot {slot} {role:?} pool"))); }
        }
    }
    Ok((out, failures, pool_failure))
}

// ---------------------------------------------------------------- native

enum Source {
    Guest(GuestRow),
    PreboundBuffer(GuestRow, crate::startup_prim_keyedtarget::TransientBuffer),
    Native(Enrollment),
}

struct Pending {
    key: TransientKey,
    first: u32,
    last: u32,
    kind: PendingKind,
}

enum PendingKind {
    Prebound {
        texture: TransientTexture,
        format: vk::Format,
        shape: TextureShape,
        usage: vk::ImageUsageFlags,
    },
    PreboundBuffer(crate::startup_prim_keyedtarget::TransientBuffer),
    Image {
        image: vk::Image,
        format: vk::Format,
        extent: vk::Extent2D,
        depth: u32,
        layers: u32,
        mips: u32,
        usage: vk::ImageUsageFlags,
        requirements: vk::MemoryRequirements,
        dedicated: bool,
    },
    Buffer {
        buffer: vk::Buffer,
        size: u64,
        requirements: vk::MemoryRequirements,
        dedicated: bool,
    },
}

fn image_usage(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    format: vk::Format,
) -> Result<vk::ImageUsageFlags> {
    let features = unsafe { instance.get_physical_device_format_properties(physical, format) }
        .optimal_tiling_features;
    let depth = image_aspects(format) != vk::ImageAspectFlags::COLOR;
    let mut required = vk::FormatFeatureFlags::SAMPLED_IMAGE;
    if depth {
        required |= vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT;
    }
    if !features.contains(required) {
        return Err(allocation(format!(
            "{format:?} lacks optimal {:?}",
            required & !features
        )));
    }
    let mut usage = vk::ImageUsageFlags::SAMPLED
        | vk::ImageUsageFlags::TRANSFER_SRC
        | vk::ImageUsageFlags::TRANSFER_DST;
    if depth {
        return Ok(usage | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
    }
    if features.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT) {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    if features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    Ok(usage)
}

struct Built {
    placement: SlotPlacement,
    owned: Arc<OwnedResources>,
}

#[allow(clippy::too_many_lines)]
unsafe fn build(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    sources: Vec<(TransientKey, Source)>,
    views: Vec<GuestView>,
    prebound: &BTreeMap<usize, TransientTexture>,
    packed_rgba8: &BTreeSet<usize>,
    keyed: &BTreeMap<usize, crate::startup_prim_keyedtarget::KeyedImageInfo>,
    failures: &mut ViewFailures,
) -> Result<Built> {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    let mut owned = OwnedResources {
        device: device.clone(),
        views: Vec::new(),
        buffer_views: Vec::new(),
        images: Vec::new(),
        buffers: Vec::new(),
        memory: Vec::new(),
    };
    let mut maintenance3 = vk::PhysicalDeviceMaintenance3Properties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance3);
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    let mut texel_properties = vk::PhysicalDeviceVulkan13Properties::default();
    unsafe {
        instance.get_physical_device_properties2(physical,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut texel_properties));
    }
    let limits = properties.properties.limits;
    let max_allocation = maintenance3.max_memory_allocation_size;
    let memory_properties = unsafe { instance.get_physical_device_memory_properties(physical) };

    let native_enrollments = sources
        .iter()
        .filter_map(|(key, source)| match source {
            Source::Native(enrollment) => Some((*key, *enrollment)),
            Source::Guest(_) | Source::PreboundBuffer(_, _) => None,
        })
        .collect();
    let mut pending = Vec::with_capacity(sources.len());
    let mut format_views = BTreeMap::<usize, Vec<(EngineVkFormat, ViewRole)>>::new();
    let mut unsupported = BTreeSet::new();
    for guest in &views {
        if let ViewRecipe::Texture { format_override: Some(mapped), .. } = guest.recipe {
            let required = if guest.role == ViewRole::Storage {
                vk::FormatFeatureFlags::STORAGE_IMAGE
            } else {
                mapped.required_features
            };
            let features = unsafe { instance.get_physical_device_format_properties(physical, mapped.format) }
                .optimal_tiling_features;
            if !features.contains(required) || (guest.role == ViewRole::Storage && !identity(mapped.swizzle)) {
                failures.add(guest.origin, allocation(format!(
                    "view format {:?} does not support exact {:?} usage", mapped.format, guest.role,
                )));
                unsupported.insert((guest.origin.role as u8, guest.origin.index));
                continue;
            }
            format_views.entry(guest.backing).or_default().push((mapped, guest.role));
        }
    }
    let mut guest_codes = BTreeMap::new();
    let mut volume_targets = BTreeSet::new();
    let mut guest_usages = BTreeMap::new();
    let mut unplaced_roots = BTreeMap::new();
    for (key, source) in sources {
        let pending_result = (|| -> Result<()> {
        match source {
            Source::Guest(row) => {
                match row.shape {
                    GuestShape::Texture(shape) => {
                        let mapped = texture_format(shape.format, row.usage).ok_or_else(|| {
                        allocation(format!(
                            "transient backing {:#x} ID {:04x}: engine format {:#x} has no native format for this backing role; refused through the planner failure path",
                            row.backing, row.id, shape.format
                        ))
                    })?;
                        ensure!(
                            (match shape.dimension {
                                0 => shape.height == 1 && row.usage & 0x60 == 0,
                                1 => true,
                                2 => shape.width == shape.height && shape.layers % 6 == 0 && row.usage & 0x60 == 0,
                                3 => row.usage & 0x40 == 0,
                                _ => false,
                            })
                                && shape.samples == 0
                                && shape.width != 0
                                && shape.height != 0
                                && shape.layers != 0
                                && shape.mips != 0,
                            "transient backing {:#x} ID {:04x}: unsupported texture shape {shape:?}",
                            row.backing,
                            row.id
                        );
                        let format = if let Some(info) = keyed.get(&row.backing) {
                            let depth = if shape.dimension == 3 { u32::from(shape.layers) } else { 1 };
                            let layers = if shape.dimension == 3 { 1 } else { u32::from(shape.layers) };
                            ensure!(info.extent == vk::Extent3D { width: shape.width.into(), height: shape.height.into(), depth }
                                        && info.layers == layers && info.mips == u32::from(shape.mips),
                                "{key:?}: native image owner geometry disagrees with placement row");
                            info.format
                        } else if let Some(declared) = prebound.get(&row.backing).and_then(|texture| texture.image_format) {
                            // The owner's own creation format wins over the engine-code mapping.
                            declared
                        } else if packed_rgba8.contains(&row.backing) {
                            vk::Format::R8G8B8A8_UNORM
                        } else if mapped.format == vk::Format::D16_UNORM_S8_UINT
                            && !prebound.contains_key(&row.backing)
                            && image_usage(instance, physical, mapped.format).is_err()
                        {
                            widen_d16_stencil(mapped).context("missing combined depth/stencil fallback")?.format
                        } else {
                            mapped.format
                        };
                        guest_codes.insert(key, shape.format);
                        guest_usages.insert(key, row.usage);
                        if shape.dimension == 3 {
                            volume_targets.insert(key);
                        }
                        if let Some(texture) = prebound.get(&row.backing) {
                            ensure!(
                                texture.id == row.id
                                    && u32::from(texture.first_pass) == row.first
                                    && u32::from(texture.last_pass) == row.last,
                                "transient ID {:04x}: prebound lease passes {:#x}..={:#x} differ from row {:#x}..={:#x}",
                                row.id,
                                texture.first_pass,
                                texture.last_pass,
                                row.first,
                                row.last
                            );
                            if let Some(bank) = texture.g4_mips {
                                ensure!(row.usage & 0x80 != 0 && u32::from(shape.mips) == bank.count,
                                    "prebound C16 G4 mip bank disagrees with its planner row");
                            }
                            if !keyed.contains_key(&row.backing) && texture.image_format.is_none()
                                && image_aspects(format).contains(vk::ImageAspectFlags::DEPTH)
                            {
                                // The lease carries no image format: the engine code decides it here.
                                sv_core::startup_guard_log::observe_once("row252_prebound_depth_format_from_code", u64::from(row.id), || {
                                    format!("ID {:04x} engine code {:#04x} assumed {format:?}; {}", row.id, shape.format, texture.describe_owner())
                                });
                            }
                            pending.push(Pending {
                            key,
                            first: row.first,
                            last: row.last,
                            kind: PendingKind::Prebound {
                                texture: texture.clone(),
                                format,
                                shape,
                                // A published same-image view proves the base role even for
                                // older owners that predate the keyed image-info registry.
                                usage: if let Some(info) = keyed.get(&row.backing) {
                                    info.usage
                                } else {
                                    // Usage the owner declared beyond its views (3D slice targets).
                                    let mut native = texture.image_usage;
                                    if texture.views.sampled.is_some() {
                                        native |= vk::ImageUsageFlags::SAMPLED;
                                    }
                                    if texture.views.storage.is_some() {
                                        native |= vk::ImageUsageFlags::STORAGE;
                                    }
                                    if texture.views.attachment.is_some() {
                                        native |= if row.usage & 0x40 != 0 {
                                            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                                        } else {
                                            vk::ImageUsageFlags::COLOR_ATTACHMENT
                                        };
                                    }
                                    native
                                },
                            },
                        });
                            return Ok(());
                        }
                        let volume_depth = (shape.dimension == 3).then_some(u32::from(shape.layers));
                        let desc = NativeTransientDesc::Image {
                            format,
                            extent: vk::Extent2D {
                                width: u32::from(shape.width),
                                height: u32::from(shape.height),
                            },
                            layers: if volume_depth.is_some() { 1 } else { u32::from(shape.layers) },
                            mip_levels: u32::from(shape.mips),
                        };
                        pending.push(unsafe {
                            create_pending(
                                instance, physical, device, &mut owned, key, desc, volume_depth, shape.dimension,
                                row.usage & 0x20 != 0,
                                format_views.get(&row.backing).map(Vec::as_slice).unwrap_or_default(),
                                row.first, row.last,
                            )?
                        });
                    }
                    GuestShape::Buffer(shape) => {
                        let desc = NativeTransientDesc::Buffer { size: shape.size };
                        pending.push(unsafe {
                            create_pending(
                                instance, physical, device, &mut owned, key, desc, None, 1, false, &[],
                                row.first, row.last,
                            )?
                        });
                    }
                }
            }
            Source::PreboundBuffer(row, buffer) => {
                let GuestShape::Buffer(shape) = row.shape else {
                    bail!("keyed buffer backing changed resource kind");
                };
                ensure!(
                    row.id == buffer.id && row.first == u32::from(buffer.first_pass)
                        && row.last == u32::from(buffer.last_pass) && shape.stride == buffer.stride
                        && (row.kind >> 7) & 0x3f == u16::from(buffer.engine_format & 0x3f)
                        && u64::from(shape.elements) * u64::from(shape.stride) == buffer.size
                        && row.usage & 0x10 == 0,
                    "{key:?}: keyed buffer publication disagrees with the planner row or requires trailing metadata"
                );
                // The creator owns the bytes already visible to native passes. Do not
                // allocate a second buffer for the same engine backing or rebind memory.
                pending.push(Pending { key, first: row.first, last: row.last,
                    kind: PendingKind::PreboundBuffer(buffer) });
            }
            Source::Native(enrollment) => pending.push(unsafe {
                create_pending(
                    instance,
                    physical,
                    device,
                    &mut owned,
                    key,
                    enrollment.desc,
                    None,
                    1,
                    false,
                    &[],
                    enrollment.first_pass,
                    enrollment.last_pass,
                )?
            }),
        }
        Ok(())
        })();
        if let Err(error) = pending_result {
            unplaced_roots.insert(key, error);
        }
    }

    // Plan only the resources created here; prebound leases keep their memory.
    let strict = |flags: vk::MemoryPropertyFlags| {
        flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            && !flags.intersects(
                vk::MemoryPropertyFlags::HOST_VISIBLE
                    | vk::MemoryPropertyFlags::PROTECTED
                    | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
            )
    };
    let loose = |flags: vk::MemoryPropertyFlags| {
        flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            && !flags.intersects(
                vk::MemoryPropertyFlags::PROTECTED | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
            )
    };
    let mask = |test: &dyn Fn(vk::MemoryPropertyFlags) -> bool| {
        (0..memory_properties.memory_type_count).fold(0u32, |mask, index| {
            if test(memory_properties.memory_types[index as usize].property_flags) {
                mask | (1 << index)
            } else {
                mask
            }
        })
    };
    let budget = (0..memory_properties.memory_heap_count)
        .map(|index| memory_properties.memory_heaps[index as usize])
        .filter(|heap| heap.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
        .map(|heap| heap.size)
        .max()
        .unwrap_or(0);
    let mut planned_rows = Vec::new();
    let mut requests = Vec::new();
    for (row, item) in pending.iter().enumerate() {
        let (requirements, dedicated) = match &item.kind {
            PendingKind::Prebound { .. } | PendingKind::PreboundBuffer(_) => continue,
            PendingKind::Image {
                requirements,
                dedicated,
                ..
            }
            | PendingKind::Buffer {
                requirements,
                dedicated,
                ..
            } => (*requirements, *dedicated),
        };
        planned_rows.push(row);
        requests.push(AliasRequest {
            request: Request {
                size: requirements.size,
                alignment: requirements.alignment,
                memory_type_bits: requirements.memory_type_bits,
                dedicated,
                first_pass: item.first,
                last_pass: item.last,
            },
            may_alias: true,
        });
    }
    let granularity = limits.buffer_image_granularity.max(1);
    let mut residences = vec![Residence::Prebound; pending.len()];
    let bind_result = (|| -> Result<_> {
        let plan = match plan_aliasing(&requests, mask(&strict), granularity, budget) {
            Err(PlanError::NoMemoryType(_)) => {
                plan_aliasing(&requests, mask(&loose), granularity, budget)
            }
            other => other,
        }
        .map_err(|error| match error {
            PlanError::NoMemoryType(_) | PlanError::BudgetExceeded(_) | PlanError::Overflow(_) => {
                allocation(error.to_string())
            }
            other => anyhow::anyhow!(other),
        })?;
        let mut memories = Vec::with_capacity(plan.blocks.len());
        for (index, block) in plan.blocks.iter().enumerate() {
            if block.size > max_allocation {
                return Err(allocation(format!(
                    "block {index} {:#x} bytes exceeds maxMemoryAllocationSize {max_allocation:#x}",
                    block.size
                )));
            }
            let mut dedicated_info = vk::MemoryDedicatedAllocateInfo::default();
            if let Some(row) = block.dedicated_row {
                match pending[planned_rows[row]].kind {
                    PendingKind::Image { image, .. } => dedicated_info = dedicated_info.image(image),
                    PendingKind::Buffer { buffer, .. } => {
                        dedicated_info = dedicated_info.buffer(buffer)
                    }
                    PendingKind::Prebound { .. } | PendingKind::PreboundBuffer(_) => unreachable!(),
                }
            }
            let mut info = vk::MemoryAllocateInfo::default()
                .allocation_size(block.size)
                .memory_type_index(block.memory_type_index);
            if block.dedicated_row.is_some() {
                info = info.push_next(&mut dedicated_info);
            }
            let memory = unsafe { device.allocate_memory(&info, None) }.map_err(|error| {
                allocation(format!(
                    "vkAllocateMemory block {index} {:#x} bytes: {error}",
                    block.size
                ))
            })?;
            owned.memory.push(memory);
            memories.push(memory);
        }
        for (planned, &row) in planned_rows.iter().enumerate() {
            let binding = &plan.bindings[planned];
            let memory = memories[binding.block];
            let size = requests[planned].request.size;
            match pending[row].kind {
                PendingKind::Image { image, .. } => unsafe {
                    device.bind_image_memory(image, memory, binding.offset)
                },
                PendingKind::Buffer { buffer, .. } => unsafe {
                    device.bind_buffer_memory(buffer, memory, binding.offset)
                },
                PendingKind::Prebound { .. } | PendingKind::PreboundBuffer(_) => unreachable!(),
            }
            .map_err(|error| allocation(format!("bind {:?}: {error}", pending[row].key)))?;
            residences[row] = Residence::Placed {
                memory,
                block: binding.block,
                offset: binding.offset,
                size,
            };
        }
        Ok(plan)
    })();
    // Unbound handles cannot be used even by diagnostic image-view creation.
    // Leave them recorded as unplaced while continuing with prebound roots
    // and any rows that were successfully bound before the shared failure.
    if let Err(error) = &bind_result {
        for &row in &planned_rows {
            if residences[row] == Residence::Prebound {
                let reason = format!("shared placement failed: {error:#}");
                let error = if error.downcast_ref::<AllocationFailure>().is_some() {
                    allocation(reason)
                } else {
                    anyhow::anyhow!(reason)
                };
                unplaced_roots.insert(pending[row].key, error);
            }
        }
    }

    let handles: BTreeMap<TransientKey, (PlacedHandle, Residence)> = pending
        .iter()
        .zip(&residences)
        .map(|(item, &residence)| {
            let handle = match &item.kind {
                PendingKind::Prebound {
                    texture,
                    format,
                    shape,
                    usage,
                } => PlacedHandle::Image {
                    image: texture.image,
                    format: *format,
                    extent: vk::Extent2D {
                        width: u32::from(shape.width),
                        height: u32::from(shape.height),
                    },
                    depth: if shape.dimension == 3 { u32::from(shape.layers) } else { 1 },
                    layers: if shape.dimension == 3 { 1 } else { u32::from(shape.layers) },
                    mip_levels: u32::from(shape.mips),
                    usage: *usage,
                },
                PendingKind::Image {
                    image,
                    format,
                    extent,
                    depth,
                    layers,
                    mips,
                    usage,
                    ..
                } => PlacedHandle::Image {
                    image: *image,
                    format: *format,
                    extent: *extent,
                    depth: *depth,
                    layers: *layers,
                    mip_levels: *mips,
                    usage: *usage,
                },
                PendingKind::PreboundBuffer(buffer) => PlacedHandle::Buffer {
                    buffer: buffer.buffer,
                    size: buffer.size,
                },
                PendingKind::Buffer { buffer, size, .. } => PlacedHandle::Buffer {
                    buffer: *buffer,
                    size: *size,
                },
            };
            (item.key, (handle, residence))
        })
        .collect();

    // Views need bound memory; create them all before publication.
    let mut placed_views = BTreeMap::new();
    for guest in views {
        if unsupported.contains(&(guest.origin.role as u8, guest.origin.index)) { continue; }
        let validation = (|| -> Result<(TransientKey, PlacedView, Option<DepthPlanes>)> {
            let mut depth_planes = None;
            let key = TransientKey::Guest {
                backing: guest.backing,
            };
            if let Some(error) = unplaced_roots.get(&key) {
                let reason = format!("view backing could not be placed: {error:#}");
                return Err(if error.downcast_ref::<AllocationFailure>().is_some() {
                    allocation(reason)
                } else {
                    anyhow::anyhow!(reason)
                });
            }
            let &(handle, residence) = handles.get(&key).context("queued view lost its backing")?;
            let view = match (guest.recipe, handle, residence) {
                (
                    ViewRecipe::Buffer {
                        first,
                        count,
                        stride,
                    },
                    PlacedHandle::Buffer { buffer, size },
                    _,
                ) => {
                    let offset = u64::from(first) * u64::from(stride);
                    let range = u64::from(count) * u64::from(stride);
                    ensure!(
                        range != 0 && offset.checked_add(range).is_some_and(|end| end <= size),
                        "{key:?} empty or out-of-bounds buffer view {offset:#x}+{range:#x} exceeds {size:#x}"
                    );
                    if range > u64::from(limits.max_storage_buffer_range) {
                        return Err(allocation(format!(
                            "storage range {range:#x} exceeds maxStorageBufferRange {:#x}",
                            limits.max_storage_buffer_range
                        )));
                    }
                    PlacedView::Buffer {
                        buffer,
                        offset,
                        range,
                    }
                }
                (
                    ViewRecipe::Texel {
                        format,
                        offset,
                        len,
                        elem,
                    },
                    PlacedHandle::Buffer { buffer, size },
                    residence,
                ) => {
                    let (offset, range) = (u64::from(offset), u64::from(len));
                    ensure!(
                        range != 0 && offset.checked_add(range).is_some_and(|end| end <= size),
                        "{key:?} empty or out-of-bounds texel buffer view {offset:#x}+{range:#x} exceeds {size:#x}"
                    );
                    let features =
                        unsafe { instance.get_physical_device_format_properties(physical, format) }
                            .buffer_features;
                    let element = u64::from(elem);
                    ensure!(element != 0 && range.is_multiple_of(element),
                        "{key:?}: texel extent {range:#x} is not a whole number of {element}-byte elements");
                    let elements = range / element;
                    let usage = if residence == Residence::Prebound {
                        pending.iter().find_map(|entry| match &entry.kind {
                            PendingKind::PreboundBuffer(root) if entry.key == key => Some(root.usage()),
                            _ => None,
                        }).context("texel view lost its prebound buffer owner")?
                    } else { PLACED_BUFFER_USAGE };
                    let alignment = texel_alignment(&texel_properties, usage, element);
                    let required_usage = if guest.role == ViewRole::Storage {
                        vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    } else {
                        vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                    };
                    let required_features = texel_features(usage);
                    if usage.contains(required_usage) && features.contains(required_features)
                        && elements <= u64::from(limits.max_texel_buffer_elements)
                        && offset.is_multiple_of(alignment)
                    {
                        let info = vk::BufferViewCreateInfo::default()
                            .buffer(buffer)
                            .format(format)
                            .offset(offset)
                            .range(range);
                        // SAFETY: `buffer` is bound to its placed memory and owned by `owned`.
                        let created = unsafe { device.create_buffer_view(&info, None) }
                            .map_err(|error| allocation(format!(
                                "vkCreateBufferView {key:?} {format:?} at {offset:#x}+{range:#x}, element {elem}: {error}"
                            )))?;
                        owned.buffer_views.push(created);
                        PlacedView::Texel {
                            buffer,
                            view: created,
                            format,
                            offset,
                            range,
                        }
                    } else {
                        // A storage texel recipe has an exact format. A byte-range
                        // binding cannot substitute for a storage imageBuffer.
                        if guest.role == ViewRole::Storage {
                            return Err(allocation(format!(
                                "{key:?}: storage texel view {format:?} at {offset:#x}+{range:#x}: usage {usage:?}, features {features:?}, required alignment {alignment}, elements {elements}/{}",
                                limits.max_texel_buffer_elements
                            )));
                        }
                        if range > u64::from(limits.max_storage_buffer_range) {
                            return Err(allocation(format!("{key:?}: texel fallback range {range:#x} exceeds maxStorageBufferRange")));
                        }
                        PlacedView::Buffer { buffer, offset, range }
                    }
                }
                (
                    ViewRecipe::PreboundStorageAlias { format },
                    PlacedHandle::Image { image, format: root_format, layers: 1, mip_levels: 1, usage, .. },
                    Residence::Prebound,
                ) => {
                    let root = prebound.get(&guest.backing).context("storage alias lost its owner")?;
                    ensure!(
                        guest.role == ViewRole::Storage && image == root.image && format != root_format
                            && usage.contains(vk::ImageUsageFlags::STORAGE)
                            && root.storage_alias.is_some_and(|alias| alias.record == guest.record && alias.format == format),
                        "{key:?}: storage alias no longer matches its producer"
                    );
                    PlacedView::Image {
                        view: root.views.storage.context("producer did not publish the storage alias")?,
                        format,
                        range: vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
                        components: vk::ComponentMapping::default(),
                    }
                }
                (
                    ViewRecipe::Texture {
                        base_mip,
                        mips,
                        base_layer,
                        layers,
                        mode,
                        selector,
                        format_override,
                        view_type,
                    },
                    PlacedHandle::Image {
                        image,
                        format,
                        layers: total_layers,
                        mip_levels,
                        usage,
                        ..
                    },
                    residence,
                ) => {
                    if view_type == vk::ImageViewType::CUBE_ARRAY &&
                        unsafe { instance.get_physical_device_features(physical) }.image_cube_array == 0
                    {
                        return Err(allocation(format!("{key:?}: device lacks imageCubeArray")));
                    }
                    let code = guest_codes[&key];
                    let depth = image_aspects(format) != vk::ImageAspectFlags::COLOR;
                    let mapped = if format_override.is_some() {
                        format_override
                    } else if depth {
                        // Mode 0 for 28/37 is a scalar color encoding of the same depth plane.
                        // 14/76 use the stock special plane builders, not a byte-compatible
                        // interleaved color reinterpretation.
                        match (mode, code) {
                            (0, 0x28 | 0x37) | (1, _) => engine_format_to_vk(code, 1),
                            (2, _) => engine_format_to_vk(code, 2),
                            _ => None,
                        }
                        // 0x76 (D16+S8): the owner allocates the stencil-capable stand-in the
                        // device supports (D16_UNORM_S8_UINT, else D32_SFLOAT_S8_UINT).
                        // Mode 1 views its depth plane, mode 2 its stencil plane (08516D21 ->
                        // 00256670); both are the owner image's own format.
                        .map(|mapped| if code == 0x76 && matches!(format,
                                vk::Format::D16_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT) {
                            EngineVkFormat { format, ..mapped }
                        } else { mapped })
                    } else if mode == 0 {
                        if code == 0x73 && format == vk::Format::R8G8B8A8_UNORM {
                            // This existing keyed owner's verified wider view has
                            // logical RGBA lanes. The writer still owns quantization.
                            engine_format_to_vk(0x1c, 0)
                        } else if format == vk::Format::B8G8R8A8_UNORM {
                            engine_bgra_attachment_to_vk(code)
                        } else if residence == Residence::Prebound && format != engine_format_to_vk(code, 0).context("unknown prebound engine format")?.format {
                            // An unrecognized owner fallback has no verified
                            // component mapping for this sampled/storage recipe.
                            None
                        } else {
                            // A render-target root selects the format with fixed route 2.
                            let selector = if guest_usages[&key] & 0x20 != 0 { 2 } else { selector };
                            sampled_recipe_format_to_vk(code, selector)
                        }
                    } else {
                        None
                    }
                    .and_then(|recipe| {
                        if format_override.is_some() || recipe.format == format {
                            Some(recipe)
                        } else {
                            widen_d16_stencil(recipe).filter(|wider| wider.format == format)
                        }
                    })
                    .ok_or_else(|| {
                        allocation(format!(
                            "{key:?}: format {code:#x} mode {mode:#x} has no compatible native view"
                        ))
                    })?;
                    let range = vk::ImageSubresourceRange::default()
                        .aspect_mask(mapped.aspect)
                        .base_mip_level(base_mip)
                        .level_count(mips)
                        .base_array_layer(base_layer)
                        .layer_count(layers);
                    // Vulkan cannot store to depth/stencil planes; an F10 (writable-list)
                    // request for one is lowered as the read-only plane view. Depth roots
                    // never carry the console UAV semantics (keyed 0x80 on depth = "readable").
                    let depth_plane_read = depth && guest.role == ViewRole::Storage && mode != 0;
                    let role_usage = if guest.role == ViewRole::Storage && !depth_plane_read {
                        vk::ImageUsageFlags::STORAGE
                    } else {
                        vk::ImageUsageFlags::SAMPLED
                    };
                    let storage_features = guest.role != ViewRole::Storage || depth_plane_read ||
                        unsafe { instance.get_physical_device_format_properties(physical, mapped.format) }
                            .optimal_tiling_features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE);
                    if guest.role == ViewRole::Storage && !depth_plane_read && (depth || !identity(mapped.swizzle) || !storage_features) {
                        return Err(allocation(format!(
                            "{key:?}: depth/non-identity storage view has no exact native mapping"
                        )));
                    }
                    if format_override.is_some() && residence == Residence::Prebound {
                        // A borrowed image cannot be retrofitted with a format list. Even
                        // for the same VkFormat, don't relabel its existing view's swizzle.
                        // The keyed owner publishes the formats of its image's format list
                        // (`KeyedImageInfo::reinterpret_formats`). r221: a Storage view in a
                        // listed format is admitted when the image has STORAGE usage; the
                        // STORAGE_IMAGE feature of the view format was checked above
                        // (`storage_features`) and `create_view` chains
                        // VkImageViewUsageCreateInfo{STORAGE} (VUID-VkImageViewCreateInfo-usage-02275).
                        let owner_lists = prebound_owner_lists(keyed.get(&guest.backing), mapped.format, guest.role);
                        if mapped.format != format && !owner_lists {
                            let owner = keyed.get(&guest.backing).map(|info| (info.caller, info.key, info.usage, info.reinterpret_formats));
                            return Err(allocation(format!(
                                "{key:?}: prebound owner did not publish the requested {:?} view (image format {format:?}, engine code {code:#x}, role {:?}, keyed owner caller/key/usage/list {owner:x?})", mapped.format, guest.role
                            )));
                        }
                        let root = &prebound[&guest.backing];
                        let has_role = if guest.role == ViewRole::Storage {
                            if root.storage_alias.is_some() {
                                return Err(allocation(format!(
                                    "{key:?}: prebound storage requires the producer's exact alias record"
                                )));
                            }
                            root.views.storage.is_some()
                        } else {
                            root.views.sampled.is_some()
                        };
                        if !usage.contains(role_usage) && !has_role {
                            return Err(allocation(format!("{key:?}: prebound image lacks {role_usage:?}; {}",
                            describe_prebound(&prebound[&guest.backing], keyed.get(&guest.backing), format, usage))));
                        }
                        let view = unsafe {
                            create_view(device, &mut owned, image, view_type, mapped.format, range,
                                role_usage, mapped.swizzle)?
                        };
                        if guest.role == ViewRole::Storage && mapped.format != format {
                            let caller = keyed.get(&guest.backing).map_or(0, |info| info.caller);
                            crate::startup_guard_log::observe_once(
                                "row252_prebound_listed_storage_view",
                                (u64::from(caller) << 32) ^ mapped.format.as_raw() as u64,
                                || format!(
                                    "row252 prebound Storage view {:?} over listed image format {format:?} (engine code {code:#x}, keyed caller {caller:08X})",
                                    mapped.format
                                ),
                            );
                        }
                        return Ok((key, view, depth_planes));
                    }
                    if residence == Residence::Prebound && !depth {
                        let texture = prebound
                            .get(&guest.backing)
                            .context("missing prebound lease")?;
                        if let Some(bank) = texture.g4_mips {
                            ensure!(
                                mode == 0 && selector == 2 && base_layer == 0 && layers == 1
                                    && total_layers == 1 && mips != 0
                                    && base_mip.checked_add(mips).is_some_and(|end| end <= bank.count)
                                    && usage.contains(role_usage),
                                "{key:?}: unsupported C16 G4 view recipe"
                            );
                            let view = if guest.role == ViewRole::Storage {
                                PlacedView::G4StorageMips { bank, format, base_mip, mips }
                            } else {
                                // 01BCA490 recipes may select a span (including just
                                // one level); never substitute the whole root view.
                                unsafe {
                                    create_view(device, &mut owned, image, vk::ImageViewType::TYPE_2D,
                                        format, range, role_usage, mapped.swizzle)?
                                }
                            };
                            return Ok((key, view, depth_planes));
                        }
                        let full = base_mip == 0 && base_layer == 0 && mips == mip_levels && layers == total_layers;
                        let existing = if guest.role == ViewRole::Storage {
                            ensure!(texture.storage_alias.is_none(), "{key:?}: storage view needs the producer's exact alias record");
                            texture.views.storage
                        } else {
                            texture.views.sampled
                        };
                        // Producers choose natural geometry; explicit view type
                        // may differ even when its range covers the entire image.
                        let natural = match view_type {
                            vk::ImageViewType::TYPE_2D_ARRAY => total_layers > 1,
                            vk::ImageViewType::TYPE_2D => total_layers == 1,
                            _ => true,
                        };
                        if full && natural && (guest.role != ViewRole::Storage || mip_levels == 1)
                            && let Some(view) = existing
                        {
                            PlacedView::Image { view, format, range, components: mapped.swizzle }
                        } else {
                            ensure!(usage.contains(role_usage), "{key:?}: prebound image lacks {role_usage:?}; {}",
                                describe_prebound(&prebound[&guest.backing], keyed.get(&guest.backing), format, usage));
                            unsafe { create_view(device, &mut owned, image, view_type,
                                mapped.format, range, role_usage, mapped.swizzle)? }
                        }
                    } else {
                        if !usage.contains(role_usage) {
                            return Err(allocation(format!(
                                "{key:?} format {format:?} lacks {role_usage:?} for {:?}",
                                guest.role
                            )));
                        }
                        unsafe {
                            create_view(
                                device,
                                &mut owned,
                                image,
                                view_type,
                                mapped.format,
                                range,
                                role_usage,
                                mapped.swizzle,
                            )?
                        }
                    }
                }
                (
                    ViewRecipe::DepthAttachment {
                        mip,
                        first_layer,
                        layers,
                        depth_read_only,
                        stencil_read_only,
                    },
                    PlacedHandle::Image {
                        image,
                        format,
                        usage,
                        ..
                    },
                    _,
                ) => {
                    let aspects = image_aspects(format);
                    ensure!(
                        usage.contains(
                            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                                | vk::ImageUsageFlags::SAMPLED
                        ) && aspects.contains(vk::ImageAspectFlags::DEPTH),
                        "{key:?}: F18 expects a sampled depth attachment"
                    );
                    let range = vk::ImageSubresourceRange::default()
                        .aspect_mask(aspects)
                        .base_mip_level(mip)
                        .level_count(1)
                        .base_array_layer(first_layer)
                        .layer_count(layers);
                    let mut make = |aspect, usage| unsafe {
                        create_view(
                            device,
                            &mut owned,
                            image,
                            view_type(layers),
                            format,
                            range.aspect_mask(aspect),
                            usage,
                            vk::ComponentMapping::default(),
                        )
                    };
                    let attachment = make(aspects, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)?;
                    let depth = make(vk::ImageAspectFlags::DEPTH, vk::ImageUsageFlags::SAMPLED)?;
                    let stencil = aspects
                        .contains(vk::ImageAspectFlags::STENCIL)
                        .then(|| make(vk::ImageAspectFlags::STENCIL, vk::ImageUsageFlags::SAMPLED))
                        .transpose()?;
                    depth_planes = Some(DepthPlanes {
                        depth,
                        stencil,
                        depth_read_only,
                        stencil_read_only,
                    });
                    attachment
                }
                (
                    ViewRecipe::PreboundColor { view, format },
                    PlacedHandle::Image { format: root_format, .. },
                    Residence::Prebound,
                ) => {
                    // The single-mip fast path may have inferred the fallback
                    // from the engine recipe; the published owner wins.
                    let format = keyed.get(&guest.backing).map_or(format, |_| root_format);
                    PlacedView::Image {
                        view,
                        format,
                        range: single_color_range(),
                        components: vk::ComponentMapping::default(),
                    }
                }
                (
                    ViewRecipe::Attachment { mip, first_layer, layers, engine_format },
                    PlacedHandle::Image {
                        image,
                        format,
                        usage,
                        layers: native_layers,
                        depth,
                        mip_levels,
                        ..
                    },
                    residence,
                ) => {
                    let volume = volume_targets.contains(&key);
                    // A borrowed 3D image must say it was created 2D-array compatible.
                    ensure!(
                        !volume || residence != Residence::Prebound
                            || prebound.get(&guest.backing)
                                .is_some_and(|root| root.image_flags.contains(vk::ImageCreateFlags::TYPE_2D_ARRAY_COMPATIBLE)),
                        "{key:?}: borrowed 3D slice target did not publish compatible image flags");
                    let layer_limit = attachment_layer_limit(volume, if volume { depth } else { native_layers }, mip);
                    ensure!(mip < mip_levels
                        && first_layer.checked_add(layers).is_some_and(|end| end <= layer_limit),
                        "{key:?}: attachment mip {mip}, layers {first_layer}+{layers} exceed native backing {mip_levels} mips, {native_layers} layers");
                    let mapped = texture_format(guest_codes[&key], 0x20)
                        .context("missing color attachment format")?;
                    if engine_format != 0 && engine_format != guest_codes[&key] {
                        let requested = texture_format(engine_format, 0x20);
                        ensure!(requested.is_some_and(|entry| entry.format == format && identity(entry.swizzle)),
                            "{key:?}: F18 explicit color format {engine_format:#x} has no same-format attachment route on {format:?}");
                    }
                    if !usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                        || image_aspects(format) != vk::ImageAspectFlags::COLOR
                        || (residence != Residence::Prebound && !identity(mapped.swizzle))
                    {
                        return Err(allocation(format!(
                            "{key:?}: format {format:?} has no exact native color attachment route"
                        )));
                    }
                    unsafe {
                        create_view(
                            device,
                            &mut owned,
                            image,
                            view_type(layers),
                            format,
                            single_color_range().base_mip_level(mip).base_array_layer(first_layer).layer_count(layers),
                            vk::ImageUsageFlags::COLOR_ATTACHMENT,
                            vk::ComponentMapping::default(),
                        )?
                    }
                }
                (recipe, handle, _) => {
                    bail!("view recipe {recipe:?} does not match backing {handle:?}")
                }
            };
            Ok((key, view, depth_planes))
        })();
        match validation {
            Ok((key, view, depth_planes)) => {
                placed_views.insert(guest.record, (key, guest.role, view, depth_planes));
            }
            Err(error) => failures.add(guest.origin, error),
        }
    }
    let plan = bind_result?;
    if let Some((_, error)) = unplaced_roots.into_iter().next() {
        return Err(error);
    }
    // place_slot reports the whole batch before unwrapping this result.
    ensure!(failures.0.is_empty(), "transient view validation did not complete successfully");

    // Publish: every created object now belongs to one shared owner.
    // Owned may hold newly rebuilt views of prebound images. Keep ALL their
    // roots until after those views have been destroyed, even when a consumer
    // only pins a different resource in this placement generation.
    let owned = Arc::new(owned);
    let lease: Arc<dyn Send + Sync> = Arc::new((
        Arc::clone(&owned),
        prebound
            .values()
            .map(|texture| Arc::clone(&texture.lease))
            .chain(pending.iter().filter_map(|row| match &row.kind {
                PendingKind::PreboundBuffer(buffer) => Some(buffer.lease()),
                _ => None,
            }))
            .collect::<Vec<_>>(),
    ));
    let mut ordinal = 0u32;
    let mut next_descriptor = || {
        ordinal += 1;
        NativeDescriptorId {
            generation,
            ordinal,
        }
    };
    let mut resources = BTreeMap::new();
    for (row, item) in pending.iter().enumerate() {
        let aliases = planned_rows
            .iter()
            .position(|&planned| planned == row)
            .map(|planned| {
                plan.aliases[planned]
                    .iter()
                    .map(|&other| pending[planned_rows[other]].key)
                    .collect()
            })
            .unwrap_or_default();
        let (handle, residence) = handles[&item.key];
        resources.insert(
            item.key,
            Entry {
                descriptor: next_descriptor(),
                first_pass: item.first,
                last_pass: item.last,
                handle,
                residence,
                aliases,
                lease: Arc::clone(&lease),
            },
        );
    }
    let views = placed_views
        .into_iter()
        .map(|(record, (backing, role, view, depth_planes))| {
            (
                record,
                ViewEntry {
                    backing,
                    role,
                    view,
                    depth_planes,
                    descriptor: next_descriptor(),
                },
            )
        })
        .collect();
    Ok(Built {
        placement: SlotPlacement {
            generation,
            native_enrollments,
            resources,
            views,
        },
        owned,
    })
}

fn view_type(layers: u32) -> vk::ImageViewType {
    if layers > 1 {
        vk::ImageViewType::TYPE_2D_ARRAY
    } else {
        vk::ImageViewType::TYPE_2D
    }
}

unsafe fn create_view(
    device: &ash::Device,
    owned: &mut OwnedResources,
    image: vk::Image,
    view_type: vk::ImageViewType,
    format: vk::Format,
    range: vk::ImageSubresourceRange,
    usage: vk::ImageUsageFlags,
    components: vk::ComponentMapping,
) -> Result<PlacedView> {
    // View usage restricts the superset image usage (resources.md 6664–6689).
    let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(view_type)
        .format(format)
        .components(components)
        .subresource_range(range)
        .push_next(&mut view_usage);
    let view = unsafe { device.create_image_view(&info, None) }.map_err(|error| {
        allocation(format!(
            "vkCreateImageView {image:?} {view_type:?} {format:?} {range:?} {usage:?}: {error}"
        ))
    })?;
    owned.views.push(view);
    Ok(PlacedView::Image {
        view,
        format,
        range,
        components,
    })
}

fn single_color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

#[allow(clippy::too_many_arguments)]
// Keep the recorded allocation contract and view validation in sync.
const PLACED_BUFFER_USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER.as_raw()
        | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_SRC.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw()
);

fn texel_features(usage: vk::BufferUsageFlags) -> vk::FormatFeatureFlags {
    let mut features = vk::FormatFeatureFlags::empty();
    if usage.contains(vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER) {
        features |= vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER;
    }
    if usage.contains(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER) {
        features |= vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER;
    }
    features
}

fn texel_alignment(
    properties: &vk::PhysicalDeviceVulkan13Properties<'_>,
    usage: vk::BufferUsageFlags,
    element: u64,
) -> u64 {
    // Legacy buffer views inherit all texel usages of the buffer (no
    // maintenance5 pNext narrowing). Meet both alignments when both apply.
    let unit = if element.is_multiple_of(3) { element / 3 } else { element };
    let align = |bytes: u64, single: vk::Bool32| {
        if single == vk::TRUE { bytes.min(unit).max(1) } else { bytes.max(1) }
    };
    let mut required = 1;
    if usage.contains(vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER) {
        required = align(properties.storage_texel_buffer_offset_alignment_bytes,
            properties.storage_texel_buffer_offset_single_texel_alignment);
    }
    if usage.contains(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER) {
        required = required.max(align(properties.uniform_texel_buffer_offset_alignment_bytes,
            properties.uniform_texel_buffer_offset_single_texel_alignment));
    }
    required
}

unsafe fn create_pending(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    owned: &mut OwnedResources,
    key: TransientKey,
    desc: NativeTransientDesc,
    volume_depth: Option<u32>,
    dimension: u8,
    color_target: bool,
    formats: &[(EngineVkFormat, ViewRole)],
    first: u32,
    last: u32,
) -> Result<Pending> {
    let mut dedicated = vk::MemoryDedicatedRequirements::default();
    let kind = match desc {
        NativeTransientDesc::Image {
            format,
            extent,
            layers,
            mip_levels,
        } => {
            let mut usage = image_usage(instance, physical, format)?;
            let slice_target = dimension == 3 && color_target;
            if slice_target && !usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
                return Err(allocation(format!("{key:?}: 3D color format {format:?} lacks attachment support")));
            }
            if dimension != 1 && !slice_target {
                usage &= !vk::ImageUsageFlags::COLOR_ATTACHMENT;
            }
            let image_type = match dimension {
                0 => vk::ImageType::TYPE_1D,
                3 => vk::ImageType::TYPE_3D,
                _ => vk::ImageType::TYPE_2D,
            };
            let depth = volume_depth.unwrap_or(1);
            let max_dimension = extent.width.max(extent.height).max(depth);
            let max_mips = u32::BITS - max_dimension.leading_zeros();
            // ALIAS_BIT is not set: aliases never reinterpret each other's
            // contents; they discard via UNDEFINED (resources.md 11970–11976).
            let mut view_formats = vec![format];
            for &(view, role) in formats {
                let (required_usage, required_features) = match role {
                    ViewRole::Sampled => (vk::ImageUsageFlags::SAMPLED, view.required_features),
                    ViewRole::Storage if identity(view.swizzle) => (vk::ImageUsageFlags::STORAGE,
                        vk::FormatFeatureFlags::STORAGE_IMAGE),
                    _ => return Err(allocation(format!("{key:?}: view format {:?} has no exact {role:?} view", view.format))),
                };
                let features = unsafe { instance.get_physical_device_format_properties(physical, view.format) }
                    .optimal_tiling_features;
                if !features.contains(required_features) {
                    return Err(allocation(format!("{key:?}: view format {:?} lacks {required_features:?}", view.format)));
                }
                usage |= required_usage;
                if !view_formats.contains(&view.format) {
                    view_formats.push(view.format);
                }
            }
            let flags = if view_formats.len() > 1 {
                // The union of root and view usages need not be supported by
                // every format (e.g. RGB9E5 can be sampled but not stored).
                vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE
            } else {
                vk::ImageCreateFlags::empty()
            } | if dimension == 2 {
                vk::ImageCreateFlags::CUBE_COMPATIBLE
            } else if slice_target {
                vk::ImageCreateFlags::TYPE_2D_ARRAY_COMPATIBLE
            } else {
                vk::ImageCreateFlags::empty()
            };
            let mut query_list = vk::ImageFormatListCreateInfo::default().view_formats(&view_formats);
            let mut query = vk::PhysicalDeviceImageFormatInfo2::default()
                .format(format).ty(image_type).tiling(vk::ImageTiling::OPTIMAL).usage(usage).flags(flags);
            if view_formats.len() > 1 {
                query = query.push_next(&mut query_list);
            }
            let mut limits = vk::ImageFormatProperties2::default();
            unsafe { instance.get_physical_device_image_format_properties2(physical, &query, &mut limits) }
                .map_err(|error| allocation(format!("{key:?}: {view_formats:?} {usage:?} unsupported: {error}")))?;
            let limits = limits.image_format_properties;
            if extent.width > limits.max_extent.width
                || extent.height > limits.max_extent.height
                || depth > limits.max_extent.depth
                || layers > limits.max_array_layers
                || mip_levels > limits.max_mip_levels.min(max_mips)
            {
                return Err(allocation(format!(
                    "{key:?} {}x{}x{depth} layers {layers} mips {mip_levels} exceeds {format:?} limits",
                    extent.width, extent.height
                )));
            }
            let mut create_list = vk::ImageFormatListCreateInfo::default().view_formats(&view_formats);
            let mut info = vk::ImageCreateInfo::default()
                .flags(flags)
                .image_type(image_type)
                .format(format)
                .extent(vk::Extent3D {
                    width: extent.width,
                    height: extent.height,
                    depth,
                })
                .mip_levels(mip_levels)
                .array_layers(layers)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .initial_layout(vk::ImageLayout::UNDEFINED);
            if view_formats.len() > 1 {
                info = info.push_next(&mut create_list);
            }
            let image = unsafe { device.create_image(&info, None) }
                .map_err(|error| allocation(format!("vkCreateImage {key:?}: {error}")))?;
            owned.images.push(image);
            let mut requirements = vk::MemoryRequirements2::default().push_next(&mut dedicated);
            unsafe {
                device.get_image_memory_requirements2(
                    &vk::ImageMemoryRequirementsInfo2::default().image(image),
                    &mut requirements,
                )
            };
            let requirements = requirements.memory_requirements;
            PendingKind::Image {
                image,
                format,
                extent,
                depth,
                layers,
                mips: mip_levels,
                usage,
                requirements,
                dedicated: dedicated.requires_dedicated_allocation != 0,
            }
        }
        NativeTransientDesc::Buffer { size } => {
            let info = vk::BufferCreateInfo::default()
                .size(size)
                .usage(PLACED_BUFFER_USAGE)
                .sharing_mode(vk::SharingMode::EXCLUSIVE);
            let buffer = unsafe { device.create_buffer(&info, None) }
                .map_err(|error| allocation(format!("vkCreateBuffer {key:?}: {error}")))?;
            owned.buffers.push(buffer);
            let mut requirements = vk::MemoryRequirements2::default().push_next(&mut dedicated);
            unsafe {
                device.get_buffer_memory_requirements2(
                    &vk::BufferMemoryRequirementsInfo2::default().buffer(buffer),
                    &mut requirements,
                )
            };
            let requirements = requirements.memory_requirements;
            PendingKind::Buffer {
                buffer,
                size,
                requirements,
                dedicated: dedicated.requires_dedicated_allocation != 0,
            }
        }
    };
    Ok(Pending {
        key,
        first,
        last,
        kind,
    })
}

/// # Safety
/// See `skylinevice_place_transient_slot`.
unsafe fn prepare_slot(
    image: *const u8,
    slot: usize,
    rows: *const [usize; 3],
    count: usize,
) -> Result<Built> {
    let (guest, row_failure) = unsafe { decode_rows(image, slot, rows, count)? };
    let prebound: BTreeMap<usize, TransientTexture> = {
        let textures = TEXTURES
            .lock()
            .ok()
            .context("transient texture owner lock poisoned")?;
        guest
            .iter()
            .filter_map(|row| {
                textures
                    .get(&(image.addr(), row.backing))
                    .map(|texture| (row.backing, texture.clone()))
            })
            .collect()
    };
    for row in &guest {
        if prebound.contains_key(&row.backing) {
            ensure!(
                row.kind == 0x0981 && unsafe { backing_id(row.backing)? } == row.id,
                "prebound transient {:#x} kind {:04x} changed",
                row.backing,
                row.kind
            );
        }
    }
    let shapes: BTreeMap<usize, (u16, u16, GuestShape)> = guest
        .iter()
        .map(|row| (row.backing, (row.kind, row.usage, row.shape)))
        .collect();
    let mut packed_rgba8 = BTreeSet::new();
    for row in &guest {
        if matches!(row.shape, GuestShape::Texture(TextureShape { format: 0x73, .. }))
            && let Some(texture) = prebound.get(&row.backing)
            && crate::startup_prim_keyedtarget::packed_color_attachment_is_rgba8(
                image.addr(), row.backing, texture.image,
            )?
        {
            packed_rgba8.insert(row.backing);
        }
    }
    let (views, mut failures, pool_failure) = unsafe { decode_views(image, slot, &shapes, &prebound, &packed_rgba8)? };
    let mut keyed = BTreeMap::new();
    for (&backing, root) in &prebound {
        if let Some(info) = crate::startup_prim_keyedtarget::keyed_image_info(image.addr(), backing, root.image)? {
            keyed.insert(backing, info);
        }
    }
    let mut sources = Vec::with_capacity(guest.len());
    for &row in &guest {
        let key = TransientKey::Guest { backing: row.backing };
        let buffer = if matches!(row.shape, GuestShape::Buffer(_)) {
            crate::startup_prim_keyedtarget::find_transient_buffer(image.addr(), row.backing)?
        } else {
            None
        };
        sources.push((key, match buffer {
            Some(buffer) => Source::PreboundBuffer(row, buffer),
            None => Source::Guest(row),
        }));
    }
    sources.extend(
        ENROLLED
            .lock()
            .ok()
            .context("transient enrollment lock poisoned")?
            .iter()
            .filter(|((owner, _), enrollment)| *owner == image.addr() && enrollment.slot == slot)
            .map(|(&(_, key), &enrollment)| (key, Source::Native(enrollment))),
    );
    let built = with_startup_device(|instance, physical, device| unsafe {
        build(instance, physical, device, sources, views, &prebound, &packed_rgba8, &keyed, &mut failures)
    });
    let view_result = failures.finish_with(sv_core::startup_guard_log::log_now);
    if let Some(error) = row_failure.or(pool_failure) {
        return Err(error);
    }
    view_result?;
    built.map_err(|error| {
        if error.downcast_ref::<AllocationFailure>().is_some()
            || error.to_string().contains("missing renderer device")
        {
            allocation(format!("{error:#}"))
        } else {
            error
        }
    })
}

// 0852FE73..FEE3 collects node+0x10 from each nonempty physical pool.
// This read-only equivalent is diagnostic only: the stock slot loop still
// owns success ordering. Validate other active slots only when it would trap.
unsafe fn diagnostic_rows(image: *const u8, slot: usize) -> Result<Vec<[usize; 3]>> {
    let pool = unsafe { PlannerPool::read(image, slot, *PHYSICAL_POOLS, PHYSICAL_CAPACITIES, PHYSICAL_STRIDE)? };
    let (lock, unlock, _) = unsafe { frame_ring_lock(image.cast_mut()) };
    unsafe { lock(pool.address) };
    let _held = ListGuard(unlock, pool.address);
    let count = unsafe { pool.count()? };
    let mut rows = Vec::with_capacity(count);
    let mut node: usize = unsafe { read(pool.address, 0x30) };
    for _ in 0..count {
        ensure!(pool.ordinal(node).is_some(), "diagnostic physical node {node:#x} is outside its slab");
        rows.push([node + 0x10, 0, 0]);
        node = unsafe { read(node as *const u8, 8) };
    }
    ensure!(node == pool.address.addr() + 0x28, "diagnostic physical pool list/count mismatch");
    Ok(rows)
}

unsafe fn inspect_sibling_slots(image: *const u8, refused: usize) {
    if image.is_null() { return; }
    let active: usize = unsafe { read(image, ACTIVE_POOLS) };
    let allocated: usize = unsafe { read(image, ALLOCATED_POOLS) };
    if refused >= active || active > allocated { return; }
    // Earlier slots already succeeded on this drain. Later slots will not
    // reach the hook once it returns the first refusal. Never publish them.
    for slot in refused + 1..active {
        let result = (|| -> Result<()> {
            let rows = unsafe { diagnostic_rows(image, slot)? };
            if !rows.is_empty() {
                drop(unsafe { prepare_slot(image, slot, rows.as_ptr(), rows.len())? });
            }
            Ok(())
        })();
        if let Err(error) = result {
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice transient placement diagnostic slot {slot}: {error:#}"
            ));
        }
    }
}

unsafe fn place_slot(image: *const u8, slot: usize, rows: *const [usize; 3], count: usize) -> Result<()> {
    let built = unsafe { prepare_slot(image, slot, rows, count)? };
    let Built { placement, owned } = built;
    let summary = (
        placement.generation,
        placement.resources.len(),
        placement.views.len(),
        placement
            .resources
            .values()
            .filter(|entry| !entry.aliases.is_empty())
            .count(),
    );
    drop(owned); // entries and views hold the remaining leases
    let previous = placements()?
        .entry(image.addr())
        .or_default()
        .insert(slot, placement);
    if previous.is_some() {
        eprintln!("SkylineVice transient slot {slot}: superseded prior native placement");
    }
    eprintln!(
        "SkylineVice transient slot {slot}: native placement generation {} with {} resources, {} views, {} aliased",
        summary.0, summary.1, summary.2, summary.3
    );
    Ok(())
}

/// Planner call site `0852FEF2`. Replaces the call to `08530C20` and the
/// remaining stock slot body; status 1 rejoins `08530BC3`.
///
/// Returns 1 (native placement published), 2 (reject: unsupported or
/// inconsistent input, focused UD2), or 3 (native allocation/device failure:
/// stock planner-NULL assertion class `0852FEFC`).
///
/// # Safety
/// `image` is the mapped PE base. `rows` holds `count` 24-byte scratch records
/// collected by the stock drain; the slot lists stay owned by the drain.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_place_transient_slot(
    image: *const u8,
    slot: usize,
    rows: *const [usize; 3],
    count: usize,
) -> u32 {
    effect_bridge_result("transient placement", || {
        let result = unsafe { place_slot(image, slot, rows, count) };
        if result.is_err() {
            unsafe { inspect_sibling_slots(image, slot) };
        }
        match result {
            Ok(()) => Ok(STATUS_NATIVE),
            Err(error) if error.downcast_ref::<AllocationFailure>().is_some()
                || error.downcast_ref::<crate::sched::row252_bufview::StockViewValidationFailed>().is_some() =>
            {
                sv_core::startup_guard_log::log_now(&format!(
                    "SkylineVice transient placement slot {slot} failed: {error:#}"
                ));
                Ok(STATUS_ALLOCATION)
            }
            Err(error) => Err(error),
        }
    })
    .unwrap_or(STATUS_REJECT)
}

/// Reset guard `0852FAC6` in `0852FA50` (ResetTransientRendererMappings).
/// Retires every native generation of `image`; recordings keep their
/// leases until their fences. The stock teardown that follows only touches
/// guest nodes that native placement left unchanged.
///
/// Returns 0 (none live), 1 (retired), 2 (error).
///
/// # Safety
/// `image` is the mapped PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reset_transient_placement(image: *const u8) -> u32 {
    effect_bridge_result("transient placement reset", || {
        ensure!(!image.is_null(), "missing title image");
        Ok(u32::from(retire_transient_placements(image)?))
    })
    .unwrap_or(STATUS_REJECT)
}

#[cfg(test)]
mod first_drain_tests {
    use super::*;

    fn keyed_info(usage: vk::ImageUsageFlags, list: [vk::Format; 3]) -> crate::startup_prim_keyedtarget::KeyedImageInfo {
        crate::startup_prim_keyedtarget::KeyedImageInfo {
            format: vk::Format::R8G8B8A8_SRGB,
            usage,
            extent: vk::Extent3D { width: 64, height: 64, depth: 1 },
            layers: 1,
            mips: 1,
            reinterpret_formats: list,
            caller: 0x064a_e2e8,
            key: 0x004d_003d,
            sampled_swizzle: vk::ComponentMapping::default(),
            sampled_aspect: vk::ImageAspectFlags::COLOR,
        }
    }

    #[test]
    fn r221_prebound_storage_view_needs_a_listed_format_and_storage_usage() {
        use vk::{Format as F, ImageUsageFlags as U};
        let writable = U::TRANSFER_DST | U::SAMPLED | U::STORAGE | U::COLOR_ATTACHMENT;
        let listed = [F::R8G8B8A8_UNORM, F::UNDEFINED, F::UNDEFINED];
        let unlisted = [F::UNDEFINED; 3];
        let ok = keyed_info(writable, listed);
        assert!(prebound_owner_lists(Some(&ok), F::R8G8B8A8_UNORM, ViewRole::Storage));
        assert!(prebound_owner_lists(Some(&ok), F::R8G8B8A8_UNORM, ViewRole::Sampled));
        // Unlisted format: refusal kept (the r220a stop shape).
        let bare = keyed_info(writable, unlisted);
        assert!(!prebound_owner_lists(Some(&bare), F::R8G8B8A8_UNORM, ViewRole::Storage));
        assert!(!prebound_owner_lists(Some(&ok), F::R8G8B8A8_UINT, ViewRole::Storage));
        assert!(!prebound_owner_lists(Some(&ok), F::UNDEFINED, ViewRole::Storage));
        // Listed but the image has no STORAGE usage: Storage refused, Sampled kept.
        let read_only = keyed_info(U::TRANSFER_DST | U::SAMPLED, listed);
        assert!(!prebound_owner_lists(Some(&read_only), F::R8G8B8A8_UNORM, ViewRole::Storage));
        assert!(prebound_owner_lists(Some(&read_only), F::R8G8B8A8_UNORM, ViewRole::Sampled));
        // No keyed owner (borrowed image): nothing is listed.
        assert!(!prebound_owner_lists(None, F::R8G8B8A8_UNORM, ViewRole::Storage));
    }

    #[test]
    fn row252_volume_lut_uses_z_slices_instead_of_array_layers() -> Result<()> {
        let shape = TextureShape {
            width: 33, height: 33, layers: 33, dimension: 3,
            format: 0x0a, samples: 0, mips: 2,
        };
        let range = attachment_range(shape, 0, 0, 1)?;
        assert_eq!(view_type(range.layer_count), vk::ImageViewType::TYPE_2D);
        assert!(attachment_range(shape, 0, 32, 1).is_ok());
        assert!(attachment_range(shape, 1, 15, 1).is_ok());
        assert!(attachment_range(shape, 1, 16, 1).is_err());
        Ok(())
    }

    #[test]
    fn row252_texel_validation_uses_both_inherited_usages() {
        let mut properties = vk::PhysicalDeviceVulkan13Properties::default()
            .storage_texel_buffer_offset_alignment_bytes(16)
            .uniform_texel_buffer_offset_alignment_bytes(32)
            .storage_texel_buffer_offset_single_texel_alignment(true);
        assert_eq!(texel_alignment(&properties, PLACED_BUFFER_USAGE, 2), 32);
        assert_eq!(texel_alignment(&properties, vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER, 2), 2);
        properties.uniform_texel_buffer_offset_single_texel_alignment = vk::TRUE;
        assert_eq!(texel_alignment(&properties, PLACED_BUFFER_USAGE, 8), 8);
        assert_eq!(texel_alignment(&properties, PLACED_BUFFER_USAGE, 12), 4);
        assert_eq!(texel_features(PLACED_BUFFER_USAGE), vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
            | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER);
    }

    #[test]
    fn row252_attachment_subranges_and_refusal_batch() -> Result<()> {
        let shape = TextureShape {
            width: 64, height: 32, layers: 4, dimension: 1,
            format: 0x1c, samples: 0, mips: 3,
        };
        let range = attachment_range(shape, 2, 1, 3)?;
        assert_eq!((range.base_mip_level, range.level_count, range.base_array_layer, range.layer_count),
            (2, 1, 1, 3));
        assert_eq!(view_type(range.layer_count), vk::ImageViewType::TYPE_2D_ARRAY);
        assert_eq!(view_type(1), vk::ImageViewType::TYPE_2D);
        assert!(attachment_range(shape, 3, 0, 1).is_err());
        assert!(attachment_range(shape, 0, 2, 3).is_err());
        assert!(attachment_range(shape, 0, u32::MAX, 2).is_err());
        let mut batch = ViewFailures::default();
        let origin = ViewOrigin::new(1, ViewRole::Attachment, 152, 0x1000, 0x2000, &[1, 2]);
        batch.add(ViewOrigin { slot: 2, role: ViewRole::Storage, index: 0, ..origin }, allocation("bad format".into()));
        batch.add(ViewOrigin { index: 153, ..origin }, anyhow::anyhow!("bad mip"));
        batch.add(origin, anyhow::anyhow!("bad extent"));
        let mut lines = Vec::new();
        let error = batch.finish_with(|line| lines.push(line.to_owned())).unwrap_err();
        assert!(error.downcast_ref::<AllocationFailure>().is_none()); // preserve first refusal class
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("slot 1 Attachment view 152 record 0x1000 backing 0x2000 recipe=[01, 02]: bad extent"));
        assert!(lines[1].contains("view 153"));
        assert!(lines[2].contains("slot 2 Storage view 0"));
        Ok(())
    }

    #[test]
    fn row252_first_drain_resolves_explicit_rgb9e5() -> Result<()> {
        let flat = TextureShape {
            width: 64, height: 32, layers: 1, dimension: 1,
            format: 0x2a, samples: 0, mips: 1,
        };
        let mut recipe = [0; 0x1c];
        recipe[0x08] = 1;
        recipe[0x10] = 1;
        recipe[0x1a] = 0x43;
        assert_eq!(color_recipe_override(&recipe, flat, 0, 0, false)?.unwrap().format,
            vk::Format::E5B9G9R9_UFLOAT_PACK32);
        assert!(texture_recipe(&recipe, flat).is_ok());
        assert!(color_recipe_override(&recipe, TextureShape { format: 0x3d, ..flat }, 0, 0, false).is_err());
        recipe[0x1a] = 0x3d;
        assert!(color_recipe_override(&recipe, TextureShape { format: 0x3e, ..flat }, 0, 0, false).is_err());
        recipe[..4].copy_from_slice(&0x204_u32.to_le_bytes());
        assert_eq!(color_recipe_override(&recipe, TextureShape { format: 0x3e, ..flat }, 0, 0, false)?.unwrap().format,
            vk::Format::R8_UNORM);
        recipe[..4].copy_from_slice(&0_u32.to_le_bytes());
        assert_eq!(color_recipe_override(&recipe, TextureShape { format: 0x3e, ..flat }, 0x20, 0, false)?.unwrap().format,
            vk::Format::R8_UNORM);
        recipe[0x1b] = 1;
        assert_eq!(color_recipe_override(&recipe, flat, 0, 0x2b, false)?.unwrap().format,
            vk::Format::R32_SINT);
        Ok(())
    }

    #[test]
    fn row252_first_drain_recipes_preserve_2d_and_3d_geometry() -> Result<()> {
        let flat = TextureShape {
            width: 256, height: 256, layers: 1, dimension: 1,
            format: 0x22, samples: 0, mips: 1,
        };
        let mut recipe = [0; 0x1c];
        for (i, word) in [2u32, 0, 1, 0, 0xfff, 0].into_iter().enumerate() {
            recipe[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        recipe[0x1a] = flat.format;
        recipe[0x19] = 4;
        assert!(matches!(texture_recipe(&recipe, flat)?, ViewRecipe::Texture {
            view_type: vk::ImageViewType::TYPE_2D, base_layer: 0, layers: 1, ..
        }));
        let volume = TextureShape { dimension: 3, layers: 64, ..flat };
        assert!(texture_recipe(&recipe, volume).is_err());
        recipe[0x19] = 0;
        assert!(matches!(texture_recipe(&recipe, volume)?, ViewRecipe::Texture {
            view_type: vk::ImageViewType::TYPE_3D, base_layer: 0, layers: 1, ..
        }));
        recipe[0x19] = 6;
        assert!(matches!(texture_recipe(&recipe, TextureShape { layers: 4, ..flat })?, ViewRecipe::Texture {
            view_type: vk::ImageViewType::TYPE_2D_ARRAY, layers: 4, ..
        }));
        recipe[0x19] = 8;
        recipe[0x0c] = 1;
        assert!(matches!(texture_recipe(&recipe, TextureShape { dimension: 2, layers: 12, ..flat })?, ViewRecipe::Texture {
            view_type: vk::ImageViewType::CUBE_ARRAY, base_layer: 6, layers: 6, ..
        }));
        recipe[0x19] = 0;
        recipe[0x0c] = 0;
        recipe[0x08] = 4;
        recipe[0x14] = 2;
        assert!(matches!(texture_recipe(&recipe, TextureShape { mips: 4, ..flat })?, ViewRecipe::Texture {
            base_mip: 2, mips: 2, ..
        }));
        assert_eq!(depth_attachment_layer_count(flat, 0, 0xfff), 1);
        assert_eq!(depth_attachment_layer_count(flat, 1, 0xfff), 0xfff);
        assert_eq!(depth_attachment_layer_count(volume, 0, 0xfff), 0xfff);
        assert_eq!(texture_format(0x14, 0xc8).map(|m| m.format), Some(vk::Format::D32_SFLOAT_S8_UINT));
        assert!(texture_format(0x14, 0x68).is_none());
        assert_eq!(texture_format(0x57, 0x28).map(|m| m.format), Some(vk::Format::B8G8R8A8_UNORM));
        assert_eq!(texture_format(0x57, 0x88).map(|m| m.format), Some(vk::Format::R8G8B8A8_UNORM));
        Ok(())
    }
}

#[cfg(test)]
mod g4_mip_tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn g4_storage_mip_binding_keeps_absolute_level_and_alias_bounds() {
        for count in [3, 8] {
            let bank = crate::startup_output::startup_transient_transition::G4MipViews {
                levels: std::array::from_fn(|i| vk::ImageView::from_raw(i as u64 + 0x100)),
                count,
            };
            let record = |base_mip, mips| PlacedView::G4StorageMips {
                bank, format: vk::Format::R16_UNORM, base_mip, mips,
            };
            let last = count - 1;
            for (record, relative) in [(record(last, 1), 0), (record(0, count), last)] {
                let (view, range) = record.g4_storage_level(relative).unwrap();
                assert_eq!(view, bank.levels[last as usize]);
                assert_eq!((range.base_mip_level, range.level_count, range.layer_count), (last, 1, 1));
            }
            assert!(record(last, 1).g4_storage_level(1).is_err());
            assert!(record(0, count).g4_storage_level(count).is_err());
        }
    }
}
