//! Row 181 Cut C. Include as a child of startup_targets; native objects never
//! enter guest cells. Reader refusal is not descriptor publication or GPU use.
use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use sv_vkcore::vk_upload::with_job_im_upload;
use crate::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
const SHIFT: usize = 0x10000;
static CELLS: std::sync::LazyLock<[[usize; 2]; 7]> =
    std::sync::LazyLock::new(|| [
    [sv_core::sym!("Row181TerrainPedCell0"), 0],
    [sv_core::sym!("Row181TerrainPedCell1"), 0],
    [sv_core::sym!("Row181TerrainPedCell2Root"), sv_core::sym!("Row181TerrainPedRow181TerrainPedGlobal46")],
    [sv_core::sym!("Row181TerrainPedCell3Root"), sv_core::sym!("Row181TerrainPedCell3View")],
    [sv_core::sym!("Row181TerrainPedCell4Root"), sv_core::sym!("Row181TerrainPedCell4View")],
    // terrain_geometry (02996140): 4 MiB raw root/view and 32-byte root/view.
    [sv_core::sym!("Row181TerrainPedCell5Root"), sv_core::sym!("Row181TerrainPedCell5View")],
    [sv_core::sym!("Row181TerrainPedCell6Root"), sv_core::sym!("Row181TerrainPedCell6View")],
]);
const COUNTS: [u32; 2] = [0x640000, 0xc80000];
/// Raw 32-bit-element counts by ordinal: PED (3, 4) then terrain_geometry (5, 6).
const ELEMENTS: [u32; 4] = [0x640000, 0xc80000, 0x10_0000, 8];
fn storage_bytes(id: usize) -> u64 {
    u64::from(ELEMENTS[id - 3]) * 4
}
const SEEDS: [u32; 2] = [0xffff00ff, 0x0080e6e6];
const DESC: [u8; 14] = [1, 0, 1, 0, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0];
const RAW: [u8; 14] = [240, 0, 135, 0, 1, 0, 1, 0x2a, 0xff, 0, 1, 0, 0, 0x10];
#[derive(Clone)]
pub(crate) struct BufferView {
    binding: vk::DescriptorBufferInfo,
    _root: Arc<OwnedBuffer>,
}
/// The order here matters: the image view is destroyed before the root lease.
enum Lease {
    Seed(Arc<DefaultTexture>),
    Image(Arc<OwnedAttachment>),
    ImageView(OwnedImageView, Arc<OwnedAttachment>),
    Buffer(Arc<OwnedBuffer>),
    BufferView(BufferView),
}
#[derive(Default)]
struct Pair {
    alias: Option<Lease>,
    root: Option<Lease>,
}
static BANK: Mutex<BTreeMap<(usize, usize), Pair>> = Mutex::new(BTreeMap::new());
/// Each acquired lease remains valid after its title publication retires. The
/// command recorder must keep it until abort or the final GPU completion.
impl BufferView {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        self.binding
    }
}
pub(crate) fn ped_alias(image: usize, slot_elf: usize) -> Option<BufferView> {
    let id = match slot_elf {
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell3View") => 3,
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell4View") => 4,
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell5View") => 5,
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell6View") => 6,
        _ => return None,
    };
    let bank = BANK.lock().ok()?;
    match bank.get(&(image, id))?.alias.as_ref()? {
        Lease::BufferView(v) => Some(v.clone()),
        _ => None,
    }
}
pub(crate) fn seed_texture(image: usize, slot_elf: usize) -> Option<Arc<DefaultTexture>> {
    let id = match slot_elf {
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell0") => 0,
        _ if slot_elf == sv_core::sym!("Row181TerrainPedCell1") => 1,
        _ => return None,
    };
    let bank = BANK.lock().ok()?;
    match bank.get(&(image, id))?.root.as_ref()? {
        Lease::Seed(v) => Some(v.clone()),
        _ => None,
    }
}
// Caller drains frame leases before device destruction; never hold the device
// lock when calling drain (producer lock order is bank, then device).
pub(crate) fn drain() {
    BANK.lock().expect("row181 owner lock").clear()
}
fn word(p: usize) -> usize {
    unsafe { (p as *const usize).read_unaligned() }
}
fn bytes<const N: usize>(p: usize) -> [u8; N] {
    unsafe { (p as *const [u8; N]).read_unaligned() }
}
fn cold(image: usize, id: usize) -> bool {
    CELLS[id]
        .iter()
        .all(|&s| s == 0 || word(image + SHIFT + s) == 0)
}
// Called only by pinned JMP sites with the original rbp and _SAVE spill.
// Compare stack identities BEFORE reading pointed-to descriptors or payload.
fn recipe(image: usize, id: usize, alias: bool, bp: usize, spill: usize) -> bool {
    let caller = word(bp + 8);
    let expected = match id {
        0 | 1 => sv_core::sym!("Row181TerrainPedRecipeCallerDirect"),
        2 => sv_core::sym!("Row181TerrainPedRecipeCallerPed"),
        5 | 6 => sv_core::sym!("Row181TerrainPedRecipeCallerTerrain"),
        _ => sv_core::sym!("Row181TerrainPedRecipeCallerDefault"),
    };
    if caller != image + SHIFT + expected {
        return false;
    }
    if matches!(id, 2 | 5 | 6) && word(word(bp) + 8) != image + SHIFT + sv_core::sym!("Row181TerrainPedRecipeCallerDirect") {
        return false;
    }
    let reg = |offset: usize| word(spill + offset);
    let (di, si, dx, cx, r8, r9) = (reg(32), reg(40), reg(48), reg(56), reg(24), reg(16));
    let stack = spill + 0xd0;
    if alias {
        if di != 0 || dx != 0 {
            return false;
        }
        if id == 2 {
            return si == bp - 0xa0
                && bytes::<28>(si)
                    == [
                        2, 0, 0, 0, 0, 0, 0, 0, 15, 0, 0, 0, 0, 0, 0, 0, 255, 15, 0, 0, 0, 0, 0, 0,
                        0, 0, 0, 0,
                    ];
        }
        let descriptor = if id >= 5 { bp - 0x34 } else { bp - 0x48 };
        return si == descriptor && bytes::<12>(si) == [0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0];
    }
    match id {
        0 | 1 => {
            let (d, s, p, c) = if id == 0 {
                (0x70, 0xa0, 0x74, 0x60)
            } else {
                (0xb2, 0x60, 0xa4, 0x70)
            };
            di == 0
                && dx == 0
                && r8 == 8
                && r9 == 0
                && si == bp - d
                && cx == bp - s
                && reg(0xd0) == bp - c
                && reg(0xd8) == 0
                && bytes::<14>(si) == DESC
                && word(cx) == bp - p
                && word(cx + 8) == 4
                && bytes::<21>(cx + 16) == [0; 21]
                && bytes::<16>(bp - c) == [0; 16]
                && bytes::<4>(bp - p) == SEEDS[id].to_le_bytes()
        }
        2 => {
            di == 0
                && si == 0
                && dx == 0
                && cx == bp - 0xc6
                && bytes::<14>(cx) == RAW
                && r8 == bp - 0x60
                && bytes::<16>(r8) == [0; 16]
                && r9 == 0
                && word(stack) == 0x88
                && word(stack + 8) == 0
        }
        5 => {
            // 0386BC10: owner argument (stack) is the cold cell's previous value.
            di == 0x280028
                && si == ELEMENTS[2] as usize
                && dx == 4
                && cx == 0x2a
                && r8 == 0x88
                && r9 == 0xff
                && word(stack) == 0
        }
        6 => {
            // 025D58D0: count 8, stride 4, flags 0x90 (kind 6, inferred); stack 0x27, 0, owner 0.
            di == 8
                && si == 4
                && dx == 1
                && cx == 0
                && r8 == 0x90
                && r9 == 0
                && word(stack) == 0x27
                && word(stack + 8) == 0
                && word(stack + 16) == 0
        }
        _ => {
            di == [0x340003, 0x360003][id - 3]
                && si == COUNTS[id - 3] as usize
                && dx == 4
                && cx == 0x2a
                && r8 == 0x88
                && r9 == 0x27
                && word(stack) == 0
        }
    }
}
struct Upload<'d> {
    device: &'d Device,
    pool: vk::CommandPool,
    timeline: vk::Semaphore,
}
impl Drop for Upload<'_> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_semaphore(self.timeline, None)
        }
    }
}
fn upload_seed(pixels: &[u8; 4]) -> Result<DefaultTexture> {
    with_job_im_upload(|ctx| unsafe {
        let d = ctx.device;
        let memory = ctx
            .instance
            .get_physical_device_memory_properties(ctx.physical_device);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let extent = vk::Extent3D {
            width: 1,
            height: 1,
            depth: 1,
        };
        let format = vk::Format::R8G8B8A8_UNORM;
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED;
        ctx.instance.get_physical_device_image_format_properties(
            ctx.physical_device,
            format,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            usage,
            vk::ImageCreateFlags::empty(),
        )?;
        let image = DefaultTexture::create_sampled(
            d,
            &memory,
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(extent)
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(usage),
            vk::ImageViewCreateInfo::default()
                .format(format)
                .view_type(vk::ImageViewType::TYPE_2D)
                .subresource_range(range),
        )?;
        let mut staging = OwnedBuffer::allocate(
            d,
            &memory,
            4,
            vk::BufferUsageFlags::TRANSFER_SRC,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        staging.write_full(pixels)?;
        let mut ty =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);
        let mut temp = Upload {
            device: d,
            pool: vk::CommandPool::null(),
            timeline: d
                .create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut ty), None)?,
        };
        temp.pool = d.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(ctx.graphics_family),
            None,
        )?;
        let cmd = d.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(temp.pool)
                .command_buffer_count(1),
        )?[0];
        d.begin_command_buffer(
            cmd,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        let barrier = vk::ImageMemoryBarrier2::default()
            .image(image.image())
            .subresource_range(range)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
        let before = [barrier
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
        d.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().image_memory_barriers(&before),
        );
        let copy = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(extent);
        d.cmd_copy_buffer_to_image(
            cmd,
            staging.handle(),
            image.image(),
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[copy],
        );
        let after = [barrier
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(
                vk::PipelineStageFlags2::ALL_GRAPHICS | vk::PipelineStageFlags2::COMPUTE_SHADER,
            )
            .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)];
        d.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().image_memory_barriers(&after),
        );
        d.end_command_buffer(cmd)?;
        let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
        let signals = [vk::SemaphoreSubmitInfo::default()
            .semaphore(temp.timeline)
            .value(1)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        d.queue_submit2(
            ctx.graphics_queue,
            &[vk::SubmitInfo2::default()
                .command_buffer_infos(&commands)
                .signal_semaphore_infos(&signals)],
            vk::Fence::null(),
        )?;
        let sem = [temp.timeline];
        if let Err(e) = d.wait_semaphores(
            &vk::SemaphoreWaitInfo::default()
                .semaphores(&sem)
                .values(&[1]),
            u64::MAX,
        ) {
            if !matches!(
                d.device_wait_idle(),
                Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST)
            ) {
                std::mem::forget((staging, temp, image));
            }
            return Err(e.into());
        };
        Ok(image)
    })
}
fn root(id: usize, bp: usize) -> Result<Lease> {
    if id < 2 {
        let pixels = bytes::<4>(bp - if id == 0 { 0x74 } else { 0xa4 });
        return Ok(Lease::Seed(Arc::new(upload_seed(&pixels)?)));
    }
    with_startup_device(|instance, physical, device| unsafe {
        if id == 2 {
            let spec = AttachmentSpec {
                format: vk::Format::R32_UINT,
                extent: vk::Extent2D {
                    width: 240,
                    height: 135,
                },
                usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
                clear: StartupClear::UintColor([0; 4]),
            };
            return Ok(Lease::Image(Arc::new(OwnedAttachment::create(
                instance, physical, device, spec,
            )?)));
        }
        let bytes = storage_bytes(id);
        let limits = instance.get_physical_device_properties(physical).limits;
        ensure!(
            bytes <= u64::from(limits.max_storage_buffer_range),
            "unsupported ped storage range"
        );
        Ok(Lease::Buffer(Arc::new(OwnedBuffer::allocate(
            device,
            &instance.get_physical_device_memory_properties(physical),
            bytes,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?)))
    })
}
fn alias(id: usize, root: &Lease) -> Result<Lease> {
    match root {
        Lease::Image(i) => Ok(Lease::ImageView(
            unsafe { OwnedImageView::create(i, vk::ImageUsageFlags::STORAGE) }?,
            i.clone(),
        )),
        Lease::Buffer(b) => Ok(Lease::BufferView(BufferView {
            binding: vk::DescriptorBufferInfo::default()
                .buffer(b.handle())
                .offset(0)
                .range(storage_bytes(id)),
            _root: b.clone(),
        })),
        _ => anyhow::bail!("wrong alias owner"),
    }
}
/// SysV (PE base, ordinal, operation, original RBP, _SAVE spill). Status:
/// 0 replay stock, 1 handled, 2 invariant violation, 3 constructor returned null.
/// # Safety
/// Only the audited site thunks may pass the live frame/spill and mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_terrain_ped(
    image: usize,
    id: usize,
    op: u32,
    bp: usize,
    spill: usize,
) -> u32 {
    let run = || -> Result<u32> {
        ensure!(image != 0 && id < CELLS.len());
        let mut bank = BANK.lock().ok().context("row181 bank lock")?;
        let key = (image, id);
        let native = bank.contains_key(&key);
        if op == 2 {
            return Ok(native as u32);
        }
        let cold = cold(image, id);
        if !cold {
            ensure!(!native, "mixed row181 ownership");
            return Ok(0);
        }
        if op == 3 || op == 4 {
            let Some(pair) = bank.get_mut(&key) else {
                return Ok(0);
            };
            if op == 3 {
                pair.alias.take();
            } else {
                ensure!(pair.alias.is_none(), "alias still published");
                pair.root.take();
            }
            return Ok(1);
        }
        ensure!(op <= 1);
        if !recipe(image, id, op == 1, bp, spill) {
            ensure!(!native, "foreign recipe for native owner");
            return Ok(0);
        }
        if op == 0 {
            ensure!(
                bank.get(&key)
                    .is_none_or(|p| p.root.is_none() && p.alias.is_none()),
                "duplicate native root"
            );
            match root(id, bp) {
                Ok(r) => {
                    bank.insert(
                        key,
                        Pair {
                            root: Some(r),
                            alias: None,
                        },
                    );
                }
                Err(e) => {
                    bank.remove(&key);
                    eprintln!("row181 root {id} failed: {e:#}");
                    return Ok(3);
                }
            }
        } else {
            let Some(p) = bank.get_mut(&key) else {
                return Ok(0);
            };
            ensure!(p.alias.is_none());
            match alias(id, p.root.as_ref().context("retired root")?) {
                Ok(a) => p.alias = Some(a),
                Err(e) => {
                    eprintln!("row181 alias {id} failed: {e:#}");
                    return Ok(3);
                }
            }
        }
        Ok(1)
    };
    match std::panic::catch_unwind(run) {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            eprintln!("row181 id={id} op={op}: {e:#}");
            2
        }
        Err(_) => 2,
    }
}
