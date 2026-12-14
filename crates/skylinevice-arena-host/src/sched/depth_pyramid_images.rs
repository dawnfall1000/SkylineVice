//! Native images selected at 01352640. Keep the previous mip and every
//! output as distinct published views for the subresource tracker.
use super::Backing;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_texfamily as tex;
use sv_prim::startup_reader_chokes::{ImageRole, ImageUse, NativeBinding, resolve_binding};
use sv_prim::startup_reader_draws::{DescriptorResource, DescriptorWrite};

const READS: u32 = 0x0B3E_FCB0;
const WRITES: u32 = 0x0B3E_FD30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Rotating,
    Depth,
    Previous,
    Output,
}

#[derive(Clone, Copy, Debug)]
struct Request {
    binding: u32,
    backing: usize,
    record: usize,
    mip: u8,
    input: Input,
}

/// Binding layout of the first block's stage. Later blocks (CS308..CS311)
/// ignore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FirstBlock {
    /// CS325..CS337 (job 65): rotating sampled image at 2, scene depth at 3,
    /// outputs at 4..7 (0 and 1 are the CA14DCC1 / CAD86F76 buffers).
    Cs329 { rotating: usize },
    /// CS316 (default technique, job 66 / job 82): scene depth at 0, outputs
    /// at 1..4. No buffers and no rotating input.
    Cs316,
}

fn select(
    mem: &dyn TitleMemory,
    layout: FirstBlock,
    source: usize,
    target: usize,
    first: u8,
    outputs: u8,
    mut emit: impl FnMut(Request) -> Result<()>,
) -> Result<()> {
    ensure!(
        target != 0
            && (1..=4).contains(&outputs)
            && first % 4 == 0
            && u32::from(first) + u32::from(outputs) <= (WRITES - READS) / 8,
        "invalid pyramid block target={target:#x} first={first} outputs={outputs}"
    );
    let array = |va, mip: u8| mem.global_ptr(va + 8 * u32::from(mip));
    let start = if first == 0 {
        let mut inputs = Vec::with_capacity(2);
        let start = match layout {
            FirstBlock::Cs329 { rotating } => {
                inputs.push((2, rotating, Input::Rotating));
                inputs.push((3, source, Input::Depth));
                4
            }
            FirstBlock::Cs316 => {
                inputs.push((0, source, Input::Depth));
                1
            }
        };
        for (binding, backing, input) in inputs {
            ensure!(backing != 0, "missing pyramid {input:?} backing");
            let record = mem.u64_at(
                backing
                    .checked_add(0x28)
                    .context("pyramid alias overflow")?,
            )? as usize;
            emit(Request {
                binding,
                backing,
                record,
                mip: 0,
                input,
            })?;
        }
        start
    } else {
        let mip = first - 1;
        emit(Request {
            binding: 0,
            backing: target,
            record: array(READS, mip)?,
            mip,
            input: Input::Previous,
        })?;
        1
    };
    for delta in 0..outputs {
        let mip = first + delta;
        emit(Request {
            binding: start + u32::from(delta),
            backing: target,
            record: array(WRITES, mip)?,
            mip,
            input: Input::Output,
        })?;
    }
    Ok(())
}

fn validate(req: Request, binding: &NativeBinding) -> Result<()> {
    let NativeBinding::Image {
        owner,
        role,
        image,
        view,
        format,
        range,
        dimensions,
        usage,
        extent,
        ..
    } = binding
    else {
        anyhow::bail!("pyramid record is not an image");
    };
    let required = if req.input == Input::Output {
        vk::ImageUsageFlags::STORAGE
    } else {
        vk::ImageUsageFlags::SAMPLED
    };
    let aspect = if req.input == Input::Depth {
        vk::ImageAspectFlags::DEPTH
    } else {
        vk::ImageAspectFlags::COLOR
    };
    ensure!(
        *owner == "texfamily"
            && *role == ImageRole::Sampled
            && *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && *format != vk::Format::UNDEFINED
            && (req.input == Input::Depth || *format == vk::Format::R32_SFLOAT)
            && extent.depth == 1
            && usage.contains(required)
            && range.aspect_mask == aspect
            && range.base_array_layer == 0
            && range.layer_count == 1
            && dimensions.1 > 0
            && range.base_mip_level == u32::from(req.mip)
            && (req.input == Input::Rotating || range.level_count == 1)
            && range.level_count > 0
            && range
                .base_mip_level
                .checked_add(range.level_count)
                .is_some_and(|end| end <= dimensions.0),
        "unexpected pyramid view {binding:?} dimensions={dimensions:?} usage={usage:?}"
    );
    Ok(())
}

// NativeBinding carries the whole allocation extent and level count even
// when the selected view covers only one mip.
fn check_backing(expected: Backing, extent: vk::Extent3D, levels: u32) -> Result<()> {
    ensure!(
        [extent.width, extent.height] == expected.extent && levels == u32::from(expected.mips),
        "pyramid backing {expected:?} resolved to {extent:?} with {levels} levels"
    );
    Ok(())
}

fn write(
    mem: &dyn TitleMemory,
    image: usize,
    req: Request,
    source: Backing,
    target: Backing,
) -> Result<DescriptorWrite> {
    let Request {
        backing, record, ..
    } = req;
    ensure!(record != 0, "missing pyramid view record");
    // Depth is excluded from acquire_sampled_view. Join the live sampled
    // token to its exact engine owner before resolving its depth-only alias.
    let token = mem.u64_at(record.checked_add(0x18).context("pyramid token overflow")?)? as usize;
    ensure!(
        tex::owner_of_token(token) == Some((image, record, backing)),
        "pyramid token {token:#x} owner mismatch"
    );
    let binding = resolve_binding(image, record)?.context("missing native pyramid binding")?;
    validate(req, &binding)?;
    let NativeBinding::Image {
        image: handle,
        view,
        extent,
        dimensions,
        ..
    } = &binding
    else {
        unreachable!()
    };
    match req.input {
        Input::Depth => check_backing(source, *extent, dimensions.0)?,
        Input::Previous | Input::Output => check_backing(target, *extent, dimensions.0)?,
        Input::Rotating => {}
    }
    if req.input == Input::Depth {
        let live = tex::resolve_backing(image, backing).context("depth backing retired")?;
        ensure!(
            live.image.depth
                && live.image.image == *handle
                && tex::view_type_of(image, record) == Some(vk::ImageViewType::TYPE_2D),
            "pyramid depth generation or view type mismatch"
        );
    } else {
        let live = tex::acquire_sampled_view(image, record, Some(backing))?;
        ensure!(
            live.image().image == *handle
                && live.view() == *view
                && live.view_type() == vk::ImageViewType::TYPE_2D,
            "pyramid color generation or view type mismatch"
        );
    }
    let (ty, layout_use) = if req.input == Input::Output {
        (
            vk::DescriptorType::STORAGE_IMAGE,
            ImageUse::ComputeStorageWrite,
        )
    } else {
        (vk::DescriptorType::SAMPLED_IMAGE, ImageUse::ComputeSampled)
    };
    Ok(DescriptorWrite {
        set: 0,
        binding: req.binding,
        ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Image {
            binding,
            layout_use,
        },
    })
}

pub(super) fn images(
    mem: &dyn TitleMemory,
    image: usize,
    layout: FirstBlock,
    source: Backing,
    target: Backing,
    first: u8,
    outputs: u8,
) -> Result<Vec<DescriptorWrite>> {
    let mut result = Vec::with_capacity(6);
    select(
        mem,
        layout,
        source.key,
        target.key,
        first,
        outputs,
        |req| {
            result.push(write(mem, image, req, source, target).with_context(|| {
                format!(
                    "pyramid {:?} binding={} backing={:#x} record={:#x} mip={}",
                    req.input, req.binding, req.backing, req.record, req.mip
                )
            })?);
            Ok(())
        },
    )?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;
    use std::sync::Arc;

    #[test]
    fn pyramid_images_follow_published_mip_arrays() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10028, 0x11000)?;
        mem.put_u64(0x20028, 0x21000)?;
        for mip in 0..16 {
            mem.put_u64(mem.g(READS + 8 * mip), 0x31000 + u64::from(mip))?;
            mem.put_u64(mem.g(WRITES + 8 * mip), 0x32000 + u64::from(mip))?;
        }
        let block = |first, outputs| -> Result<Vec<_>> {
            let mut list = Vec::new();
            select(&mem, FirstBlock::Cs329 { rotating: 0x10000 }, 0x20000, 0x30000, first, outputs, |r| {
                list.push((r.binding, r.record, r.mip));
                Ok(())
            })?;
            Ok(list)
        };
        assert_eq!(
            block(0, 4)?,
            [
                (2, 0x11000, 0),
                (3, 0x21000, 0),
                (4, 0x32000, 0),
                (5, 0x32001, 1),
                (6, 0x32002, 2),
                (7, 0x32003, 3)
            ]
        );
        let mut cs316 = Vec::new();
        select(&mem, FirstBlock::Cs316, 0x20000, 0x30000, 0, 4, |r| {
            cs316.push((r.binding, r.record, r.mip, r.input));
            Ok(())
        })?;
        assert_eq!(
            cs316,
            [
                (0, 0x21000, 0, Input::Depth),
                (1, 0x32000, 0, Input::Output),
                (2, 0x32001, 1, Input::Output),
                (3, 0x32002, 2, Input::Output),
                (4, 0x32003, 3, Input::Output)
            ]
        );
        let mut later = Vec::new();
        select(&mem, FirstBlock::Cs316, 0x20000, 0x30000, 4, 4, |r| {
            later.push((r.binding, r.mip));
            Ok(())
        })?;
        assert_eq!(later, [(0, 3), (1, 4), (2, 5), (3, 6), (4, 7)]);
        assert_eq!(
            block(4, 4)?,
            [
                (0, 0x31003, 3),
                (1, 0x32004, 4),
                (2, 0x32005, 5),
                (3, 0x32006, 6),
                (4, 0x32007, 7)
            ]
        );
        assert_eq!(block(8, 1)?, [(0, 0x31007, 7), (1, 0x32008, 8)]);
        assert_eq!(
            block(8, 2)?,
            [(0, 0x31007, 7), (1, 0x32008, 8), (2, 0x32009, 9)]
        );
        for n in 1..=4 {
            let list = block(12, n)?;
            assert_eq!(list.len(), 1 + usize::from(n));
            assert_eq!(list[0], (0, 0x3100b, 11));
            for delta in 0..n {
                assert_eq!(
                    list[1 + usize::from(delta)],
                    (
                        1 + u32::from(delta),
                        0x3200c + usize::from(delta),
                        12 + delta
                    )
                );
            }
        }
        assert!(block(8, 0).is_err());
        assert!(block(16, 1).is_err());
        Ok(())
    }

    #[test]
    fn pyramid_views_require_matching_backing_geometry() -> Result<()> {
        let target = Backing {
            key: 1,
            extent: [1024, 512],
            mips: 10,
        };
        let extent = vk::Extent3D {
            width: 1024,
            height: 512,
            depth: 1,
        };
        check_backing(target, extent, 10)?;
        assert!(check_backing(target, extent, 9).is_err());
        assert!(
            check_backing(
                target,
                vk::Extent3D {
                    width: 512,
                    ..extent
                },
                10
            )
            .is_err()
        );
        assert!(
            check_backing(
                target,
                vk::Extent3D {
                    height: 256,
                    ..extent
                },
                10
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn pyramid_images_require_exact_aspect_mip_and_usage() -> Result<()> {
        let mut req = Request {
            binding: 1,
            backing: 1,
            record: 2,
            mip: 4,
            input: Input::Output,
        };
        let binding = |aspect, usage, format, mips| NativeBinding::Image {
            owner: "texfamily",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format,
            extent: vk::Extent3D {
                width: 512,
                height: 256,
                depth: 1,
            },
            usage,
            dimensions: (9, 1),
            clear: None,
            lease: Arc::new(()),
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .base_mip_level(4)
                .level_count(mips)
                .layer_count(1),
        };
        let color = vk::ImageAspectFlags::COLOR;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let storage = vk::ImageUsageFlags::STORAGE;
        let fmt = vk::Format::R32_SFLOAT;
        validate(req, &binding(color, storage, fmt, 1))?;
        assert!(validate(req, &binding(color, sampled, fmt, 1)).is_err());
        assert!(validate(req, &binding(color, storage, fmt, 2)).is_err());
        req.mip = 3;
        assert!(validate(req, &binding(color, storage, fmt, 1)).is_err());
        req.mip = 4;
        req.input = Input::Depth;
        let depth = vk::ImageAspectFlags::DEPTH;
        validate(req, &binding(depth, sampled, vk::Format::D32_SFLOAT, 1))?;
        assert!(
            validate(
                req,
                &binding(
                    depth | vk::ImageAspectFlags::STENCIL,
                    sampled,
                    vk::Format::D32_SFLOAT_S8_UINT,
                    1
                )
            )
            .is_err()
        );
        Ok(())
    }
}
