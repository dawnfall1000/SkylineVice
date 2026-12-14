//! Wetupdate uses the 0386EFE2/0386F00E transient roots and the queued
//! 01BC9780 views. Pass 34h lies inside the 00660031 placement interval.
use crate::sched::row252_placement::{
    PlacedHandle, PlacedTransient, PlacedView, TransientKey, ViewRole, find_placed_transient,
    find_placed_view,
};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

const WET: u32 = 0x34;
// The type 17 entry range is 4. Context modes 1 and 2 select 5 then
// 7 in the driver (0249E617). Preflight requires coverage through 7.
const EARLY: u32 = 4;

pub(super) struct WaterView {
    pub(super) image: vk::Image,
    pub(super) view: vk::ImageView,
    pub(super) format: vk::Format,
    pub(super) range: vk::ImageSubresourceRange,
    /// Full backing extent. The selected level is range.base_mip_level.
    pub(super) extent: vk::Extent2D,
    pub(super) generation: u64,
    pub(super) alias: bool,
    pub(super) lease: Lease,
}

fn validate(
    handle: PlacedHandle,
    role: ViewRole,
    mip: Option<u32>,
    view: vk::ImageView,
    format: vk::Format,
    range: vk::ImageSubresourceRange,
) -> Result<(vk::Image, vk::Extent2D)> {
    let required = match role {
        ViewRole::Sampled => vk::ImageUsageFlags::SAMPLED,
        ViewRole::Storage => vk::ImageUsageFlags::STORAGE,
        ViewRole::Attachment => vk::ImageUsageFlags::COLOR_ATTACHMENT,
    };
    let PlacedHandle::Image {
        image,
        format: native,
        extent,
        depth,
        layers,
        mip_levels,
        usage,
    } = handle
    else {
        bail!("water mip backing is a buffer");
    };
    ensure!(
        image != vk::Image::null()
            && view != vk::ImageView::null()
            && native != vk::Format::UNDEFINED
            && native == format
            && extent.width != 0
            && extent.height != 0
            && depth == 1
            && layers == 1
            && usage.contains(required),
        "invalid water {role:?} backing {handle:?} for {view:?} {format:?}"
    );
    ensure!(
        range.level_count != 0
            && range
                .base_mip_level
                .checked_add(range.level_count)
                .is_some_and(|end| end <= mip_levels)
            && mip.is_none_or(|n| range.base_mip_level == n && range.level_count == 1)
            && (range.aspect_mask == vk::ImageAspectFlags::COLOR
                || (role == ViewRole::Sampled
                    && range.aspect_mask == vk::ImageAspectFlags::DEPTH
                    && crate::native_post::compute::view_comp(format, range.aspect_mask)
                        == Some(sv_shader::Comp::Float)))
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "water {role:?} needs a compatible view of {mip_levels} levels, got {range:?}"
    );
    Ok((image, extent))
}

fn same_root(root: &PlacedTransient, owner: &PlacedTransient, pass: u32) -> Result<()> {
    ensure!(
        owner.key == root.key
            && owner.slot == root.slot
            && owner.generation == root.generation
            && owner.descriptor == root.descriptor
            && owner.handle == root.handle
            && (owner.first_pass..=owner.last_pass).contains(&pass),
        "water mip view has stale placement {owner:?}, expected {root:?}"
    );
    Ok(())
}

// The whole-chain storage alias selected by wetupdate authorizes a
// write to its base level. Resolve the matching single-level view from
// the same owner's per-mip table. Never bind a multi-level UAV to Vulkan.
pub(super) fn wet_output(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    image: usize,
    backing: usize,
    record: usize,
    wrapper: usize,
) -> Result<WaterView> {
    let alias = resolve(image, backing, record, ViewRole::Storage, None, WET)?;
    if alias.range.level_count == 1 {
        ensure!(
            alias.range.base_mip_level == 0,
            "wetupdate alias misses mip zero"
        );
        return Ok(alias);
    }
    ensure!(
        alias.range.base_mip_level == 0,
        "wetupdate alias misses mip zero"
    );
    let table = m.u64_at(wrapper.checked_add(0x48).context("water UAV table")?)? as usize;
    let base = acquire(
        image,
        backing,
        m.u64_at(table)? as usize,
        ViewRole::Storage,
        0,
    )?;
    ensure!(
        alias.image == base.image
            && alias.generation == base.generation
            && alias.format == base.format,
        "wetupdate mip zero differs from storage alias"
    );
    Ok(base)
}

pub(super) fn acquire(
    image: usize,
    backing: usize,
    record: usize,
    role: ViewRole,
    mip: u32,
) -> Result<WaterView> {
    resolve(image, backing, record, role, Some(mip), WET)
}

pub(super) fn disturbance_target(image: usize, backing: usize, record: usize) -> Result<WaterView> {
    resolve(image, backing, record, ViewRole::Attachment, Some(0), EARLY)
}

pub(super) fn early_output(
    image: usize,
    backing: usize,
    writer: usize,
    format: vk::Format,
    extent: vk::Extent2D,
) -> Result<WaterView> {
    let dst = resolve(image, backing, writer, ViewRole::Storage, Some(0), EARLY)?;
    ensure!(
        dst.format == format && dst.extent == extent,
        "ocean transform expected {format:?} {extent:?}, got {:?} {:?}",
        dst.format,
        dst.extent
    );
    Ok(dst)
}

// CS726 and CS727 write a single-level transform, sampled by the next
// dispatch. The root wrapper isn't a deferred SRV. Its matching queued UAV
// proves the image and range, but has STORAGE-only VkImageViewUsage.
pub(super) fn transform(
    image: usize,
    backing: usize,
    writer: usize,
    format: vk::Format,
    extent: vk::Extent2D,
) -> Result<(WaterView, WaterView)> {
    let dst = early_output(image, backing, writer, format, extent)?;
    let sampled = crate::vk_device::with_startup_device(|_, _, device| {
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
        let info = vk::ImageViewCreateInfo::default()
            .image(dst.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(dst.range)
            .push_next(&mut usage);
        // SAFETY: resolve verified a live single-layer 2D placement with
        // sampled usage. The owning lease drops the new view before the image.
        Ok(crate::vk_targets::OwnedImageView {
            device: device.clone(),
            view: unsafe { device.create_image_view(&info, None) }?,
        })
    })?;
    let src = WaterView {
        image: dst.image,
        view: sampled.view,
        format,
        range: dst.range,
        extent,
        generation: dst.generation,
        alias: dst.alias,
        lease: Arc::new((sampled, dst.lease.clone())),
    };
    Ok((dst, src))
}

pub(super) fn levels(image: usize, backing: usize, output: &WaterView) -> Result<u32> {
    let key = TransientKey::Guest { backing };
    let root = find_placed_transient(image as *const u8, key)?.context("missing wet output")?;
    ensure!(
        root.key == key
            && root.generation == output.generation
            && root.descriptor.generation == root.generation
            && (root.first_pass..=root.last_pass).contains(&WET),
        "wet output generation changed"
    );
    match root.handle {
        PlacedHandle::Image {
            image,
            format,
            mip_levels,
            ..
        } if image == output.image && format == output.format => Ok(mip_levels),
        _ => bail!("wet backing no longer names output"),
    }
}

pub(super) fn resolve(
    image: usize,
    backing: usize,
    record: usize,
    role: ViewRole,
    mip: Option<u32>,
    pass: u32,
) -> Result<WaterView> {
    resolve_plane(image, backing, record, role, mip, pass).map(|p| p.0)
}

pub(crate) fn placed_binding(image: usize, backing: usize, record: usize, role: ViewRole, pass: u32)
    -> Result<crate::startup_reader_chokes::NativeBinding>
{
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    let (plane, handle) = resolve_plane(image, backing, record, role, None, pass)?;
    let PlacedHandle::Image { depth, layers, mip_levels, usage, .. } = handle else {
        bail!("expected a placed 2D image")
    };
    Ok(NativeBinding::Image {
        owner: "row252 placed plane",
        role: ImageRole::Sampled,
        image: plane.image,
        view: plane.view,
        format: plane.format,
        extent: vk::Extent3D { width: plane.extent.width, height: plane.extent.height, depth },
        usage,
        range: plane.range,
        dimensions: (mip_levels, layers),
        clear: None,
        lease: plane.lease,
    })
}

fn resolve_plane(
    image: usize,
    backing: usize,
    record: usize,
    role: ViewRole,
    mip: Option<u32>,
    pass: u32,
) -> Result<(WaterView, PlacedHandle)> {
    ensure!(
        image != 0 && backing != 0 && record != 0,
        "missing water placement identity"
    );
    let title = image as *const u8;
    let key = TransientKey::Guest { backing };
    let root = find_placed_transient(title, key)?
        .with_context(|| format!("unplaced water backing {backing:#x}"))?;
    ensure!(
        root.key == key
            && root.descriptor.generation == root.generation
            && (root.first_pass..=root.last_pass).contains(&pass),
        "water backing {root:?} unavailable for pass {pass:#x}"
    );
    if pass == EARLY {
        ensure!(
            root.last_pass >= 7,
            "ocean transform expires before range 7"
        );
        ensure!(
            matches!(root.handle, PlacedHandle::Image { mip_levels: 1, usage, .. }
            if usage.contains(vk::ImageUsageFlags::SAMPLED)),
            "ocean transform needs a single sampled mip"
        );
    }
    let mut guest = [0; 8];
    let link = record
        .checked_add(8)
        .context("water view backing address overflow")?;
    ensure!(
        sv_core::startup_title_memory::copy_title_span(link, &mut guest)
            && u64::from_le_bytes(guest) as usize == backing,
        "water record {record:#x} does not name backing {backing:#x}"
    );
    // A one-deep volume and a 2D image can both have depth=layers=1.
    let mut kind = [0; 1];
    let kind_at = backing
        .checked_add(0x3E)
        .context("water backing kind address overflow")?;
    ensure!(
        sv_core::startup_title_memory::copy_title_span(kind_at, &mut kind) && kind[0] == 1,
        "water backing {backing:#x} is not a 2D texture"
    );

    // A late F10 publication supersedes the queued view for the same record.
    let late = if role == ViewRole::Storage {
        crate::startup_prim_textureview_late::acquire(image, record)?
    } else {
        None
    };
    let (view, format, range, view_lease): (_, _, _, Lease) = if let Some((native, owner)) = late {
        same_root(&root, &owner, pass)?;
        ensure!(
            matches!(root.handle, PlacedHandle::Image { image, .. } if image == native.image),
            "late water view {record:#x} belongs to another image"
        );
        (native.view, native.format, native.range, native)
    } else {
        let placed = find_placed_view(title, record)
            .with_context(|| format!("unplaced water {role:?} record {record:#x}"))?;
        same_root(&root, &placed.backing, pass)?;
        ensure!(
            placed.view_record == record
                && placed.role == role
                && placed.descriptor.generation == root.generation,
            "wrong water {role:?} publication for {record:#x}: {placed:?}"
        );
        let PlacedView::Image {
            view,
            format,
            range,
            ..
        } = placed.view
        else {
            bail!("water {role:?} record {record:#x} is not a single image view");
        };
        (view, format, range, Arc::new(placed))
    };
    let (image, extent) = validate(root.handle, role, mip, view, format, range)?;
    let handle = root.handle;
    Ok((WaterView {
        image,
        view,
        format,
        range,
        extent,
        generation: root.generation,
        alias: root.must_discard(),
        lease: Arc::new((view_lease, root)),
    }, handle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn water_depth_plane_is_sampled_only() -> Result<()> {
        let handle = PlacedHandle::Image {
            image: vk::Image::from_raw(1),
            format: vk::Format::D32_SFLOAT,
            extent: vk::Extent2D {
                width: 128,
                height: 64,
            },
            depth: 1,
            layers: 1,
            mip_levels: 1,
            usage: vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::COLOR_ATTACHMENT,
        };
        let view = vk::ImageView::from_raw(2);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::DEPTH)
            .layer_count(1)
            .level_count(1);
        let check = |role, range| validate(handle, role, None, view, vk::Format::D32_SFLOAT, range);
        check(ViewRole::Sampled, range)?;
        assert!(check(ViewRole::Storage, range).is_err());
        assert!(check(ViewRole::Attachment, range).is_err());
        assert!(
            check(
                ViewRole::Sampled,
                range.aspect_mask(vk::ImageAspectFlags::STENCIL)
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn water_view_matches_exact_usage_and_single_color_mip() -> Result<()> {
        let image = vk::Image::from_raw(1);
        let view = vk::ImageView::from_raw(2);
        let format = vk::Format::R16_SFLOAT;
        let extent = vk::Extent2D {
            width: 512,
            height: 256,
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(2)
            .level_count(1)
            .layer_count(1);
        let handle = |usage, depth, layers| PlacedHandle::Image {
            image,
            format,
            extent,
            depth,
            layers,
            mip_levels: 3,
            usage,
        };
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage = vk::ImageUsageFlags::STORAGE;
        for (role, usage, wrong) in [
            (ViewRole::Sampled, sampled, storage),
            (ViewRole::Storage, storage, sampled),
        ] {
            let root = handle(usage, 1, 1);
            let chain = range.base_mip_level(0).level_count(3);
            validate(root, role, None, view, format, chain)?;
            assert!(validate(root, role, Some(0), view, format, chain).is_err());
            assert!(validate(root, role, None, view, format, chain.level_count(4)).is_err());
            assert_eq!(
                validate(root, role, Some(2), view, format, range)?,
                (image, extent)
            );
            for bad in [
                handle(wrong, 1, 1),
                handle(usage, 2, 1),
                handle(usage, 1, 2),
            ] {
                assert!(validate(bad, role, Some(2), view, format, range).is_err());
            }
            for bad in [
                range.base_mip_level(1),
                range.level_count(2),
                range.base_array_layer(1),
                range.layer_count(2),
                range.aspect_mask(vk::ImageAspectFlags::DEPTH),
            ] {
                assert!(validate(root, role, Some(2), view, format, bad).is_err());
            }
            assert!(validate(root, role, Some(3), view, format, range.base_mip_level(3)).is_err());
            assert!(validate(root, role, Some(2), vk::ImageView::null(), format, range).is_err());
            assert!(validate(root, role, Some(2), view, vk::Format::R32_SFLOAT, range).is_err());
            assert!(validate(root, ViewRole::Attachment, Some(2), view, format, range).is_err());
        }
        Ok(())
    }
}
