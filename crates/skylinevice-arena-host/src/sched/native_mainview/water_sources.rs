//! Type 82 (03162324..031629CE) supplies backing keys for both wetupdate
//! inputs. Keep each sampled view with the owner of its contents.
use super::water_placement::{self, WaterView};
use crate::native_geometry::title_mem::TitleMemory;
use crate::sched::row252_placement::ViewRole;
use crate::startup_prim_texfamily::{OwnedSampledRead, acquire_sampled_read, resolve_backing};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

pub(super) enum Source {
    Uploaded(OwnedSampledRead),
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
            Self::Placed(view) => format!(
                "placed gen={} {:?} mips={} needs writer dependency",
                view.generation, view.format, view.range.level_count,
            ),
        }
    }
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
