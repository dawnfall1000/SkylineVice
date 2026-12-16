//! Native Vulkan owner and null-slot ABI for retail ELF 040B98F0, mode 1.
//!
//! Evidence: docs/history/ps5-row180-hair-resource-tails.md §A and target/hairA-consumers.md.
//! The empty-frame +30 attach is a CPU recorder receipt, not a GPU binding or clear.
//! No GPU commands may reference this bank until consumers retain its generation
//! in FrameCommands through the actual last-use receipt.

use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub(crate) static INITIAL_CALL: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180HairExtentBankSite4") as u32);
pub(crate) static RECREATE_CALL: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180HairExtentBankSite5") as u32);
static SHELL_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairExtentBankShell") + 0x10000);
pub(crate) const GUEST_SLOTS: [u8; 13] = [
    0x00, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58, 0x60,
];

#[derive(Clone, Copy)]
struct ImagePlan {
    root: u8,
    alias: Option<u8>,
    extent: [u16; 2],
    engine_format: u8,
    option: u8,
    flags: u8,
    key: u32,
}

impl ImagePlan {
    fn spec(self) -> AttachmentSpec {
        let (format, clear) = if self.engine_format == 0x11 {
            (vk::Format::R32G32_UINT, StartupClear::UintColor([0; 4]))
        } else {
            (vk::Format::R8_UNORM, StartupClear::Color([0.0; 4]))
        };
        let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        if self.flags == 0xa8 {
            usage |= vk::ImageUsageFlags::STORAGE;
        }
        if self.root == 0x30 {
            usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        AttachmentSpec {
            extent: vk::Extent2D {
                width: u32::from(self.extent[0]),
                height: u32::from(self.extent[1]),
            },
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear,
        }
    }
}

#[derive(Clone, Copy)]
struct BufferPlan {
    root: u8,
    alias: u8,
    elements: u32,
    tag: u8,
    flags: u8,
    // None denotes the fixed kind-1 factory; the keyed factory has no kind argument here.
    key: Option<u32>,
}

impl BufferPlan {
    fn bytes(self) -> vk::DeviceSize {
        u64::from(self.elements) * 4
    }
}

struct BankPlan {
    images: [ImagePlan; 3],
    buffers: [BufferPlan; 4],
}

impl BankPlan {
    fn new(width: u32, height: u32) -> Result<Self> {
        // Stock shifts are logical and both IMULs keep the low dword. Only
        // texture descriptors truncate to u16; the buffer recipes use the dwords.
        let tw = width.wrapping_add(15) >> 4;
        let th = height.wrapping_add(15) >> 4;
        let large = [width as u16, height as u16];
        let tiles = [tw as u16, th as u16];
        let segments = (width.wrapping_mul(2).wrapping_add(6) & !7)
            .wrapping_mul(height.wrapping_add(7) >> 3)
            .wrapping_add(8);
        let tile_elements = tw.wrapping_mul(th);
        ensure!(
            !large.contains(&0) && !tiles.contains(&0) && segments != 0 && tile_elements != 0,
            "zero dimension/range in row 180 hair targets: {width}x{height}"
        );
        // The keyed factory also does count × stride in a dword (0386BF0F).
        // Refuse a wrapped byte range rather than allocate a different range.
        ensure!(
            segments.checked_mul(4).is_some() && tile_elements.checked_mul(4).is_some(),
            "row 180 hair buffer byte range overflows the stock dword"
        );
        let large_key = 0x002c_0020;
        let tile_key = 0x0094_0020;
        Ok(Self {
            images: [
                ImagePlan {
                    root: 0x00,
                    alias: Some(0x08),
                    extent: large,
                    engine_format: 0x11,
                    option: 0x13,
                    flags: 0xa8,
                    key: large_key,
                },
                ImagePlan {
                    root: 0x30,
                    alias: Some(0x38),
                    extent: tiles,
                    engine_format: 0x3d,
                    option: 0x13,
                    flags: 0xa8,
                    key: tile_key,
                },
                ImagePlan {
                    root: 0x40,
                    alias: None,
                    extent: tiles,
                    engine_format: 0x3d,
                    option: 0x03,
                    flags: 0x28,
                    key: tile_key,
                },
            ],
            buffers: [
                BufferPlan {
                    root: 0x10,
                    alias: 0x18,
                    elements: segments,
                    tag: 0x2d,
                    flags: 0x88,
                    key: Some(large_key),
                },
                BufferPlan {
                    root: 0x20,
                    alias: 0x28,
                    elements: 64,
                    tag: 0x27,
                    flags: 0x90,
                    key: None,
                },
                BufferPlan {
                    root: 0x48,
                    alias: 0x50,
                    elements: tile_elements,
                    tag: 0x2d,
                    flags: 0x88,
                    key: Some(tile_key),
                },
                BufferPlan {
                    root: 0x58,
                    alias: 0x60,
                    elements: 8,
                    tag: 0x27,
                    flags: 0x90,
                    key: None,
                },
            ],
        })
    }
}

struct ImageTarget {
    // Explicit alias drops before the image's inline view and backing.
    alias: Option<OwnedImageView>,
    root: OwnedAttachment,
    plan: ImagePlan,
}

struct BufferAlias {
    // Full raw view {0, UINT_MAX, 0}, resolved to a byte range of this pair's
    // backing. It is not a typed VkBufferView or a second buffer allocation.
    request: [u32; 3],
    range: vk::DescriptorBufferInfo,
}

struct BufferTarget {
    alias: BufferAlias,
    root: OwnedBuffer,
    plan: BufferPlan,
}

struct HairTargetBank {
    // Stock construction order. No slot is visible until all succeed.
    full: ImageTarget,
    segments: BufferTarget,
    fixed64: BufferTarget,
    tiled: ImageTarget,
    tiled_separate: ImageTarget,
    tile_records: BufferTarget,
    fixed8: BufferTarget,
}

impl Drop for HairTargetBank {
    fn drop(&mut self) {
        // Explicit aliases are retired before any root in this generation.
        drop(self.full.alias.take());
        drop(self.tiled.alias.take());
    }
}

fn check_storage_image(spec: AttachmentSpec, features: vk::FormatFeatureFlags) -> Result<()> {
    ensure!(
        !spec.usage.contains(vk::ImageUsageFlags::STORAGE)
            || features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE),
        "format {:?} lacks optimal-tiling STORAGE_IMAGE support",
        spec.format
    );
    Ok(())
}

impl HairTargetBank {
    /// # Safety
    /// `physical` belongs to `instance`; `device` was created for it and must
    /// outlive the returned allocation. Allocates only, and records no work.
    unsafe fn allocate(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        plan: BankPlan,
    ) -> Result<Self> {
        // SAFETY: handles are paired and live by the caller's contract.
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let image = |plan: ImagePlan| -> Result<_> {
            let spec = plan.spec();
            if spec.usage.contains(vk::ImageUsageFlags::STORAGE) {
                let format = unsafe {
                    instance.get_physical_device_format_properties(physical, spec.format)
                };
                check_storage_image(spec, format.optimal_tiling_features)
                    .with_context(|| format!("allocate hair image +{:02x}", plan.root))?;
            }
            let root = unsafe {
                OwnedAttachment::create_with_view_usage(
                    instance,
                    physical,
                    device,
                    spec,
                    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
                )
            }
            .with_context(|| format!("allocate hair image +{:02x}", plan.root))?;
            // Same-image, one-subresource identity view; neither engine format
            // is on the backing-format override list. The stock alias begins
            // {2,0,15,0}, then 0xFFF and a zero tail.
            let alias = plan
                .alias
                .map(|slot| {
                    unsafe { OwnedImageView::create(&root, vk::ImageUsageFlags::STORAGE) }
                        .with_context(|| format!("allocate hair image alias +{slot:02x}"))
                })
                .transpose()?;
            Ok(ImageTarget { alias, root, plan })
        };
        let buffer = |plan: BufferPlan| -> Result<_> {
            let bytes = plan.bytes();
            ensure!(
                bytes <= u64::from(limits.max_storage_buffer_range),
                "hair buffer +{:02x} range {bytes:#x} exceeds maxStorageBufferRange",
                plan.root
            );
            // Allocation capability only, not a binding or proof that the
            // selected pass can use a storage-buffer descriptor. No seed data.
            let root = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    bytes,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }
            .with_context(|| format!("allocate hair buffer +{:02x}", plan.root))?;
            let alias = BufferAlias {
                request: [0, u32::MAX, 0],
                range: vk::DescriptorBufferInfo::default()
                    .buffer(root.handle())
                    .range(bytes),
            };
            Ok(BufferTarget { alias, root, plan })
        };
        let [full, tiled, tiled_separate] = plan.images;
        let [segments, fixed64, tile_records, fixed8] = plan.buffers;
        Ok(Self {
            full: image(full)?,
            segments: buffer(segments)?,
            fixed64: buffer(fixed64)?,
            tiled: image(tiled)?,
            tiled_separate: image(tiled_separate)?,
            tile_records: buffer(tile_records)?,
            fixed8: buffer(fixed8)?,
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct HairTargetCall {
    pub(crate) site: u32,
    pub(crate) image_base: usize,
    pub(crate) shell: usize,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) ordinals: [u32; 3],
    pub(crate) mode: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HairTargetDisposition {
    Stock,
    // Native metadata mirrors shell +7C, but there are no guest root/alias
    // publications. This is not permission to rejoin an unguarded consumer.
    Native { mode: u8 },
}

/// Embed in the Vulkan device owner; drop before destroying that device.
/// No guest objects, frame recording or native recreation are exposed here.
#[derive(Default)]
pub(crate) struct HairTargetBankOwner {
    native: Option<(usize, std::sync::Arc<HairTargetBank>)>,
}

impl HairTargetBankOwner {
    /// # Safety
    /// The Vulkan handles must be paired and remain live until this owner is
    /// dropped. The caller serializes the 13-cell snapshot with guest writes.
    /// Until all readers are lowered, guard every stock read/retirement of
    /// the hair shell (not just known direct RIP references), or leave stock
    /// startup unchanged. `Err` at an admitted cut must stop, not fall back.
    pub(crate) unsafe fn prepare(
        &mut self,
        call: HairTargetCall,
        guest_slots: [usize; GUEST_SLOTS.len()],
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<HairTargetDisposition> {
        self.prepare_with(call, guest_slots, |plan| unsafe {
            HairTargetBank::allocate(instance, physical, device, plan)
        })
    }

    fn prepare_with(
        &mut self,
        call: HairTargetCall,
        guest_slots: [usize; GUEST_SLOTS.len()],
        allocate: impl FnOnce(BankPlan) -> Result<HairTargetBank>,
    ) -> Result<HairTargetDisposition> {
        if ![(*INITIAL_CALL), (*RECREATE_CALL)].contains(&call.site) {
            self.guard_stock_access(call.shell, call.site)?;
            return Ok(HairTargetDisposition::Stock); // Includes the mode-0 mirror wrapper.
        }
        ensure!(
            call.image_base != 0 && call.image_base.checked_add(*SHELL_RVA) == Some(call.shell),
            "row 180 hair target shell mismatch"
        );
        ensure!(
            call.mode == 1 && call.ordinals == [0x20, 0x2c, 0x94],
            "row 180 hair target recipe mismatch"
        );
        if let Some((owned_shell, _)) = &self.native {
            ensure!(
                call.site == (*RECREATE_CALL) && *owned_shell == call.shell,
                "duplicate or foreign hair target owner"
            );
            ensure!(
                guest_slots == [0; 13],
                "mixed guest/native hair target bank"
            );
        } else if guest_slots.iter().any(|&slot| slot != 0) {
            return Ok(HairTargetDisposition::Stock);
        }
        // Detached registry transaction: the prior set remains live across every
        // fallible operation. No guest descriptor, shell field or fence is implied.
        let bank = allocate(BankPlan::new(call.width, call.height)?)?;
        self.native = Some((call.shell, std::sync::Arc::new(bank)));
        Ok(HairTargetDisposition::Native { mode: call.mode })
    }

    /// Guard stock first use before any slot or mode load, including the
    /// attachment path 011EA2A0, dispatch 030F5C43, and teardown 0647E4A0.
    /// The caller still needs full reader coverage before installing the cut.
    pub(crate) fn guard_stock_access(&self, shell: usize, site: u32) -> Result<()> {
        if let Some((owned_shell, _)) = &self.native {
            ensure!(
                *owned_shell != shell,
                "stock access to guarded row 180 hair target bank at {site:08X}"
            );
        }
        Ok(())
    }
}

// Lock order: RendererPool -> LIVE. Admission reserves under LIVE, releases
// it, then requests the device. Commit and renderer destruction both hold
// the renderer lock before LIVE. No renderer calls happen from a reader.
#[derive(Default)]
struct LiveEntry {
    owner: HairTargetBankOwner,
    generation: u64,
    device: Option<vk::Device>,
    pending: bool,
    retired: bool,
    failure: Option<String>,
    attached: BTreeMap<usize, AttachReceipt>,
}

#[derive(Debug, PartialEq, Eq)]
struct AttachReceipt {
    generation: u64,
    slot: u8,
    extent: [u16; 2],
}

impl LiveEntry {
    fn bank(&self) -> Result<&HairTargetBank> {
        if let Some(reason) = &self.failure {
            bail!("BuildHairExtentResourceBank failed: {reason}");
        }
        ensure!(!self.pending, "BuildHairExtentResourceBank still pending");
        ensure!(
            !self.retired,
            "BuildHairExtentResourceBank generation retired"
        );
        self.owner
            .native
            .as_ref()
            .map(|(_, bank)| bank.as_ref())
            .context("BuildHairExtentResourceBank generation missing")
    }

    fn record_attach(&mut self, context: usize) -> Result<()> {
        let tiled = self.bank()?.tiled.plan;
        ensure!(
            context != 0,
            "missing title recorder for native hair +30 attach"
        );
        let receipt = AttachReceipt {
            generation: self.generation,
            slot: tiled.root,
            extent: tiled.extent,
        };
        self.attached.insert(context, receipt);
        Ok(())
    }
}

static LIVE: Mutex<BTreeMap<(usize, usize), LiveEntry>> = Mutex::new(BTreeMap::new());

/// 0643BB28 reads BF00018 (+30) for CS123 D9865C25. Return the sampled
/// root and its generation. The producer separately establishes contents.
pub(crate) fn classifier_plane(image: usize) -> Result<(u64, NativeBinding)> {
    let shell = image.checked_add(*SHELL_RVA).context("hair shell overflow")?;
    let key = owner_key(image, shell).context("invalid classifier hair shell")?;
    let state = LIVE.lock().map_err(|_| anyhow::anyhow!("hair owner lock poisoned"))?;
    let entry = state.get(&key).context("missing classifier hair bank")?;
    let target = &entry.bank()?.tiled;
    let (owned_shell, bank) = entry.owner.native.as_ref().context("missing hair generation")?;
    let root = &target.root;
    let plan = target.plan;
    let spec = root.spec;
    let range = spec.range;
    let device = root.device.handle();
    ensure!(
        *owned_shell == shell && entry.generation != 0 && device != vk::Device::null()
            && entry.device == Some(device) && root.image != vk::Image::null()
            && root.view != vk::ImageView::null()
            && target.alias.as_ref().is_some_and(|alias| {
                alias.device.handle() == device && alias.view != vk::ImageView::null()
                    && alias.view != root.view
            }),
        "invalid classifier hair +30 generation {} or device", entry.generation
    );
    ensure!(
        plan.root == 0x30 && plan.alias == Some(0x38) && plan.key == 0x0094_0020
            && plan.engine_format == 0x3d && plan.option == 0x13 && plan.flags == 0xa8
            && !plan.extent.contains(&0) && spec.extent == plan.spec().extent
            && spec.format == vk::Format::R8_UNORM && spec.samples == vk::SampleCountFlags::TYPE_1
            && spec.usage.contains(plan.spec().usage)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0 && range.level_count == 1
            && range.base_array_layer == 0 && range.layer_count == 1,
        "classifier hair +30 shape {:?} {:?} {:?} {:?}", spec.format, spec.extent, spec.usage, range
    );
    Ok((entry.generation, NativeBinding::Image {
        owner: "row180 hair +30",
        role: ImageRole::Sampled,
        image: root.image,
        view: root.view,
        format: spec.format,
        extent: vk::Extent3D { width: spec.extent.width, height: spec.extent.height, depth: 1 },
        usage: spec.usage,
        range,
        dimensions: (1, 1),
        clear: None,
        lease: bank.clone(),
    }))
}

fn owner_key(image: usize, shell: usize) -> Option<(usize, usize)> {
    (image != 0 && image.checked_add(*SHELL_RVA) == Some(shell)).then_some((image, shell))
}

fn logged(site: u32, fallback: u64, run: impl FnOnce() -> Result<u64>) -> u64 {
    match run() {
        Ok(status) => status,
        Err(err) => {
            eprintln!("[arena] Row 180 hair extent bank ELF {site:08X}: {err:#}");
            fallback
        }
    }
}

unsafe fn guest_snapshot(shell: *mut u8) -> [usize; GUEST_SLOTS.len()] {
    GUEST_SLOTS.map(|offset| unsafe { shell.add(offset.into()).cast::<usize>().read_unaligned() })
}

/// The exact call/owner/recipe and cold guest cells admit the native path.
/// 0 = stock, 1 = complete, 2 = recorded native allocation failure (void
/// caller continuation), 3 = broken owned contract (producer UD2).
///
/// # Safety
/// The installed thunk identifies the pinned mapped PE and serializes the
/// stock guest shell writes with constructor/teardown execution.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_hair_extent_bank(
    image: usize,
    return_pc: usize,
    shell: *mut u8,
    width: u32,
    height: u32,
    ordinal0: u32,
    ordinal1: u32,
    ordinal2: u32,
    mode: u32,
) -> u64 {
    unsafe {
        prepare_via(
            image,
            return_pc,
            shell,
            width,
            height,
            [ordinal0, ordinal1, ordinal2],
            mode,
            |allocate| crate::vk_device::with_startup_device(allocate),
        )
    }
}

type AllocateBank<'a> = dyn FnMut(&Instance, vk::PhysicalDevice, &Device) -> Result<()> + 'a;

unsafe fn prepare_via(
    image: usize,
    return_pc: usize,
    shell: *mut u8,
    width: u32,
    height: u32,
    ordinals: [u32; 3],
    mode: u32,
    use_device: impl FnOnce(&mut AllocateBank<'_>) -> Result<()>,
) -> u64 {
    let Some(key) = owner_key(image, shell.addr()) else {
        return 0;
    };
    let site = [(*INITIAL_CALL), (*RECREATE_CALL)]
        .into_iter()
        .find(|&site| image.checked_add(0x10000 + site as usize + 5) == Some(return_pc));
    logged(site.unwrap_or(*INITIAL_CALL), 3, || {
        let mut state = LIVE
            .lock()
            .map_err(|_| anyhow::anyhow!("hair owner lock poisoned"))?;
        let existing = state.get(&key);
        let owned = existing.is_some_and(|entry| !entry.retired);
        if site.is_none() || ordinals != [0x20, 0x2c, 0x94] || mode != 1 {
            ensure!(
                existing.is_none(),
                "rejected stock recipe/return for native-owned hair shell"
            );
            return Ok(0);
        }
        let site = site.unwrap();
        let slots = unsafe { guest_snapshot(shell) };
        if slots != [0; GUEST_SLOTS.len()] {
            ensure!(existing.is_none(), "mixed guest/native hair target bank");
            return Ok(0);
        }
        ensure!(
            !existing.is_some_and(|entry| entry.pending),
            "overlapping hair build"
        );
        ensure!(
            !owned || site == (*RECREATE_CALL),
            "duplicate initial hair build"
        );
        let entry = state.entry(key).or_default();
        let generation = entry
            .generation
            .checked_add(1)
            .context("hair generation exhausted")?;
        entry.pending = true;
        entry.retired = false;
        drop(state);

        // The original callee writes +7C before its first allocation and does
        // not write the outgoing argument slot. Guest publications stay null.
        unsafe { shell.add(0x7c).write(mode as u8) };
        let call = HairTargetCall {
            site,
            image_base: image,
            shell: shell.addr(),
            width,
            height,
            ordinals,
            mode: mode as u8,
        };
        let result = use_device(&mut |instance, physical, device| {
            let mut state = LIVE
                .lock()
                .map_err(|_| anyhow::anyhow!("hair owner lock poisoned"))?;
            let entry = state.get_mut(&key).context("missing reserved hair owner")?;
            ensure!(entry.pending, "hair build lost admission");
            ensure!(
                entry
                    .device
                    .is_none_or(|previous| previous == device.handle()),
                "hair renderer changed"
            );
            ensure!(
                unsafe { entry.owner.prepare(call, slots, instance, physical, device) }?
                    == HairTargetDisposition::Native { mode: 1 },
                "admitted hair build returned stock"
            );
            entry.device = Some(device.handle());
            entry.generation = generation;
            entry.pending = false;
            entry.retired = false;
            entry.failure = None;
            entry.attached.clear();
            eprintln!(
                "[arena] BuildHairExtentResourceBank ELF {site:08X}: native generation {generation}, {width}x{height}, 13 null guest slots"
            );
            Ok(())
        });
        if let Err(err) = result {
            let mut state = LIVE
                .lock()
                .map_err(|_| anyhow::anyhow!("hair owner lock poisoned"))?;
            let entry = state.get_mut(&key).context("missing failed hair owner")?;
            entry.pending = false;
            entry.failure = Some(format!("{err:#}"));
            eprintln!(
                "[arena] BuildHairExtentResourceBank ELF {site:08X}: {err:#}; keep null slots"
            );
            return Ok(2);
        }
        Ok(1)
    })
}

fn with_owned(
    image: usize,
    shell: usize,
    f: impl FnOnce(&mut LiveEntry) -> Result<u64>,
) -> Result<u64> {
    let Some(key) = owner_key(image, shell) else {
        return Ok(0);
    };
    let mut state = LIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("hair owner lock poisoned"))?;
    state.get_mut(&key).map_or(Ok(0), f)
}

/// 0 = stock; 1 = failed/retired (UD2); bit 32 + packed H:W = native extent.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_hair_extent(image: usize, shell: usize) -> u64 {
    logged(sv_core::sym!("Row180HairExtentBankSite6") as u32, 1, || {
        with_owned(image, shell, |entry| {
            let [w, h] = entry.bank()?.full.plan.extent;
            Ok(0x1_0000_0000 | (u64::from(h) << 16) | u64::from(w))
        })
    })
}

/// 0 = stock; 1 = native +30 CPU attach receipt; 2 = UD2.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_attach_row180_hair_extent_plane(
    image: usize,
    shell: usize,
    context: usize,
) -> u64 {
    logged(sv_core::sym!("Row180HairExtentBankSite7") as u32, 2, || {
        with_owned(image, shell, |entry| {
            entry.record_attach(context)?;
            Ok(1)
        })
    })
}

/// 0 = unrelated/unclaimed; 1 = named guard trap (including failed owners).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_hair_extent_bank(
    image: usize,
    shell: usize,
    site: u32,
) -> u64 {
    logged(site, 1, || {
        with_owned(image, shell, |entry| {
            entry.bank()?;
            bail!(
                "unported reader of BuildHairExtentResourceBank generation {}",
                entry.generation
            )
        })
    })
}

/// Both 0 and 1 run the original null-tolerant destructor, 2 traps.
/// # Safety
/// Called from the pinned teardown with a still mapped, serialized shell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_hair_extent_bank(
    image: usize,
    shell: *mut u8,
) -> u64 {
    logged(sv_core::sym!("Row180HairExtentBankSite8") as u32, 2, || {
        with_owned(image, shell.addr(), |entry| {
            ensure!(!entry.pending, "retirement overlaps hair build");
            ensure!(
                unsafe { guest_snapshot(shell) } == [0; GUEST_SLOTS.len()],
                "mixed hair teardown"
            );
            // GPU readers retain the bank through their own generation lease.
            entry.attached.clear();
            entry.device = None;
            entry.retired = true;
            entry.owner.native.take();
            Ok(1)
        })
    })
}

/// Called by RendererPool::drop after GPU readers retire, before device destruction.
pub(crate) fn release_device_hair_extent_banks(device: vk::Device) {
    let mut state = LIVE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for entry in state
        .values_mut()
        .filter(|entry| entry.device == Some(device))
    {
        entry.attached.clear();
        entry.device = None;
        entry.retired = true;
        entry.owner.native.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initial_call() -> HairTargetCall {
        let image_base = 0x003f_0000;
        HairTargetCall {
            site: (*INITIAL_CALL),
            image_base,
            shell: image_base + (*SHELL_RVA),
            width: 1921,
            height: 1081,
            ordinals: [0x20, 0x2c, 0x94],
            mode: 1,
        }
    }

    #[test]
    fn mode_one_uses_unrounded_input_and_stock_dword_arithmetic() {
        let plan = BankPlan::new(1921, 1081).unwrap();
        assert_eq!(
            plan.images.map(|image| image.spec().usage.contains(vk::ImageUsageFlags::TRANSFER_DST)),
            [false, true, false]
        );
        assert_eq!(
            plan.images.map(|image| image.extent),
            [[1921, 1081], [121, 68], [121, 68]]
        );
        assert_eq!(
            plan.buffers.map(|buffer| buffer.bytes()),
            [2_093_344, 256, 32_912, 32]
        );
        assert_eq!(
            plan.images
                .map(|image| (image.root, image.alias, image.key)),
            [
                (0, Some(8), 0x002c_0020),
                (0x30, Some(0x38), 0x0094_0020),
                (0x40, None, 0x0094_0020)
            ]
        );
        assert_eq!(
            plan.buffers
                .map(|buffer| (buffer.root, buffer.alias, buffer.tag)),
            [
                (0x10, 0x18, 0x2d),
                (0x20, 0x28, 0x27),
                (0x48, 0x50, 0x2d),
                (0x58, 0x60, 0x27)
            ]
        );
        assert_eq!(BankPlan::new(65_537, 9).unwrap().images[0].extent, [1, 9]);
        let wrapped = BankPlan::new(65_535, 262_145).unwrap();
        assert_eq!(wrapped.images[0].extent, [65_535, 1]);
        assert_eq!(wrapped.buffers[0].elements, 131_080);
        assert!(BankPlan::new(65_536, 9).is_err());
        assert!(BankPlan::new(65_535, 65_535).is_err());
    }

    #[test]
    fn stock_mode_zero_and_preexisting_cells_do_not_allocate() -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        let untouched = |_: BankPlan| panic!("stock path attempted a native allocation");
        let mirror = HairTargetCall {
            site: 0x040b_98d4,
            shell: call.image_base + 0x10000 + 0x0bf0_c2d0,
            mode: 0,
            ..call
        };
        assert_eq!(
            owner.prepare_with(mirror, [0; 13], untouched)?,
            HairTargetDisposition::Stock
        );
        for index in 0..GUEST_SLOTS.len() {
            let mut cells = [0; 13];
            cells[index] = 1;
            assert_eq!(
                owner.prepare_with(call, cells, untouched)?,
                HairTargetDisposition::Stock
            );
        }
        owner.guard_stock_access(call.shell, 0x011e_a2a0)?;
        Ok(())
    }

    #[test]
    fn invalid_admission_and_failed_allocation_publish_nothing() -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        let untouched = |_: BankPlan| panic!("invalid path attempted a native allocation");
        for invalid in [
            HairTargetCall { shell: 0, ..call },
            HairTargetCall { mode: 0, ..call },
            HairTargetCall {
                ordinals: [0x94, 0x2c, 0x20],
                ..call
            },
            HairTargetCall { width: 0, ..call },
            HairTargetCall { height: 0, ..call },
        ] {
            assert!(owner.prepare_with(invalid, [0; 13], untouched).is_err());
        }
        assert!(
            owner
                .prepare_with(call, [0; 13], |_| bail!("injected device failure"))
                .is_err()
        );
        assert!(owner.native.is_none());
        owner.guard_stock_access(call.shell, sv_core::sym!("Row180HairExtentBankAnchorsSite23") as u32)?;
        Ok(())
    }

    fn bridge_call(
        site: u32,
        shell: *mut u8,
        w: u32,
        h: u32,
        use_device: impl FnOnce(&mut AllocateBank<'_>) -> Result<()>,
    ) -> u64 {
        let image = shell.addr() - (*SHELL_RVA);
        unsafe {
            prepare_via(
                image,
                image + site as usize + 0x10000 + 5,
                shell,
                w,
                h,
                [0x20, 0x2c, 0x94],
                1,
                use_device,
            )
        }
    }

    #[test]
    fn admitted_bridge_failure_is_named_and_preserves_every_guest_slot() {
        let mut storage = [0u64; 16];
        let shell = storage.as_mut_ptr().cast::<u8>();
        let image = shell.addr() - (*SHELL_RVA);
        let pc = image + (*INITIAL_CALL) as usize + 0x10005;
        let invoke = |pc, mode| unsafe {
            skylinevice_prepare_row180_hair_extent_bank(
                image, pc, shell, 1921, 1081, 0x20, 0x2c, 0x94, mode,
            )
        };
        assert_eq!(invoke(pc + 1, 1), 0);
        assert_eq!(invoke(pc, 0), 0);
        storage[3] = 123;
        assert_eq!(invoke(pc, 1), 0);
        assert_eq!(storage[3], 123);
        storage[3] = 0;
        storage[15] = 0x887766A544332211;
        assert_eq!(
            bridge_call((*INITIAL_CALL), shell, 1921, 1081, |_| bail!(
                "injected device failure"
            )),
            2
        );
        assert_eq!(storage[15], 0x8877660144332211);
        assert_eq!(&storage[..13], &[0; 13]);
        assert_eq!(skylinevice_row180_hair_extent(image, shell.addr()), 1);
        assert_eq!(
            skylinevice_attach_row180_hair_extent_plane(image, shell.addr(), 1),
            2
        );
        assert_eq!(
            skylinevice_guard_row180_hair_extent_bank(image, shell.addr(), sv_core::sym!("Row180HairExtentBankGuardSite31") as u32),
            1
        );
        assert_eq!(
            skylinevice_guard_row180_hair_extent_bank(image, shell.addr() + 8, sv_core::sym!("Row180HairExtentBankGuardSite31") as u32),
            0
        );
        assert_eq!(invoke(pc, 0), 3);
        let key = (image, shell.addr());
        assert_eq!(
            LIVE.lock().unwrap()[&key].failure.as_deref(),
            Some("injected device failure")
        );
        assert_eq!(
            unsafe { skylinevice_retire_row180_hair_extent_bank(image, shell) },
            1
        );
        LIVE.lock().unwrap().remove(&key);
    }

    #[test]
    fn r8_storage_requires_optimal_tiling_feature_only_when_requested() {
        let plan = BankPlan::new(1921, 1081).unwrap();
        let r8_color =
            vk::FormatFeatureFlags::COLOR_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE;
        assert!(check_storage_image(plan.images[1].spec(), r8_color).is_err());
        assert!(
            check_storage_image(
                plan.images[1].spec(),
                r8_color | vk::FormatFeatureFlags::STORAGE_IMAGE
            )
            .is_ok()
        );
        assert!(check_storage_image(plan.images[2].spec(), r8_color).is_ok());
    }

    #[test]
    #[ignore = "requires a Vulkan device"]
    fn device_allocates_complete_bank_without_exposing_first_use() -> Result<()> {
        // No surface, queues submitted, title data or title startup.
        let entry = unsafe { ash::Entry::load() }?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
        }?;
        let result = (|| -> Result<()> {
            let physical = unsafe { instance.enumerate_physical_devices() }?
                .into_iter()
                .next()
                .context("no Vulkan physical device")?;
            let props = unsafe { instance.get_physical_device_properties(physical) };
            eprintln!(
                "Vulkan test device: {}",
                props.device_name_as_c_str()?.to_string_lossy()
            );
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|q| {
                    q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .context("no Vulkan graphics family")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )
            }?;
            let result = check_device_bank(
                &instance,
                physical,
                &device,
                props.limits.max_image_dimension2_d,
            )
            .and_then(|()| check_device_bridge(&instance, physical, &device));
            // Even a failed fixture assertion must not destroy Vulkan before
            // clearing this test's graph owners.
            release_device_hair_extent_banks(device.handle());
            unsafe { device.destroy_device(None) };
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }

    fn check_device_bridge(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<()> {
        let mut storage = [0u64; 16];
        let shell = storage.as_mut_ptr().cast::<u8>();
        let image = shell.addr() - (*SHELL_RVA);
        let key = (image, shell.addr());
        let use_device = |allocate: &mut AllocateBank<'_>| allocate(instance, physical, device);
        let dims = || skylinevice_row180_hair_extent(image, shell.addr());
        let recorder = 0xDEADBEEF;
        ensure!(
            bridge_call((*INITIAL_CALL), shell, 1921, 1081, use_device) == 1,
            "bridge allocate"
        );
        ensure!(
            dims() == 0x1_0439_0781 && storage[15] == (1 << 32),
            "bridge extent and mode"
        );
        ensure!(
            skylinevice_attach_row180_hair_extent_plane(image, shell.addr(), recorder) == 1,
            "attach receipt"
        );
        let first = {
            let state = LIVE.lock().unwrap();
            let entry = &state[&key];
            ensure!(
                entry.attached[&recorder]
                    == (AttachReceipt {
                        generation: 1,
                        slot: 0x30,
                        extent: [121, 68]
                    }),
                "wrong +30 receipt"
            );
            std::sync::Arc::downgrade(&entry.owner.native.as_ref().unwrap().1)
        };
        let (generation, plane) = classifier_plane(image)?;
        {
            let bank = first.upgrade().context("missing first hair generation")?;
            ensure!(
                generation == 1 && matches!(&plane, NativeBinding::Image {
                    role: ImageRole::Sampled, image, view, clear: None, ..
                } if *image == bank.tiled.root.image && *view == bank.tiled.root.view),
                "classifier did not select sampled +30 root"
            );
        }
        // Bad dimensions use the real planning path to fail without replacing
        // the prior complete generation; readers may not treat it as success.
        ensure!(
            bridge_call((*RECREATE_CALL), shell, 0, 39, use_device) == 2,
            "failed recreate status"
        );
        ensure!(
            dims() == 1 && classifier_plane(image).is_err() && first.strong_count() == 2,
            "failed recreation leaked success or old bank"
        );
        ensure!(
            bridge_call((*RECREATE_CALL), shell, 75, 39, use_device) == 1,
            "bridge recreate"
        );
        ensure!(first.strong_count() == 1, "classifier lost first generation lease");
        drop(plane);
        ensure!(
            dims() == 0x1_0027_004B && first.strong_count() == 0 && classifier_plane(image)?.0 == 2,
            "whole generation was not replaced"
        );
        let next = {
            let state = LIVE.lock().unwrap();
            let entry = &state[&key];
            ensure!(
                entry.generation == 2 && entry.attached.is_empty(),
                "recreation kept stale receipt"
            );
            std::sync::Arc::downgrade(&entry.owner.native.as_ref().unwrap().1)
        };
        ensure!(
            unsafe { skylinevice_retire_row180_hair_extent_bank(image, shell) } == 1,
            "bridge retire"
        );
        ensure!(
            next.strong_count() == 0 && dims() == 1 && storage[..13] == [0; 13]
                && classifier_plane(image).is_err(),
            "retirement did not drop null-slot bank"
        );
        LIVE.lock().unwrap().remove(&key);
        Ok(())
    }

    fn check_device_bank(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        max_image_2d: u32,
    ) -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        if max_image_2d < u32::from(u16::MAX) {
            // Fail the fifth backing after the first four allocations and
            // their aliases; error must not publish the earlier objects.
            let err = owner
                .prepare_with(call, [0; 13], |mut plan| {
                    plan.images[2].extent[0] = u16::MAX;
                    unsafe { HairTargetBank::allocate(instance, physical, device, plan) }
                })
                .unwrap_err();
            assert!(err.to_string().contains("+40"));
            assert!(owner.native.is_none());
        }
        assert_eq!(
            unsafe { owner.prepare(call, [0; 13], instance, physical, device) }?,
            HairTargetDisposition::Native { mode: 1 }
        );
        let (_, bank) = owner
            .native
            .as_ref()
            .context("missing bank after allocation")?;
        let images = [&bank.full, &bank.tiled, &bank.tiled_separate];
        assert_eq!(
            images.map(|target| target.root.spec.format),
            [
                vk::Format::R32G32_UINT,
                vk::Format::R8_UNORM,
                vk::Format::R8_UNORM
            ]
        );
        assert_eq!(images.map(|target| target.plan.option), [0x13, 0x13, 0x03]);
        assert_eq!(
            images.map(|target| target.plan.alias),
            [Some(8), Some(0x38), None]
        );
        assert_eq!(
            images.map(|target| target.alias.is_some()),
            [true, true, false]
        );
        assert_ne!(bank.tiled.root.image, bank.tiled_separate.root.image);
        for target in images {
            assert_ne!(target.root.image, vk::Image::null());
            if let Some(alias) = &target.alias {
                assert_ne!(alias.view, vk::ImageView::null());
                assert_ne!(alias.view, target.root.view);
            }
        }
        let buffers = [
            &bank.segments,
            &bank.fixed64,
            &bank.tile_records,
            &bank.fixed8,
        ];
        let handles = buffers.map(|target| target.root.handle());
        assert!(handles.iter().all(|&buffer| buffer != vk::Buffer::null()));
        assert_eq!(
            handles
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4
        );
        assert_eq!(
            buffers.map(|target| target.alias.range.range),
            [2_093_344, 256, 32_912, 32]
        );
        assert_eq!(
            buffers.map(|target| target.plan.flags),
            [0x88, 0x90, 0x88, 0x90]
        );
        assert_eq!(
            buffers.map(|target| target.plan.key),
            [Some(0x002c_0020), None, Some(0x0094_0020), None]
        );
        for target in buffers {
            assert_eq!(target.alias.request, [0, u32::MAX, 0]);
        }
        for site in [0x011e_a2a0, 0x030f_5c43, sv_core::sym!("Row180HairExtentBankAnchorsSite23") as u32] {
            assert!(owner.guard_stock_access(call.shell, site).is_err());
        }
        owner.guard_stock_access(call.shell + 0x100, 0x011e_a2a0)?;
        for site in [(*INITIAL_CALL), 0x040b_98d4] {
            let second_call = HairTargetCall { site, ..call };
            assert!(
                owner
                    .prepare_with(second_call, [0; 13], |_| panic!(
                        "replacement attempted allocation"
                    ))
                    .is_err()
            );
        }
        let (_, bank) = owner.native.as_ref().context("guard discarded the bank")?;
        assert_eq!(bank.segments.root.handle(), handles[0]);
        let retained = bank.clone();
        let recreate = HairTargetCall {
            site: (*RECREATE_CALL),
            width: 75,
            height: 39,
            ..call
        };
        assert!(
            owner
                .prepare_with(recreate, [0; 13], |_| bail!("allocation failure"))
                .is_err()
        );
        assert!(
            owner
                .prepare_with(recreate, [1; 13], |_| panic!("mixed owner"))
                .is_err()
        );
        assert!(std::sync::Arc::ptr_eq(
            &retained,
            &owner.native.as_ref().unwrap().1
        ));
        unsafe { owner.prepare(recreate, [0; 13], instance, physical, device) }?;
        let next = &owner.native.as_ref().unwrap().1;
        assert_eq!(next.full.plan.extent, [75, 39]);
        assert_ne!(retained.full.root.image, next.full.root.image);
        assert_eq!(retained.segments.root.handle(), handles[0]);
        Ok(())
    }
}
