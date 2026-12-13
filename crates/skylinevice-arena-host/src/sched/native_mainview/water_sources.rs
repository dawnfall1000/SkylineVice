//! Type 82 (03162324..031629CE) supplies backing keys for both wetupdate
//! inputs. Keep each sampled view with the owner of its contents.
use super::water_placement::{self, WaterView};
use crate::native_geometry::title_mem::TitleMemory;
use crate::sched::row252_placement::ViewRole;
use crate::startup_prim_texfamily::{
    OwnedSampledRead, OwnedSampledView, acquire_sampled_read, acquire_sampled_view, resolve_backing,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) enum Source {
    Uploaded(OwnedSampledRead),
    /// Written on this primary. The consumer must still insert a compute dependency.
    Recorded {
        view: OwnedSampledView,
        shader: u32,
    },
    /// Placement leases storage only. Dispatch still needs the writer dependency.
    Placed(WaterView),
}

impl Source {
    pub(super) fn describe(&self) -> String {
        match self {
            Self::Uploaded(read) => format!(
                "uploaded gen={} view_gen={} {:?} mips={} upload_dependency={:?}",
                read.backing_generation(),
                read.view_generation(),
                read.format(),
                read.range().level_count,
                read.content().upload_dependency(),
            ),
            Self::Recorded { view, shader } => format!(
                "recorded CS{shader} gen={} view_gen={} {:?} needs write-to-sample barrier",
                view.backing_generation(),
                view.view_generation(),
                view.format(),
            ),
            Self::Placed(view) => format!(
                "placed gen={} {:?} mips={} needs writer dependency",
                view.generation, view.format, view.range.level_count,
            ),
        }
    }
}

fn check_recorded_plane(
    format: vk::Format,
    ty: vk::ImageViewType,
    range: vk::ImageSubresourceRange,
) -> Result<()> {
    ensure!(
        format == vk::Format::R16_SFLOAT
            && ty == vk::ImageViewType::TYPE_2D
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "wetupdate recorded source requires a single R16_SFLOAT 2D color plane, got {format:?} {ty:?} {range:?}"
    );
    Ok(())
}

pub(super) fn acquire(m: &dyn TitleMemory, image: usize, backing: usize) -> Result<Source> {
    ensure!(
        image != 0 && backing != 0,
        "missing wetupdate source identity"
    );
    let at = backing
        .checked_add(0x28)
        .context("wetupdate source view address")?;
    let record = m.u64_at(at)? as usize;
    ensure!(
        record != 0,
        "wetupdate source {backing:#x} has no sampled view"
    );
    let link = record
        .checked_add(8)
        .context("wetupdate source backing address")?;
    ensure!(
        m.u64_at(link)? as usize == backing,
        "wetupdate source record {record:#x} does not name {backing:#x}"
    );

    // A missing receipt on a texture-family owner must never fall through
    // to the transient path. The sampled read pins the exact publication.
    let (source, format) = if let Some(owner) = resolve_backing(image, backing) {
        // BF68D90 and DC8B150 name GPU outputs. A matching current writer
        // takes precedence over any older initial upload on this generation.
        let mut writer = None;
        super::services::with_job_recording(&mut |rec| {
            writer = super::water_writes::lookup(
                rec,
                image,
                owner.image.image,
                owner.image.format,
                owner.generation,
            )?;
            Ok(())
        })?;
        if let Some(shader) = writer {
            ensure!(
                matches!(shader, 728 | 729 | 1446),
                "unexpected wetupdate writer CS{shader} for {backing:#x}"
            );
            let view = acquire_sampled_view(image, record, Some(backing)).with_context(|| {
                format!("wetupdate CS{shader} source {backing:#x} record {record:#x}")
            })?;
            let native = view.image();
            ensure!(
                view.backing_generation() == owner.generation
                    && Arc::ptr_eq(native, &owner.image)
                    && native.image != vk::Image::null()
                    && view.view() != vk::ImageView::null()
                    && native.format == vk::Format::R16_SFLOAT
                    && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
                    && native.extent.width != 0
                    && native.extent.height != 0
                    && native.extent.depth == 1
                    && native.layers == 1
                    && native.mips == 1
                    && !native.depth,
                "wetupdate CS{shader} source {backing:#x} changed generation or image shape"
            );
            check_recorded_plane(view.format(), view.view_type(), view.range())?;
            return Ok(Source::Recorded { view, shader });
        }
        let read = acquire_sampled_read(image, record, backing)
            .with_context(|| format!("wetupdate source {backing:#x} record {record:#x}"))?;
        let native = read.image();
        let range = read.range();
        ensure!(
            read.backing_generation() == owner.generation && Arc::ptr_eq(native, &owner.image),
            "wetupdate source {backing:#x} changed generation"
        );
        ensure!(
            native.image != vk::Image::null()
                && native.extent.width != 0
                && native.extent.height != 0
                && native.extent.depth == 1
                && native.layers == 1
                && read.view_type() == vk::ImageViewType::TYPE_2D
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_array_layer == 0
                && range.layer_count == 1,
            "wetupdate source {backing:#x} invalid {:?} view {range:?}",
            read.view_type()
        );
        let format = read.format();
        (Source::Uploaded(read), format)
    } else {
        // acquire checks the exact guest placement key, pass interval,
        // generation, sampled role and single mip before returning a lease.
        let view = water_placement::acquire(image, backing, record, ViewRole::Sampled, 0)?;
        let format = view.format;
        (Source::Placed(view), format)
    };
    ensure!(
        matches!(format, vk::Format::R16_SFLOAT | vk::Format::R32_SFLOAT),
        "unsupported wetupdate source {backing:#x} format {format:?}"
    );
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_wet_source_requires_the_written_plane() {
        let format = vk::Format::R16_SFLOAT;
        let ty = vk::ImageViewType::TYPE_2D;
        let plane = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        assert!(check_recorded_plane(format, ty, plane).is_ok());
        assert!(check_recorded_plane(vk::Format::R32_SFLOAT, ty, plane).is_err());
        assert!(check_recorded_plane(format, vk::ImageViewType::TYPE_2D_ARRAY, plane).is_err());
        for invalid in [
            plane.aspect_mask(vk::ImageAspectFlags::DEPTH),
            plane.base_mip_level(1),
            plane.level_count(2),
            plane.base_array_layer(1),
            plane.layer_count(2),
        ] {
            assert!(check_recorded_plane(format, ty, invalid).is_err());
        }
    }
}
