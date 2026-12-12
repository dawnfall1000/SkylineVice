//! Job 65 selects reconstruction depth at 02E35C6A..02E35CB1 without a
//! colour target. The texfamily record was adopted at 0423863B.
use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::startup_regular_targets::RegularTarget;
use sv_frame::startup_scene_registry::SCENE_ATTACHMENTS;
use sv_vkcore::vk_targets::{AttachmentBinding, StartupClear};

pub(super) struct Target {
    pub(super) target: RegularTarget,
    pub(super) backing: usize,
}

impl Target {
    pub(super) fn describe(&self) -> String {
        let b = self.target.binding();
        format!(
            "depth record={:#x} backing={:#x} image={:?} format={:?} extent={}x{} view={:?} range={:?} clear={:?}",
            b.title, self.backing, b.image, b.format, b.extent.width, b.extent.height,
            b.view, b.range, b.clear,
        )
    }
}

fn check_binding(record: usize, b: &AttachmentBinding<'_>) -> Result<()> {
    ensure!(
        record != 0 && b.title == record,
        "job 65 depth record {record:#x} differs from scene attachment 5 {:#x}", b.title
    );
    ensure!(
        *b.image != vk::Image::null() && *b.view != vk::ImageView::null(),
        "job 65 depth record {record:#x} has no image or view"
    );
    ensure!(
        b.format == vk::Format::D32_SFLOAT_S8_UINT && b.samples == vk::SampleCountFlags::TYPE_1
            && matches!(b.clear, StartupClear::Depth(_)),
        "job 65 depth format {:?}, samples {:?}, clear {:?}", b.format, b.samples, b.clear
    );
    let r = b.range;
    ensure!(
        r.aspect_mask == (vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
            && r.base_mip_level == 0 && r.level_count == 1
            && r.base_array_layer == 0 && r.layer_count == 1,
        "job 65 depth view range {r:?}"
    );
    Ok(())
}

fn check_extent(mem: &dyn TitleMemory, backing: usize, extent: vk::Extent2D) -> Result<()> {
    let width = u32::from(mem.u16_at(backing + 0x38)?);
    let height = u32::from(mem.u16_at(backing + 0x3a)?);
    ensure!(
        width != 0 && height != 0 && width == extent.width && height == extent.height,
        "job 65 depth backing {backing:#x} is {width}x{height}, attachment {extent:?}"
    );
    Ok(())
}

pub(super) fn acquire(mem: &dyn TitleMemory) -> Result<Target> {
    let record = mem.global_ptr(sv_core::sym!("TemporalReconstructionInputReference08") as u32)?;
    let target = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?[5]
        .as_ref().context("job 65 missing scene attachment 5")?.regular_target();
    ensure!(target.is_engine_record(), "job 65 depth requires a texfamily record");
    let binding = target.binding();
    check_binding(record, &binding)?;
    let backing = mem.u64_at(record + 8)? as usize;
    ensure!(backing != 0, "job 65 depth record {record:#x} has no backing");
    let image = mem.global(0).checked_sub(PE_BIAS).context("job 65 invalid image base")?;
    let owner = sv_prim::startup_prim_texfamily::resolve_backing(image, backing)
        .with_context(|| format!("job 65 depth backing {backing:#x} is not published"))?;
    ensure!(
        owner.image.image == *binding.image && owner.image.format == binding.format
            && owner.image.layers == 1 && owner.image.mips == 1,
        "job 65 depth backing {backing:#x} does not match the retained scene image"
    );
    check_extent(mem, backing, binding.extent)?;
    Ok(Target { target, backing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn depth_target_requires_live_record_and_combined_single_layer() -> Result<()> {
        let image = vk::Image::from_raw(1);
        let view = vk::ImageView::from_raw(2);
        let mut b = AttachmentBinding {
            image: &image,
            view: &view,
            title: 0x10000,
            extent: vk::Extent2D { width: 1280, height: 720 },
            format: vk::Format::D32_SFLOAT_S8_UINT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                .level_count(1).layer_count(1),
            clear: StartupClear::Depth(0.),
        };
        check_binding(b.title, &b)?;
        assert!(check_binding(0, &b).is_err());
        assert!(check_binding(0x20000, &b).is_err());
        b.samples = vk::SampleCountFlags::TYPE_2;
        assert!(check_binding(b.title, &b).is_err());
        b.samples = vk::SampleCountFlags::TYPE_1;
        b.format = vk::Format::D32_SFLOAT;
        assert!(check_binding(b.title, &b).is_err());
        b.format = vk::Format::D32_SFLOAT_S8_UINT;
        b.range.base_array_layer = 1;
        assert!(check_binding(b.title, &b).is_err());
        b.range.base_array_layer = 0;
        b.range.aspect_mask = vk::ImageAspectFlags::DEPTH;
        assert!(check_binding(b.title, &b).is_err());
        Ok(())
    }

    #[test]
    fn depth_target_requires_matching_backing_extent() -> Result<()> {
        let mut mem = FakeMemory::default();
        let extent = vk::Extent2D { width: 1280, height: 720 };
        mem.put_u32(0x20038, 1280 | (720 << 16))?;
        check_extent(&mem, 0x20000, extent)?;
        mem.put_u32(0x20038, 1280 | (721 << 16))?;
        assert!(check_extent(&mem, 0x20000, extent).is_err());
        mem.put_u32(0x20038, 0)?;
        assert!(check_extent(&mem, 0x20000, vk::Extent2D::default()).is_err());
        Ok(())
    }
}
