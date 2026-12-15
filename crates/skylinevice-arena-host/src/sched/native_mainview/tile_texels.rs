//! CS2705 reads x at 016C (A501), xy at 1B78 (A170), and writes x at
//! 1A20 (C557). Keep typed views alive through the dispatch's retirement.
use crate::{
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{Lease, NativeBinding},
    startup_row180_mode2_buffers, startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

fn shape(item: &NativeBinding, storage: bool) -> Result<(vk::Format, u8)> {
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        element_stride,
        format,
        ..
    } = item
    else {
        bail!("CS2705 expected a texel buffer, got {item:?}");
    };
    let format = format.context("CS2705 missing texel format")?;
    let (stride, components) = match (storage, format) {
        (false, vk::Format::R8_UINT) => (1, 1),
        (false, vk::Format::R16_UINT) => (2, 1),
        (false, vk::Format::R32_UINT) => (4, 1),
        (false, vk::Format::R16G16_UINT) => {
            ensure!(
                *offset == 0 && *shader_offset == 0 && *range == 0x1004,
                "CS2705 A170 expected the full 1025-pair window, got {item:?}"
            );
            (4, 2)
        }
        (true, vk::Format::R32_UINT) => {
            ensure!(
                *shader_offset == 0 && *range == 28_800 * 4,
                "CS2705 C557 expected the whole indirect diffuse list, got {item:?}"
            );
            (4, 1)
        }
        _ => bail!("CS2705 unsupported texel format {format:?} storage={storage}"),
    };
    // Sampled grid views can carry an alignment bias. The shared provider
    // folds it into the view start. Reject partial trailing texels first.
    let bias = u64::from(*shader_offset);
    ensure!(
        *buffer != vk::Buffer::null()
            && element_stride.is_none_or(|s| u64::from(s) == stride)
            && *range > bias
            && offset.checked_add(*range).is_some()
            && (*offset + bias).is_multiple_of(stride)
            && (*range - bias).is_multiple_of(stride),
        "CS2705 invalid {format:?} texel range {item:?} stride={element_stride:?}"
    );
    Ok((format, components))
}

pub(super) fn resource(
    base: usize,
    item: &NativeBinding,
    storage: bool,
) -> Result<(Resource, Lease)> {
    let (format, components) = shape(item, storage)?;
    let (view, lease) = if format == vk::Format::R16G16_UINT {
        // The row 180 factory already created this dedicated typed view.
        // Reacquiring a new generation must never redirect an old binding.
        let owner = startup_row180_mode2_buffers::acquire(base, 0x0D6F_F2E8)?
            .context("CS2705 A170 row 180 owner absent")?;
        let NativeBinding::Buffer { buffer, lease, .. } = item else {
            bail!("CS2705 A170 expected a buffer")
        };
        let binding = owner.binding();
        let view = owner
            .texel()
            .context("CS2705 A170 missing dedicated texel view")?;
        ensure!(
            owner.geometry() == (0x401, 4)
                && owner.format() == Some(format)
                && binding.buffer == *buffer
                && binding.offset == 0
                && binding.range == 0x1004,
            "CS2705 A170 owner {binding:?} differs from {item:?}"
        );
        let retained: Lease = owner;
        ensure!(Arc::ptr_eq(&retained, lease), "CS2705 A170 owner changed");
        (view, retained)
    } else {
        let ty = if storage {
            vk::DescriptorType::STORAGE_TEXEL_BUFFER
        } else {
            vk::DescriptorType::UNIFORM_TEXEL_BUFFER
        };
        let typed = startup_texel_views::provide(item, ty)?;
        ensure!(typed.format == format, "CS2705 provider changed {format:?}");
        (typed.view, typed.lease)
    };
    ensure!(view != vk::BufferView::null(), "CS2705 null texel view");
    Ok((
        Resource::Texel {
            view,
            format,
            comp: sv_shader::Comp::Uint,
            components,
            storage,
        },
        lease,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn buffer(
        format: vk::Format,
        stride: u32,
        offset: u64,
        range: u64,
        bias: u32,
    ) -> NativeBinding {
        NativeBinding::Buffer {
            owner: "CS2705 fixture",
            buffer: vk::Buffer::from_raw(1),
            offset,
            range,
            shader_offset: bias,
            element_stride: Some(stride),
            format: Some(format),
            lease: Arc::new(()),
        }
    }

    #[test]
    fn sampled_grid_requires_whole_uint_texels_after_bias() {
        for (f, s) in [
            (vk::Format::R8_UINT, 1),
            (vk::Format::R16_UINT, 2),
            (vk::Format::R32_UINT, 4),
        ] {
            assert_eq!(shape(&buffer(f, s, 64, 20, 4), false).unwrap(), (f, 1));
            assert!(shape(&buffer(f, s, 64, 4, 4), false).is_err());
            assert!(shape(&buffer(f, s, u64::MAX - 3, 8, 4), false).is_err());
        }
        assert!(shape(&buffer(vk::Format::R16_UINT, 2, 0, 9, 1), false).is_err());
        assert!(shape(&buffer(vk::Format::R32_UINT, 4, 0, 13, 4), false).is_err());
        assert!(shape(&buffer(vk::Format::R32_SINT, 4, 0, 16, 0), false).is_err());
    }

    #[test]
    fn pair_table_and_list_have_distinct_typed_windows() {
        let pair = vk::Format::R16G16_UINT;
        let list = vk::Format::R32_UINT;
        assert_eq!(
            shape(&buffer(pair, 4, 0, 0x1004, 0), false).unwrap(),
            (pair, 2)
        );
        assert!(shape(&buffer(pair, 4, 0, 0x1000, 0), false).is_err());
        assert!(shape(&buffer(pair, 4, 4, 0x1004, 0), false).is_err());
        assert!(shape(&buffer(pair, 4, 0, 115_200, 0), true).is_err());
        assert_eq!(
            shape(&buffer(list, 4, 256, 115_200, 0), true).unwrap(),
            (list, 1)
        );
        assert!(shape(&buffer(list, 4, 0, 64, 0), true).is_err());
        assert!(shape(&buffer(list, 4, 0, 115_204, 4), true).is_err());
        assert!(shape(&buffer(list, 1, 0, 115_200, 0), true).is_err());
    }
}
