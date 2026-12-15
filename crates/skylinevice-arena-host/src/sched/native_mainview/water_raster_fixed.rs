//! Fixed state for the water scene and orthographic strips.
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_sv_pixel_binding::binder;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use sv_prim::startup_state_registry as state;

fn state_ids(m: &dyn TitleMemory, variation: usize) -> Result<(u16, u16, u8)> {
    // 062DA3A1 selects one of technique 4's seven configurations. 062DA3D5
    // passes the record to 0197A7F0. Its override IDs follow the vertex recipe.
    ensure!(
        variation < 7,
        "WMG raster variation {variation} outside technique 4"
    );
    let record = m.u64_at(m.global(0x0BF6_3DF8) + variation * 8)? as usize;
    ensure!(
        record != 0,
        "invalid WMG raster configuration {record:#x} for variation {variation}"
    );
    record_ids(m, record)
}

pub(crate) fn record_ids(m: &dyn TitleMemory, record: usize) -> Result<(u16, u16, u8)> {
    record
        .checked_add(0x1c)
        .context("water state record overflow")?;
    Ok((
        m.u16_at(record + 0x18)?,
        m.u16_at(record + 0x1a)?,
        m.u8_at(record + 0x1c)?,
    ))
}

fn ortho_ids(m: &dyn TitleMemory) -> Result<(u16, u16, u8)> {
    // 0369F4BE copies the record pointer passed to 062CFC70. A null
    // override leaves the defaults from 0195B889..0195B915 selected.
    let record = m.global_ptr(0x0BF6_92D8)?;
    if record != 0 {
        return record_ids(m, record);
    }
    Ok((
        m.u16_at(m.global(0x0BF6_92A4))?,
        m.u16_at(m.global(0x0BF6_92A6))?,
        m.u8_at(m.global(0x0BF6_92A8))?,
    ))
}

// Integer attachments take the exported value directly. A broadcast blend
// equation still applies to the floating-point surface in the same pass.
fn attachments(
    color: &state::ColorBlendState,
    independent: bool,
) -> Result<[vk::PipelineColorBlendAttachmentState; 2]> {
    let ids = vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(color.attachment(0).color_write_mask);
    let surface = color.attachment(1);
    ensure!(
        independent
            || (surface.blend_enable == vk::FALSE
                && ids.color_write_mask == surface.color_write_mask),
        "WMG attachment states require independentBlend"
    );
    Ok([ids, surface])
}

pub(crate) fn color_and_raster(
    image: usize,
    color_id: u16,
    raster_id: u8,
) -> Result<(state::ColorBlendState, state::RasterState)> {
    ensure!(
        sv_core::startup_core_win32::title_image().is_some_and(|(base, _)| base == image),
        "WMG state registry unavailable for image {image:#x}"
    );
    // SAFETY: the live title base was checked above. Each registry lookup
    // checks the ID against its own interner before decoding the state key.
    let (color, raster) = unsafe {
        (
            state::color_state(image, color_id.into()),
            state::raster_state(image, raster_id.into()),
        )
    };
    let color = color?.with_context(|| format!("WMG missing color state {color_id}"))?;
    let raster = raster?.with_context(|| format!("WMG missing raster state {raster_id}"))?;
    ensure!(
        raster.polygon_mode == vk::PolygonMode::FILL
            && !raster.bias_enabled()
            && !raster.depth_clamp
            && !raster.conservative && !raster.overestimate
            && raster.opaque_flags == 0,
        "WMG unsupported raster state {raster_id}: {raster:?}"
    );
    ensure!(
        color.opaque_head == 0 && !color.dual_source,
        "WMG unsupported color flags {color_id}: {color:?}"
    );
    Ok((color, raster))
}

/// The caller retains the returned pipeline through the indirect draw's last GPU use.
pub(super) fn build(
    m: &dyn TitleMemory,
    image: usize,
    variation: usize,
    device: &Device,
    plan: &binder::BindPlan,
    stages: &[binder::LoweredStage],
    enabled: EnabledShaderFeatures,
) -> Result<binder::SvPipeline> {
    let (color_id, depth_id, raster_id) = state_ids(m, variation)?;
    let (color, raster) = color_and_raster(image, color_id, raster_id)?;
    // SAFETY: color_and_raster verified the active title and the registry
    // checks the depth interner before decoding the key.
    let depth = unsafe { state::depth_state(image, depth_id.into()) }?
        .with_context(|| format!("WMG missing depth state {depth_id}"))?;
    ensure!(
        !depth.stencil_test && !depth.depth_bounds && depth.opaque == [0; 4],
        "WMG unsupported D32 state {depth_id}: {depth:?}"
    );
    // The integer target cannot blend. The second attachment can only use
    // equations independent of the context's separate blend constant register.
    if let Some(blend) = color.blends[1] {
        use vk::BlendFactor as F;
        for eq in [blend.color, blend.alpha] {
            ensure!(
                ![eq.src, eq.dst].iter().any(|&f| matches!(
                    f,
                    F::CONSTANT_COLOR
                        | F::ONE_MINUS_CONSTANT_COLOR
                        | F::CONSTANT_ALPHA
                        | F::ONE_MINUS_CONSTANT_ALPHA
                )),
                "WMG color state {color_id} needs context blend constants"
            );
        }
    }
    let blend = attachments(&color, enabled.independent_blend())?;
    let depth = depth.to_vk()?;
    let fixed = binder::FixedGraphics {
        vertex_bindings: &[],
        vertex_attributes: &[],
        topology: vk::PrimitiveTopology::TRIANGLE_STRIP,
        raster: binder::FixedGraphics::fill(raster.cull_mode, raster.front_face),
        blend: &blend,
        blend_constants: [0.0; 4],
        depth: &depth,
        color_formats: &[vk::Format::R16_UINT, vk::Format::R16G16_SFLOAT],
        depth_format: vk::Format::D32_SFLOAT,
        stencil_format: vk::Format::UNDEFINED,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    // SAFETY: the caller passes the active renderer's enabled feature snapshot
    // and retains the pipeline with the recording.
    unsafe { binder::build_graphics(device, plan, stages, &fixed, enabled) }
}

fn ortho_format(format: vk::Format) -> bool {
    // Only color views with float exports (including normalized targets).
    // The acquired keyed attachment already owns any usage fallback.
    [
        0x02, 0x0a, 0x0b, 0x0d, 0x10, 0x15, 0x1a, 0x1c, 0x1d, 0x1f, 0x22, 0x23, 0x25, 0x29, 0x31,
        0x33, 0x36, 0x38, 0x3a, 0x3d, 0x3f, 0x43,
    ]
    .into_iter()
    .filter_map(|code| sv_vkcore::vk_formats::engine_format_to_vk(code, 0))
    .any(|mapped| mapped.format == format)
}

pub(super) fn build_ortho(
    m: &dyn TitleMemory,
    image: usize,
    format: vk::Format,
    device: &Device,
    plan: &binder::BindPlan,
    stages: &[binder::LoweredStage],
    enabled: EnabledShaderFeatures,
) -> Result<binder::SvPipeline> {
    ensure!(
        ortho_format(format),
        "WMG orthographic float color target {format:?}"
    );
    ensure!(
        stages.len() == 2
            && stages[0].flags == vk::ShaderStageFlags::VERTEX
            && stages[1].flags == vk::ShaderStageFlags::FRAGMENT
            && stages[1]
                .lowered
                .outputs
                .iter()
                .filter(|o| o.builtin.is_none())
                .map(|o| o.location)
                .eq([0]),
        "WMG orthographic strip requires VS and PS with one color export"
    );
    let (color_id, _, raster_id) = ortho_ids(m)?;
    let (color, raster) = color_and_raster(image, color_id, raster_id)?;
    // 0195BFF6 deselects the depth target, regardless of the depth state ID.
    let depth = vk::PipelineDepthStencilStateCreateInfo::default();
    let fixed = binder::FixedGraphics {
        vertex_bindings: &[],
        vertex_attributes: &[],
        topology: vk::PrimitiveTopology::TRIANGLE_STRIP,
        raster: binder::FixedGraphics::fill(raster.cull_mode, raster.front_face),
        blend: &[color.attachment(0)],
        blend_constants: [1.0; 4],
        depth: &depth,
        color_formats: &[format],
        depth_format: vk::Format::UNDEFINED,
        stencil_format: vk::Format::UNDEFINED,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    // SAFETY: the renderer supplies its enabled features and retains the
    // linked shaders and graphics pipeline through the recorded strip.
    unsafe { binder::build_graphics(device, plan, stages, &fixed, enabled) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn ortho_null_falls_back_and_override_replaces_all_three_ids() -> Result<()> {
        let mut m = FakeMemory::default();
        let ptr = m.global(0x0BF6_92D8);
        m.put_u64(ptr, 0)?;
        m.write(m.global(0x0BF6_92A4), &[1, 2, 3, 4, 5, 0xff])?;
        assert_eq!(ortho_ids(&m)?, (0x0201, 0x0403, 5));
        m.put_u64(ptr, 0x2000)?;
        m.write(0x2018, &[6, 7, 0, 0, 9, 0xff])?;
        assert_eq!(ortho_ids(&m)?, (0x0706, 0, 9));
        m.put_u64(ptr, u64::MAX)?;
        assert!(ortho_ids(&m).is_err());
        Ok(())
    }

    #[test]
    fn ortho_color_requires_float_exports() {
        assert!(ortho_format(vk::Format::R16_SFLOAT));
        assert!(ortho_format(vk::Format::R8_UNORM));
        assert!(!ortho_format(vk::Format::R16_UINT));
        assert!(!ortho_format(vk::Format::D32_SFLOAT));
        assert!(!ortho_format(vk::Format::UNDEFINED));
    }

    #[test]
    fn broadcast_blend_preserves_integer_ids_and_surface_equation() -> Result<()> {
        let color = state::ColorBlendState {
            independent_targets: false,
            blends: [Some(state::default_blends()[0]); 8],
            masks: [3; 8],
            dual_source: false,
            opaque_head: 0,
        };
        assert!(attachments(&color, false).is_err());
        let [ids, surface] = attachments(&color, true)?;
        assert_eq!(ids.blend_enable, vk::FALSE);
        assert_eq!(ids.color_write_mask.as_raw(), 3);
        assert_eq!(surface.blend_enable, vk::TRUE);
        assert_eq!(
            surface.src_color_blend_factor,
            color.attachment(1).src_color_blend_factor
        );
        Ok(())
    }

    #[test]
    fn configuration_uses_selected_record_and_independent_id_widths() -> Result<()> {
        let mut m = FakeMemory::default();
        let table = m.global(0x0BF6_3DF8);
        m.put_u64(table, 0)?;
        m.put_u64(table + 8, 0x1000)?;
        m.write(0x1018, &[0x34, 0x12, 0x78, 0x56, 9, 0xff])?;
        assert_eq!(state_ids(&m, 1)?, (0x1234, 0x5678, 9));
        assert!(state_ids(&m, 0).is_err());
        assert!(state_ids(&m, 7).is_err());
        Ok(())
    }
}
