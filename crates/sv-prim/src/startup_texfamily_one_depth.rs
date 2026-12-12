//! 01BC42AE supplies 3F800000 to the 01BC4645 scalar constructor. Its
//! 01BC4671 publication is an R32 color image. A comparison read needs the
//! same 1.0 value in a depth plane, while ordinary reads keep the color view.
use super::*;
use crate::startup_default_cells::{DefaultKind, resolve_default};
use crate::startup_reader_chokes::{FreshTarget, ImageRole, NativeBinding, register_fresh_target};

pub(super) struct Cached {
    generation: u64,
    binding: NativeBinding,
}

const DEPTH: Desc = Desc {
    w: 1, h: 1, cnt: 1, kind: 1, fmt: 0x28, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 2,
};
const CLEAR: [f32; 4] = [1.0, 0.0, 0.0, 0.0];
const EXTENT: vk::Extent3D = vk::Extent3D { width: 1, height: 1, depth: 1 };

fn live_source(image: usize, expected: Option<(usize, usize)>) -> Result<Option<OwnedSampledView>> {
    let Some(default) = resolve_default(image, DefaultKind::OneScalar2d) else {
        return Ok(None);
    };
    ensure!(expected.is_none_or(|pair| pair == (default.backing, default.record)),
        "OneScalar2d backing or record mismatch");
    // This checks the sampled role, backing generation and view/image ownership
    // under one bank lock. Release that lock before any Vulkan allocation.
    let sampled = acquire_sampled_view(image, default.record, Some(default.backing))?;
    let source = sampled.image();
    ensure!(default.view == sampled.view()
        && Arc::ptr_eq(&default.image, source), "OneScalar2d publication changed");
    ensure!(default.format == vk::Format::R32_SFLOAT && sampled.format() == default.format
        && source.format == default.format && source.image != vk::Image::null()
        && sampled.view_type() == vk::ImageViewType::TYPE_2D
        && source.extent == EXTENT
        && (source.mips, source.layers) == (1, 1),
        "OneScalar2d requires a single 1x1 R32_SFLOAT view");
    Ok(Some(sampled))
}

/// Mesh reads occur after the first-init drain. Only lease the generation
/// prepared at startup, where the clear could still be queued.
pub fn default_one_depth(image: usize, backing: usize, record: usize) -> Result<NativeBinding> {
    ensure!(image != 0 && backing != 0 && record != 0, "missing OneScalar2d identity");
    let sampled = live_source(image, Some((backing, record)))?.context("OneScalar2d is not published")?;
    let cached = sampled.image().one_depth.lock().ok().context("OneScalar2d depth cache poisoned")?;
    let depth = cached.as_ref().filter(|depth| depth.generation == sampled.backing_generation())
        .context("OneScalar2d depth generation was not prepared at startup")?;
    Ok(depth.binding.clone())
}

/// Run at the end of startup default publication, before the first frame's
/// pending-target drain. Absent or stock cells have no native work here.
pub fn prepare_default_one_depth(image: usize) -> Result<()> {
    let Some(sampled) = live_source(image, None)? else { return Ok(()) };
    let source = sampled.image();
    let generation = sampled.backing_generation();
    let mut cached = source.one_depth.lock().ok().context("OneScalar2d depth cache poisoned")?;
    if cached.as_ref().is_some_and(|depth| depth.generation == generation) {
        return Ok(());
    }

    let depth = Arc::new(make_image(&DEPTH, false, None)?.context("OneScalar2d D32 unsupported")?);
    ensure!(depth.dev.handle() == source.dev.handle() && depth.depth
        && depth.format == vk::Format::D32_SFLOAT && depth.extent == source.extent
        && depth.usage.contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST),
        "OneScalar2d needs a sampleable, clearable D32 image on the source device");
    let (view, range) = make_view(&depth, sampled.range, Role::Sampled, None)?
        .context("OneScalar2d D32 sampled view unsupported")?;
    let target = FreshTarget {
        owner: "texfamily", image_base: image, image: depth.image, image_type: vk::ImageType::TYPE_2D,
        format: depth.format, extent: depth.extent, usage: depth.usage, clear: Some(CLEAR),
        range: vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::DEPTH,
            base_mip_level: range.first_mip, level_count: range.mips,
            base_array_layer: range.first_layer, layer_count: range.layers,
        },
    };
    let dimensions = (depth.mips, depth.layers);
    let lease: crate::startup_reader_chokes::Lease = depth;
    register_fresh_target(target, &lease)?;
    let binding = NativeBinding::Image {
        owner: target.owner, role: ImageRole::Sampled, image: target.image, view,
        format: target.format, extent: target.extent, usage: target.usage,
        dimensions, range: target.range, clear: target.clear, lease,
    };
    *cached = Some(Box::new(Cached { generation, binding }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_chokes::{InitClear, init_clear_value};

    #[test]
    fn default_one_depth_matches_the_scalar_seed_and_depth_recipe() -> Result<()> {
        assert!(is_depth_class(&DEPTH));
        assert_eq!(depth_vk(DEPTH.fmt), Some(vk::Format::D32_SFLOAT));
        assert_eq!((DEPTH.w, DEPTH.h, DEPTH.cnt, DEPTH.mips, DEPTH.samples), (1, 1, 1, 1, 0));
        assert_eq!(vk_view_type(view_type_kind(&DEPTH, 0).0), Some(vk::ImageViewType::TYPE_2D));
        assert_eq!(init_clear_value(vk::Format::D32_SFLOAT, Some(CLEAR))?,
            InitClear::DepthStencil { depth: f32::from_bits(0x3f80_0000), stencil: 0 });
        prepare_default_one_depth(0)?;
        assert!(default_one_depth(0, 0, 0).is_err());
        Ok(())
    }

    #[cfg(feature = "fixture-support")]
    #[test]
    fn default_one_depth_follows_only_the_live_color_generation() -> Result<()> {
        use crate::startup_default_cells::BACKING_INLINE_VIEW;
        use crate::startup_reader_chokes::{pending_count, purge_first_init};
        let _serial = crate::test_device::serial();
        crate::test_device::register();
        let mut guest = [0usize; 32];
        let backing = guest.as_mut_ptr() as usize;
        let record = backing + 0x60;
        guest[BACKING_INLINE_VIEW / size_of::<usize>()] = record;
        let cell = std::cell::Cell::new(0usize);
        let image = (cell.as_ptr() as usize).wrapping_sub(PE + DefaultKind::OneScalar2d.cell());
        let publish = |generation, desc: Desc| -> Result<_> {
            let source = Arc::new(make_image(&desc, false, None)?.context("fixture color image")?);
            let (view, range) = make_view(&source, standalone_color_range(), Role::Sampled, None)?
                .context("fixture sampled view")?;
            let root = NativeBacking { image: source.clone(), desc, generation, clear: [0.0; 4] };
            let sampled = Record::new(Role::Sampled, backing, view, source.format, source.clone(), range,
                (0, heap::SlotOwner { record, index: 0, id: generation, generation, body: false }));
            with_bank(image, |b| {
                b.backings.insert(backing, Arc::new(root));
                b.records.insert(record, sampled);
            });
            Ok(source)
        };
        let lookup = || default_one_depth(image, backing, record);
        let color = Desc { fmt: 0x29, f13: 0, ..DEPTH };
        let source = publish(1, color)?;
        assert!(lookup().is_err()); // published view, empty OneScalar2d cell
        prepare_default_one_depth(image)?;
        assert_eq!(pending_count(image), 0);
        cell.set(backing);
        assert!(default_one_depth(image, backing + 8, record).is_err());
        assert!(default_one_depth(image, backing, record + 8).is_err());
        assert!(lookup().is_err()); // a draw cannot allocate or queue a late clear
        assert!(source.one_depth.lock().unwrap().is_none());
        prepare_default_one_depth(image)?;
        prepare_default_one_depth(image)?;
        assert_eq!(pending_count(image), 1);
        let NativeBinding::Image { image: first, view, role, range, format, usage, clear, lease, .. } = lookup()?
            else { panic!("missing depth image") };
        assert_ne!(first, source.image);
        assert_eq!(role, ImageRole::Sampled);
        assert_eq!(format, vk::Format::D32_SFLOAT);
        assert!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!((range.base_mip_level, range.level_count, range.base_array_layer, range.layer_count), (0, 1, 0, 1));
        assert_eq!(clear, Some(CLEAR));
        assert_eq!(purge_first_init(image, first), 1);
        prepare_default_one_depth(image)?;
        assert_eq!(pending_count(image), 0); // repeated preparation after drain cannot clear again
        assert!(matches!(lookup()?, NativeBinding::Image { image, view: again, .. }
            if image == first && again == view));
        assert_eq!(source.format, vk::Format::R32_SFLOAT);
        assert!(Arc::ptr_eq(&source, acquire_sampled_view(image, record, Some(backing))?.image()));
        with_bank(image, |b| b.records.get_mut(&record).unwrap().generation += 1);
        assert!(lookup().is_err()); // a cached depth view cannot authorize a stale generation
        assert!(prepare_default_one_depth(image).is_err());
        let depth = Arc::downgrade(&lease);
        drop(source);
        publish(2, Desc { fmt: 0x1c, ..color })?;
        assert!(prepare_default_one_depth(image).is_err());
        assert!(lookup().is_err());
        publish(3, Desc { w: 2, ..color })?;
        assert!(prepare_default_one_depth(image).is_err());
        assert!(lookup().is_err());
        publish(4, color)?;
        assert!(lookup().is_err());
        assert_eq!(pending_count(image), 0);
        prepare_default_one_depth(image)?;
        let NativeBinding::Image { image: next, .. } = lookup()? else { panic!("missing replacement") };
        assert_ne!(next, first);
        assert_eq!(purge_first_init(image, next), 1);
        retire_all(image);
        assert!(lookup().is_err());
        assert_eq!(pending_count(image), 0);
        assert!(depth.upgrade().is_some());
        drop(lease);
        assert!(depth.upgrade().is_none());
        Ok(())
    }
}
