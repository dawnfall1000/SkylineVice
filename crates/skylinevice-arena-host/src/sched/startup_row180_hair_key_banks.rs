//! Row 180 hair key tables: CPU state remains guest-owned. Native GPU use is
//! deliberately fenced off at the transfer call until its recorder is lowered.
use std::{ptr, sync::Mutex};

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

use crate::vk_device::with_startup_device;

const SHIFT: usize = 0x10000;
static DEST: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180HairKeyBanksCreateSite2") as u32);
static SOURCE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180HairKeyBanksCreateSite3") as u32);
static CLOSE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180HairKeyBanksClose") as u32);
const STOCK: usize = 1;
const REJECT: usize = 2;
const ROW_BYTES: u32 = 64 * 4;

#[derive(Clone, Copy)]
struct Recipe {
    owner: usize,
    parent: usize,
    map: u32,
    copy: u32,
    release: [u32; 2], // destination, source
    height: u16,
    format: u8,
    vk_format: vk::Format,
}

static BANKS: std::sync::LazyLock<[Recipe; 3]> = std::sync::LazyLock::new(|| [
    Recipe {
        owner: sv_core::sym!("Row180HairKeyBanksAddress0E676418"),
        parent: sv_core::sym!("Row180HairKeyBanksAddress08B89618"),
        map: sv_core::sym!("Row180HairKeyBanksMapSite5") as u32,
        copy: sv_core::sym!("Row180HairKeyBanksCopySite8") as u32,
        release: [sv_core::sym!("Row180HairKeyBanksReleaseSite11") as u32, sv_core::sym!("Row180HairKeyBanksReleaseSite10") as u32],
        height: 150,
        format: 0x1d,
        vk_format: vk::Format::R8G8B8A8_SRGB,
    },
    Recipe {
        owner: sv_core::sym!("Row180HairKeyBanksAddress0E676480"),
        parent: sv_core::sym!("Row180HairKeyBanksAddress08B8962E"),
        map: sv_core::sym!("Row180HairKeyBanksMapSite4") as u32,
        copy: sv_core::sym!("Row180HairKeyBanksCopySite7") as u32,
        release: [sv_core::sym!("Row180HairKeyBanksReleaseSite13") as u32, sv_core::sym!("Row180HairKeyBanksReleaseSite12") as u32],
        height: 128,
        format: 0x1c,
        vk_format: vk::Format::R8G8B8A8_UNORM,
    },
    Recipe {
        owner: sv_core::sym!("Row180HairKeyBanksAddress0E6764E8"),
        parent: sv_core::sym!("Row180HairGlobalBuffersAnchorsAnchor65"),
        map: sv_core::sym!("Row180HairKeyBanksMapSite6") as u32,
        copy: sv_core::sym!("Row180HairKeyBanksCopySite9") as u32,
        release: [sv_core::sym!("Row180HairKeyBanksReleaseSite15") as u32, sv_core::sym!("Row180HairKeyBanksReleaseSite14") as u32],
        height: 320,
        format: 0x29,
        vk_format: vk::Format::R32_SFLOAT,
    },
]);

fn va(base: usize, elf: usize) -> Option<usize> {
    (base != 0)
        .then_some(())
        .and_then(|_| base.checked_add(elf + SHIFT))
}

unsafe fn get<T: Copy>(base: usize, off: usize) -> T {
    unsafe { ptr::read_unaligned((base + off) as *const T) }
}

unsafe fn put<T>(base: usize, off: usize, value: T) {
    unsafe { ptr::write_unaligned((base + off) as *mut T, value) }
}

fn encode<const N: usize>(object: &mut [u8], offset: usize, bytes: [u8; N]) {
    object[offset..offset + N].copy_from_slice(&bytes);
}

#[repr(C, align(16))]
struct Shell<const N: usize>([u8; N]);

struct Image {
    device: Device,
    handle: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

fn find_memory(
    props: &vk::PhysicalDeviceMemoryProperties,
    req: vk::MemoryRequirements,
    required: vk::MemoryPropertyFlags,
    preferred: vk::MemoryPropertyFlags,
) -> Result<(u32, vk::MemoryPropertyFlags)> {
    props
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .filter(|(i, ty)| {
            req.memory_type_bits & (1 << i) != 0 && ty.property_flags.contains(required)
        })
        .max_by_key(|(_, ty)| ty.property_flags.contains(preferred))
        .map(|(i, ty)| (i as u32, ty.property_flags))
        .context("no hair key bank memory type")
}

unsafe fn allocate_memory(
    device: &Device,
    req: vk::MemoryRequirements,
    i: u32,
) -> Result<vk::DeviceMemory> {
    unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(i),
            None,
        )
    }
    .context("allocate key bank memory")
}

fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

impl Image {
    /// Device and physical device are paired and outlive the returned image.
    unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        recipe: Recipe,
    ) -> Result<Self> {
        let kind = vk::ImageType::TYPE_2D;
        let tiling = vk::ImageTiling::OPTIMAL;
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED;
        let info = vk::ImageCreateInfo::default()
            .image_type(kind)
            .format(recipe.vk_format)
            .extent(vk::Extent3D {
                width: 64,
                height: recipe.height.into(),
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(tiling)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let format = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                recipe.vk_format,
                kind,
                tiling,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }
        .context("hair key destination format")?;
        ensure!(
            format.max_extent.width >= 64
                && format.max_extent.height >= u32::from(recipe.height)
                && format.max_extent.depth >= 1
                && format.max_mip_levels >= 1
                && format.max_array_layers >= 1
                && format.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
            "hair key destination exceeds the format limits"
        );
        let mut result = Self {
            device: device.clone(),
            handle: unsafe { device.create_image(&info, None) }.context("create hair key image")?,
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
        };
        let req = unsafe { device.get_image_memory_requirements(result.handle) };
        let props = unsafe { instance.get_physical_device_memory_properties(physical) };
        let (index, _) = find_memory(
            &props,
            req,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
            vk::MemoryPropertyFlags::empty(),
        )?;
        result.memory = unsafe { allocate_memory(device, req, index)? };
        unsafe { device.bind_image_memory(result.handle, result.memory, 0) }
            .context("bind hair key image")?;
        let info = vk::ImageViewCreateInfo::default()
            .image(result.handle)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(recipe.vk_format)
            .subresource_range(color_range());
        result.view =
            unsafe { device.create_image_view(&info, None) }.context("hair destination view")?;
        Ok(result)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            if self.view != vk::ImageView::null() {
                self.device.destroy_image_view(self.view, None);
            }
            self.device.destroy_image(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ShadowLayout {
    pitch: u32,
    extent: u32,
}

impl ShadowLayout {
    fn new(height: u16, alignment: u64) -> Result<Self> {
        // optimalBufferCopyRowPitchAlignment is a device hint. Choose an
        // aligned layout, then expose this layout's pitch (not owner+60).
        let align = u32::try_from(alignment.max(4))?;
        let pitch = ROW_BYTES
            .checked_add(align - 1)
            .context("round hair shadow pitch")?
            / align
            * align;
        ensure!(
            pitch % 4 == 0,
            "hair shadow pitch must consist of whole texels"
        );
        Ok(Self {
            pitch,
            extent: pitch
                .checked_mul(u32::from(height))
                .context("hair shadow extent")?,
        })
    }

    fn copy_region(self, height: u16) -> vk::BufferImageCopy {
        vk::BufferImageCopy::default()
            .buffer_offset(0)
            .buffer_row_length(self.pitch / 4)
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: 64,
                height: height.into(),
                depth: 1,
            })
    }
}

struct Shadow {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    mapped: usize,
    coherent: bool,
    layout: ShadowLayout,
}

impl Shadow {
    unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        height: u16,
    ) -> Result<Self> {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let layout = ShadowLayout::new(height, limits.optimal_buffer_copy_row_pitch_alignment)?;
        let info = vk::BufferCreateInfo::default()
            .size(layout.extent.into())
            .usage(vk::BufferUsageFlags::TRANSFER_SRC)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let mut result = Self {
            device: device.clone(),
            layout,
            mapped: 0,
            coherent: false,
            memory: vk::DeviceMemory::null(),
            handle: unsafe { device.create_buffer(&info, None) }.context("create hair shadow")?,
        };
        let req = unsafe { device.get_buffer_memory_requirements(result.handle) };
        let props = unsafe { instance.get_physical_device_memory_properties(physical) };
        let (index, flags) = find_memory(
            &props,
            req,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
            vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        result.coherent = flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
        result.memory = unsafe { allocate_memory(device, req, index)? };
        unsafe { device.bind_buffer_memory(result.handle, result.memory, 0) }
            .context("bind hair shadow")?;
        let ptr = unsafe {
            device.map_memory(
                result.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )
        }
        .context("persistently map the hair source shadow")?;
        ensure!(!ptr.is_null(), "hair shadow returned a null mapping");
        result.mapped = ptr as usize;
        // Only a new generation clears the shadow; opening another write
        // lease or recycling keys preserves all untouched rows.
        unsafe { ptr.cast::<u8>().write_bytes(0, layout.extent as usize) };
        result.flush()?;
        Ok(result)
    }

    fn flush(&self) -> Result<()> {
        if !self.coherent {
            let range = vk::MappedMemoryRange::default()
                .memory(self.memory)
                .size(vk::WHOLE_SIZE);
            unsafe { self.device.flush_mapped_memory_ranges(&[range]) }
                .context("flush hair key shadow")?;
        }
        Ok(())
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        unsafe {
            if self.mapped != 0 {
                self.device.unmap_memory(self.memory);
            }
            self.device.destroy_buffer(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.device.free_memory(self.memory, None);
            }
        }
    }
}

struct Generation {
    roots: [Box<Shell<0x50>>; 2],
    _inline: Box<Shell<0x20>>,
    destination: Image,
    source: Shadow,
    leased: bool,
}

impl Generation {
    unsafe fn new(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        recipe: Recipe,
        desc: [u8; 14],
    ) -> Result<Self> {
        let destination = unsafe { Image::new(instance, physical, device, recipe)? };
        let source = unsafe { Shadow::new(instance, physical, device, recipe.height)? };
        let mut roots = [Box::new(Shell([0; 0x50])), Box::new(Shell([0; 0x50]))];
        let mut inline = Box::new(Shell([0; 0x20]));
        let dst = roots[0].0.as_ptr() as usize;
        let view = inline.0.as_ptr() as usize;
        // 01BCC414/421 and 0133D25B/260: texture root+8 is an element
        // count, NOT a backing pointer as in some other factory wrappers.
        // 01BCC0E9 associates the inline view with this exact root at view+8.
        // No fake title registry ID or AGC descriptor is exported.
        let image_bytes = [ROW_BYTES * u32::from(recipe.height), source.layout.extent];
        for (i, root) in roots.iter_mut().enumerate() {
            encode(&mut root.0, 0x08, (image_bytes[i] / 4).to_le_bytes());
            encode(&mut root.0, 0x0c, 4u16.to_le_bytes());
            encode(&mut root.0, 0x10, [0x81 + i as u8, 0x09]);
            encode(
                &mut root.0,
                0x18,
                (if i == 1 { source.mapped } else { 0 }).to_le_bytes(),
            );
            root.0[0x38..0x46].copy_from_slice(&desc);
            root.0[0x46] = 1;
            root.0[0x4c] = i as u8;
        }
        encode(&mut roots[0].0, 0x28, view.to_le_bytes());
        encode(&mut inline.0, 0x08, dst.to_le_bytes());
        inline.0[0x10] = 0x41;
        inline.0[0x12..0x18].fill(0xff);
        Ok(Self {
            roots,
            _inline: inline,
            destination,
            source,
            leased: false,
        })
    }

    fn root(&self, n: usize) -> usize {
        self.roots[n].0.as_ptr() as usize
    }
    fn identities(&self) -> [usize; 2] {
        [self.root(0), self.root(1)]
    }

    /// Prepared recording primitive; the retail guard does NOT call this.
    /// Caller must exclusively own the command buffer, retain this generation
    /// through abort or completion, and block reopen until the copy retires.
    /// `previous_stages` and `previous_access` describe the actual last use.
    #[allow(dead_code)]
    unsafe fn record_upload(
        &self,
        command: vk::CommandBuffer,
        recipe: Recipe,
        old_layout: vk::ImageLayout,
        previous_stages: vk::PipelineStageFlags2,
        previous_access: vk::AccessFlags2,
        readers: vk::PipelineStageFlags2,
    ) -> Result<()> {
        ensure!(!self.leased, "hair transfer overlaps a CPU write lease");
        ensure!(
            !readers.is_empty(),
            "hair transfer requires a consumer stage"
        );
        let image = self.destination.handle;
        let device = &self.destination.device;
        let transition = vk::ImageMemoryBarrier2::default()
            .image(image)
            .subresource_range(color_range())
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
        let before = [transition
            .old_layout(old_layout)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .src_stage_mask(previous_stages)
            .src_access_mask(previous_access)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
        let after = [transition
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(readers)
            .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)];
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&before),
            );
            device.cmd_copy_buffer_to_image(
                command,
                self.source.handle,
                image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[self.source.layout.copy_region(recipe.height)],
            );
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&after),
            );
        }
        Ok(())
    }
}

#[derive(Default)]
struct Slot {
    active: Option<Generation>,
    // First call reserves BOTH textures, so any allocation error is known
    // before either stock store. Pending(None) is the original NULL result.
    pending: Option<Option<Generation>>,
    source_before: usize,
    stock_sequence: bool,
    // Retain old native inline identities past replacement; stock caches
    // can still hold them. Remove when the consumers/teardown are lowered.
    retired: Vec<Generation>,
    failed: bool,
}

impl Slot {
    fn owns(&self) -> bool {
        self.active.is_some() || self.pending.is_some() || self.failed
    }
}

#[derive(Default)]
struct Owner {
    image: usize,
    slots: [Slot; 3],
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn specify(site: u32, image: usize, owner: usize, caller: usize) -> Option<usize> {
    if ![*DEST, *SOURCE].contains(&site) {
        return None;
    }
    BANKS.iter().position(|bank| {
        va(image, bank.owner) == Some(owner) && va(image, bank.parent) == Some(caller)
    })
}

// ABI: raw addresses are validated by the checked call-site and owner before
// reading the guest stack/shell. Renderer and guest callbacks remain alive.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_key_create(
    image: usize,
    site: u32,
    owner: usize,
    caller: usize,
    desc: usize,
    prior: usize,
) -> usize {
    let Ok(mut guard) = OWNER.lock() else {
        return REJECT;
    };
    let admitted = specify(site, image, owner, caller);
    let Some(i) = admitted else {
        if let Some(state) = guard.as_ref().filter(|state| state.image == image) {
            if BANKS
                .iter()
                .enumerate()
                .any(|(i, b)| va(image, b.owner) == Some(owner) && state.slots[i].owns())
            {
                return REJECT;
            }
        }
        return STOCK;
    };
    let state = guard.get_or_insert_with(|| Owner {
        image,
        ..Owner::default()
    });
    if state.image != image {
        return REJECT;
    }
    let slot = &mut state.slots[i];
    let recipe = (*BANKS)[i];
    let expected = [
        64,
        0,
        recipe.height as u8,
        (recipe.height >> 8) as u8,
        1,
        0,
        1,
        recipe.format,
        0,
        0,
        1,
        0,
        0,
        0,
    ];
    if desc == 0 || unsafe { get::<[u8; 14]>(desc, 0) } != expected {
        return REJECT;
    }
    let guest = unsafe { [get::<usize>(owner, 0), get::<usize>(owner, 8)] };
    if prior != guest[usize::from(site == *SOURCE)] {
        return REJECT;
    }
    if site == *DEST {
        if slot.pending.is_some()
            || slot.stock_sequence
            || slot.active.as_ref().is_some_and(|g| g.leased)
        {
            return REJECT;
        }
        if slot
            .active
            .as_ref()
            .is_some_and(|g| g.identities() != guest)
        {
            return REJECT;
        }
        if slot.active.is_none() && guest != [0, 0] {
            slot.stock_sequence = true;
            slot.failed = false;
            return STOCK;
        }
        if unsafe { get::<usize>(owner, 0x18) } != 0 {
            return REJECT;
        }
        let pair = with_startup_device(|instance, physical, device| unsafe {
            Generation::new(instance, physical, device, recipe, expected)
        });
        slot.source_before = guest[1];
        slot.pending = Some(match pair {
            Ok(pair) => Some(pair),
            Err(err) => {
                eprintln!(
                    "[arena] hair key bank {:#010x} factory failure: {err:#}",
                    recipe.owner
                );
                None
            }
        });
        return slot
            .pending
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(0, |g| g.root(0));
    }
    if std::mem::take(&mut slot.stock_sequence) {
        return STOCK;
    }
    let Some(pending) = slot.pending.as_ref() else {
        return if slot.active.is_some() || guest == [0, 0] {
            REJECT
        } else {
            STOCK
        };
    };
    if guest
        != [
            pending.as_ref().map_or(0, |g| g.root(0)),
            slot.source_before,
        ]
    {
        return REJECT;
    }
    let Some(pending) = slot.pending.take() else {
        return REJECT;
    };
    let result = pending.as_ref().map_or(0, |g| g.root(1));
    if let Some(previous) = slot.active.take() {
        slot.retired.push(previous);
    }
    slot.failed = pending.is_none();
    slot.active = pending;
    result // stock stores owner+8 and proceeds through its unchanged TLS/CPU path
}

/// Returns the mapper's boolean, STOCK encoded as 3, or REJECT (2).
/// On success owner+18 is the actual host pointer, published last.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_key_map(
    image: usize,
    site: u32,
    output: usize,
) -> usize {
    let Some(i) = BANKS
        .iter()
        .position(|b| va(image, b.owner + 0x18) == Some(output))
    else {
        return 3;
    };
    let Ok(mut guard) = OWNER.lock() else {
        return REJECT;
    };
    let Some(state) = guard.as_mut().filter(|state| state.image == image) else {
        return 3;
    };
    let slot = &mut state.slots[i];
    if (*BANKS)[i].map != site {
        return if slot.owns() { REJECT } else { 3 };
    }
    if slot.pending.is_some() {
        return REJECT;
    }
    let Some(pair) = slot.active.as_mut() else {
        return if slot.failed { 0 } else { 3 };
    };
    let owner = output - 0x18;
    if pair.leased
        || unsafe {
            get::<usize>(owner, 0x18) != 0
                || get::<usize>(owner, 8) != pair.root(1)
                || get::<usize>(owner, 0x48) != pair.root(1)
                || get::<u32>(owner, 0x50) != 0
                || get::<u8>(owner, 0x54) != 2
        }
    {
        return REJECT;
    }
    pair.leased = true;
    unsafe {
        put(owner, 0x20, pair.source.layout.pitch);
        put(owner, 0x24, pair.source.layout.extent);
        put(owner, 0x30, pair.source.layout.extent);
        put(owner, 0x18, pair.source.mapped);
    }
    1
}

/// Uses the original close callback's writer-quiescence boundary. All three
/// stock clear stores execute in stock order before any lease is released.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_key_close(image: usize, site: u32) -> usize {
    if site != *CLOSE {
        return 0;
    }
    let Ok(mut guard) = OWNER.lock() else {
        return REJECT;
    };
    let Some(state) = guard.as_mut().filter(|state| state.image == image) else {
        return 0;
    };
    if state
        .slots
        .iter()
        .all(|slot| slot.active.is_none() && slot.pending.is_none())
    {
        return 0;
    }
    let mut owners = [0; 3];
    for (i, bank) in BANKS.iter().enumerate() {
        let Some(owner) = va(image, bank.owner) else {
            return REJECT;
        };
        owners[i] = owner;
        let slot = &state.slots[i];
        if slot.pending.is_some() {
            return REJECT;
        }
        if let Some(pair) = &slot.active {
            if unsafe { get::<usize>(owner, 0x18) }
                != if pair.leased { pair.source.mapped } else { 0 }
            {
                return REJECT;
            }
        }
    }
    for i in [1, 0, 2] {
        unsafe {
            put(owners[i], 0x18, 0usize);
        }
    }
    for slot in &mut state.slots {
        if let Some(pair) = slot.active.as_mut().filter(|pair| pair.leased) {
            if let Err(err) = pair.source.flush() {
                eprintln!("[arena] hair key bank close: {err:#}");
                return REJECT;
            }
            pair.leased = false;
        }
    }
    1
}

/// 0 = replay original CALL; 2 = focused unsupported-operation trap.
/// Transfer and retail destructor never consume native texture shells.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_hair_key_guard(
    image: usize,
    site: u32,
    operand: usize,
) -> usize {
    let Ok(guard) = OWNER.lock() else {
        return REJECT;
    };
    let Some(state) = guard.as_ref().filter(|state| state.image == image) else {
        return 0;
    };
    for (i, bank) in BANKS.iter().enumerate() {
        let slot = &state.slots[i];
        if BANKS.iter().any(|b| b.copy == site)
            && va(image, bank.owner) == Some(operand)
            && slot.owns()
        {
            eprintln!("[arena] hair key bank transfer has no native recorder at {site:#010x}");
            return REJECT;
        }
        if let Some(n) = bank.release.iter().position(|&s| s == site) {
            let matches = |g: &Generation| g.root(n) == operand;
            if slot.active.as_ref().is_some_and(matches)
                || slot.retired.iter().any(matches)
                || slot
                    .pending
                    .as_ref()
                    .and_then(Option::as_ref)
                    .is_some_and(matches)
            {
                eprintln!("[arena] hair key bank native teardown not lowered at {site:#010x}");
                return REJECT;
            }
        }
    }
    0
}
