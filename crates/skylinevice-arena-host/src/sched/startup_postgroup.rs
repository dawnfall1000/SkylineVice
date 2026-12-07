//! Paired NV12 producer on the post-group AvPlayer arm (ELF 08D5694E).
//! The hook replays stock until a native reader explicitly arms this owner.
//! No stock texture pointer is manufactured and no console pool is touched.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

use crate::stream_upload::with_eager_texture_upload;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::vk_formats::engine_format_to_vk;
use crate::stream_upload::{AccessScope, ImageTarget, UploadCopy, UploadPoint, UploadQueue};

const PE_SHIFT: usize = 0x10000;
// 08D561DF..08D5627F: frame+18/+1c/+3c become these three cells.
static WIDTH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupWidth0E7BB518"));
static HEIGHT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupHeight0E7BB51C"));
static PROVIDER_PITCH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupProviderPitch0E7BB520"));
static CROP_LEFT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupCropLeft0E7BB524"));
static CROP_TOP: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupCropTop0E7BB528"));
static CROP_RIGHT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupCropRight0E7BB52C"));
static CROP_BOTTOM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupCropBottom0E7BB530"));
static SAMPLE_ASPECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupSampleAspect0E7BB534"));
static BIT_DEPTH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupBitDepth0E7BB54C"));
static TILING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupTiling0E7BB554"));
static PARITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostgroupBuildThunkGlobal9"));
static STOCK_CELLS: std::sync::LazyLock<[usize; 6]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("PostgroupStockCells10E7BB560"),
        sv_core::sym!("PostgroupStockCells20E7BB568"),
        sv_core::sym!("PostgroupStockCells30E7BB570"),
        sv_core::sym!("PostgroupStockCells40E7BB578"),
        sv_core::sym!("PostgroupStockCells50E7BB580"),
        sv_core::sym!("PostgroupStockCells60E7BB588"),
    ]
});

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Plan {
    pitch: u32,
    height: u32,
    luma_bytes: usize,
    total_bytes: usize,
    chroma_offset: usize,
    visible: [u32; 4], // left, top, exclusive right, exclusive bottom
}

impl Plan {
    fn new(width: u32, height: u32, pitch: u32, allocation: usize, crop: [u32; 4]) -> Result<Self> {
        // AnyPS5 openDecoder allocates pitch * bufferHeight * 3 / 2.
        // deliverVideo reports the current coded height, not bufferHeight;
        // a smaller switched stream can therefore leave a gap before UV.
        ensure!(
            width != 0
                && width <= pitch
                && width % 16 == 0
                && pitch <= u16::MAX as u32
                && pitch % 256 == 0
                && height != 0
                && height <= u16::MAX as u32
                && height % 16 == 0,
            "invalid provider NV12 dimensions ({width}, {height}, {pitch})"
        );
        ensure!(
            allocation <= 64 * 1024 * 1024,
            "NV12 allocation exceeds 64 MiB"
        );
        let rows_per_block = pitch as usize * 3 / 2;
        ensure!(
            allocation % rows_per_block == 0,
            "misaligned NV12 allocation size"
        );
        let buffer_height = allocation / rows_per_block;
        ensure!(
            buffer_height >= height as usize && buffer_height % 16 == 0,
            "invalid NV12 allocation height {buffer_height}"
        );
        let luma_bytes = pitch as usize * height as usize;
        let [left, top, right, bottom] = crop;
        let right = pitch.checked_sub(right).context("invalid right crop")?;
        let bottom = height.checked_sub(bottom).context("invalid bottom crop")?;
        ensure!(
            left < right && right <= width && top < bottom,
            "empty or out-of-range NV12 crop"
        );
        Ok(Self {
            pitch,
            height,
            luma_bytes,
            total_bytes: luma_bytes * 3 / 2,
            chroma_offset: pitch as usize * buffer_height,
            visible: [left, top, right, bottom],
        })
    }

    fn snapshot(self, data: usize) -> Result<Vec<u8>> {
        let mut pixels = vec![0; self.total_bytes];
        let (y, uv) = pixels.split_at_mut(self.luma_bytes);
        snapshot(data, y)?;
        snapshot(
            data.checked_add(self.chroma_offset)
                .context("UV address overflow")?,
            uv,
        )?;
        Ok(pixels)
    }
}

/// Transfer source lifetime is covered by UploadQueue. The frame recorder must
/// retain this Arc through GPU last use on the renderer's graphics queue.
pub(crate) struct VideoPair {
    pub(crate) planes: [Arc<DefaultTexture>; 2],
    pub(crate) extent: vk::Extent2D,
    pub(crate) uploaded: UploadPoint,
    pub(crate) generation: u64,
    pub(crate) visible: [u32; 4],
    pub(crate) sample_aspect: f32,
}

impl VideoPair {
    /// In the same left/top/right/bottom order as the retail 32-byte constant
    /// at 08D55895..08D55903. Horizontal denominator is the actual Y/UV stride.
    pub(crate) fn uv_bounds(&self) -> [f32; 4] {
        let [l, t, r, b] = self.visible;
        let w = self.extent.width as f32;
        let h = self.extent.height as f32;
        [l as f32 / w, t as f32 / h, r as f32 / w, b as f32 / h]
    }
    /// Recover the im pass's clip extents and plane UV rectangle before the
    /// console transient-constant publication. The two sampled image views
    /// are kept alive by the caller's `Arc<VideoPair>` through GPU completion.
    pub(crate) fn draw_inputs(&self, target: vk::Extent2D) -> Result<VideoDrawInputs> {
        ensure!(
            target.width != 0 && target.height != 0,
            "empty NV12 draw target"
        );
        let [l, t, r, b] = self.visible;
        let source_aspect = (r - l) as f32 / (b - t) as f32 * self.sample_aspect;
        let target_aspect = target.width as f32 / target.height as f32;
        let ratio = source_aspect / target_aspect;
        ensure!(ratio.is_finite() && ratio > 0.0, "invalid NV12 draw aspect");
        let (x, y) = if ratio > 1.0 {
            (1.0, ratio.recip())
        } else {
            (ratio, 1.0)
        };
        Ok(VideoDrawInputs {
            clip: [-x, y, x, -y],
            uv: self.uv_bounds(),
            planes: self.planes.each_ref().map(|texture| texture.sampled_view()),
        })
    }
}

pub(crate) struct VideoDrawInputs {
    pub(crate) clip: [f32; 4],
    pub(crate) uv: [f32; 4],
    pub(crate) planes: [vk::ImageView; 2],
}

static PROVIDER_BUFFERS: LazyLock<Mutex<HashMap<(usize, usize), u32>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// Track the requested size (not the rounded heap block) on success. A zero
// size records the exact free before stock gives the address back to the heap.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_postgroup_video_buffer(image: usize, data: usize, size: u32) {
    if data != 0
        && let Ok(mut buffers) = PROVIDER_BUFFERS.lock()
    {
        if size == 0 {
            buffers.remove(&(image, data));
        } else {
            buffers.insert((image, data), size);
        }
    }
}

// Called after stop/close and legacy slot reset, still in the title's lock.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_postgroup_video_reset(image: usize) {
    retire_video(image);
    if let Ok(mut buffers) = PROVIDER_BUFFERS.lock() {
        buffers.retain(|(owner, _), _| *owner != image);
    }
}

fn upload_pair(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    uploads: &mut UploadQueue,
    plan: Plan,
    pixels: &[u8],
    generation: u64,
    sample_aspect: f32,
) -> Result<VideoPair> {
    ensure!(
        pixels.len() == plan.total_bytes,
        "short NV12 producer frame"
    );
    uploads.collect()?;
    let (luma, chroma) = pixels.split_at(plan.luma_bytes);
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let mut copies = Vec::with_capacity(2);
    let mut planes = Vec::with_capacity(2);
    for (selector, divisor, pixels) in [(0x3d, 1, luma), (0x31, 2, chroma)] {
        let format = engine_format_to_vk(selector, 0).context("missing NV12 engine format")?;
        let extent = vk::Extent3D {
            width: plan.pitch / divisor,
            height: plan.height / divisor,
            depth: 1,
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        let properties =
            unsafe { instance.get_physical_device_format_properties(physical, format.format) };
        ensure!(
            properties.optimal_tiling_features.contains(
                vk::FormatFeatureFlags::SAMPLED_IMAGE | vk::FormatFeatureFlags::TRANSFER_DST
            ),
            "device cannot sample and upload NV12 plane format {:?}",
            format.format
        );
        let limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format.format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }
        .context("query NV12 plane image limits")?;
        ensure!(
            extent.width <= limits.max_extent.width && extent.height <= limits.max_extent.height,
            "NV12 plane exceeds device extent"
        );
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let texture = Arc::new(unsafe {
            DefaultTexture::create_sampled(
                device,
                &memory,
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format.format)
                    .extent(extent)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage),
                vk::ImageViewCreateInfo::default()
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format.format)
                    .components(format.swizzle)
                    .subresource_range(range),
            )?
        });
        copies.push(UploadCopy::Image(
            uploads.arena().reserve(pixels.len(), 4)?.fill(pixels)?,
            ImageTarget {
                image: texture.image(),
                format: format.format,
                base_extent: extent,
                mip_levels: 1,
                array_layers: 1,
                mip: 0,
                first_layer: 0,
                layer_count: 1,
                old_layout: vk::ImageLayout::UNDEFINED,
                new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                before: AccessScope::NONE,
                after: AccessScope {
                    stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                },
                owner: texture.clone(),
            },
        ));
        planes.push(texture);
    }
    let planes: [_; 2] = planes
        .try_into()
        .ok()
        .context("missing paired NV12 plane")?;
    let uploaded = unsafe { uploads.submit(&mut copies) }?;
    Ok(VideoPair {
        planes,
        extent: vk::Extent2D {
            width: plan.pitch,
            height: plan.height,
        },
        uploaded,
        generation,
        visible: plan.visible,
        sample_aspect,
    })
}

#[derive(Default)]
struct Owner {
    parity: [Option<Arc<VideoPair>>; 2],
    current: Option<usize>,
    generation: u64,
}

static VIDEO: LazyLock<Mutex<HashMap<usize, Owner>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Enable only after every active-frame reader selects this registry and both
/// producer and consumer queues are serialized. Call before any stock upload.
pub(crate) fn arm_video(image: usize) -> Result<()> {
    ensure!(image != 0, "null post-group image");
    VIDEO
        .lock()
        .map_err(|_| anyhow::anyhow!("video owner poisoned"))?
        .entry(image)
        .or_default();
    Ok(())
}

/// Acquire the lease before taking the renderer lock. Producer order is video
/// registry, then renderer queue; taking these locks in reverse can deadlock.
pub(crate) fn current_video(image: usize) -> Option<Arc<VideoPair>> {
    let bank = VIDEO.lock().ok()?;
    let owner = bank.get(&image)?;
    owner.parity[owner.current?].clone()
}

/// Called after disabling frame admission and before renderer device teardown.
/// In-flight transfers retain their images; consumers retain their own lease.
pub(crate) fn retire_video(image: usize) {
    if let Ok(mut bank) = VIDEO.lock() {
        bank.remove(&image);
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        size: usize,
        read: *mut usize,
    ) -> i32;
}

fn snapshot(address: usize, dst: &mut [u8]) -> Result<()> {
    let mut read = 0;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            dst.as_mut_ptr(),
            dst.len(),
            &mut read,
        )
    };
    ensure!(
        ok != 0 && read == dst.len(),
        "unreadable post-group span at {address:#x}"
    );
    Ok(())
}

fn global<const N: usize>(image: usize, elf: usize) -> Result<[u8; N]> {
    let address = image
        .checked_add(PE_SHIFT + elf)
        .context("post-group image address overflow")?;
    let mut bytes = [0; N];
    snapshot(address, &mut bytes)?;
    Ok(bytes)
}

/// 0: exact stock replay. 1: complete native pair, rejoin at 08D5658C.
/// 2: armed owner encountered an unported/mixed/failed operation; stop.
///
/// # Safety
/// Called only from the verified retail engine branch, whose image and source
/// buffer remain live through the synchronous staging copy. Caller serialization
/// covers the original parity dword store on return.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_postgroup_video_pair(image: usize, data: usize) -> u32 {
    fn run(image: usize, data: usize) -> Result<u32> {
        let mut bank = VIDEO
            .lock()
            .map_err(|_| anyhow::anyhow!("video owner poisoned"))?;
        let Some(owner) = bank.get_mut(&image) else {
            return Ok(0);
        };
        for cell in STOCK_CELLS.iter().copied() {
            ensure!(
                u64::from_le_bytes(global(image, cell)?) == 0,
                "stock NV12 cell {cell:#x} is live"
            );
        }
        let field = |elf| global(image, elf).map(u32::from_le_bytes);
        ensure!(
            data != 0 && field(*TILING)? == 0,
            "not the stock linear NV12 producer"
        );
        ensure!(
            global::<1>(image, *BIT_DEPTH)?[0] == 8,
            "NV12 path needs 8-bit components"
        );
        let parity = field(*PARITY)? as usize;
        ensure!(parity < 2, "invalid retail NV12 parity");
        let buffers = PROVIDER_BUFFERS
            .lock()
            .map_err(|_| anyhow::anyhow!("video buffer ledger poisoned"))?;
        let allocation = buffers
            .get(&(image, data))
            .copied()
            .context("missing AvPlayer texture allocation receipt")?;
        let plan = Plan::new(
            field(*WIDTH)?,
            field(*HEIGHT)?,
            field(*PROVIDER_PITCH)?,
            allocation as usize,
            [
                field(*CROP_LEFT)?,
                field(*CROP_TOP)?,
                field(*CROP_RIGHT)?,
                field(*CROP_BOTTOM)?,
            ],
        )?;
        let sample_aspect = f32::from_bits(field(*SAMPLE_ASPECT)?);
        let sample_aspect = if sample_aspect == 0.0 {
            1.0
        } else {
            sample_aspect
        };
        ensure!(
            sample_aspect.is_finite() && sample_aspect > 0.0,
            "invalid AvPlayer aspect ratio"
        );
        let generation = owner
            .generation
            .checked_add(1)
            .context("NV12 generation overflow")?;
        let pixels = plan.snapshot(data)?;
        drop(buffers);
        let pair = with_eager_texture_upload(|i, p, d, _, q| {
            upload_pair(i, p, d, q, plan, &pixels, generation, sample_aspect)
        })?;
        owner.generation = generation;
        owner.parity[parity] = Some(Arc::new(pair));
        owner.current = Some(parity);
        Ok(1)
    }
    match run(image, data) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("post-group NV12 producer: {error:#}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_provider_geometry_and_skips_vertical_padding_before_chroma() {
        let plan = Plan::new(192, 48, 256, 256 * 64 * 3 / 2, [2, 1, 68, 3]).unwrap();
        assert_eq!(
            (plan.luma_bytes, plan.total_bytes, plan.chroma_offset),
            (12288, 18432, 16384)
        );
        assert_eq!(plan.visible, [2, 1, 188, 45]);
        let mut pixels = vec![0x10u8; 256 * 64 * 3 / 2];
        pixels[plan.luma_bytes..plan.chroma_offset].fill(0xdd);
        pixels[plan.chroma_offset..].fill(0x80);
        let copy = plan.snapshot(pixels.as_ptr() as usize).unwrap();
        assert!(copy[..plan.luma_bytes].iter().all(|&x| x == 0x10));
        assert!(copy[plan.luma_bytes..].iter().all(|&x| x == 0x80));
        for (width, height, pitch, allocation, crop) in [
            (0, 48, 256, 24576, [0, 0, 64, 0]),
            (192, 47, 256, 24576, [0, 0, 64, 0]),
            (192, 48, 255, 24576, [0, 0, 64, 0]),
            (192, 48, 256, 12288, [0, 0, 64, 0]),
            (192, 48, 256, 24577, [0, 0, 64, 0]),
            (192, 48, 256, 24576, [0, 0, 0, 0]),
            (192, 48, 256, 24576, [0, 0, 64, 48]),
        ] {
            assert!(Plan::new(width, height, pitch, allocation, crop).is_err());
        }
        assert_eq!(unsafe { skylinevice_postgroup_video_pair(1, 0) }, 0);
        arm_video(1).unwrap();
        assert_eq!(unsafe { skylinevice_postgroup_video_pair(1, 0) }, 2);
        assert!(current_video(1).is_none());
        skylinevice_postgroup_video_buffer(1, 99, 24576);
        skylinevice_postgroup_video_buffer(1, 98, 24576);
        skylinevice_postgroup_video_buffer(2, 99, 12288);
        skylinevice_postgroup_video_buffer(1, 99, 0);
        assert!(!PROVIDER_BUFFERS.lock().unwrap().contains_key(&(1, 99)));
        skylinevice_postgroup_video_reset(1);
        assert!(!PROVIDER_BUFFERS.lock().unwrap().contains_key(&(1, 98)));
        assert_eq!(
            PROVIDER_BUFFERS.lock().unwrap().get(&(2, 99)).copied(),
            Some(12288)
        );
        skylinevice_postgroup_video_reset(2);
        assert_eq!(unsafe { skylinevice_postgroup_video_pair(1, 0) }, 0);
    }

    #[test]
    #[ignore = "requires NVIDIA GeForce RTX 5080 with Vulkan 1.3"]
    fn uploads_both_real_planes() -> Result<()> {
        use crate::stream_upload::UploadLimits;
        let loader = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe {
            loader.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let result = (|| unsafe {
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    let props = instance.get_physical_device_properties(p);
                    props
                        .device_name_as_c_str()
                        .is_ok_and(|name| name.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not found")?;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queue_info)
                    .push_next(&mut f12)
                    .push_next(&mut f13),
                None,
            )?;
            let result = (|| {
                let queue = device.get_device_queue(family, 0);
                let mut uploads = UploadQueue::new(
                    &instance,
                    physical,
                    &device,
                    queue,
                    family,
                    UploadLimits {
                        bytes: 65536,
                        leases: 8,
                        batches: 2,
                        copies_per_batch: 2,
                    },
                )?;
                let plan = Plan::new(192, 48, 256, 256 * 64 * 3 / 2, [0, 0, 64, 0])?;
                let mut source = vec![0x10; 256 * 64 * 3 / 2];
                source[plan.luma_bytes..plan.chroma_offset].fill(0xdd);
                source[plan.chroma_offset..].fill(0x80);
                let pixels = plan.snapshot(source.as_ptr() as usize)?;
                assert!(
                    upload_pair(
                        &instance,
                        physical,
                        &device,
                        &mut uploads,
                        plan,
                        &pixels[..100],
                        1,
                        1.0,
                    )
                    .is_err()
                );
                let pair = upload_pair(
                    &instance,
                    physical,
                    &device,
                    &mut uploads,
                    plan,
                    &pixels,
                    1,
                    1.0,
                )?;
                let draw = pair.draw_inputs(vk::Extent2D {
                    width: 256,
                    height: 128,
                })?;
                assert_eq!(draw.uv, [0., 0., 0.75, 1.]);
                assert_eq!(draw.clip, [-1., 0.5, 1., -0.5]);
                assert_eq!(
                    draw.planes,
                    pair.planes.each_ref().map(|texture| texture.sampled_view())
                );
                assert!(pair.draw_inputs(vk::Extent2D::default()).is_err());
                assert_ne!(pair.planes[0].sampled_view(), pair.planes[1].sampled_view());
                assert_eq!(
                    pair.planes[0].sampled_view() == vk::ImageView::null(),
                    false
                );
                assert_eq!(
                    pair.planes[1].sampled_view() == vk::ImageView::null(),
                    false
                );
                assert_eq!(
                    (pair.extent.width, pair.extent.height, pair.generation),
                    (256, 48, 1)
                );
                device.queue_wait_idle(queue)?;
                uploads.collect()?;
                assert!(uploads.is_complete(pair.uploaded));
                Ok(())
            })();
            device.destroy_device(None);
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
