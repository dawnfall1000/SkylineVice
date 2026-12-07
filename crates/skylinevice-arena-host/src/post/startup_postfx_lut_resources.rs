//! Device-backed volumes allocated by the postfx LUT startup producer.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;

/// Describes each selected volume recipe at ELF 03F709C0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LutVolumeSpec {
    Primary,
    HdrFirst,
    HdrSecond,
    HdrThird,
    AcesOutput,
}

impl LutVolumeSpec {
    pub(crate) fn edge(self) -> u32 {
        match self {
            Self::Primary => 33,
            Self::HdrFirst | Self::HdrThird => 32,
            Self::HdrSecond | Self::AcesOutput => 64,
        }
    }

    pub(crate) fn engine_format(self) -> u8 {
        match self {
            Self::Primary | Self::AcesOutput => 0x0a,
            Self::HdrFirst | Self::HdrThird => 0x18,
            Self::HdrSecond => 0x0b,
        }
    }

    pub(crate) fn format(self) -> vk::Format {
        match self {
            // Engine table ELF 09E8DF00 maps 0x0A/0x18/0x0B to hardware
            // formats 0x47/0x32/0x41 with the same RGBA component routing.
            Self::Primary | Self::AcesOutput => vk::Format::R16G16B16A16_SFLOAT,
            Self::HdrFirst | Self::HdrThird => vk::Format::A2B10G10R10_UNORM_PACK32,
            Self::HdrSecond => vk::Format::R16G16B16A16_UNORM,
        }
    }

    pub(crate) fn extent(self) -> vk::Extent3D {
        let edge = self.edge();
        vk::Extent3D {
            width: edge,
            height: edge,
            depth: edge,
        }
    }
}

const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

struct StorageAlias {
    device: Device,
    view: vk::ImageView,
}

impl Drop for StorageAlias {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

pub(crate) struct LutVolume {
    // Drop the storage alias before releasing the shared image.
    storage: Option<StorageAlias>,
    texture: DefaultTexture,
    spec: LutVolumeSpec,
    image_flags: vk::ImageCreateFlags,
    image_usage: vk::ImageUsageFlags,
}

impl LutVolume {
    pub(crate) fn image(&self) -> vk::Image {
        self.texture.image()
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.texture.sampled_view()
    }

    pub(crate) fn storage_view(&self) -> Option<vk::ImageView> {
        self.storage.as_ref().map(|alias| alias.view)
    }

    /// Creation flags of the image: TYPE_2D_ARRAY_COMPATIBLE when the engine's
    /// per-slice F18 attachments of this 3D target (row 252 `Attachment` views over
    /// the 33^3 volume) can be lowered as 2D views of single depth slices.
    pub(crate) fn image_flags(&self) -> vk::ImageCreateFlags {
        self.image_flags
    }

    pub(crate) fn image_usage(&self) -> vk::ImageUsageFlags {
        self.image_usage
    }

    pub(crate) fn spec(&self) -> LutVolumeSpec {
        self.spec
    }

    pub(crate) fn range(&self) -> vk::ImageSubresourceRange {
        RANGE
    }
}

fn allocation_refused(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// The startup operation allocates a volume and its full-range writable
/// view, with no source upload or bake. The image starts in UNDEFINED.
/// The first bake recorder transitions it before writes, and retains the
/// volume through submission retirement. Sampling requires a completed write.
///
/// Stock preserves a null result if the primary allocation fails. If only
/// the companion view is refused, the sampled volume still exists.
pub(crate) fn create_lut_volume(spec: LutVolumeSpec) -> Result<Option<Arc<LutVolume>>> {
    with_startup_device(|instance, physical, device| {
        let extent = spec.extent();
        let format = spec.format();
        let base_usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
        // Slice attachments need COLOR_ATTACHMENT + 2D_ARRAY_COMPATIBLE. Add them only
        // when the device supports the combination for this exact format; otherwise
        // the volume is the previous sampled/storage image and placement refuses.
        let slice_usage = base_usage | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let slice_flags = vk::ImageCreateFlags::TYPE_2D_ARRAY_COMPATIBLE;
        let query = |usage, flags| unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format,
                vk::ImageType::TYPE_3D,
                vk::ImageTiling::OPTIMAL,
                usage,
                flags,
            )
        };
        let (usage, flags, properties) = match query(slice_usage, slice_flags) {
            Ok(properties) => (slice_usage, slice_flags, properties),
            Err(_) => (
                base_usage,
                vk::ImageCreateFlags::empty(),
                query(base_usage, vk::ImageCreateFlags::empty())
                    .with_context(|| format!("unsupported {spec:?} LUT volume format {format:?}"))?,
            ),
        };
        ensure!(
            properties.max_extent.width >= extent.width
                && properties.max_extent.height >= extent.height
                && properties.max_extent.depth >= extent.depth
                && properties.max_mip_levels >= 1
                && properties.max_array_layers >= 1
                && properties
                    .sample_counts
                    .contains(vk::SampleCountFlags::TYPE_1),
            "{spec:?} LUT volume exceeds device limits"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let image_info = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(vk::ImageType::TYPE_3D)
            .format(format)
            .extent(extent)
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // Whole-volume views never carry attachment usage.
        // (SAMPLED|STORAGE as before: existing consumers may bind either through this view.)
        let mut sampled_usage = vk::ImageViewUsageCreateInfo::default().usage(base_usage);
        let mut storage_usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
        let view = vk::ImageViewCreateInfo::default()
            .view_type(vk::ImageViewType::TYPE_3D)
            .format(format)
            .subresource_range(RANGE);
        let sampled_view = view.push_next(&mut sampled_usage);
        let texture =
            match unsafe { DefaultTexture::create_sampled(device, &memory, &image_info, sampled_view) } {
                Err(err) if allocation_refused(&err) => {
                    eprintln!("SkylineVice {spec:?} LUT volume allocation refused: {err:#}");
                    return Ok(None);
                }
                result => result?,
            };
        let storage = match unsafe { device.create_image_view(&view.push_next(&mut storage_usage).image(texture.image()), None) }
            .context("create LUT writable alias")
        {
            Ok(view) => Some(StorageAlias {
                device: device.clone(),
                view,
            }),
            Err(err) if allocation_refused(&err) => {
                eprintln!("SkylineVice {spec:?} LUT writable alias refused: {err:#}");
                None
            }
            Err(err) => return Err(err),
        };
        eprintln!(
            "SkylineVice allocated {spec:?} {}^3 {format:?} LUT volume, writable alias {}",
            spec.edge(),
            storage.is_some()
        );
        Ok(Some(Arc::new(LutVolume {
            storage,
            texture,
            spec,
            image_flags: flags,
            image_usage: usage,
        })))
    })
}
