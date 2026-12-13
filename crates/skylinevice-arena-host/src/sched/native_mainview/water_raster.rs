//! 065143DD invokes 062D9FD0 with two colors and the cleared scene depth.
//! 062DA3A1 selects by receiver+F0h after the queue and patch tests.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_output::startup_row180_passtables::selected_pass,
    startup_reader_chokes::{ImageRole, NativeBinding},
    startup_sv_pixel_binding::{lower_pass_stage_with_features, lower_stage_with_reflection},
    vk_device::{self, EnabledShaderFeatures},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::{color_attachment, water_scene_depth_attachment};
use sv_shader::{Lowered, Options, reflect::ReflectOptions};
const NAME: &str = "water_micro_geom_renderer";
const COLORS: [vk::Format; 2] = [vk::Format::R16_UINT, vk::Format::R16G16_SFLOAT];

pub(super) fn lower_pixel(
    db: &EffectReadiness,
    variation: usize,
    formats: [vk::Format; 2],
    enabled: EnabledShaderFeatures,
) -> Result<Lowered> {
    // 0386DACA uses engine format 39h, 0386B05D uses 22h. Never
    // infer unsigned shader output just from the number of attachments.
    ensure!(
        formats == COLORS,
        "WMG_RasterizeHW color formats {formats:?}"
    );
    let effect = db.effect(NAME).context("water effect")?;
    let tech = effect.techniques.get(4).context("water selector")?;
    ensure!(
        effect.ordinal == 850 && &db.catalog().bytes()[tech.name.clone()] == b"WMG_RasterizeHW",
        "wrong water technique"
    );
    let pass = effect
        .pass(4, variation)
        .context("invalid raster variation")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(ps),
        ..
    } = pass.stages
    else {
        bail!("missing raster stage")
    };
    let expected = [6826, 6826, 6827, 6828, 6828, 6829, 6829]
        .get(variation)
        .context("unknown raster variant")?;
    ensure!(
        pass.ordinal == 11 + variation
            && (vertex.family, vertex.ordinal) == (0, 6763 + variation as u32)
            && (ps.family, ps.ordinal) == (1, *expected),
        "unexpected water raster pair {vertex:?} {ps:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, ps)?;
    let hints = ReflectOptions {
        uint16_color_targets: 1,
        ..Default::default()
    };
    lower_stage_with_reflection(&input, &Options::default(), &hints, enabled)
}

fn target(m: &dyn TitleMemory, image: usize, cell: u32, depth: bool) -> Result<NativeBinding> {
    let wrapper = m.global_ptr(cell)?;
    ensure!(wrapper != 0, "absent wrapper {cell:x}");
    let root = m.u64_at(wrapper + 8)? as usize;
    let binding = if depth {
        water_scene_depth_attachment(image, root, wrapper)?.map(|p| p.0)
    } else {
        color_attachment(image, root, wrapper)?
    };
    binding
        .with_context(|| format!("no keyed attachment {cell:x} wrapper={wrapper:x} root={root:x}"))
}

fn indirect(
    m: &dyn TitleMemory,
    image: usize,
    receiver: usize,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    let root = m.u64_at(receiver + 0xd0)? as usize;
    let record = m.u64_at(receiver + 0xd8)? as usize;
    let (b, usage) = crate::startup_prim_grid_roots::dedicated_root(image, root)
        .context("missing raster arguments")?;
    let a = sv_prim::startup_prim_rawview::acquire(image, record)?
        .context("missing cull output alias")?;
    ensure!(
        usage.contains(vk::BufferUsageFlags::INDIRECT_BUFFER)
            && a.buffer == b.buffer
            && a.root == root
            && a.backing_generation == b.generation
            && a.offset == b.base
            && a.shader_offset == 0
            && a.range == 96
            && b.size == 96
            && b.base % 4 == 0,
        "raster arguments disagree with cull output"
    );
    Ok(crate::startup_reader_draws::BufferSlice {
        buffer: b.buffer,
        offset: b.base,
        range: b.size,
        lease: b.lease,
    })
}

pub(super) fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    receiver: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
) -> Result<()> {
    let variation = usize::from(m.u8_at(receiver + 0xf0)?);
    let selector = usize::from(m.u8_at(m.global(0x0B3D_3963))?);
    let (db, e, p) = selected_pass(image, m.global_ptr(0x0B3D_3958)?, selector, variation)
        .with_context(|| format!("water raster selector={selector} variation={variation}"))?;
    ensure!(
        selector == 4 && e == 850 && p == 11 + variation,
        "unhandled water raster {selector}/{variation} {e}/{p}"
    );
    let pass = db
        .effect(NAME)
        .and_then(|e| e.pass(selector, variation))
        .context("missing raster pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(ps),
        ..
    } = pass.stages
    else {
        bail!("non-graphics raster pass")
    };
    let (_, enabled) = vk_device::try_shader_device().context("raster device")?;
    let targets = [0x0BF6_3D98, 0x0D6F_ABE0, 0x0BF6_3DB8]
        .map(|cell| target(m, image, cell, cell == 0x0BF6_3DB8));
    let args = indirect(m, image, receiver);
    let vs = lower_pass_stage_with_features(&db, &pass.stages, vertex, enabled);
    let pixel = (|| -> Result<Lowered> {
        let mut formats = [vk::Format::UNDEFINED; 2];
        for i in 0..2 {
            let Ok(NativeBinding::Image {
                role: ImageRole::Color,
                format,
                ..
            }) = &targets[i]
            else {
                bail!("missing color {i}")
            };
            formats[i] = *format;
        }
        lower_pixel(&db, variation, formats, enabled)
    })();
    use crate::startup_reader_draws::Table;
    use crate::startup_sv_pixel_binding::binder::{self, PassUserData, StageProgram};
    use sv_prim::bind_tables::SlotClass;
    let effect = db.effect(NAME).context("water effect")?;
    let link = crate::startup_native_pass_slots::link_graphics_pass(
        &db,
        effect,
        NAME,
        p,
        &mut |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash),
    )?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let keys = link.keys();
    let range = ctx.current_range().context("missing raster range")?;
    let tls = super::services::job_env()?.tls;
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| {
            b.as_any_mut()
                .downcast_mut::<super::services::ArenaBindTables>()
        })
        .context("water raster tables")?
        .tables;
    let mut slots = Vec::new();
    for k in &keys {
        let class = match k.table {
            Table::A | Table::B => SlotClass::C0,
            Table::C | Table::D => SlotClass::C12,
            Table::F => SlotClass::C3,
        };
        let bound = tables.gfx.get(class, usize::from(k.slot));
        slots.push(format!(
            "{}+{:x} {:?}{}={bound:?}",
            link.user[k.stage as usize],
            u32::from(k.dword) * 8,
            k.table,
            k.slot
        ));
    }
    let mut resources = None;
    let plan = (|| -> Result<_> {
        let mut programs = Vec::new();
        for (stage, flags, shader) in [
            (vertex, vk::ShaderStageFlags::VERTEX, &vs),
            (ps, vk::ShaderStageFlags::FRAGMENT, &pixel),
        ] {
            let lowered = shader
                .as_ref()
                .map_err(|_| anyhow::anyhow!("stage {stage:?} unavailable"))?;
            let reflection = &db
                .stage(stage)
                .and_then(|s| s.program.as_ref())
                .context("water header")?
                .reflection;
            programs.push(StageProgram {
                flags,
                lowered,
                user_end: reflection.user_data_dwords.end,
                vertex_tables: [8usize, 10]
                    .iter()
                    .filter_map(|&k| reflection.direct_user_dwords[k])
                    .collect(),
            });
        }
        let plan = binder::plan_with_inline(&user, &keys, &programs)?;
        let modules = binder::relocated_modules(&plan, &programs)?;
        resources = Some(
            super::water_raster_resources::Owner {
                m,
                image,
                tls,
                receiver,
                pass: range,
                tables,
                users: &link.user,
                frame,
                variation,
            }
            .acquire(&plan, &programs),
        );
        Ok((
            modules.len(),
            plan.bindings.len(),
            plan.owner_claims,
            plan.value_dwords,
        ))
    })();
    let leased = resources.as_ref().map(|r| {
        (
            r.native.len(),
            r.placed.len(),
            r.pairs.is_some(),
            r.bank.as_ref().map(|b| (b.samples.len(), b.bank.rows)),
            &r.strides,
            &r.errors,
        )
    });
    let config = m.u64_at(m.global(0x0BF6_3DF8) + variation * 8)?;
    let state = [0x0BF5_F510, 0x0BF5_F512, 0x0BF5_F514].map(|cell| m.u8_at(m.global(cell)));
    let describe = |s: Result<Lowered>| s.map(|x| (x.key, x.descriptors.len()));
    bail!(
        "WMG_RasterizeHW needs graphics binding and indirect draw at 062DA439 variation={variation} pass={p} {vertex:?}/{ps:?} args={:?} targets={targets:?} VS={:?} PS={:?} config={config:x} state={state:?} leased={leased:?} plan={plan:?} slots={slots:?}",
        args.map(|v| (v.buffer, v.offset, v.range)),
        describe(vs),
        describe(pixel)
    )
}
