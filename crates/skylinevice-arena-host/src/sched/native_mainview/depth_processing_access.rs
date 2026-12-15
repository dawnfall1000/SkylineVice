//! CS280 reads the previous depth inputs and writes individual output mips.
//! A write to one level never establishes contents for another.
use crate::{
    startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording},
    startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER,
};
use anyhow::{Context, Result, ensure};
use ash::vk::{self, AccessFlags2 as Access, PipelineStageFlags2 as Stage};
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;

struct Plane<'a> {
    handle: vk::Image,
    format: vk::Format,
    dims: (u32, u32),
    sub: SubRange,
    writable: bool,
    immutable: bool,
    lease: &'a Lease,
}

fn span(start: u32, count: u32, limit: u32) -> Result<u32> {
    let available = limit
        .checked_sub(start)
        .context("CS280 invalid subresource base")?;
    let n = if count == u32::MAX { available } else { count };
    ensure!(
        n > 0 && n <= available,
        "CS280 invalid subresource span {start}+{n}/{limit}"
    );
    Ok(n)
}

fn overlaps(a: SubRange, b: SubRange) -> bool {
    a.mip0 < b.end_mip()
        && b.mip0 < a.end_mip()
        && a.layer0 < b.end_layer()
        && b.layer0 < a.end_layer()
}

impl Plane<'_> {
    fn check_contents(&self, image: usize) -> Result<bool> {
        if self.immutable || self.writable {
            return Ok(true);
        }
        if chokes::tracked_whole_access(image, self.handle)?
            .is_some_and(|s| s.layout != vk::ImageLayout::UNDEFINED)
        {
            return Ok(true);
        }
        let r = self.sub;
        let mut covered = 0u64;
        for (m, n, l, k, layout) in chokes::tracked_runs(image, self.handle)? {
            if layout.is_some_and(|s| s != vk::ImageLayout::UNDEFINED) {
                let mips = (m + n).min(r.end_mip()).saturating_sub(m.max(r.mip0));
                let layers = (l + k).min(r.end_layer()).saturating_sub(l.max(r.layer0));
                covered += u64::from(mips) * u64::from(layers);
            }
        }
        Ok(covered == u64::from(r.mips) * u64::from(r.layers))
    }

    fn transition(&self, rec: &mut Recording<'_>, image: usize) -> Result<()> {
        // Immutable mounted TXD publications already carry a full sampled
        // barrier on the graphics queue and stay outside the mutable tracker.
        if self.immutable {
            return (rec.retain)(self.lease.clone());
        }
        let (layout, access) = if self.writable {
            (vk::ImageLayout::GENERAL, Access::SHADER_STORAGE_WRITE)
        } else {
            (
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                Access::SHADER_SAMPLED_READ,
            )
        };
        chokes::apply_image_access(
            rec,
            image,
            self.handle,
            self.format,
            Some(self.dims),
            Some(self.sub),
            Want::State(AccessState {
                layout,
                stage: Stage::COMPUTE_SHADER,
                access,
            }),
            self.lease,
        )?;
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct MissingReads(Vec<String>);

impl std::fmt::Display for MissingReads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "sampled images without a tracked producer: {:?}", self.0)
    }
}

impl std::error::Error for MissingReads {}

pub(super) fn prepare(
    rec: &mut Recording<'_>,
    image: usize,
    endpoints: &[(NativeBinding, bool)],
) -> Result<()> {
    prepare_access(rec, image, endpoints, None)
}

// The caller must identify the two views of one in-place operation.
// Keep all other overlap checks, including third-party aliases.
pub(super) fn prepare_access(
    rec: &mut Recording<'_>,
    image: usize,
    endpoints: &[(NativeBinding, bool)],
    in_place: Option<vk::DescriptorBufferInfo>,
) -> Result<()> {
    let mut combined = [false; 2];
    let mut planes: Vec<Plane<'_>> = Vec::new();
    let mut buffers: Vec<vk::BufferMemoryBarrier2<'static>> = Vec::new();
    let mut leases = Vec::new();
    // Complete the alias and range checks before any tracker or recorder mutation.
    for (n, write) in endpoints {
        let writable = *write;
        match n {
            NativeBinding::Image {
                owner,
                image: handle,
                format,
                view,
                usage,
                range,
                dimensions,
                lease,
                ..
            } => {
                let immutable = *owner == MOUNTED_TXD_SAMPLE_OWNER;
                let required = if writable {
                    vk::ImageUsageFlags::STORAGE
                } else {
                    vk::ImageUsageFlags::SAMPLED
                };
                ensure!(
                    *owner != PLACEHOLDER_OWNER
                        && *handle != vk::Image::null()
                        && *view != vk::ImageView::null()
                        && usage.contains(required)
                        && (!immutable || (!writable && *usage == vk::ImageUsageFlags::SAMPLED)),
                    "invalid CS280 image endpoint {n:?}"
                );
                let sub = SubRange {
                    mip0: range.base_mip_level,
                    mips: span(range.base_mip_level, range.level_count, dimensions.0)?,
                    layer0: range.base_array_layer,
                    layers: span(range.base_array_layer, range.layer_count, dimensions.1)?,
                    aspect: if range.aspect_mask == vk::ImageAspectFlags::COLOR {
                        AspectClass::Color
                    } else {
                        ensure!(
                            !writable && range.aspect_mask == vk::ImageAspectFlags::DEPTH,
                            "invalid CS280 aspect {range:?}"
                        );
                        AspectClass::DepthStencil
                    },
                };
                ensure!(
                    !writable || sub.mips == 1,
                    "CS280 storage view spans multiple levels"
                );
                for old in planes.iter().filter(|p| p.handle == *handle) {
                    ensure!(
                        old.dims == *dimensions
                            && old.immutable == immutable
                            && (!(writable || old.writable) || !overlaps(old.sub, sub)),
                        "CS280 conflicting views {handle:?} {:?} and {sub:?}",
                        old.sub
                    );
                }
                planes.push(Plane {
                    handle: *handle,
                    format: *format,
                    dims: *dimensions,
                    sub,
                    writable,
                    immutable,
                    lease,
                });
            }
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                lease,
                ..
            } => {
                let end = offset
                    .checked_add(*range)
                    .context("CS280 buffer range overflow")?;
                ensure!(
                    *buffer != vk::Buffer::null() && *range != 0,
                    "invalid CS280 buffer {n:?}"
                );
                let shared = in_place.is_some_and(|b| {
                    b.buffer == *buffer && b.offset == *offset && b.range == *range
                });
                if shared {
                    let seen = &mut combined[usize::from(writable)];
                    ensure!(!*seen, "duplicate in-place access {buffer:?}");
                    *seen = true;
                    if !writable {
                        leases.push(lease);
                        continue;
                    }
                }
                for old in buffers.iter().filter(|b| b.buffer == *buffer) {
                    ensure!(
                        !(writable || old.dst_access_mask.contains(Access::SHADER_STORAGE_WRITE))
                            || old.offset >= end
                            || old.offset + old.size <= *offset,
                        "CS280 overlapping buffer {buffer:?} at {offset}+{range}"
                    );
                }
                let access = if shared {
                    Access::SHADER_STORAGE_READ | Access::SHADER_STORAGE_WRITE
                } else if writable {
                    Access::SHADER_STORAGE_WRITE
                } else {
                    Access::SHADER_STORAGE_READ
                };
                buffers.push(
                    vk::BufferMemoryBarrier2::default()
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .src_stage_mask(Stage::ALL_COMMANDS | Stage::HOST)
                        .src_access_mask(Access::MEMORY_WRITE | Access::HOST_WRITE)
                        .dst_stage_mask(Stage::COMPUTE_SHADER)
                        .dst_access_mask(access)
                        .buffer(*buffer)
                        .offset(*offset)
                        .size(*range),
                );
                leases.push(lease);
            }
        }
    }

    ensure!(
        in_place.is_none() || combined == [true, true],
        "incomplete in-place buffer binding"
    );
    // Drain queued creation clears before first use, including writes, so
    // an outstanding initialization cannot later overwrite the dispatch.
    let mut errors = Vec::new();
    let mut missing = Vec::new();
    for p in &planes {
        let mut check = || -> Result<bool> {
            if !p.immutable && !chokes::image_tracked(image, p.handle)? {
                chokes::drain_first_init_of(rec, image, p.handle)?;
            }
            p.check_contents(image)
        };
        match check() {
            Ok(true) => {}
            Ok(false) => missing.push(format!("{:?} {:?} {:?}", p.handle, p.format, p.sub)),
            Err(e) => errors.push(format!("{e:#}")),
        }
    }
    ensure!(
        errors.is_empty(),
        "depth input access {errors:?}, missing {missing:?}"
    );
    if !missing.is_empty() {
        return Err(MissingReads(missing).into());
    }
    for l in leases {
        (rec.retain)(l.clone())?;
    }
    for p in &planes {
        p.transition(rec, image)?;
    }
    if !buffers.is_empty() {
        // SAFETY: the owner records outside rendering on the active job primary.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&buffers),
            );
        }
    }
    Ok(())
}

pub(super) fn finish(rec: &mut Recording<'_>) {
    // The writable texel buffer can be consumed through another view. The
    // image tracker handles subsequent per-subresource layout transitions.
    let barrier = [vk::MemoryBarrier2::default()
        .src_stage_mask(Stage::COMPUTE_SHADER)
        .src_access_mask(Access::SHADER_STORAGE_WRITE)
        .dst_stage_mask(Stage::ALL_COMMANDS)
        .dst_access_mask(Access::MEMORY_READ)];
    // SAFETY: immediately after CS280 on the same primary, outside rendering.
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(&barrier),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_mips_and_layers_can_share_the_output_image() {
        let a = SubRange {
            mip0: 1,
            mips: 1,
            layer0: 0,
            layers: 1,
            aspect: AspectClass::Color,
        };
        let b = SubRange { mip0: 2, ..a };
        assert!(!overlaps(a, b));
        assert!(!overlaps(a, SubRange { layer0: 1, ..a }));
        assert!(overlaps(SubRange { mips: 2, ..a }, b));
        assert!(overlaps(b, b));
        assert_eq!(span(1, vk::REMAINING_MIP_LEVELS, 4).unwrap(), 3);
        assert!(span(2, 3, 4).is_err());
    }
}
