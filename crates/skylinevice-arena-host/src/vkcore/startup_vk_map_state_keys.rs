//! CPU map state keys lowered at the native attachment boundary.

use ash::vk;

/// Exact engine color key. Slot zero contains the shared equation unless
/// independent targets are enabled. Lower against the attachment contract at draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MapColorKey([u8; 68]);

/// Exact engine depth/stencil key, including both faces and the producer's masks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MapDepthStencilKey([u8; 24]);

impl MapColorKey {
    pub(crate) const fn from_engine_bytes(bytes: [u8; 68]) -> Self {
        Self(bytes)
    }

    /// State before the draw's attachment/channel and shader-export masks.
    pub(crate) fn attachment(&self, slot: usize) -> Option<vk::PipelineColorBlendAttachmentState> {
        if slot >= 8 {
            return None;
        }
        let target = if self.0[1] == 0 { 0 } else { slot };
        let row: &[u8; 8] = self.0[4 + target * 8..][..8].try_into().ok()?;
        let mut state = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(row[7])));
        if row[0] != 0 {
            state = state
                .blend_enable(true)
                .src_color_blend_factor(blend_factor(row[1])?)
                .dst_color_blend_factor(blend_factor(row[2])?)
                .color_blend_op(blend_op(row[3])?)
                .src_alpha_blend_factor(blend_factor(row[4])?)
                .dst_alpha_blend_factor(blend_factor(row[5])?)
                .alpha_blend_op(blend_op(row[6])?);
        }
        Some(state)
    }
}

fn blend_factor(code: u8) -> Option<vk::BlendFactor> {
    // The four retail factor tables agree for codes in the admitted map keys.
    use vk::BlendFactor as F;
    Some(match code {
        1 => F::ZERO,
        2 => F::ONE,
        3 => F::SRC_COLOR,
        4 => F::ONE_MINUS_SRC_COLOR,
        5 => F::SRC_ALPHA,
        6 => F::ONE_MINUS_SRC_ALPHA,
        7 => F::DST_ALPHA,
        8 => F::ONE_MINUS_DST_ALPHA,
        _ => return None,
    })
}

fn blend_op(code: u8) -> Option<vk::BlendOp> {
    Some(match code {
        1 => vk::BlendOp::ADD,
        2 => vk::BlendOp::SUBTRACT,
        3 => vk::BlendOp::REVERSE_SUBTRACT,
        4 => vk::BlendOp::MIN,
        5 => vk::BlendOp::MAX,
        _ => return None,
    })
}

impl MapDepthStencilKey {
    pub(crate) const fn from_engine_bytes(bytes: [u8; 24]) -> Self {
        Self(bytes)
    }

    /// All six map presets use the same stencil state on both faces. The
    /// draw supplies the actual test reference separately from the recipe.
    pub(crate) fn state(
        &self,
        reference: u8,
    ) -> Option<vk::PipelineDepthStencilStateCreateInfo<'static>> {
        let key = self.0;
        let pass = match key[8] {
            1 => vk::StencilOp::KEEP,
            3 => vk::StencilOp::REPLACE,
            _ => return None,
        };
        let stencil = vk::StencilOpState::default()
            .fail_op(vk::StencilOp::KEEP)
            .pass_op(pass)
            .depth_fail_op(vk::StencilOp::KEEP)
            .compare_op(vk::CompareOp::from_raw(i32::from(key[9]) - 1))
            .compare_mask(u32::from(key[4]))
            .write_mask(u32::from(key[5]))
            .reference(u32::from(reference));
        Some(
            vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(key[0] != 0)
                .depth_write_enable(key[1] != 0)
                .depth_compare_op(vk::CompareOp::from_raw(i32::from(key[2]) - 1))
                .stencil_test_enable(key[3] != 0)
                .front(stencil)
                .back(stencil),
        )
    }
}
