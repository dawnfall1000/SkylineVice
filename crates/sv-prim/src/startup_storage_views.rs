//! Identity-swizzle views for storage-image descriptor writes (AA2).
//!
//! A `STORAGE_IMAGE` (or `INPUT_ATTACHMENT`) descriptor must name a view created with the
//! identity component mapping (VUID-VkWriteDescriptorSet-descriptorType-00336). The texfamily
//! owner creates its sampled views with the engine format's lane route as a component mapping,
//! and the same `NativeBinding::Image` can reach a shader slot reflected as a storage image
//! (first seen: `volume_atlas_utils CS 2882`, texfamily R16G16B16A16_SFLOAT with B,G,R,A).
//!
//! The owner registers every non-identity view it creates ([`register_swizzled`]). The shared
//! descriptor-write paths resolve the view they write through [`descriptor_image_view`]: a
//! storage write of a registered swizzled view gets an identity view of the same image, format,
//! view type and subresource range. That view is created once, cached by that key and destroyed
//! by the owning image's release ([`release_image`], called from the owner's drop after its
//! last lease retired), so it lives exactly as long as the owner lease the binding already
//! carries. The sampled view itself is never altered or replaced for sampled writes.

use anyhow::{Context, Result};
use ash::vk::Handle;
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::Mutex;

/// Create parameters of a swizzled view, minus the swizzle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewKey {
    pub image: vk::Image,
    pub format: vk::Format,
    pub view_type: vk::ImageViewType,
    pub range: RangeKey,
}

/// `vk::ImageSubresourceRange` as a hashable key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RangeKey {
    pub aspect: u32,
    pub base_mip: u32,
    pub mips: u32,
    pub base_layer: u32,
    pub layers: u32,
}

impl From<vk::ImageSubresourceRange> for RangeKey {
    fn from(r: vk::ImageSubresourceRange) -> Self {
        Self {
            aspect: r.aspect_mask.as_raw(),
            base_mip: r.base_mip_level,
            mips: r.level_count,
            base_layer: r.base_array_layer,
            layers: r.layer_count,
        }
    }
}

impl RangeKey {
    pub fn range(self) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::from_raw(self.aspect),
            base_mip_level: self.base_mip,
            level_count: self.mips,
            base_array_layer: self.base_layer,
            layer_count: self.layers,
        }
    }
}

/// `true` for descriptor types whose image view must carry the identity swizzle.
pub fn requires_identity(ty: vk::DescriptorType) -> bool {
    matches!(ty, vk::DescriptorType::STORAGE_IMAGE | vk::DescriptorType::INPUT_ATTACHMENT)
}

/// Swizzled views (by raw handle) and their identity counterparts (by create key).
#[derive(Default)]
pub struct Registry {
    swizzled: HashMap<u64, ViewKey>,
    identity: HashMap<ViewKey, vk::ImageView>,
}

impl Registry {
    pub fn register(&mut self, view: vk::ImageView, key: ViewKey) {
        self.swizzled.insert(view.as_raw(), key);
    }

    /// The view a descriptor of type `ty` must write for `view`. `create` makes the identity
    /// view for a key that has none cached yet; it is called at most once per key.
    pub fn select(
        &mut self,
        ty: vk::DescriptorType,
        view: vk::ImageView,
        create: impl FnOnce(&ViewKey) -> Result<vk::ImageView>,
    ) -> Result<vk::ImageView> {
        if !requires_identity(ty) {
            return Ok(view);
        }
        let Some(key) = self.swizzled.get(&view.as_raw()).copied() else { return Ok(view) };
        if let Some(&identity) = self.identity.get(&key) {
            return Ok(identity);
        }
        let identity = create(&key)?;
        self.identity.insert(key, identity);
        Ok(identity)
    }

    /// Forget every entry of `image`; returns the identity views the caller must destroy.
    pub fn release(&mut self, image: vk::Image) -> Vec<vk::ImageView> {
        self.swizzled.retain(|_, key| key.image != image);
        let mut views = Vec::new();
        self.identity.retain(|key, view| {
            if key.image == image {
                views.push(*view);
                false
            } else {
                true
            }
        });
        views
    }
}

struct Shared {
    registry: Registry,
    devices: HashMap<u64, Device>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn with_shared<R>(f: impl FnOnce(&mut Shared) -> R) -> Result<R> {
    let mut guard = SHARED.lock().ok().context("storage view registry lock poisoned")?;
    let shared = guard.get_or_insert_with(|| Shared { registry: Registry::default(), devices: HashMap::new() });
    Ok(f(shared))
}

/// Owner side: `view` was created on `dev` with a non-identity component mapping.
pub fn register_swizzled(dev: &Device, view: vk::ImageView, key: ViewKey) {
    let _ = with_shared(|s| {
        s.devices.entry(key.image.as_raw()).or_insert_with(|| dev.clone());
        s.registry.register(view, key);
    });
}

/// Owner side, before `image` is destroyed (after its last lease retired): destroy the
/// identity views created for it and forget its swizzled views.
pub fn release_image(image: vk::Image) {
    let Ok((dev, views)) = with_shared(|s| (s.devices.remove(&image.as_raw()), s.registry.release(image))) else {
        return;
    };
    if let Some(dev) = dev {
        for view in views {
            unsafe { dev.destroy_image_view(view, None) };
        }
    }
}

/// Shared descriptor-write paths: the image view to write for a descriptor of type `ty`.
/// Identical to `view` unless `ty` requires the identity swizzle and `view` is a registered
/// swizzled view; then the cached identity view of the same image, format, type and range.
pub fn descriptor_image_view(ty: vk::DescriptorType, view: vk::ImageView) -> Result<vk::ImageView> {
    if !requires_identity(ty) {
        return Ok(view);
    }
    with_shared(|s| {
        let devices = &s.devices;
        s.registry.select(ty, view, |key| {
            let dev = devices.get(&key.image.as_raw()).context("swizzled view without its device")?;
            let identity = unsafe {
                dev.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(key.image)
                        .view_type(key.view_type)
                        .format(key.format)
                        .components(vk::ComponentMapping::default())
                        .subresource_range(key.range.range()),
                    None,
                )?
            };
            sv_core::startup_guard_log::observe_once("storage identity view", key.image.as_raw(), || {
                format!(
                    "storage descriptor of swizzled view {:#x}: identity view {:#x} of image {:#x} {:?} {:?} {:?}",
                    view.as_raw(), identity.as_raw(), key.image.as_raw(), key.format, key.view_type, key.range
                )
            });
            Ok(identity)
        })
    })?
    .with_context(|| format!("identity view for storage descriptor of view {:#x}", view.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(image: u64, base_mip: u32) -> ViewKey {
        ViewKey {
            image: vk::Image::from_raw(image),
            format: vk::Format::R16G16B16A16_SFLOAT,
            view_type: vk::ImageViewType::TYPE_3D,
            range: RangeKey { aspect: vk::ImageAspectFlags::COLOR.as_raw(), base_mip, mips: 1, base_layer: 0, layers: 1 },
        }
    }

    fn v(raw: u64) -> vk::ImageView {
        vk::ImageView::from_raw(raw)
    }

    #[test]
    fn storage_write_of_swizzled_view_selects_cached_identity_view() {
        let mut r = Registry::default();
        r.register(v(0x10), key(0x1, 0));
        let mut made = Vec::new();
        let first = r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), |k| {
            made.push(*k);
            Ok(v(0x99))
        });
        assert_eq!(first.unwrap(), v(0x99));
        let again = r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), |_| panic!("cached"));
        assert_eq!(again.unwrap(), v(0x99));
        assert_eq!(made, vec![key(0x1, 0)]);
        // A second swizzled view with the same create key shares the identity view.
        r.register(v(0x11), key(0x1, 0));
        assert_eq!(r.select(vk::DescriptorType::INPUT_ATTACHMENT, v(0x11), |_| panic!("cached")).unwrap(), v(0x99));
    }

    #[test]
    fn sampled_and_unregistered_views_are_unchanged() {
        let mut r = Registry::default();
        r.register(v(0x10), key(0x1, 0));
        for ty in [vk::DescriptorType::SAMPLED_IMAGE, vk::DescriptorType::COMBINED_IMAGE_SAMPLER] {
            assert_eq!(r.select(ty, v(0x10), |_| panic!("sampled")).unwrap(), v(0x10));
        }
        assert_eq!(r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x20), |_| panic!("identity")).unwrap(), v(0x20));
    }

    #[test]
    fn distinct_ranges_get_distinct_views_and_release_returns_them() {
        let mut r = Registry::default();
        r.register(v(0x10), key(0x1, 0));
        r.register(v(0x11), key(0x1, 1));
        r.register(v(0x12), key(0x2, 0));
        let mut next = 0x90;
        let mut make = |_: &ViewKey| {
            next += 1;
            Ok(v(next))
        };
        let a = r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), &mut make).unwrap();
        let b = r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x11), &mut make).unwrap();
        let c = r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x12), &mut make).unwrap();
        assert!(a != b && b != c && a != c);
        let mut released = r.release(vk::Image::from_raw(0x1));
        released.sort_by_key(|h| h.as_raw());
        assert_eq!(released, vec![a, b]);
        // The released image's views are no longer substituted; the other image keeps its view.
        assert_eq!(r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), |_| panic!("released")).unwrap(), v(0x10));
        assert_eq!(r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x12), |_| panic!("cached")).unwrap(), c);
    }

    #[test]
    fn create_failure_is_not_cached() {
        let mut r = Registry::default();
        r.register(v(0x10), key(0x1, 0));
        assert!(r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), |_| anyhow::bail!("no view")).is_err());
        assert_eq!(r.select(vk::DescriptorType::STORAGE_IMAGE, v(0x10), |_| Ok(v(0x99))).unwrap(), v(0x99));
    }
}
