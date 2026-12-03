//! Fixed-state inputs of the regular CS_BLIT_COLOUR draw: the retail blend and
//! raster keys, viewport/scissor rounding and the blit vertex/constant layout.
//! Owned by the frame; the UI draw owners import these (ui depends on frame).

use anyhow::{Result, bail, ensure};
use ash::vk;

pub(crate) const BLIT_COLOUR_VERTEX_STRIDE: u32 = 0x18;

pub(crate) fn blit_colour_attributes() -> [vk::VertexInputAttributeDescription; 3] {
    [
        vk::VertexInputAttributeDescription::default().format(vk::Format::R32G32B32_SFLOAT),
        vk::VertexInputAttributeDescription::default()
            .location(1)
            .offset(12)
            .format(vk::Format::R8G8B8A8_UNORM),
        vk::VertexInputAttributeDescription::default()
            .location(2)
            .offset(16)
            .format(vk::Format::R32G32_SFLOAT),
    ]
}

pub(crate) fn blit_colour_range() -> vk::PushConstantRange {
    vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        .size(16)
}

/// Extract the four words read by the pixel program from the chosen live
/// 96-byte constant source. The shader does not read the preceding words.
pub(crate) fn blit_colour_constants(source: &[u8; 0x60]) -> &[u8; 16] {
    source[0x20..0x30].try_into().unwrap()
}

/// Slot-zero logical recipe from 0x0135d470 (+4..+0xb), after selection by
/// the render owner and linked pass. `context_mask` is the target-zero nibble
/// of the independent write enable at context +0x12210.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct UiRetailBlend {
    pub slot: [u8; 8],
    pub context_mask: u8,
}

impl UiRetailBlend {
    pub(crate) fn attachment(self) -> Result<vk::PipelineColorBlendAttachmentState> {
        let [enable, src, dst, op, src_a, dst_a, op_a, mask] = self.slot;
        ensure!(
            enable <= 1 && (self.context_mask | mask) <= 15,
            "invalid UI blend enable or write mask"
        );
        let state = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(
                mask & self.context_mask,
            )))
            .blend_enable(enable == 1);
        if enable == 0 {
            return Ok(state);
        }
        let factor = |raw| -> Result<_> {
            use vk::BlendFactor as F;
            Ok(match raw {
                1 | 12 | 13 => F::ZERO,
                2 => F::ONE,
                3 => F::SRC_COLOR,
                4 => F::ONE_MINUS_SRC_COLOR,
                5 => F::SRC_ALPHA,
                6 => F::ONE_MINUS_SRC_ALPHA,
                7 => F::DST_ALPHA,
                8 => F::ONE_MINUS_DST_ALPHA,
                9 => F::DST_COLOR,
                10 => F::ONE_MINUS_DST_COLOR,
                11 => F::SRC_ALPHA_SATURATE,
                14 => F::CONSTANT_COLOR,
                15 => F::ONE_MINUS_CONSTANT_COLOR,
                _ => bail!("unsupported UI blend factor {raw}"),
            })
        };
        let operation = |raw| -> Result<_> {
            use vk::BlendOp as O;
            Ok(match raw {
                1 => O::ADD,
                2 => O::SUBTRACT,
                3 => O::REVERSE_SUBTRACT,
                4 => O::MIN,
                5 => O::MAX,
                _ => bail!("unsupported UI blend op {raw}"),
            })
        };
        Ok(state
            .src_color_blend_factor(factor(src)?)
            .dst_color_blend_factor(factor(dst)?)
            .color_blend_op(operation(op)?)
            .src_alpha_blend_factor(factor(src_a)?)
            .dst_alpha_blend_factor(factor(dst_a)?)
            .alpha_blend_op(operation(op_a)?))
    }
}

/// Selected logical raster key passed to 0x02f35760. Accept the two verified
/// filled presets with unclamped depth, zero bias and first provoking vertex.
pub(crate) struct UiRetailRaster(pub [u8; 16]);

impl UiRetailRaster {
    pub(crate) fn cull(&self) -> Result<vk::CullModeFlags> {
        match self.0 {
            [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::NONE),
            [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::BACK),
            _ => bail!("unsupported UI raster key"),
        }
    }
}

pub(crate) fn ui_rectangles(
    pending_viewport: [f32; 6],
    pending_scissor: [i32; 4],
    extent: vk::Extent2D,
    area: vk::Rect2D,
) -> Result<(vk::Viewport, vk::Rect2D)> {
    let [x, y, width, height, min_depth, max_depth] = pending_viewport;
    ensure!(
        pending_viewport.iter().all(|x| x.is_finite())
            && x >= 0.0
            && y >= 0.0
            && (0.0..=1.0).contains(&min_depth)
            && (0.0..=1.0).contains(&max_depth),
        "unsupported UI viewport"
    );
    // 0x0012a87e rounds the nonnegative origin and extent independently.
    let [x, y, width, height] = [x, y, width, height].map(|v| (v + 0.5).trunc());
    ensure!(
        width > 0.0
            && height > 0.0
            && x + width <= extent.width as f32
            && y + height <= extent.height as f32,
        "UI viewport exceeds target extent"
    );
    let viewport = vk::Viewport {
        x,
        y: y + height,
        width,
        height: -height,
        min_depth,
        max_depth,
    };
    let [sx, sy, sw, sh] = pending_scissor;
    let left = i64::from(area.offset.x);
    let top = i64::from(area.offset.y);
    let right = left + i64::from(area.extent.width);
    let bottom = top + i64::from(area.extent.height);
    ensure!(
        left >= 0
            && top >= 0
            && right <= i64::from(extent.width)
            && bottom <= i64::from(extent.height)
            && sw >= 0
            && sh >= 0,
        "invalid UI scissor or render area"
    );
    let x = i64::from(sx).clamp(left, right);
    let y = i64::from(sy).clamp(top, bottom);
    let right = (i64::from(sx) + i64::from(sw)).clamp(x, right);
    let bottom = (i64::from(sy) + i64::from(sh)).clamp(y, bottom);
    Ok((
        viewport,
        vk::Rect2D {
            offset: vk::Offset2D {
                x: x as i32,
                y: y as i32,
            },
            extent: vk::Extent2D {
                width: (right - x) as u32,
                height: (bottom - y) as u32,
            },
        },
    ))
}
