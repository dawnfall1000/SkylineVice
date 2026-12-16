//! 0384C364..73 loads the resized staging D and optional E from the direct display suffix.

use super::compute::ImageFacts;
use super::frame_contract::{PostFrame, PublicationKey, TargetRef};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_display_direct_suffix::display_suffix_root;
use crate::startup_output::startup_transient_transition::acquire_transient_texture;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const MAIN_COLOR: u32 = 0x0CD2_6080;
const MAIN_SAMPLED: u32 = 0x0BF0_F210;

fn current_alias(
    mem: &dyn TitleMemory,
    wrapper: usize,
    backing: usize,
    id: u16,
    published: bool,
) -> Result<Option<usize>> {
    let child = |token: usize| -> Result<usize> {
        Ok(mem.u64_at(
            token
                .checked_add(8)
                .context("display suffix view overflow")?,
        )? as usize)
    };
    ensure!(
        wrapper != 0
            && backing != 0
            && mem.global_ptr(MAIN_COLOR)? == wrapper
            && child(wrapper)? == backing,
        "GenerationChanged: staging D wrapper {wrapper:#x} backing {backing:#x}"
    );
    ensure!(
        id != 0
            && mem.u16_at(
                backing
                    .checked_add(0x12)
                    .context("display suffix ID overflow")?
            )? == id,
        "GenerationChanged: staging D planner ID {id:#x}"
    );
    // The owner publishes alias presence, not a second wrapper identity. Keep
    // the exact E token loaded by this caller only if it still names D's backing.
    let alias = mem.global_ptr(MAIN_SAMPLED)?;
    ensure!(
        (alias != 0) == published && (!published || child(alias)? == backing),
        "GenerationChanged: staging E alias {alias:#x} for backing {backing:#x}, published={published}"
    );
    Ok(published.then_some(alias))
}

pub(super) fn acquire(image: usize, frame: &PostFrame) -> Result<(TargetRef, Option<TargetRef>)> {
    let mem = ImageMemory::live()?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(mem.global(0)),
        "GenerationChanged: display suffix title image"
    );
    let root = display_suffix_root(image as *const u8, MAIN_COLOR as usize)?
        .context("MissingPublication: direct display suffix MAIN_COLOR")?;
    let (wrapper, backing, id, last_pass) = root.stock_identity();
    let alias = current_alias(&mem, wrapper, backing, id, root.sampled_alias().is_some())?;
    // SAFETY: the live title and the published wrapper's current backing were matched above.
    let texture = unsafe { acquire_transient_texture(image as *const u8, backing, 173) }?;
    ensure!(
        texture.id == id
            && texture.first_pass == 0xa5
            && last_pass == 0xaf
            && texture.last_pass == last_pass
            && texture.allocation_generation != 0
            && texture.image == root.image()
            && texture.views == root.views()
            && Arc::ptr_eq(&texture.lease, &root.native_lease()),
        "GenerationChanged: staging D {wrapper:#x} transient owner {}",
        texture.describe_owner()
    );
    let spec = root.attachment_spec();
    let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
    let sampled = vk::ImageUsageFlags::SAMPLED;
    ensure!(
        spec.extent == root.extent()
            && spec.extent.width != 0
            && spec.extent.height != 0
            && spec.samples == vk::SampleCountFlags::TYPE_1
            && spec.usage.contains(color | sampled)
            && spec.range.aspect_mask == vk::ImageAspectFlags::COLOR
            && spec.range.base_mip_level == 0
            && spec.range.level_count == 1
            && spec.range.base_array_layer == 0
            && spec.range.layer_count == 1,
        "MissingPublication: staging D colour creation spec"
    );
    let publication = PublicationKey {
        device_epoch: frame.frame.device_epoch,
        owner_instance: u64::from(MAIN_COLOR),
        generation: texture.allocation_generation,
    };
    let target = |token, view, view_usage| -> Result<TargetRef> {
        let facts = ImageFacts {
            image: texture.image,
            view,
            image_type: vk::ImageType::TYPE_2D,
            view_type: vk::ImageViewType::TYPE_2D,
            view_format: spec.format,
            extent: vk::Extent3D {
                width: spec.extent.width,
                height: spec.extent.height,
                depth: 1,
            },
            mips: 1,
            layers: 1,
            samples: spec.samples,
            tiling: vk::ImageTiling::OPTIMAL,
            usage: spec.usage,
            view_usage,
            components: vk::ComponentMapping::default(),
            view_range: spec.range,
            allocation_generation: texture.allocation_generation,
        };
        let binding = TargetRef {
            engine_view_identity: token,
            backing_identity: backing,
            publication,
            // SAFETY: allocate() creates the restricted attachment and sampled
            // views from this spec. The matched native lease owns both views.
            facts: unsafe { facts.attest() },
            lease: texture.lease.clone(),
        };
        binding.validate(frame.frame.device_epoch)?;
        Ok(binding)
    };
    let d = target(
        wrapper,
        texture
            .views
            .attachment
            .context("missing staging D attachment")?,
        color,
    )?;
    let e = alias
        .map(|token| {
            target(
                token,
                root.sampled_alias().context("missing staging E view")?,
                sampled,
            )
        })
        .transpose()?;
    Ok((d, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn alias_must_match_publication_and_the_live_attachment() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(MAIN_COLOR), 0x1000)?;
        mem.put_u64(0x1008, 0x2000)?;
        mem.write(0x2012, &7u16.to_le_bytes())?;
        let check = |m: &FakeMemory, published| current_alias(m, 0x1000, 0x2000, 7, published);
        assert_eq!(check(&mem, false)?, None);
        assert!(check(&mem, true).is_err());
        mem.put_u64(mem.g(MAIN_SAMPLED), 0x3000)?;
        mem.put_u64(0x3008, 0x2000)?;
        assert_eq!(check(&mem, true)?, Some(0x3000));
        assert!(check(&mem, false).is_err());
        assert!(current_alias(&mem, 0x1000, 0x2000, 8, true).is_err());
        assert!(current_alias(&mem, 0x3000, 0x2000, 7, true).is_err());
        mem.put_u64(0x3008, 0x4000)?;
        assert!(check(&mem, true).is_err());
        mem.put_u64(0x3008, 0x2000)?;
        mem.put_u64(0x1008, 0x4000)?;
        assert!(check(&mem, true).is_err());
        Ok(())
    }
}
