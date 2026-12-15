//! 0394F3D9..0394F41C publishes the keyed D16 wrapper at 0BF69CC0.
//! 065131D6..06513253 uses its depth attachment without color targets.
use super::{KeyedImageInfo, TEXTURES};
use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use anyhow::{Context, Result, ensure};
use ash::vk;

const KEY: u32 = 0x0043_0040;
const SCENE_KEY: u32 = 0x0084_0040;

/// D16 water depth attachment at 0BF69CC0.
pub fn water_depth_attachment(
    title: usize,
    backing: usize,
    wrapper: usize,
) -> Result<Option<(NativeBinding, KeyedImageInfo)>> {
    depth_attachment(title, backing, wrapper, (KEY, vk::Format::D16_UNORM))
}

/// 0386D77C creates the D32 scene target (format 0x28) at 0BF63DB8.
/// 06512A0B prepares this attachment separately from the D16 water depth.
pub fn water_scene_depth_attachment(
    title: usize,
    backing: usize,
    wrapper: usize,
) -> Result<Option<(NativeBinding, KeyedImageInfo)>> {
    depth_attachment(title, backing, wrapper, (SCENE_KEY, vk::Format::D32_SFLOAT))
}

// The caller reads the backing from wrapper+8. Resolve the attachment
// and check the sampled publication under one lock so wrapper recycling
// cannot combine an old attachment with a newer sampled generation.
fn depth_attachment(
    title: usize,
    backing: usize,
    wrapper: usize,
    recipe: (u32, vk::Format),
) -> Result<Option<(NativeBinding, KeyedImageInfo)>> {
    if title == 0 || backing == 0 || wrapper == 0 {
        return Ok(None);
    }
    let owned = TEXTURES
        .lock()
        .ok()
        .context("keyed texture registry poisoned")?;
    let Some(g) = owned.get(&(title, backing)) else {
        return Ok(None);
    };
    let info = g.info;
    if g.wrapper != Some(wrapper)
        || (info.key, info.format) != recipe
        || info.sampled_aspect != vk::ImageAspectFlags::DEPTH
        || !info
            .usage
            .contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED)
        || info.layers != 1
        || info.mips != 1
        || info.extent.depth != 1
        || info.extent.width == 0
        || info.extent.height == 0
    {
        return Ok(None);
    }
    let identity = || {
        format!(
            "water depth wrapper={wrapper:#x} backing={backing:#x} generation={}",
            g.generation
        )
    };
    ensure!(g.image != vk::Image::null(), "{} missing image", identity());
    ensure!(
        g.sampled.is_some_and(|v| v != vk::ImageView::null()),
        "{} missing sampled view",
        identity()
    );
    let view = g
        .attachment
        .filter(|v| *v != vk::ImageView::null())
        .with_context(|| format!("{} missing depth attachment", identity()))?;
    let lease = g
        .lease
        .upgrade()
        .with_context(|| format!("{} expired", identity()))?;
    Ok(Some((
        NativeBinding::Image {
            owner: "keyedtarget",
            role: ImageRole::Depth,
            image: g.image,
            view,
            format: info.format,
            extent: info.extent,
            usage: info.usage,
            dimensions: (info.mips, info.layers),
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH)
                .level_count(1)
                .layer_count(1),
            clear: None,
            lease,
        },
        info,
    )))
}

#[cfg(test)]
mod tests {
    use super::super::Generation;
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn generation(wrapper: usize, lease: &Arc<dyn Send + Sync>) -> Generation {
        Generation {
            creation: None,
            wrapper: Some(wrapper),
            image: vk::Image::from_raw(1),
            sampled: Some(vk::ImageView::from_raw(2)),
            attachment: Some(vk::ImageView::from_raw(3)),
            lease: Arc::downgrade(lease),
            generation: 1,
            caller: 0,
            info: KeyedImageInfo {
                caller: 0,
                key: KEY,
                format: vk::Format::D16_UNORM,
                sampled_aspect: vk::ImageAspectFlags::DEPTH,
                sampled_swizzle: Default::default(),
                usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                extent: vk::Extent3D {
                    width: 512,
                    height: 256,
                    depth: 1,
                },
                layers: 1,
                mips: 1,
                reinterpret_formats: [vk::Format::UNDEFINED; 3],
            },
        }
    }

    #[test]
    fn water_depth_uses_attachment_and_retains_generation() -> Result<()> {
        let (title, backing, wrapper) = (0xfec1_1000, 0xfec1_2000, 0xfec1_3000);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let key = (title, backing);
        TEXTURES
            .lock()
            .unwrap()
            .insert(key, generation(wrapper, &lease));
        let lookup = || water_depth_attachment(title, backing, wrapper);
        assert!(water_depth_attachment(title, backing, wrapper + 8)?.is_none());
        let Some((
            NativeBinding::Image {
                role: ImageRole::Depth,
                view,
                image,
                range,
                dimensions,
                lease: retained,
                ..
            },
            info,
        )) = lookup()?
        else {
            panic!("missing water depth attachment")
        };
        assert_eq!(view, vk::ImageView::from_raw(3));
        assert_eq!(image, vk::Image::from_raw(1));
        assert_eq!(info.key, KEY);
        assert_eq!(dimensions, (1, 1));
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!((range.base_mip_level, range.level_count), (0, 1));
        assert_eq!((range.base_array_layer, range.layer_count), (0, 1));
        assert!(Arc::ptr_eq(&lease, &retained));
        TEXTURES.lock().unwrap().remove(&key);
        drop(lease);
        assert!(lookup()?.is_none());
        assert!(weak.upgrade().is_some());
        drop(retained);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn water_scene_depth_requires_its_own_key_and_format() -> Result<()> {
        let (title, backing, wrapper) = (0xfec3_1000, 0xfec3_2000, 0xfec3_3000);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        for (key, format, d16, scene) in [
            (0x0043_0040, vk::Format::D16_UNORM, true, false),
            (0x0043_0040, vk::Format::D32_SFLOAT, false, false),
            (0x0084_0040, vk::Format::D16_UNORM, false, false),
            (0x0084_0040, vk::Format::D32_SFLOAT, false, true),
        ] {
            let mut g = generation(wrapper, &lease);
            g.info.key = key;
            g.info.format = format;
            TEXTURES.lock().unwrap().insert((title, backing), g);
            assert_eq!(
                water_depth_attachment(title, backing, wrapper)?.is_some(),
                d16
            );
            let selected = water_scene_depth_attachment(title, backing, wrapper)?;
            assert_eq!(selected.is_some(), scene);
            if let Some((binding, info)) = selected {
                assert_eq!((info.key, info.format), (key, format));
                assert!(matches!(
                    binding,
                    NativeBinding::Image {
                        role: ImageRole::Depth,
                        format: vk::Format::D32_SFLOAT,
                        dimensions: (1, 1),
                        ..
                    }
                ));
            }
        }
        TEXTURES.lock().unwrap().remove(&(title, backing));
        Ok(())
    }

    #[test]
    fn water_depth_rejects_wrong_recipe_missing_views_and_expired_owner() -> Result<()> {
        let (title, backing, wrapper) = (0xfec2_1000, 0xfec2_2000, 0xfec2_3000);
        let lease: Arc<dyn Send + Sync> = Arc::new(());
        let key = (title, backing);
        let lookup = || water_depth_attachment(title, backing, wrapper);
        let install = |g| {
            TEXTURES.lock().unwrap().insert(key, g);
        };
        let wrong: [fn(&mut Generation); 8] = [
            |g| g.wrapper = None,
            |g| g.info.key ^= 1,
            |g| g.info.format = vk::Format::D32_SFLOAT,
            |g| g.info.sampled_aspect = vk::ImageAspectFlags::COLOR,
            |g| g.info.usage = vk::ImageUsageFlags::SAMPLED,
            |g| g.info.usage = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            |g| g.info.layers = 2,
            |g| g.info.mips = 2,
        ];
        for change in wrong {
            let mut g = generation(wrapper, &lease);
            change(&mut g);
            install(g);
            assert!(lookup()?.is_none());
        }
        let mut g = generation(wrapper, &lease);
        g.sampled = None;
        install(g);
        assert!(lookup().is_err());
        let mut g = generation(wrapper, &lease);
        g.attachment = Some(vk::ImageView::null());
        install(g);
        assert!(lookup().is_err());
        install(generation(wrapper, &lease));
        drop(lease);
        assert!(lookup().is_err());
        TEXTURES.lock().unwrap().remove(&key);
        Ok(())
    }
}
