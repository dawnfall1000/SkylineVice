//! Row 180 hair key tables. The guest updates a persistent shadow. Job 62
//! snapshots it at each full-bank copy so the next open cannot race the GPU.
use std::{ptr, sync::{Arc, Mutex}};

use crate::startup_reader_chokes::{Lease, Recording, apply_image_access};
use sv_frame::resource_access::{NativeAccess, Want};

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

fn allocate_shadow_memory<T>(
    props: &vk::PhysicalDeviceMemoryProperties,
    req: vk::MemoryRequirements,
    mut allocate: impl FnMut(u32) -> Result<T>,
) -> Result<(T, bool)> {
    use vk::MemoryPropertyFlags as Flags;

    // Keep transfer sources off the device-local heap when possible. Two
    // memory types on one heap share its budget, even with different flags.
    let mut failed = Vec::new();
    let mut last_error = None;
    'priority: for (local, coherent) in [(false, true), (false, false), (true, true), (true, false)] {
        for (index, ty) in props.memory_types_as_slice().iter().enumerate() {
            let flags = ty.property_flags;
            if req.memory_type_bits & (1 << index) == 0
                || !flags.contains(Flags::HOST_VISIBLE)
                || flags.contains(Flags::DEVICE_LOCAL) != local
                || flags.contains(Flags::HOST_COHERENT) != coherent
                || failed.iter().any(|&(_, heap)| heap == ty.heap_index)
            {
                continue;
            }
            match allocate(index as u32) {
                Ok(memory) => return Ok((memory, coherent)),
                Err(err) => {
                    failed.push((index, ty.heap_index));
                    let exhausted = err.downcast_ref::<vk::Result>()
                        == Some(&vk::Result::ERROR_OUT_OF_DEVICE_MEMORY);
                    last_error = Some(err);
                    if !exhausted {
                        break 'priority;
                    }
                }
            }
        }
    }
    let err = last_error.unwrap_or_else(|| anyhow::anyhow!("no compatible host-visible type"));
    Err(err.context(format!(
        "allocate hair shadow size={} memory_type_bits={:#x} failed (type, heap)={failed:?}",
        req.size, req.memory_type_bits,
    )))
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
        let shadow = unsafe { Self::allocate(instance, physical, device, layout)? };
        // Only a new generation clears the shadow. Reopening preserves untouched rows.
        unsafe { (shadow.mapped as *mut u8).write_bytes(0, layout.extent as usize) };
        shadow.flush()?;
        Ok(shadow)
    }

    unsafe fn allocate(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        layout: ShadowLayout,
    ) -> Result<Self> {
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
        (result.memory, result.coherent) = allocate_shadow_memory(&props, req, |index| unsafe {
            allocate_memory(device, req, index)
        })?;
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
    destination: Arc<Image>,
    source: Shadow,
    snapshots: Vec<Arc<Shadow>>,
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
            destination: Arc::new(destination),
            source,
            snapshots: Vec::new(),
            leased: false,
        })
    }

    fn root(&self, n: usize) -> usize {
        self.roots[n].0.as_ptr() as usize
    }
    fn identities(&self) -> [usize; 2] {
        [self.root(0), self.root(1)]
    }

    /// Copy the padding too. VkBufferImageCopy takes the pitch in texels.
    ///
    /// # Safety
    /// Hold OWNER after writer quiescence. `owner` addresses this live title bank.
    unsafe fn snapshot(&mut self, owner: usize, recipe: Recipe) -> Result<Upload> {
        ensure!(!self.leased, "hair transfer overlaps a CPU write lease");
        // The caller has matched this exact live title bank for this generation.
        let roots = unsafe { [get::<usize>(owner, 0), get::<usize>(owner, 8)] };
        ensure!(roots == self.identities(), "hair transfer root generation mismatch");
        ensure!(unsafe { get::<usize>(owner, 0x18) } == 0, "hair transfer mapping still open");
        let source = with_startup_device(|instance, physical, device| unsafe {
            ensure!(device.handle() == self.destination.device.handle(), "hair transfer device changed");
            // The primary retains each source through completion. Exclusive ownership
            // also rules out weak references that could upgrade during a write.
            let index = match self.snapshots.iter_mut().position(|s| Arc::get_mut(s).is_some()) {
                Some(index) => index,
                None => {
                    let shadow = Shadow::allocate(instance, physical, device, self.source.layout)?;
                    self.snapshots.push(Arc::new(shadow));
                    self.snapshots.len() - 1
                }
            };
            let copy = &self.snapshots[index];
            ptr::copy_nonoverlapping(self.source.mapped as *const u8, copy.mapped as *mut u8, copy.layout.extent as usize);
            copy.flush()?;
            Ok(Arc::clone(copy))
        })?;
        Ok(Upload { source, destination: self.destination.clone(), recipe })
    }
}

struct Upload {
    source: Arc<Shadow>,
    destination: Arc<Image>,
    recipe: Recipe,
}

impl Upload {
    /// Called between passes in the synchronous primary recording. Each
    /// apply_image_access retains the destination through the frame fence.
    fn record_upload(&self, image: usize, rec: &mut Recording<'_>) -> Result<()> {
        ensure!(rec.key.is_some() && rec.command != vk::CommandBuffer::null(), "hair transfer has no active primary");
        ensure!(rec.device.handle() == self.destination.device.handle(), "wrong hair transfer recording device");
        (rec.retain)(self.source.clone())?;
        let lease: Lease = self.destination.clone();
        let transition = |rec: &mut Recording<'_>, state| {
            apply_image_access(rec, image, self.destination.handle, self.recipe.vk_format, Some((1, 1)), None, Want::State(state), &lease)
        };
        transition(rec, NativeAccess::TransferDst.state())?;
        unsafe {
            rec.device.cmd_copy_buffer_to_image(
                rec.command,
                self.source.handle,
                self.destination.handle,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[self.source.layout.copy_region(self.recipe.height)],
            );
        }
        let mut sampled = NativeAccess::Sampled.state();
        sampled.stage |= vk::PipelineStageFlags2::COMPUTE_SHADER;
        transition(rec, sampled)?;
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
    if let Some(mut previous) = slot.active.take() {
        previous.snapshots.clear();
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

/// 0 replays the original call, 1 resumes after a recorded copy, 2 refuses.
/// # Safety
/// The checked call supplies the live image containing all three bank globals.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_key_guard(
    image: usize,
    site: u32,
    operand: usize,
) -> usize {
    let Ok(mut guard) = OWNER.lock() else {
        return REJECT;
    };
    let Some(state) = guard.as_mut().filter(|state| state.image == image) else {
        return 0;
    };
    if let Some(i) = BANKS.iter().position(|b| b.copy == site) {
        let recipe = BANKS[i];
        let slot = &state.slots[i];
        if va(image, recipe.owner) != Some(operand) {
            let other_native = BANKS.iter().zip(&state.slots).any(|(b, s)| va(image, b.owner) == Some(operand) && s.owns());
            return if slot.owns() || other_native { REJECT } else { 0 };
        }
        if !slot.owns() {
            return 0;
        }
        if slot.pending.is_some() || slot.failed {
            return REJECT;
        }
        let Some(pair) = state.slots[i].active.as_mut() else { return REJECT };
        // A failed copy can leave only an unpublished scratch buffer. Every reuse overwrites it in full.
        let snapshot = std::panic::AssertUnwindSafe(|| {
            unsafe { pair.snapshot(operand, recipe) }
        });
        let Some(upload) = sv_core::startup_guard_log::effect_bridge_result("hair key bank snapshot", snapshot) else { return REJECT };
        drop(guard);
        return sv_core::startup_guard_log::effect_bridge_result("hair key bank transfer", || {
            let mut frame = None;
            let recorded = crate::startup_resource_access_bridge::try_record(image, |rec| {
                upload.record_upload(image, rec)?;
                frame = rec.key;
                Ok(())
            })?;
            let frame = frame.filter(|_| recorded).with_context(|| format!("hair key bank transfer {site:08X} has no active primary"))?;
            sv_core::startup_guard_log::observe_once("hair key bank transfer", u64::from(site), || {
                let layout = upload.source.layout;
                format!("hair key transfer {site:08X} height={} pitch={} bytes={} frame={frame:?}", recipe.height, layout.pitch, layout.extent)
            });
            Ok(1)
        }).unwrap_or(REJECT);
    }
    for (i, bank) in BANKS.iter().enumerate() {
        let slot = &state.slots[i];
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

#[cfg(test)]
mod hair_shadow_memory {
    use super::*;

    fn fixture() -> (vk::PhysicalDeviceMemoryProperties, vk::MemoryRequirements) {
        use vk::MemoryPropertyFlags as Flags;
        let visible = Flags::HOST_VISIBLE;
        let coherent = visible | Flags::HOST_COHERENT;
        let local = Flags::DEVICE_LOCAL;
        let mut props = vk::PhysicalDeviceMemoryProperties::default();
        let types = [
            (local, 0),            // invisible
            (coherent, 1),         // incompatible with this buffer
            (visible | local, 0),
            (coherent | local, 2),
            (visible, 3),
            (visible, 4),          // same heap as preferred type
            (coherent, 4),
        ];
        props.memory_type_count = types.len() as u32;
        props.memory_heap_count = 5;
        for (ty, (flags, heap)) in props.memory_types.iter_mut().zip(types) {
            ty.property_flags = flags;
            ty.heap_index = heap;
        }
        let req = vk::MemoryRequirements::default().size(32768).memory_type_bits(0b1111101);
        (props, req)
    }

    #[test]
    fn hair_shadow_prefers_host_memory_and_returns_actual_coherence() {
        let (props, req) = fixture();
        for (success, coherent) in [(6, true), (4, false), (3, true), (2, false)] {
            let mut attempts = Vec::new();
            let selected = allocate_shadow_memory(&props, req, |index| {
                attempts.push(index);
                if index == success {
                    Ok(index)
                } else {
                    Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY).context("allocate key bank memory")
                }
            }).unwrap();
            assert_eq!(selected, (success, coherent));
            let order = [6, 4, 3, 2];
            let last = order.iter().position(|&i| i == success).unwrap();
            assert_eq!(attempts, &order[..=last]);
        }
    }

    #[test]
    fn hair_shadow_exhaustion_lists_distinct_heaps() {
        let (props, req) = fixture();
        let err = allocate_shadow_memory::<()>(&props, req, |_| {
            Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into())
        }).unwrap_err();
        assert_eq!(err.downcast_ref::<vk::Result>(), Some(&vk::Result::ERROR_OUT_OF_DEVICE_MEMORY));
        let message = err.to_string();
        assert!(message.contains("size=32768"));
        assert!(message.contains("[(6, 4), (4, 3), (3, 2), (2, 0)]"));
    }

    #[test]
    fn hair_shadow_propagates_other_errors_without_retrying() {
        let (props, req) = fixture();
        for failure in [vk::Result::ERROR_OUT_OF_HOST_MEMORY, vk::Result::ERROR_DEVICE_LOST] {
            let mut attempts = Vec::new();
            let err = allocate_shadow_memory::<()>(&props, req, |index| {
                attempts.push(index);
                Err(failure).context("allocate key bank memory")
            }).unwrap_err();
            assert_eq!(attempts, [6]);
            assert_eq!(err.downcast_ref::<vk::Result>(), Some(&failure));
        }
    }
}

#[test]
#[ignore = "requires an isolated Vulkan renderer pool"]
fn hair_key_bank_upload_vulkan() -> Result<()> {
    let mut guest = vec![0u8; 0x10140];
    let first = guest.as_mut_ptr() as usize + 0x10000;
    let image = first - 0x0e686418;
    let recipes = [(150u16, 0x1d, 0x08b89618, 0x0626e8ac, 0x06f6a05d, 0x064debd8),
                   (128, 0x1c, 0x08b8962e, 0x0626e7e1, 0x06f6a04e, 0x064dec38),
                   (320, 0x29, 0x08b89644, 0x0626e977, 0x06f6a06c, 0x064dec98)];
    ensure!(crate::renderer_resources::skylinevice_initialize_renderer_pool(256));
    let mut commands = crate::renderer_resources::create_startup_frame_commands()?;
    let device = with_startup_device(|_, _, device| Ok(device.clone()))?;
    let frame = commands.begin(0)?.context("busy hair upload fixture")?;
    let key = frame.key();
    let mut retired = Vec::new();
    unsafe {
        for (i, (height, format, caller, map, copy, release)) in recipes.into_iter().enumerate() {
            let owner = first + i * 0x68;
            let [lo, hi] = height.to_le_bytes();
            let desc = [64u8, 0, lo, hi, 1, 0, 1, format, 0, 0, 1, 0, 0, 0];
            let caller = image + 0x10000 + caller;
            let desc = desc.as_ptr() as usize;
            put(owner - 0x10000, 0, 0xDEADC0DEusize);
            put(owner, 0x10, 0x0123456789usize);
            put(owner, 0x60, 0x100u32);
            assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller+1, 0, 0), 1);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x19), 3);
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), 0);
            if i == 0 {
                // Prior stock state: both calls replay, even when the first stock return was NULL.
                put(owner, 0, 0x1111usize);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, 0x1111), 1);
                put(owner, 0, 0usize);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0), 1);
                // Simulate the pending null pair from a failed allocation.
                OWNER.lock().unwrap().as_mut().unwrap().slots[i].pending = Some(None);
                assert_eq!(skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0), 0);
                assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 0);
            }
            let dst = skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, 0);
            assert!(dst > 2);
            put(owner, 0, dst);
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), REJECT);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 2);
            let src = skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, 0);
            assert!(src > 2 && dst != src);
            put(owner, 8, src);
            let view = get::<usize>(dst, 0x28);
            assert_eq!(get::<usize>(view, 8), dst);
            assert_eq!(get::<usize>(src, 0x28), 0);
            assert_eq!(get::<u16>(src, 0x10) & 0x1f80, 0x0980);
            assert_eq!(get::<u8>(dst, 0x3f), format);
            // The thread has no active primary. Replaying into stock would dereference the native shell.
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), REJECT);
            assert_eq!(skylinevice_hair_key_guard(image, BANKS[(i + 1) % 3].copy, owner), REJECT);
            assert_eq!(skylinevice_hair_key_guard(image, release, dst), 2);
            put(owner, 0x48, src);
            put(owner, 0x54, 2u8);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 1);
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 2);
            let mapped = get::<usize>(owner, 0x18);
            let pitch = get::<u32>(owner, 0x20);
            let size = (usize::from(height)-1) * pitch as usize;
            assert_eq!(mapped, get::<usize>(src, 0x18));
            assert!(pitch >= 256 && pitch % 4 == 0);
            assert_eq!(get::<u32>(owner, 0x24), u32::from(height)*pitch);
            assert_eq!(get::<u32>(owner, 0x30), u32::from(height)*pitch);
            put(mapped, size + 252, 0xCAFEDEADu32);
            assert_eq!(skylinevice_hair_key_guard(image, copy, owner), REJECT);
            assert_eq!(skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, dst), 2);
            assert_eq!(skylinevice_hair_key_close(image, 0x06288274), 1);
            assert_eq!(get::<usize>(owner, 0x18), 0);
            let upload = {
                let mut guard = OWNER.lock().unwrap();
                let pair = guard.as_mut().unwrap().slots[i].active.as_mut().unwrap();
                let first = pair.snapshot(owner, BANKS[i])?;
                let second = pair.snapshot(owner, BANKS[i])?;
                assert_ne!(first.source.handle, second.source.handle);
                let free = first.source.handle;
                drop(first);
                let reused = pair.snapshot(owner, BANKS[i])?;
                assert_eq!(reused.source.handle, free);
                assert_eq!(pair.snapshots.len(), 2);
                reused
            };
            assert_ne!(upload.source.mapped, mapped);
            assert_eq!(upload.source.layout.pitch, pitch);
            assert_eq!(upload.source.layout.extent, pitch * u32::from(height));
            let region = upload.source.layout.copy_region(height);
            assert_eq!(region.buffer_row_length, pitch / 4);
            assert_eq!(region.image_extent.height, u32::from(height));
            let mut rec = Recording {
                device: &device,
                command: frame.command_buffer(),
                key: Some(key),
                frame: key.generation(),
                dynamic_rendering: true,
                retain: &mut |lease| commands.retain(key, lease),
            };
            upload.record_upload(image, &mut rec)?;
            retired.push((Arc::downgrade(&upload.source), Arc::downgrade(&upload.destination)));
            assert_eq!(skylinevice_hair_key_map(image, map, owner+0x18), 1);
            assert_eq!(get::<usize>(owner, 0x18), mapped);
            assert_eq!(get::<u32>(mapped, size + 252), 0xCAFEDEAD);
            assert_eq!(get::<u32>(mapped, 0), 0);
            put(mapped, size + 252, 0x12345678u32);
            assert_eq!(get::<u32>(upload.source.mapped, size + 252), 0xCAFEDEAD);
            drop(upload);
            assert_eq!(skylinevice_hair_key_close(image, 0x06288274), 1);
            let new_dst = skylinevice_hair_key_create(image, 0x08b893fd, owner, caller, desc, dst);
            assert!(new_dst > 2 && new_dst != dst);
            put(owner, 0, new_dst);
            let new_src = skylinevice_hair_key_create(image, 0x08b89432, owner, caller, desc, src);
            assert!(new_src > 2 && new_src != src);
            put(owner, 8, new_src);
            assert_eq!(get::<usize>(view, 8), dst);
            assert_eq!(get::<u32>(mapped, size + 252), 0x12345678);
            assert_eq!(skylinevice_hair_key_guard(image, release, dst), REJECT);
            assert_eq!(get::<u32>(owner, 0x60), 0x100);
            assert_eq!(get::<usize>(owner, 0x10), 0x0123456789);
            assert_eq!(get::<usize>(owner - 0x10000, 0), 0xDEADC0DE);
            println!("{height}-row bank: pitch={pitch}, map/close/reopen/recreation passed");
        }
        // The submitted commands are independent of every guest shell and live writer.
        OWNER.lock().unwrap().take();
        assert!(retired.iter().all(|(src, dst)| src.upgrade().is_some() && dst.upgrade().is_some()));
        let submitted = commands.submit(key, vk::SubmitInfo::default())?;
        ensure!(commands.wait_complete(submitted, u64::MAX)?, "hair upload fence did not retire");
        // Stamped submissions hand leases to the completion ledger. The slot fence
        // proves queue completion, then the same refresh as frame rotation releases them.
        sv_frame::startup_frame_completion::refresh_completion()?;
        assert!(retired.iter().all(|(src, dst)| src.upgrade().is_none() && dst.upgrade().is_none()));
    }
    Ok(())
}
