//! MV-14 fixed state from the recipe published at 0252C4E9..0252C542.
use super::tile_targets::Targets;
use crate::{
    startup_deferred_cpu_recipes::PipelineState, startup_reader_chokes::NativeBinding,
    startup_sv_pixel_binding::binder,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::startup_state_registry as state;

fn topology(layout: usize, multiplier: u32) -> Result<vk::PrimitiveTopology> {
    ensure!(
        layout == 0,
        "VS6348 requires vertex ID only, got layout {layout:#x}"
    );
    match multiplier {
        6 => Ok(vk::PrimitiveTopology::TRIANGLE_LIST),
        3 => bail!("VS6348 received an unexpanded source count"),
        _ => bail!("VS6348 unknown tile vertex multiplier {multiplier}"),
    }
}

fn format(binding: &NativeBinding) -> Result<vk::Format> {
    let NativeBinding::Image { format, .. } = binding else {
        bail!("MV-14 buffer supplied as attachment");
    };
    Ok(*format)
}

fn attachments(
    color: &state::ColorBlendState,
    formats: &[vk::Format],
    independent: bool,
) -> Result<Vec<vk::PipelineColorBlendAttachmentState>> {
    use vk::{BlendFactor as F, Format as T};
    ensure!(
        matches!(
            formats,
            [T::R16G16B16A16_SFLOAT] | [T::R16G16B16A16_SFLOAT, T::R32_UINT]
        ),
        "MV-14 incompatible colour formats {formats:?}"
    );
    ensure!(
        color.opaque_head == 0 && !color.dual_source,
        "MV-14 unsupported blend flags {color:?}"
    );
    // As in water_raster_fixed, integer outputs take the exported bits
    // directly. Check independence after applying the format restriction.
    if formats.len() == 2 && !independent {
        ensure!(
            color.blends[0].is_none() && color.masks[0] == color.masks[1],
            "MV-14 attachment states require independentBlend"
        );
    }
    formats
        .iter()
        .enumerate()
        .map(|(slot, &format)| {
            let blend = color.attachment(slot);
            if format == T::R32_UINT {
                return Ok(vk::PipelineColorBlendAttachmentState::default()
                    .color_write_mask(blend.color_write_mask));
            }
            if blend.blend_enable != vk::FALSE {
                for factor in [
                    blend.src_color_blend_factor,
                    blend.dst_color_blend_factor,
                    blend.src_alpha_blend_factor,
                    blend.dst_alpha_blend_factor,
                ] {
                    ensure!(
                        !matches!(
                            factor,
                            F::CONSTANT_COLOR
                                | F::ONE_MINUS_CONSTANT_COLOR
                                | F::CONSTANT_ALPHA
                                | F::ONE_MINUS_CONSTANT_ALPHA
                                | F::SRC1_COLOR
                                | F::ONE_MINUS_SRC1_COLOR
                                | F::SRC1_ALPHA
                                | F::ONE_MINUS_SRC1_ALPHA
                        ),
                        "MV-14 unsupported blend factor {factor:?} at attachment {slot}"
                    );
                }
            }
            Ok(blend)
        })
        .collect()
}

fn read_only(
    depth: &state::DepthStencilState,
) -> Result<vk::PipelineDepthStencilStateCreateInfo<'static>> {
    ensure!(!depth.depth_bounds, "MV-14 depth bounds lack a producer");
    ensure!(
        !(depth.depth_test && depth.depth_write),
        "MV-14 depth writes to read-only attachment"
    );
    let effectless = |face: &state::StencilFace| {
        face.compare == vk::CompareOp::ALWAYS
            && [face.fail, face.depth_fail, face.pass]
                .into_iter()
                .all(|op| op == vk::StencilOp::KEEP)
    };
    ensure!(
        !depth.stencil_test
            || (effectless(&depth.front) && (!depth.two_sided || effectless(&depth.back))),
        "MV-14 active stencil operation on read-only attachment {depth:?}"
    );
    // Inactive stencil operands have no effect, even when they have no Vulkan encoding.
    Ok(vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(depth.depth_test)
        .depth_compare_op(depth.depth_compare)
        .depth_write_enable(false)
        .stencil_test_enable(false))
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Key {
    color: state::ColorBlendState,
    raster: state::RasterState,
    depth: state::DepthStencilState,
    formats: Vec<vk::Format>,
    depth_format: vk::Format,
    topology: vk::PrimitiveTopology,
}

pub(super) fn with_fixed<T>(
    image: usize,
    state: &PipelineState,
    multiplier: u32,
    targets: &Targets,
    callback: impl FnOnce(Key, &binder::FixedGraphics<'_>) -> Result<T>,
) -> Result<T> {
    let key = snapshot(image, state, multiplier, targets)?;
    let (_, enabled) = crate::vk_device::try_shader_device().context("MV-14 graphics device")?;
    from_snapshot(key, enabled.independent_blend(), callback)
}

pub(super) fn snapshot(
    image: usize,
    state: &PipelineState,
    multiplier: u32,
    targets: &Targets,
) -> Result<Key> {
    let topology = topology(state.layout, multiplier)?;
    let mut formats = vec![format(&targets.colour)?];
    if let Some(second) = &targets.secondary {
        formats.push(format(second)?);
    }
    let depth_format = format(&targets.depth)?;
    ensure!(
        sv_core::startup_core_win32::title_image().is_some_and(|(base, _)| base == image),
        "MV-14 state registry unavailable for image {image:#x}"
    );
    // SAFETY: checked the live image above. Each registry checks its own interner.
    let (color, raster, depth) = unsafe {
        (
            state::color_state(image, state.blend.into())?,
            state::raster_state(image, state.rasterizer.into())?,
            state::depth_state(image, state.depth_stencil.into())?,
        )
    };
    let color = color.with_context(|| format!("MV-14 missing blend state {}", state.blend))?;
    let raster =
        raster.with_context(|| format!("MV-14 missing raster state {}", state.rasterizer))?;
    let depth =
        depth.with_context(|| format!("MV-14 missing depth state {}", state.depth_stencil))?;
    ensure!(
        raster.polygon_mode == vk::PolygonMode::FILL
            && !raster.bias_enabled()
            && !raster.depth_clamp
            && !raster.conservative
            && !raster.overestimate
            && raster.opaque_flags == 0,
        "MV-14 unsupported raster state {} {raster:?}",
        state.rasterizer
    );
    Ok(Key { color, raster, depth, formats, depth_format, topology })
}

pub(super) fn from_snapshot<T>(
    key: Key,
    independent: bool,
    callback: impl FnOnce(Key, &binder::FixedGraphics<'_>) -> Result<T>,
) -> Result<T> {
    let Key { color, raster, depth, formats, depth_format, topology } = key.clone();
    // Like the range-81 recorder, bind both aspects for combined formats.
    let stencil_format = match depth_format {
        vk::Format::D16_UNORM_S8_UINT
        | vk::Format::D24_UNORM_S8_UINT
        | vk::Format::D32_SFLOAT_S8_UINT => depth_format,
        vk::Format::D16_UNORM | vk::Format::X8_D24_UNORM_PACK32 | vk::Format::D32_SFLOAT => {
            vk::Format::UNDEFINED
        }
        _ => bail!("MV-14 incompatible depth format {depth_format:?}"),
    };
    let depth = read_only(&depth)?;
    // VS6348 emits 0,1,2 then 1,2,3. One half has opposite winding.
    ensure!(
        raster.cull_mode == vk::CullModeFlags::NONE,
        "MV-14 tile pairs require both windings, got {:?}",
        raster.cull_mode
    );
    let blend = attachments(&color, &formats, independent)?;
    callback(
        key,
        &binder::FixedGraphics {
            vertex_bindings: &[],
            vertex_attributes: &[],
            topology,
            raster: binder::FixedGraphics::fill(raster.cull_mode, raster.front_face),
            blend: &blend,
            blend_constants: [0.0; 4],
            depth: &depth,
            color_formats: &formats,
            depth_format,
            stencil_format,
            samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vertex_id_triangle_pairs() -> Result<()> {
        assert_eq!(topology(0, 6)?, vk::PrimitiveTopology::TRIANGLE_LIST);
        assert!(topology(0, 3).is_err());
        assert!(topology(1, 6).is_err());
        assert!(topology(0, 0).is_err());
        Ok(())
    }

    #[test]
    fn depth_write_bit_is_inert_only_when_testing_is_off() -> Result<()> {
        let mut depth = state::DepthStencilState::from_key(&[0; 24])?;
        depth.depth_write = true;
        assert_eq!(read_only(&depth)?.depth_write_enable, vk::FALSE);
        depth.depth_test = true;
        assert!(read_only(&depth).is_err());
        depth.depth_write = false;
        depth.depth_compare = vk::CompareOp::GREATER;
        depth.stencil_test = true;
        depth.front.compare = vk::CompareOp::ALWAYS;
        depth.front.fail = vk::StencilOp::KEEP;
        depth.front.pass = vk::StencilOp::KEEP;
        depth.front.depth_fail = vk::StencilOp::KEEP;
        let ds = read_only(&depth)?;
        assert_eq!(ds.depth_compare_op, vk::CompareOp::GREATER);
        assert_eq!(ds.stencil_test_enable, vk::FALSE);
        depth.two_sided = true;
        depth.back = depth.front;
        depth.back.pass = vk::StencilOp::REPLACE;
        assert!(read_only(&depth).is_err());
        depth.stencil_test = false;
        depth.depth_bounds = true;
        assert!(read_only(&depth).is_err());
        Ok(())
    }

    #[test]
    fn independent_integer_target_must_be_unblended() -> Result<()> {
        use vk::BlendFactor as F;
        let formats = [vk::Format::R16G16B16A16_SFLOAT, vk::Format::R32_UINT];
        let mut color = state::ColorBlendState::from_key(&[0; 68])?;
        let add = state::BlendEq {
            src: F::ONE,
            dst: F::ONE,
            op: vk::BlendOp::ADD,
        };
        color.blends[0] = Some(state::AttachmentBlend {
            color: add,
            alpha: add,
        });
        color.masks[0] = 15;
        color.masks[1] = 1;
        let blend = attachments(&color, &formats, true)?;
        assert_eq!(blend[0].blend_enable, vk::TRUE);
        assert_eq!(blend[1].color_write_mask, vk::ColorComponentFlags::R);
        assert!(attachments(&color, &formats, false).is_err());
        color.blends[1] = color.blends[0];
        let split = attachments(&color, &formats, true)?;
        assert_eq!(split[0].blend_enable, vk::TRUE);
        assert_eq!(split[0].dst_color_blend_factor, F::ONE);
        assert_eq!(split[1].blend_enable, vk::FALSE);
        assert_eq!(split[1].color_write_mask, vk::ColorComponentFlags::R);
        color.masks[1] = color.masks[0];
        assert!(attachments(&color, &formats, false).is_err());
        color.masks[1] = 0;
        assert!(attachments(&color, &formats, true)?[1].color_write_mask.is_empty());
        assert_eq!(attachments(&color, &formats[..1], false)?.len(), 1);
        for factor in [F::CONSTANT_ALPHA, F::ONE_MINUS_SRC1_COLOR] {
            color.blends[0].as_mut().unwrap().alpha.dst = factor;
            assert!(attachments(&color, &formats[..1], false).is_err());
        }
        Ok(())
    }
}
