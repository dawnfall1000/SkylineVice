use super::{
    AccessScope, DestinationOwner, UploadQueue, ImageTarget, UploadCopy, UploadError, UploadPoint, image_mip_extent,
    packed_image_layout, texel_block,
};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

#[derive(Clone, Copy, Debug)]
pub enum EagerTextureKind {
    /// One row (height 1): VK_IMAGE_TYPE_1D with a 1D view.
    D1,
    /// 1D array: VK_IMAGE_TYPE_1D with a 1D_ARRAY view.
    D1Array,
    D2,
    D2Array,
    Cube,
    CubeArray,
    D3,
}

#[derive(Clone, Copy, Debug)]
pub struct EagerTextureDesc {
    pub format: vk::Format,
    pub components: vk::ComponentMapping,
    pub kind: EagerTextureKind,
    pub extent: vk::Extent3D,
    pub array_layers: u32,
    pub mip_levels: u32,
}

/// One full mip in Vulkan buffer-copy order. Each 2D layer is contiguous,
/// and 3D copies have one array layer and consecutive depth slices.
pub struct EagerTextureMip<'a> {
    pub extent: vk::Extent3D,
    pub bytes: &'a [u8],
}

/// Device-local sampled image created by the host. The owner keeps the image
/// and view alive; the upload and the consumer each hold a clone.
pub struct EagerImageParts {
    pub owner: DestinationOwner,
    pub image: vk::Image,
    pub view: vk::ImageView,
    /// Device that owns `image`; used to create derived views of it.
    pub device: ash::Device,
}

/// A view derived from an [`EagerTexture`]'s image. Destroys itself on drop; drop it
/// before the texture it was derived from.
pub struct EagerDerivedView {
    device: ash::Device,
    view: vk::ImageView,
}

impl EagerDerivedView {
    pub fn view(&self) -> vk::ImageView {
        self.view
    }
}

impl Drop for EagerDerivedView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

/// Device services injected by the renderer side, so stream-bridge depends on
/// no renderer or default-texture module.
pub trait EagerTextureHost {
    /// Run eager allocation and upload under the renderer queue lock.
    fn with_upload<T>(
        &self,
        work: impl FnOnce(
            &Instance,
            vk::PhysicalDevice,
            &Device,
            vk::PhysicalDeviceFeatures,
            &mut UploadQueue,
        ) -> Result<T>,
    ) -> Result<T>;

    /// # Safety
    /// The caller validated image support and compatible view geometry.
    unsafe fn create_sampled(
        &self,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        image_info: &vk::ImageCreateInfo<'_>,
        view_info: vk::ImageViewCreateInfo<'_>,
    ) -> Result<EagerImageParts>;
}

pub struct EagerTexture {
    _owner: DestinationOwner,
    image: vk::Image,
    view: vk::ImageView,
    usage: vk::ImageUsageFlags,
    device: ash::Device,
    upload_point: UploadPoint,
}

impl EagerTexture {
    /// Create an additional view over this texture's image. The caller validated the
    /// view type, format and range against the image (VkImageViewCreateInfo VUIDs).
    pub fn create_derived_view(&self, info: vk::ImageViewCreateInfo<'_>) -> Result<EagerDerivedView> {
        let view = unsafe { self.device.create_image_view(&info.image(self.image), None) }
            .context("create derived eager texture view")?;
        Ok(EagerDerivedView { device: self.device.clone(), view })
    }

    pub fn image(&self) -> vk::Image {
        self.image
    }

    /// Includes the caller's extra flags passed at image creation.
    pub fn usage(&self) -> vk::ImageUsageFlags {
        self.usage
    }

    pub fn view(&self) -> vk::ImageView {
        self.view
    }

    pub fn upload_point(&self) -> UploadPoint {
        self.upload_point
    }
}

impl EagerTextureDesc {
    fn image_shape(&self) -> Result<(vk::ImageType, vk::ImageViewType, vk::ImageCreateFlags)> {
        use EagerTextureKind::*;
        let cube = vk::ImageCreateFlags::CUBE_COMPATIBLE;
        let plain = vk::ImageCreateFlags::empty();
        let square = self.extent.width == self.extent.height;
        ensure!(
            self.extent.width != 0 && self.extent.height != 0 && self.extent.depth != 0,
            "empty eager TxdStore texture extent"
        );
        ensure!(
            matches!(self.kind, D3) || self.extent.depth == 1,
            "non-volume eager texture has volume depth"
        );
        // VUID-VkImageCreateInfo-imageType-00956: 1D height and depth are 1.
        ensure!(
            !matches!(self.kind, D1 | D1Array) || self.extent.height == 1,
            "1D eager texture has more than one row"
        );
        let (image_type, view_type, flags) = match self.kind {
            D1 if self.array_layers == 1 => {
                (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D, plain)
            }
            D1Array if self.array_layers != 0 => (
                vk::ImageType::TYPE_1D,
                vk::ImageViewType::TYPE_1D_ARRAY,
                plain,
            ),
            D2 if self.array_layers == 1 => {
                (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D, plain)
            }
            D2Array if self.array_layers != 0 => (
                vk::ImageType::TYPE_2D,
                vk::ImageViewType::TYPE_2D_ARRAY,
                plain,
            ),
            Cube if square && self.array_layers == 6 => {
                (vk::ImageType::TYPE_2D, vk::ImageViewType::CUBE, cube)
            }
            CubeArray
                if square && self.array_layers != 0 && self.array_layers.is_multiple_of(6) =>
            {
                (vk::ImageType::TYPE_2D, vk::ImageViewType::CUBE_ARRAY, cube)
            }
            D3 if self.array_layers == 1 => {
                (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D, plain)
            }
            _ => anyhow::bail!("invalid eager TxdStore image kind or layer count"),
        };
        Ok((image_type, view_type, flags))
    }
}

/// Realize a verified eager sampled TxdStore texture. Callers apply the stock
/// failure path on errors, without registering a partial image. The source
/// need only survive this call. On success the upload owns staging and an
/// image reference until the copy timeline reaches the returned point.
/// The consumer retains this owner through its own GPU last use and submits
/// those commands on the renderer's graphics queue after this upload.
pub fn realize_eager_texture<H: EagerTextureHost>(
    host: &H,
    description: EagerTextureDesc,
    mips: &[EagerTextureMip<'_>],
) -> Result<EagerTexture> {
    realize_eager_texture_with_usage(host, description, mips, vk::ImageUsageFlags::empty())
}

/// Upload a sampled texture also used as a color attachment by a later producer.
pub fn realize_eager_texture_with_usage<H: EagerTextureHost>(
    host: &H,
    description: EagerTextureDesc,
    mips: &[EagerTextureMip<'_>],
    extra_usage: vk::ImageUsageFlags,
) -> Result<EagerTexture> {
    let (image_type, view_type, flags) = description.image_shape()?;
    let extent = description.extent;
    let dimensions = extent.width.max(extent.height).max(extent.depth);
    ensure!(
        description.mip_levels != 0
            && description.mip_levels <= u32::BITS - dimensions.leading_zeros()
            && description.mip_levels as usize == mips.len(),
        "invalid eager TxdStore mip count"
    );
    let format = description.format;
    let (block_width, _, alignment) =
        texel_block(format).context("unsupported eager TxdStore texel format")?;
    let components = description.components;
    let valid_swizzle = |component: vk::ComponentSwizzle| {
        (vk::ComponentSwizzle::IDENTITY.as_raw()..=vk::ComponentSwizzle::A.as_raw())
            .contains(&component.as_raw())
    };
    ensure!(
        [components.r, components.g, components.b, components.a]
            .into_iter()
            .all(valid_swizzle),
        "invalid eager TxdStore sampled component mapping"
    );
    let layers = description.array_layers;
    for (level, mip) in mips.iter().enumerate() {
        let expected = image_mip_extent(extent, level as u32);
        let (bytes, _) = packed_image_layout(format, expected, layers)?;
        ensure!(
            (mip.extent.width, mip.extent.height, mip.extent.depth)
                == (expected.width, expected.height, expected.depth)
                && mip.bytes.len() == bytes,
            "eager TxdStore mip {level} does not match the tight Vulkan extent or byte count"
        );
    }

    let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED | extra_usage;
    host.with_upload(|instance, physical, device, features, uploads| {
        ensure!(
            block_width == 1 || features.texture_compression_bc == vk::TRUE,
            "BC compression was not enabled on the renderer device"
        );
        ensure!(
            !matches!(description.kind, EagerTextureKind::CubeArray)
                || features.image_cube_array == vk::TRUE,
            "cube arrays were not enabled on the renderer device"
        );
        let limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format,
                image_type,
                vk::ImageTiling::OPTIMAL,
                usage,
                flags,
            )
        }
        .context("query eager TxdStore image support")?;
        ensure!(
            extent.width <= limits.max_extent.width
                && extent.height <= limits.max_extent.height
                && extent.depth <= limits.max_extent.depth
                && description.mip_levels <= limits.max_mip_levels
                && layers <= limits.max_array_layers
                && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
            "renderer image limits reject the eager TxdStore geometry"
        );
        uploads.collect()?;
        let arena = uploads.arena();
        let staging = loop {
            let result = mips
                .iter()
                .map(|mip| arena.reserve(mip.bytes.len(), alignment)?.fill(mip.bytes))
                .collect::<super::Result<Vec<_>>>();
            match result {
                Ok(staging) => break staging,
                Err(UploadError::Backpressure) if uploads.wait_for_oldest()? => {}
                Err(error) => return Err(error.into()),
            }
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(description.mip_levels)
            .layer_count(layers);
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let texture = unsafe {
            host.create_sampled(
                device,
                &memory,
                &vk::ImageCreateInfo::default()
                    .flags(flags)
                    .image_type(image_type)
                    .format(format)
                    .extent(extent)
                    .mip_levels(description.mip_levels)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage),
                vk::ImageViewCreateInfo::default()
                    .view_type(view_type)
                    .format(format)
                    .components(components)
                    .subresource_range(range),
            )?
        };
        let mut batch = staging
            .into_iter()
            .enumerate()
            .map(|(level, source)| {
                UploadCopy::Image(
                    source,
                    ImageTarget {
                        image: texture.image,
                        format,
                        base_extent: extent,
                        mip_levels: description.mip_levels,
                        array_layers: layers,
                        mip: level as u32,
                        first_layer: 0,
                        layer_count: layers,
                        old_layout: vk::ImageLayout::UNDEFINED,
                        new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        before: AccessScope::NONE,
                        after: AccessScope {
                            stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                        },
                        owner: texture.owner.clone(),
                    },
                )
            })
            .collect();
        let upload_point = loop {
            match unsafe { uploads.submit(&mut batch) } {
                Ok(point) => break point,
                Err(UploadError::Backpressure) if uploads.wait_for_oldest()? => {}
                Err(error) => return Err(error.into()),
            }
        };
        Ok(EagerTexture {
            _owner: texture.owner,
            image: texture.image,
            view: texture.view,
            usage,
            device: texture.device,
            upload_point,
        })
    })
}
