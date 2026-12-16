//! MV-08, 0644C660. The storage wrappers identify row 252 views even when
//! the console descriptor at +18h is empty. Acquire the selected mip itself.
use super::cascade_record::ImageInput;
use crate::sched::row252_placement::{
    PlacedHandle, PlacedView, TransientKey, ViewRole, resolve_transient_view,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{num::NonZeroU64, sync::Arc};

const PASS: u32 = 70;

struct BaseLevelView {
    device: ash::Device,
    view: vk::ImageView,
    _placement: crate::startup_reader_chokes::Lease,
}

impl Drop for BaseLevelView {
    fn drop(&mut self) {
        // The frame holds this lease through completion. Its original placement
        // stays live until after the derived view has been destroyed.
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

pub(super) fn acquire(
    image: usize,
    wrapper: usize,
    backing: usize,
    device: &ash::Device,
) -> Result<ImageInput> {
    ensure!(
        image != 0 && wrapper != 0 && backing != 0,
        "missing cascade storage identity"
    );
    let placed = resolve_transient_view(image as *const u8, wrapper, PASS)
        .with_context(|| format!("cascade storage {wrapper:#x} backing {backing:#x}"))?;
    let root = &placed.backing;
    ensure!(
        placed.role == ViewRole::Storage
            && placed.view_record == wrapper
            && root.key == (TransientKey::Guest { backing })
            && root.descriptor.generation == root.generation
            && placed.descriptor.generation == root.generation,
        "cascade storage {wrapper:#x} backing {backing:#x} mismatched {:?} {:?} {root:?}",
        placed.role,
        placed.descriptor
    );
    let PlacedHandle::Image {
        image,
        extent,
        depth,
        layers,
        mip_levels,
        usage,
        ..
    } = root.handle
    else {
        bail!("cascade storage {wrapper:#x} has a buffer backing");
    };
    let (view, format, range, components) = match placed.view {
        PlacedView::Image {
            view,
            format,
            range,
            components,
        } => (view, format, range, components),
        // Whole-chain storage companion: not mapped to a base-level view yet.
        PlacedView::G4StorageMips {
            format,
            base_mip,
            mips,
            ..
        } => bail!(
            "cascade storage {wrapper:#x} backing {backing:#x} is a G4StorageMips companion ({format:?} base_mip={base_mip} mips={mips}); no native single-level mapping"
        ),
        other => bail!("cascade storage {wrapper:#x} needs a single image view, got {other:?}"),
    };
    let level = storage_level(depth, layers, usage, format, range, components)
        .with_context(|| format!("cascade storage {wrapper:#x} backing {backing:#x}"))?;
    let mut input = ImageInput {
        engine_backing: backing as u64,
        publication: NonZeroU64::new(root.generation)
            .context("zero cascade placement generation")?,
        image,
        view,
        format,
        usage,
        range,
        total_mips: mip_levels,
        total_layers: layers,
        backing_extent: [extent.width, extent.height],
        lease: Arc::new(placed),
    };
    // Validate the entire source range against the placement before narrowing.
    input.validate()?;
    if range.level_count > 1 {
        let mut restriction =
            vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
        let info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .components(components)
            .subresource_range(level)
            .push_next(&mut restriction);
        let view = unsafe { device.create_image_view(&info, None) }
            .with_context(|| format!("CS131 base mip view {wrapper:#x} {format:?} {level:?}"))?;
        input.lease = Arc::new(BaseLevelView {
            device: device.clone(),
            view,
            _placement: input.lease,
        });
        input.view = view;
        input.range = level;
    }
    Ok(input)
}

/// CS123 814466D0 uses the root's inline primary at +60h, distinct
/// from the four-level alias at +6210. Keep both the factory generation
/// and its pass-70 placement until the consumer's frame retires.
pub(super) fn primary_mask(image: usize, backing: usize, record: usize)
    -> Result<crate::startup_reader_chokes::NativeBinding>
{
    use crate::sched::row252_placement::{Residence, resolve_transient};
    use crate::startup_reader_chokes::NativeBinding;
    let mut binding = sv_prim::startup_prim_keyedtarget::sampled_cascade_mask(image, backing, record)?
        .context("missing eight-level cascade primary at 01BC74B0")?;
    let placed = resolve_transient(image as *const u8, TransientKey::Guest { backing }, PASS)?;
    let NativeBinding::Image { image, format, extent, usage, range, dimensions, lease, .. } = &mut binding
        else { bail!("cascade primary is not an image") };
    ensure!(placed.residence == Residence::Prebound
        && placed.descriptor.generation == placed.generation
        && matches!(placed.handle, PlacedHandle::Image {
            image: handle, format: f, extent: size, depth, layers, mip_levels, usage: flags
        } if handle == *image && f == *format && size.width == extent.width
            && size.height == extent.height && depth == extent.depth
            && (mip_levels, layers) == *dimensions && flags.contains(vk::ImageUsageFlags::SAMPLED)),
        "cascade primary differs from row 252 placement {placed:?}");
    sampled_range(extent.depth, dimensions.1, *usage, *format, *range)?;
    *lease = Arc::new((lease.clone(), placed));
    Ok(binding)
}

/// A sampled cascade view (B9E/BA0 of 0644AFF0). Same placement, pass window
/// and lease as `acquire`, but keeps the wrapper's whole mip range: the
/// sampled kernels may address any level of the chain the wrapper names.
pub(super) fn acquire_sampled(image: usize, wrapper: usize, backing: usize) -> Result<ImageInput> {
    ensure!(
        image != 0 && wrapper != 0 && backing != 0,
        "missing cascade sampled identity"
    );
    let placed = resolve_transient_view(image as *const u8, wrapper, PASS)
        .with_context(|| format!("cascade sampled {wrapper:#x} backing {backing:#x}"))?;
    let root = &placed.backing;
    ensure!(
        placed.role == ViewRole::Sampled
            && placed.view_record == wrapper
            && root.key == (TransientKey::Guest { backing })
            && root.descriptor.generation == root.generation
            && placed.descriptor.generation == root.generation,
        "cascade sampled {wrapper:#x} backing {backing:#x} mismatched {:?} {:?} {root:?}",
        placed.role,
        placed.descriptor
    );
    let PlacedHandle::Image {
        image,
        extent,
        depth,
        layers,
        mip_levels,
        usage,
        ..
    } = root.handle
    else {
        bail!("cascade sampled {wrapper:#x} has a buffer backing");
    };
    let PlacedView::Image {
        view,
        format,
        range,
        ..
    } = placed.view
    else {
        bail!("cascade sampled {wrapper:#x} needs a single image view, got {:?}", placed.view);
    };
    sampled_range(depth, layers, usage, format, range)
        .with_context(|| format!("cascade sampled {wrapper:#x} backing {backing:#x}"))?;
    let input = ImageInput {
        engine_backing: backing as u64,
        publication: NonZeroU64::new(root.generation)
            .context("zero cascade placement generation")?,
        image,
        view,
        format,
        usage,
        range,
        total_mips: mip_levels,
        total_layers: layers,
        backing_extent: [extent.width, extent.height],
        lease: Arc::new(placed),
    };
    input.validate()?;
    Ok(input)
}

/// Lowered B9E/BA0 are non-arrayed, single-sample float 2D samples.
fn sampled_range(
    depth: u32,
    layers: u32,
    usage: vk::ImageUsageFlags,
    format: vk::Format,
    range: vk::ImageSubresourceRange,
) -> Result<()> {
    ensure!(
        depth == 1
            && layers == 1
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1
            && range.base_array_layer == 0
            && range.level_count > 0
            && crate::native_post::compute::view_comp(format, range.aspect_mask)
                == Some(sv_shader::Comp::Float),
        "expected sampled float 2D cascade view, got depth={depth} layers={layers} {usage:?} {format:?} {range:?}"
    );
    Ok(())
}

// CS131 image_store has no explicit LOD. In particular the chain companions
// at +6278 and +6220 address just their base levels. Sibling mips are separate
// writes with their own layout transitions and output publications.
fn storage_level(
    depth: u32,
    layers: u32,
    usage: vk::ImageUsageFlags,
    format: vk::Format,
    range: vk::ImageSubresourceRange,
    components: vk::ComponentMapping,
) -> Result<vk::ImageSubresourceRange> {
    ensure!(
        [components.r, components.g, components.b, components.a]
            == [vk::ComponentSwizzle::IDENTITY; 4],
        "non-identity cascade storage mapping {components:?}"
    );
    ensure!(
        depth == 1
            && layers == 1
            && usage.contains(vk::ImageUsageFlags::STORAGE)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1
            && range.base_array_layer == 0
            && range.level_count > 0
            && crate::native_post::compute::view_comp(format, range.aspect_mask)
                == Some(sv_shader::Comp::Float),
        "expected writable float 2D cascade mip, got depth={depth} layers={layers} {usage:?} {format:?} {range:?}"
    );
    Ok(range.level_count(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minmax_uses_one_writable_float_level() {
        let mip = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1)
            .base_mip_level(2)
            .level_count(1);
        let storage = vk::ImageUsageFlags::STORAGE;
        let float = vk::Format::R16_SFLOAT;
        let check_storage =
            |d, l, u, f, r| storage_level(d, l, u, f, r, vk::ComponentMapping::default());
        assert_eq!(
            check_storage(1, 1, storage, float, mip)
                .unwrap()
                .base_mip_level,
            2
        );
        assert!(check_storage(1, 1, storage, float, mip.level_count(0)).is_err());
        assert!(check_storage(1, 1, storage, vk::Format::R32_UINT, mip).is_err());
        assert!(check_storage(1, 1, vk::ImageUsageFlags::SAMPLED, float, mip).is_err());
        assert!(check_storage(1, 1, storage, float, mip.base_array_layer(1)).is_err());
        assert!(check_storage(2, 1, storage, float, mip).is_err());
        assert!(
            storage_level(
                1,
                1,
                storage,
                float,
                mip,
                vk::ComponentMapping {
                    r: vk::ComponentSwizzle::B,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn sampled_keeps_the_whole_float_chain() {
        let chain = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1)
            .base_mip_level(0)
            .level_count(3);
        let sampled = vk::ImageUsageFlags::SAMPLED;
        assert!(sampled_range(1, 1, sampled, vk::Format::R16_UNORM, chain).is_ok());
        assert!(sampled_range(1, 1, sampled, vk::Format::R16G16_UNORM, chain.level_count(8)).is_ok());
        assert!(sampled_range(1, 1, sampled, vk::Format::R32_UINT, chain).is_err());
        assert!(
            sampled_range(1, 1, vk::ImageUsageFlags::STORAGE, vk::Format::R16_UNORM, chain)
                .is_err()
        );
        assert!(sampled_range(1, 2, sampled, vk::Format::R16_UNORM, chain).is_err());
        assert!(sampled_range(1, 1, sampled, vk::Format::R16_UNORM, chain.level_count(0)).is_err());
    }

    #[test]
    fn whole_chain_store_only_writes_the_selected_base() {
        for (format, base, levels) in [
            (vk::Format::R16_UNORM, 0, 3),
            (vk::Format::R16G16_UNORM, 0, 8),
            (vk::Format::R16_UNORM, 1, 2),
        ] {
            let chain = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1)
                .base_mip_level(base)
                .level_count(levels);
            let selected = storage_level(
                1,
                1,
                vk::ImageUsageFlags::STORAGE,
                format,
                chain,
                vk::ComponentMapping::default(),
            )
            .unwrap();
            assert_eq!(selected.base_mip_level, base);
            assert_eq!(selected.level_count, 1);
        }
    }
}
