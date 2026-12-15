//! Native ownership for admitted late transient texture registrations.

use sv_core::startup_guard_log::effect_bridge;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::vk_device::with_startup_device;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use sv_vkcore::startup_targets::{SceneAttachment, TitleAttachmentDesc, TransientStorageView};
use sv_vkcore::vk_targets::StartupClear;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[path = "startup_transient_placement_plan.rs"]
#[allow(dead_code)] // plan_non_aliasing is kept for initialized resources.
pub(crate) mod placement_plan;

static MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode") + 0x10000);
static REQUEST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientTransitionRequest") + 0x10000);
static ADMISSION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailRegularRendererAdmissionState") + 0x10000);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransientViews {
    pub(crate) sampled: Option<vk::ImageView>,
    pub(crate) storage: Option<vk::ImageView>,
    pub(crate) attachment: Option<vk::ImageView>,
}

/// The C16 G4 roots have at most eight levels. Every non-null entry is a
/// STORAGE-only view of that single absolute mip, owned by the texture lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct G4MipViews {
    pub(crate) levels: [vk::ImageView; 8],
    pub(crate) count: u32,
}

/// A producer-created full-range storage view whose format differs from the
/// backing's. Only this exact guest view record may use the reinterpretation.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransientStorageAlias {
    pub(crate) record: usize,
    pub(crate) engine_format: u8,
    pub(crate) format: vk::Format,
}

/// Keep a clone in the recording and in its submission until the fence completes.
#[derive(Clone)]
pub(crate) struct TransientTexture {
    pub(crate) id: u16,
    /// Stable across lease clones and exact republications, even when planner IDs recycle.
    pub(crate) allocation_generation: u64,
    pub(crate) first_pass: u16,
    pub(crate) last_pass: u16,
    pub(crate) image: vk::Image,
    pub(crate) views: TransientViews,
    pub(crate) g4_mips: Option<G4MipViews>,
    pub(crate) storage_alias: Option<TransientStorageAlias>,
    /// Creation flags of `image` when the owner publishes them (3D slice targets need
    /// TYPE_2D_ARRAY_COMPATIBLE); empty for owners that predate the field.
    pub(crate) image_flags: vk::ImageCreateFlags,
    /// Image usage the owner created beyond what its published views prove (for
    /// example COLOR_ATTACHMENT on a 3D image that has only per-slice attachment views).
    pub(crate) image_usage: vk::ImageUsageFlags,
    /// Rust call site of the publishing owner (`#[track_caller]` through every
    /// `publish_transient_texture*` wrapper), so refusals name their owner.
    pub(crate) origin: &'static std::panic::Location<'static>,
    pub(crate) lease: Arc<dyn Send + Sync>,
}

impl TransientTexture {
    /// Self-identifying owner description for placement refusals.
    pub(crate) fn describe_owner(&self) -> String {
        format!(
            "owner {}:{} ID {:#x} passes {:#x}..={:#x} views[sampled={} storage={} attachment={}] image_flags {:?} declared_usage {:?}{}",
            self.origin.file().rsplit(['/', '\\']).next().unwrap_or("?"),
            self.origin.line(),
            self.id, self.first_pass, self.last_pass,
            self.views.sampled.is_some(), self.views.storage.is_some(), self.views.attachment.is_some(),
            self.image_flags, self.image_usage,
            if self.g4_mips.is_some() { " g4_mips" } else { "" },
        )
    }
}

impl TransientTexture {
    /// Call immediately before the lowered engine pass first records a use.
    /// The caller still supplies the resource's actual access and image barrier.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
        pass: u16,
    ) -> Result<()> {
        ensure!(
            (self.first_pass..=self.last_pass).contains(&pass),
            "transient ID {:02x} recorded outside its pass lifetime",
            self.id
        );
        commands.retain(frame, Arc::clone(&self.lease))
    }
}

pub(crate) struct TransientColorView {
    pub(crate) texture: TransientTexture,
    pub(crate) view: vk::ImageView,
    pub(crate) format: vk::Format,
    pub(crate) range: vk::ImageSubresourceRange,
}

pub(crate) static TEXTURES: Mutex<BTreeMap<(usize, usize), TransientTexture>> = Mutex::new(BTreeMap::new());
static LAST_GENERATION: AtomicU64 = AtomicU64::new(0);

fn next_allocation_generation(last: &AtomicU64) -> Result<u64> {
    // TEXTURES synchronizes publication. The counter only assigns unique identities.
    last.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .map(|previous| previous + 1)
        .map_err(|_| anyhow::anyhow!("transient texture allocation generation exhausted"))
}

/// # Safety
/// The real title registration supplies a live backing descriptor with an
/// initialized type and ID. The producer owns all supplied Vulkan handles in
/// `lease` on the production renderer device. Serialize publish with retirement.
#[track_caller]
pub(crate) unsafe fn publish_transient_texture(
    image: *const u8,
    backing: usize,
    first_pass: u16,
    last_pass: u16,
    image_handle: vk::Image,
    views: TransientViews,
    lease: Arc<dyn Send + Sync>,
) -> Result<()> {
    unsafe {
        publish_transient_texture_with_g4_mips(
            image, backing, first_pass, last_pass, image_handle, views, lease, None,
        )
    }
}

/// Same contract as `publish_transient_texture`; `g4_mips` must be views of
/// the supplied image at the indexed levels, all owned by `lease`.
#[track_caller]
pub(crate) unsafe fn publish_transient_texture_with_g4_mips(
    image: *const u8,
    backing: usize,
    first_pass: u16,
    last_pass: u16,
    image_handle: vk::Image,
    views: TransientViews,
    lease: Arc<dyn Send + Sync>,
    g4_mips: Option<G4MipViews>,
) -> Result<()> {
    unsafe {
        publish_transient_texture_views(
            image, backing, first_pass, last_pass, image_handle, views, lease, g4_mips, None,
        )
    }
}

/// The producer's lease owns every view; a storage alias identifies the exact
/// guest record for `views.storage` (full range, identity components).
#[track_caller]
pub(crate) unsafe fn publish_transient_texture_views(
    image: *const u8,
    backing: usize,
    first_pass: u16,
    last_pass: u16,
    image_handle: vk::Image,
    views: TransientViews,
    lease: Arc<dyn Send + Sync>,
    g4_mips: Option<G4MipViews>,
    storage_alias: Option<TransientStorageAlias>,
) -> Result<()> {
    unsafe {
        publish_transient_texture_native(
            image, backing, first_pass, last_pass, image_handle, views, lease, g4_mips,
            storage_alias, vk::ImageCreateFlags::empty(), vk::ImageUsageFlags::empty(),
        )
    }
}

/// As `publish_transient_texture_views`, plus the native image's creation flags and
/// the usage it was created with beyond its views. Row-252 placement uses these to
/// build views of the borrowed image (e.g. per-slice attachments of a 3D target).
#[track_caller]
pub(crate) unsafe fn publish_transient_texture_native(
    image: *const u8,
    backing: usize,
    first_pass: u16,
    last_pass: u16,
    image_handle: vk::Image,
    views: TransientViews,
    lease: Arc<dyn Send + Sync>,
    g4_mips: Option<G4MipViews>,
    storage_alias: Option<TransientStorageAlias>,
    image_flags: vk::ImageCreateFlags,
    image_usage: vk::ImageUsageFlags,
) -> Result<()> {
    let id = unsafe { backing_id(backing)? };
    if let Some(alias) = storage_alias {
        ensure!(alias.record != 0 && alias.engine_format != 0 && alias.format != vk::Format::UNDEFINED
            && views.storage.is_some() && g4_mips.is_none(), "incomplete transient storage alias");
    }
    if let Some(bank) = g4_mips {
        let count = bank.count as usize;
        ensure!(
            (2..=bank.levels.len()).contains(&count)
                && views.storage == Some(bank.levels[0])
                && views.sampled.is_some()
                && views.attachment.is_none()
                && bank.levels[..count].iter().all(|v| *v != vk::ImageView::null()),
            "incomplete G4 storage mip publication"
        );
    }
    ensure!(
        !image.is_null() && first_pass <= last_pass && last_pass <= u8::MAX.into(),
        "invalid transient title image or pass lifetime"
    );
    let handles = [views.sampled, views.storage, views.attachment];
    ensure!(
        image_handle != vk::Image::null()
            && handles.iter().any(Option::is_some)
            && handles
                .into_iter()
                .flatten()
                .all(|view| view != vk::ImageView::null()),
        "missing native transient image or view"
    );
    let mut textures = TEXTURES
        .lock()
        .ok()
        .context("transient texture owner lock poisoned")?;
    let key = (image.addr(), backing);
    if let Some(current) = textures.get(&key) {
        if current.id == id
            && current.first_pass == first_pass
            && current.last_pass == last_pass
            && current.image == image_handle
            && current.views == views
            && current.g4_mips == g4_mips
            && current.storage_alias == storage_alias
            && current.image_flags == image_flags
            && current.image_usage == image_usage
            && Arc::ptr_eq(&current.lease, &lease)
        {
            return Ok(());
        }
        // A new native generation for the same stock backing. Recordings hold their own
        // lease clones (acquire_transient_texture), so the lookup entry is replaced.
        let origin = current.origin;
        sv_core::startup_guard_log::observe_once("transient texture replaced", u64::from(id), || {
            format!("transient ID {id:#x} at backing {backing:#x} republished without retirement (previous from {origin}); entry replaced")
        });
    }
    let allocation_generation = next_allocation_generation(&LAST_GENERATION)?;
    let stale: Vec<_> = textures
        .iter()
        .filter(|&(&(base, other), known)| base == image.addr() && other != backing && known.id == id)
        .map(|(&key, _)| key)
        .collect();
    for stale_key in stale {
        // The planner recycles registry IDs (free list 01BCB3A0); an entry whose backing missed its
        // retirement edge is stale once another backing carries the ID.
        sv_core::startup_guard_log::observe_once("transient ID recycled", u64::from(id), || {
            format!("transient ID {id:#x} moved from backing {:#x} to {backing:#x}; stale lookup dropped", stale_key.1)
        });
        textures.remove(&stale_key);
    }
    textures.insert(
        key,
        TransientTexture {
            id,
            allocation_generation,
            first_pass,
            last_pass,
            image: image_handle,
            views,
            g4_mips,
            storage_alias,
            image_flags,
            image_usage,
            origin: std::panic::Location::caller(),
            lease,
        },
    );
    Ok(())
}

pub(crate) fn retire_transient_texture(image: *const u8, backing: usize) -> Result<()> {
    let retired = TEXTURES
        .lock()
        .ok()
        .context("transient texture owner lock poisoned")?
        .remove(&(image.addr(), backing));
    drop(retired);
    Ok(())
}

/// # Safety
/// The mapped image and published backing come from the matched title use.
pub(crate) unsafe fn acquire_transient_texture(
    image: *const u8,
    backing: usize,
    pass: u16,
) -> Result<TransientTexture> {
    ensure!(
        !image.is_null() && unsafe { image.add((*MODE)).read() } == 1,
        "transient mode is inactive"
    );
    let textures = TEXTURES
        .lock()
        .ok()
        .context("transient texture owner lock poisoned")?;
    let texture = textures
        .get(&(image.addr(), backing))
        .context("missing transient backing owner")?;
    ensure!(
        (texture.first_pass..=texture.last_pass).contains(&pass),
        "transient ID {:#x} used outside its pass lifetime",
        texture.id
    );
    Ok(texture.clone())
}

pub(crate) unsafe fn backing_id(backing: usize) -> Result<u16> {
    ensure!(backing != 0, "missing stock transient backing");
    let fields = unsafe {
        (backing as *const u8)
            .add(0x10)
            .cast::<[u16; 2]>()
            .read_unaligned()
    };
    ensure!(
        fields[0] == 0x0981 && fields[1] != 0,
        "unexpected stock transient backing kind or ID"
    );
    Ok(fields[1])
}

pub(crate) unsafe fn read<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_unaligned() }
}

static HALF_PAIR_FIRST_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientTransitionHalfPairFirstRoot") + 0x10000);
static A9_AA_FIRST_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientTransitionA9AaFirstRoot") + 0x10000);

/// Resolve the exact full-color rebuild at ELF 0x08530B9E for the
/// half-resolution pair and A9–AA bank. The corresponding 0x08517340
/// operation refreshes its attachment descriptor without accessing texels.
///
/// # Safety
/// The real planner supplies its original, live wrapper and normalized
/// 13-byte logical input at node+0x18. All mapped title pointers stay live
/// through this call under the stock planner's list ownership.
pub(crate) unsafe fn resolve_transient_color_rebuild(
    image: *const u8,
    wrapper: *const u8,
    recipe: *const u8,
) -> Result<TransientColorView> {
    ensure!(
        !image.is_null() && !wrapper.is_null() && !recipe.is_null(),
        "missing planner color view input"
    );
    let backing: usize = unsafe { read(wrapper, 8) };
    let id = unsafe { backing_id(backing)? };
    // The registry ID at backing+0x12 is a free-list index (01BCB3A0) and
    // depends on allocation and retirement order, so identity comes from the
    // title's own root cell that holds this wrapper, never from the ID value.
    let in_bank = |first: usize, count: usize| {
        (0..count).find_map(|index| {
            (unsafe { read::<usize>(image, first + index * 8) } == wrapper.addr())
                .then_some(first + index * 8)
        })
    };
    let (root, engine_format, format, lifetime) = if let Some(root) = in_bank((*HALF_PAIR_FIRST_ROOT), 2) {
        (root, 0x0a, vk::Format::R16G16B16A16_SFLOAT, (0x87, 0x88))
    } else if let Some(root) = in_bank((*A9_AA_FIRST_ROOT), 7) {
        (root, 0x1a, vk::Format::B10G11R11_UFLOAT_PACK32, (0xa9, 0xaa))
    } else {
        anyhow::bail!("unresolved color view rebuild for transient ID {id:02x}")
    };
    ensure!(
        unsafe { read::<usize>(image, root) } == wrapper.addr(),
        "transient ID {id:02x} rebuild selected a different wrapper"
    );
    let backing = backing as *const u8;
    let usage: u16 = unsafe { read(backing, 0x0e) };
    let flags: u8 = unsafe { read(wrapper, 0x12) };
    ensure!(
        usage & 0x20 != 0 && (flags & 1 != 0 || usage & 0x40 == 0),
        "transient ID {id:02x} did not select the stock color rebuild"
    );
    ensure!(
        unsafe { read::<[u32; 3]>(recipe, 0) } == [0, 0, 1]
            && unsafe { read::<u8>(recipe, 0x0c) } == engine_format
            && unsafe { read::<u16>(backing, 0x3c) } == 1
            && unsafe { read::<[u8; 2]>(backing, 0x3e) } == [1, engine_format]
            && unsafe { read::<u8>(backing, 0x42) } == 1,
        "transient ID {id:02x} color rebuild changed format or subresources"
    );
    let textures = TEXTURES
        .lock()
        .ok()
        .context("transient texture owner lock poisoned")?;
    let texture = textures
        .get(&(image.addr(), backing.addr()))
        .filter(|known| known.id == id && (known.first_pass, known.last_pass) == lifetime)
        .with_context(|| format!("missing native backing for color rebuild ID {id:02x}"))?;
    let view = texture
        .views
        .attachment
        .context("missing native transient color view")?;
    Ok(TransientColorView {
        texture: texture.clone(),
        view,
        format,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1),
    })
}

// 08543605..1A passes the configured pool count and the two capacity
// arrays to 03E0FC20. Pool initializers allocate stable node slabs from
// those arrays (03E0FAA0 for physical rows, 03E0FEA0 for final views).
static PLANNER_ACTIVE_POOLS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererSlotCount") + 0x10000);
static PLANNER_ALLOCATED_POOLS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientTransitionPlannerAllocatedPools") + 0x10000);

pub(crate) struct PlannerPool {
    pub(crate) address: *mut u8,
    slab: usize,
    capacity: usize,
    stride: usize,
}

impl PlannerPool {
    pub(crate) unsafe fn read(
        image: *const u8,
        slot: usize,
        pool_rva: usize,
        capacities_rva: usize,
        stride: usize,
    ) -> Result<Self> {
        let active: usize = unsafe { read(image, (*PLANNER_ACTIVE_POOLS)) };
        let allocated: usize = unsafe { read(image, (*PLANNER_ALLOCATED_POOLS)) };
        ensure!(
            slot < active && active <= allocated,
            "transient pool {slot} outside active/allocated bounds {active}/{allocated}"
        );
        let pools: *mut u8 = unsafe { read(image, pool_rva) };
        let capacities: *const usize = unsafe { read(image, capacities_rva) };
        ensure!(
            !pools.is_null() && !capacities.is_null(),
            "missing transient pool or capacity array"
        );
        let offset = slot
            .checked_mul(0x50)
            .context("transient pool offset overflow")?;
        let address = unsafe { pools.add(offset) };
        let capacity = unsafe { capacities.add(slot).read_unaligned() };
        let slab: usize = unsafe { read(address, 0x20) };
        ensure!(
            (slab != 0 || capacity == 0) && capacity <= isize::MAX as usize / stride,
            "invalid transient pool {slot} slab {slab:#x} capacity {capacity}"
        );
        Ok(Self {
            address,
            slab,
            capacity,
            stride,
        })
    }

    pub(crate) fn ordinal(&self, node: usize) -> Option<usize> {
        let offset = node.checked_sub(self.slab)?;
        let ordinal = offset / self.stride;
        (offset.is_multiple_of(self.stride) && ordinal < self.capacity).then_some(ordinal)
    }

    pub(crate) unsafe fn count(&self) -> Result<usize> {
        let count = unsafe { read(self.address, 0x40) };
        ensure!(
            count <= self.capacity,
            "transient pool count {count} exceeds slab capacity {}",
            self.capacity
        );
        Ok(count)
    }
}

unsafe fn inspect_color_rebuilds(
    image: *const u8,
    slot: usize,
    owned: &BTreeMap<usize, TransientTexture>,
) -> Result<()> {
    // Match the exact wrapper and backing selected by the final stock walk
    // at 08530B61. Multiple view records may refer to a single backing.
    let pool = unsafe { PlannerPool::read(image, slot, (sv_core::sym!("TransientTransitionPlannerPool2Slots") + 0x10000), (sv_core::sym!("TransientTransitionPlannerPool2Capacity") + 0x10000), 0x28)? };
    let list = pool.address;
    let (lock, unlock, _) = unsafe { sv_frame::startup_frame_ring_lock::frame_ring_lock(image.cast_mut()) };
    struct HeldList(sv_core::startup_title_memory::TitleLockOperation, *mut u8);
    impl Drop for HeldList {
        fn drop(&mut self) {
            unsafe { (self.0)(self.1) }
        }
    }
    unsafe { lock(list) };
    let _locked = HeldList(unlock, list);
    let count = unsafe { pool.count()? };
    let sentinel = list.addr() + 0x28;
    let mut node: usize = unsafe { read(list, 0x30) };
    for index in 0..count {
        ensure!(
            pool.ordinal(node).is_some(),
            "transient pool {slot}, view {index}: node {node:#x} is outside the live slab"
        );
        let current = node as *const u8;
        let wrapper: *const u8 = unsafe { read(current, 0x10) };
        ensure!(
            !wrapper.is_null(),
            "transient pool {slot}, view {index}: missing stock wrapper"
        );
        let backing: usize = unsafe { read(wrapper, 8) };
        ensure!(
            backing != 0,
            "transient pool {slot}, view {index}: missing stock backing"
        );
        let usage: u16 = unsafe { read(backing as *const u8, 0x0e) };
        let flags: u8 = unsafe { read(wrapper, 0x12) };
        let consumer = if flags & 1 == 0 && usage & 0x40 != 0 {
            if flags & 0x80 == 0 {
                ((sv_core::sym!("BuildRetailDeferredDepthAttachment")) as u32)
            } else {
                ((sv_core::sym!("BuildRetailDeferredCompoundDepth")) as u32)
            }
        } else if usage & 0x20 != 0 {
            ((sv_core::sym!("BuildRetailDeferredColorAttachment")) as u32)
        } else {
            node = unsafe { read(current, 8) };
            continue;
        };
        let native = owned.get(&backing).with_context(|| format!(
            "missing native transient consumer input: pool {slot} view {index}, ELF {consumer:08x}, wrapper {:#x} backing {backing:#x}",
            wrapper.addr()
        ))?;
        let context = || {
            format!(
                "missing native transient consumer: pool {slot} view {index}, ELF {consumer:08x}, backing {backing:#x} ID {:04x} passes {:02x}..={:02x}",
                native.id, native.first_pass, native.last_pass
            )
        };
        ensure!(consumer == ((sv_core::sym!("BuildRetailDeferredColorAttachment")) as u32), "{}", context());
        let view = unsafe { resolve_transient_color_rebuild(image, wrapper, current.add(0x18)) }
            .with_context(context)?;
        eprintln!(
            "SkylineVice transient pool {slot} view {index} resolved ID {:02x} native color view {:?} {:?} mip {}+{} layer {}+{}",
            view.texture.id,
            view.view,
            view.format,
            view.range.base_mip_level,
            view.range.level_count,
            view.range.base_array_layer,
            view.range.layer_count
        );
        node = unsafe { read(current, 8) };
    }
    ensure!(
        node == sentinel,
        "transient pool {slot} view list exceeded its count"
    );
    Ok(())
}

/// Half-pair root and its optional storage view; the view drops first.
struct HalfPairLease {
    storage: Option<TransientStorageView>,
    target: SceneAttachment,
}

/// Realize the half-resolution pair following the stock CPU registration and
/// publication at ELF 0x04236C35 or 0x04236C74.
///
/// # Safety
/// The pinned producer supplies the mapped image, original descriptor and clear.
/// `wrapper` is the published stock return. Zero preserves stock failure.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_scene_transient_half_pair(
    image: *const u8,
    ordinal: u32,
    wrapper: usize,
    description: *const [u8; 14],
    clear: *const [u32; 4],
) -> bool {
    effect_bridge("scene transient half pair", || {
        let index = usize::try_from(ordinal)?;
        ensure!(
            index < 2 && !image.is_null(),
            "invalid scene transient owner"
        );
        let root = *HALF_PAIR_FIRST_ROOT + 8 * index;
        let published = unsafe { image.add(root).cast::<usize>().read_unaligned() };
        if published != wrapper {
            sv_core::startup_guard_log::observe_once("scene transient half-pair publication", index as u64, || {
                format!("scene transient half-pair root {index} holds {published:#x}, the factory returned {wrapper:#x}; publishing the returned wrapper")
            });
        }
        if wrapper == 0 {
            return Ok(());
        }
        let backing = unsafe { ((wrapper + 8) as *const usize).read_unaligned() };
        // Registry IDs are allocation-order dependent; `backing_id` checks the
        // 0x0981 kind and a nonzero ID, and the registry rejects duplicates.
        let _ = unsafe { backing_id(backing)? };
        if TEXTURES
            .lock()
            .ok()
            .context("transient texture owner lock poisoned")?
            .contains_key(&(image.addr(), backing))
        {
            return Ok(());
        }
        let fields = unsafe { description.read_unaligned() };
        let extent = sv_frame::startup_scene_registry::scene_extent(&fields);
        let [width, height] = unsafe { image.add((sv_core::sym!("TransientTransitionSkylinevicePublishSceneTransientHalfPairImageOperand1") + 0x10000)).cast::<[i32; 2]>().read_unaligned() };
        ensure!(
            width > 1
                && height > 1
                && extent.width == (width / 2) as u32
                && extent.height == (height / 2) as u32
                && fields[4..] == [1, 0, 1, 0x0a, 0xff, 0, 1, 0, 0, 3]
                && unsafe { clear.read_unaligned() } == [0; 4],
            "scene transient half-pair recipe changed"
        );
        // The stock factory call (04236C00..04236C21, `0386A690` with flags 0x28) gives
        // the backing usage 0x28: no engine UAV bit. The planner nevertheless queues
        // this backing's view on the F10 list (`01BCADB0` edx=1 -> `08516CB0` default
        // view with descriptor bit +0x40&2, writable) and row 252 requests it as a
        // Storage view. The builder never tests the usage word, so the engine's own
        // request is the data: create the root with STORAGE and publish a storage view.
        let engine_usage: u16 = unsafe { read(backing as *const u8, 0x0e) };
        ensure!(
            engine_usage & 0x20 != 0 && engine_usage & !0xa8 == 0,
            "scene transient half-pair backing usage {engine_usage:#x} is outside the lowered set"
        );
        let storage = true;
        let target = with_startup_device(|instance, physical, device| unsafe {
            let target = SceneAttachment::create(
                instance,
                physical,
                device,
                TitleAttachmentDesc {
                    extent,
                    layers: 1,
                    kind: 1,
                    format: 0x0a,
                    layout_request: 0xff,
                    sample_mode: 0,
                    mip_levels: 1,
                    options: 0,
                    option_byte: 3,
                    usage_flags: if storage { 0xa8 } else { 0x28 },
                    clear: StartupClear::Color([0.0; 4]),
                },
            )?;
            let storage = storage.then(|| target.create_transient_storage_view()).transpose()?;
            Ok(Arc::new(HalfPairLease { storage, target }))
        })?;
        let binding = target.target.binding();
        let handle = *binding.image;
        let view = *binding.view;
        unsafe {
            publish_transient_texture(
                image,
                backing,
                0x87,
                0x88,
                handle,
                TransientViews {
                    sampled: Some(view),
                    storage: target.storage.as_ref().map(TransientStorageView::handle),
                    attachment: Some(view),
                },
                target,
            )
        }
    })
}

/// # Safety
/// Called at the pair's original teardown before either stock wrapper drops.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_scene_transient_half_pair(
    image: *const u8,
) -> bool {
    effect_bridge("retire scene transient half pair", || {
        ensure!(!image.is_null(), "missing title image");
        for root in [*HALF_PAIR_FIRST_ROOT, *HALF_PAIR_FIRST_ROOT + 8] {
            let wrapper = unsafe { image.add(root).cast::<usize>().read_unaligned() };
            if wrapper != 0 {
                let backing = unsafe { ((wrapper + 8) as *const usize).read_unaligned() };
                retire_transient_texture(image, backing)?;
            }
        }
        Ok(())
    })
}

/// # Safety
/// Run on the regular render thread at the stock state-2 acknowledgment path,
/// after its prior work and before the original CAS to state 3.
/// Returns 0 for an unrelated handoff, 1 after the native fence, or 2 on error.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_quiesce_regular_transient_handoff(
    image: *const u8,
) -> u32 {
    effect_bridge_result("regular transient handoff", || {
        ensure!(!image.is_null(), "missing title image");
        let request = unsafe { image.add((*REQUEST)).read() };
        if request == 0 {
            return Ok(0);
        }
        let admission = unsafe { &*image.add((*ADMISSION)).cast::<AtomicU32>() };
        let mode = unsafe { image.add((*MODE)).read() };
        let admitted = admission.load(Ordering::Acquire);
        if request != 1 || mode != 0 || admitted != 2 {
            // Still fence native work before the stock state CAS; the fence is safe in any state.
            sv_core::startup_guard_log::observe_once("transient render handoff state", u64::from(request) << 16 | u64::from(mode) << 8 | u64::from(admitted), || {
                format!("transient render handoff with request {request}, mode {mode}, admission {admitted} (retail 1, 0, 2); native fence taken")
            });
        }
        unsafe { crate::startup_post_services::complete_regular_transient_handoff(image) }?;
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// The matched stock planner caller owns the slot walk and supplies its
/// readable 24-byte scratch records.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_report_transient_planner_coverage(
    image: *const u8,
    slot: usize,
    rows: *const [usize; 3],
    count: usize,
) {
    effect_bridge("transient planner admission", || {
        ensure!(
            !image.is_null() && !rows.is_null() && count != 0,
            "missing stock transient planner input (pool {slot}, count {count})"
        );
        let pool = unsafe { PlannerPool::read(image, slot, (sv_core::sym!("WitnessR25WitnessGenG181") + 0x10000), (sv_core::sym!("TransientTransitionPlannerPool0Capacity") + 0x10000), 0x30)? };
        ensure!(
            count == unsafe { pool.count()? },
            "transient pool {slot} changed during scratch collection (count {count})"
        );
        let textures = TEXTURES
            .lock()
            .ok()
            .context("transient texture owner lock poisoned")?;
        let mut seen = std::collections::BTreeSet::new();
        let mut owned = BTreeMap::new();
        for index in 0..count {
            // Only the first scratch word is initialized before 08530C20.
            let record = unsafe { rows.add(index).cast::<*const u8>().read_unaligned() };
            let ordinal = record.addr().checked_sub(0x10)
                .and_then(|node| pool.ordinal(node))
                .filter(|ordinal| seen.insert(*ordinal))
                .with_context(|| format!(
                    "transient pool {slot}, row {index}: invalid or repeated slab node for {record:p}"
                ))?;
            let backing: usize = unsafe { read(record, 0) };
            ensure!(
                backing != 0,
                "transient pool {slot}, row {index}, node {ordinal}: missing stock backing"
            );
            let [kind, id] = unsafe { read::<[u16; 2]>(backing as *const u8, 0x10) };
            let [first, last] = unsafe { read::<[u32; 2]>(record, 0x10) };
            ensure!(
                first <= last && id != 0,
                "transient pool {slot}, row {index}, node {ordinal}: backing {backing:#x} has invalid ID {id:04x} or passes {first:02x}..={last:02x}"
            );
            // Keyed-target buffer rows (prim keyedtarget, 0386BC10) hold a
            // native buffer lease; buffer placement is still unimplemented.
            if kind & 1 == 1 && kind != 0x0981 {
                if let Some((bid, bfirst, blast)) =
                    crate::startup_prim_keyedtarget::transient_buffer_interval(image.addr(), backing)
                {
                    ensure!(
                        bid == id && u32::from(bfirst) == first && u32::from(blast) == last,
                        "transient pool {slot}, row {index}: keyed buffer {backing:#x} lease ID {bid:04x} passes {bfirst:02x}..={blast:02x} != {id:04x} {first:02x}..={last:02x}"
                    );
                    continue;
                }
            }
            let candidate = textures.get(&(image.addr(), backing));
            let texture = candidate
                .filter(|texture| {
                    kind == 0x0981
                        && texture.id == id
                        && u32::from(texture.first_pass) == first
                        && u32::from(texture.last_pass) == last
                })
                .with_context(|| {
                    let mut detail = format!(
                        "missing matching native transient producer: pool {slot} row {index}/{count} node {ordinal}, backing {backing:#x} kind {kind:04x} ID {id:04x} passes {first:02x}..={last:02x}"
                    );
                    if kind == 0x0981 {
                        let pointer = backing as *const u8;
                        let [width, height, layers] = unsafe { read::<[u16; 3]>(pointer, 0x38) };
                        let usage: u16 = unsafe { read(pointer, 0x0e) };
                        let format: u8 = unsafe { read(pointer, 0x3f) };
                        detail.push_str(&format!(
                            ", {width}x{height} layers {layers} format {format:02x} usage {usage:04x}"
                        ));
                    }
                    if let Some(known) = candidate {
                        detail.push_str(&format!(
                            ", published lease ID {:04x} passes {:02x}..={:02x}",
                            known.id, known.first_pass, known.last_pass
                        ));
                    }
                    detail
                })?;
            owned.insert(backing, texture.clone());
        }
        drop(textures);
        unsafe { inspect_color_rebuilds(image, slot, &owned)? };
        anyhow::bail!(
            "transient pool {slot}: {count} rows matched to native leases, but native placement and descriptor rebinding remain unimplemented (stock ELF 08530C20 / 0852FF57)"
        )
    });
}

/// # Safety
/// The byte-checked hook supplies the backing identity just unlinked by stock.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_unlinked_transient_texture(
    image: *const u8,
    backing: usize,
) -> bool {
    effect_bridge("retire unlinked transient texture", || {
        // Keyed-target owner first (its generation, buffer lease); both
        // retirements are idempotent for backings the owner never published.
        crate::startup_prim_keyedtarget::skylinevice_prim_keyedtarget_retire(image.addr(), backing);
        retire_transient_texture(image, backing)
    })
}

#[cfg(test)]
mod survey_stop1_tests {
    use super::*;
    use ash::vk::Handle;

    const IMAGE_BYTES: usize = 0x0d70_ac00;

    unsafe fn put<T: Copy>(base: *mut u8, offset: usize, value: T) {
        unsafe { base.add(offset).cast::<T>().write_unaligned(value) }
    }

    /// Registry IDs are free-list indexes, so a half-pair backing with any
    /// nonzero ID (3 here, not 0x0a/0x0b) must be admitted by its root cell.
    #[test]
    fn color_rebuild_resolves_half_pair_by_root_cell_not_registry_id() {
        let mut memory = vec![0_u8; IMAGE_BYTES];
        let image = memory.as_mut_ptr();
        let mut backing = [0_usize; 16];
        let mut wrapper = [0_usize; 4];
        let recipe = [0_u32, 0, 1, 0x0a];
        unsafe {
            let b = backing.as_mut_ptr().cast::<u8>();
            put(b, 0x0e, 0x28_u16);
            put(b, 0x10, [0x0981_u16, 3]);
            put(b, 0x3c, 1_u16);
            put(b, 0x3e, [1_u8, 0x0a]);
            put(b, 0x42, 1_u8);
            let w = wrapper.as_mut_ptr().cast::<u8>();
            put(w, 8, b.addr());
            // Ordinal 1 of the half pair (second stock store at ELF 04236C74).
            put(image, (*HALF_PAIR_FIRST_ROOT) + 8, w.addr());
            let recipe_bytes = {
                let mut raw = [0_u8; 13];
                raw[..12].copy_from_slice(
                    &recipe[..3]
                        .iter()
                        .flat_map(|word| word.to_le_bytes())
                        .collect::<Vec<_>>(),
                );
                raw[12] = 0x0a;
                raw
            };
            publish_transient_texture(
                image,
                b.addr(),
                0x87,
                0x88,
                vk::Image::from_raw(7),
                TransientViews {
                    sampled: None,
                    storage: None,
                    attachment: Some(vk::ImageView::from_raw(9)),
                },
                Arc::new(()),
            )
            .unwrap();
            let view =
                resolve_transient_color_rebuild(image, w, recipe_bytes.as_ptr()).unwrap();
            assert_eq!(view.texture.id, 3);
            assert_eq!(view.format, vk::Format::R16G16B16A16_SFLOAT);
            assert_eq!(view.view, vk::ImageView::from_raw(9));

            // A wrapper that no root cell owns is still refused.
            put(image, (*HALF_PAIR_FIRST_ROOT) + 8, 0_usize);
            assert!(resolve_transient_color_rebuild(image, w, recipe_bytes.as_ptr()).is_err());
            retire_transient_texture(image, b.addr()).unwrap();
        }
    }
}

#[cfg(test)]
mod owner_identity_tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn allocation_generation_never_wraps_or_reuses_zero() {
        let last = AtomicU64::new(0);
        assert_eq!(next_allocation_generation(&last).unwrap(), 1);
        last.store(u64::MAX - 1, Ordering::Relaxed);
        assert_eq!(next_allocation_generation(&last).unwrap(), u64::MAX);
        assert!(next_allocation_generation(&last).is_err());
        assert_eq!(last.load(Ordering::Relaxed), u64::MAX);
    }

    #[test]
    fn exact_republication_preserves_generation_and_replacement_keeps_old_snapshot() {
        let views = TransientViews { sampled: Some(vk::ImageView::from_raw(1)), storage: None, attachment: None };
        let image = [0u8; 8];
        let mut backing = [0u8; 0x40];
        backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        backing[0x12] = 7;
        let key = (image.as_ptr().addr(), backing.as_ptr().addr());
        let publish = |lease: Arc<dyn Send + Sync>| {
            unsafe {
                publish_transient_texture(image.as_ptr(), key.1, 1, 2, vk::Image::from_raw(2), views, lease).unwrap();
            }
            TEXTURES.lock().unwrap()[&key].clone()
        };
        let original = publish(Arc::new(()));
        let repeated = publish(original.lease.clone());
        let replacement = publish(Arc::new(()));
        retire_transient_texture(image.as_ptr(), key.1).unwrap();
        assert_ne!(original.allocation_generation, 0);
        assert_eq!(original.allocation_generation, repeated.allocation_generation);
        assert!(replacement.allocation_generation > original.allocation_generation);
        assert!(Arc::ptr_eq(&original.lease, &repeated.lease));
        assert!(!Arc::ptr_eq(&original.lease, &replacement.lease));
    }

    #[test]
    fn refusal_description_names_the_publishing_owner_site() {
        let views = TransientViews { sampled: Some(vk::ImageView::from_raw(1)), storage: None, attachment: None };
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let image = [0u8; 8];
        // A fake backing record: kind 0x0981 at +0x10, nonzero ID at +0x12.
        let mut backing = [0u8; 0x40];
        backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        backing[0x12] = 7;
        unsafe {
            publish_transient_texture(image.as_ptr(), backing.as_ptr().addr(), 1, 2,
                vk::Image::from_raw(2), views, lease).unwrap();
        }
        let texture = TEXTURES.lock().unwrap().remove(&(image.as_ptr().addr(), backing.as_ptr().addr())).unwrap();
        let text = texture.describe_owner();
        assert!(text.contains("startup_transient_transition.rs:"), "{text}");
        assert!(text.contains("storage=false") && text.contains("ID 0x7"), "{text}");
    }
}
