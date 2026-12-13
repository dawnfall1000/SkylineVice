//! 062DC9E8..062DCA0F selects the optional water list with variation 3 * mode.
//! Keep the VS and PS together for flat and interpolated reads of one attribute.
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_native_pass_slots::{USER_LAYOUT_BYTES, engine_semantic_id, link_graphics_pass},
    startup_output::startup_row180_passtables::selected_pass,
    startup_sv_pixel_binding::{
        binder::{self, BindPlan, PassUserData},
        lower_stage,
    },
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{Lowered, Options, fxdb::pass_stage_input};

const NAME: &str = "water_micro_geom_renderer";
const TECHNIQUE: usize = 5;
const PAIRS: [(u32, u32); 15] = [
    (6770, 6830),
    (6771, 6831),
    (6772, 6831),
    (6773, 6832),
    (6774, 6833),
    (6775, 6833),
    (6776, 6834),
    (6777, 6835),
    (6778, 6835),
    (6779, 6836),
    (6780, 6837),
    (6781, 6837),
    (6773, 6838),
    (6774, 6839),
    (6775, 6839),
];

pub(super) fn lower(
    db: &EffectReadiness,
    variation: usize,
    enabled: EnabledShaderFeatures,
) -> Result<(Lowered, Lowered)> {
    let &(vs, ps) = PAIRS
        .get(variation)
        .context("unknown orthographic water variation")?;
    let effect = db.effect(NAME).context("water effect")?;
    let tech = effect
        .techniques
        .get(TECHNIQUE)
        .context("orthographic technique")?;
    ensure!(
        effect.ordinal == 850
            && &db.catalog().bytes()[tech.name.clone()] == b"WMG_RasterizeOrthographic",
        "wrong orthographic water technique"
    );
    let pass = effect
        .pass(TECHNIQUE, variation)
        .context("missing orthographic water pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = pass.stages
    else {
        bail!("missing orthographic water stages")
    };
    ensure!(
        pass.ordinal == 18 + variation
            && (vertex.family, vertex.ordinal) == (0, vs)
            && (pixel.family, pixel.ordinal) == (1, ps),
        "unexpected orthographic water pair {vertex:?} {pixel:?}"
    );
    let v = pass_stage_input(db, &pass.stages, vertex)?;
    let p = pass_stage_input(db, &pass.stages, pixel)?;
    let defaults = Options::default();
    lower_stage(&p, &defaults, enabled, |pixel, opts| {
        sv_shader::lower_graphics_pair(&v, pixel, &defaults, opts)
    })
    .with_context(|| format!("WMG_RasterizeOrthographic VS{vs} PS{ps}"))
}

pub(super) struct Prepared {
    pub(super) plan: BindPlan,
    pub(super) stages: Vec<binder::LoweredStage>,
    pub(super) users: [u8; USER_LAYOUT_BYTES],
}

pub(super) fn plan(
    image: usize,
    selector: usize,
    variation: usize,
    enabled: EnabledShaderFeatures,
) -> Result<Prepared> {
    let m = ImageMemory::live()?;
    let (db, e, p) = selected_pass(image, m.global_ptr(0x0B3D_3958)?, selector, variation)
        .with_context(|| format!("water orthographic selector={selector} variation={variation}"))?;
    ensure!(
        selector == TECHNIQUE && e == 850 && variation < PAIRS.len() && p == 18 + variation,
        "unhandled water orthographic {selector}/{variation} {e}/{p}"
    );
    let (vs, ps) = lower(&db, variation, enabled)?;
    let effect = db.effect(NAME).context("water effect")?;
    let pass = effect
        .pass(selector, variation)
        .context("missing orthographic water pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = pass.stages
    else {
        bail!("missing orthographic water stages")
    };
    let link = link_graphics_pass(&db, effect, NAME, p, &mut |class, hash| {
        engine_semantic_id(image, class, hash)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let mut stages = Vec::with_capacity(2);
    for (stage, flags, shader) in [
        (vertex, vk::ShaderStageFlags::VERTEX, vs),
        (pixel, vk::ShaderStageFlags::FRAGMENT, ps),
    ] {
        let reflection = &db
            .stage(stage)
            .and_then(|s| s.program.as_ref())
            .context("water orthographic header")?
            .reflection;
        stages.push(binder::LoweredStage {
            flags,
            lowered: std::sync::Arc::new(shader),
            user_end: reflection.user_data_dwords.end,
            vertex_tables: [8usize, 10]
                .iter()
                .filter_map(|&k| reflection.direct_user_dwords[k])
                .collect(),
        });
    }
    let programs = stages
        .iter()
        .map(binder::LoweredStage::program)
        .collect::<Vec<_>>();
    let plan = binder::plan_with_inline(&user, &link.keys(), &programs)?;
    Ok(Prepared {
        plan,
        stages,
        users: link.user,
    })
}

pub(super) fn record(
    m: &ImageMemory,
    env: super::services::JobEnv,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    frame: sv_frame::FrameGeneration,
    receiver: usize,
    view: usize,
    count: u32,
    target: crate::startup_reader_chokes::NativeBinding,
) -> Result<()> {
    use crate::{
        startup_reader_chokes::{ImageRole, NativeBinding},
        vk_device,
    };
    use sv_frame::frame_graph::JobServices;
    let NativeBinding::Image {
        format,
        role: ImageRole::Color,
        ..
    } = &target
    else {
        bail!("missing water color view")
    };
    let format = *format;
    let image = env.image;
    let range = ctx.current_range().context("missing grid range")?;
    let selector = usize::from(m.u8_at(m.global(0x0B3D_3964))?);
    let (_, enabled) = vk_device::try_shader_device().context("grid device")?;
    let variation = 9;
    let linked = plan(image, selector, variation, enabled);
    let JobServices { binds, declare, .. } = &mut ctx.services;
    let tables = &mut binds
        .as_deref_mut()
        .and_then(|b| {
            b.as_any_mut()
                .downcast_mut::<super::services::ArenaBindTables>()
        })
        .context("grid tables")?
        .tables;
    let accesses = declare.as_deref_mut().context("grid declarations")?;
    let rotating = super::water_patch_inputs::publish_rotating(
        m,
        env.tls,
        receiver,
        tables,
        |key, span, kind| accesses.declare_title(0, key, span, kind),
    );
    let Prepared {
        plan,
        stages,
        users,
    } = linked.with_context(|| {
        format!("grid selector={selector} target={format:?} rotating={rotating:?}")
    })?;
    rotating?;
    let programs = stages
        .iter()
        .map(binder::LoweredStage::program)
        .collect::<Vec<_>>();
    let inputs = super::water_raster_resources::Owner {
        m,
        image,
        tls: env.tls,
        receiver,
        pass: range,
        tables,
        users: &users,
        frame,
        variation,
    }
    .acquire_ortho(&plan, &programs, count);
    ensure!(
        inputs.errors.is_empty(),
        "water grid pass 27 {format:?} inputs {:?}, resolved {:?}, strides {:?}",
        inputs.errors,
        inputs.native.keys(),
        inputs.strides
    );
    let bank = inputs.bank.as_ref().context("missing grid image bank")?;
    let capacity = u32::try_from(bank.samples.len())?
        .checked_add(1)
        .context("grid bank overflow")?;
    ensure!(
        enabled.null_descriptor(),
        "grid image sentinel requires nullDescriptor"
    );
    let plan = binder::water_bank_plan(&plan, &programs, capacity, &inputs.strides)?;
    let scalar = crate::startup_native_pass_slots::linked_scalar_window(&users);
    ensure!(scalar == Some((6, 1)), "orthographic water scalar range {scalar:?}");
    let pushes = plan.push(|flags, dword| {
        // 062DCA06 supplies first row zero to 062CFC70. 062CFCAF
        // saves R8D, and 062CFD75..83 writes that one dword at index 0.
        if flags == vk::ShaderStageFlags::VERTEX && dword == 6 {
            return Some(0);
        }
        inputs
            .strides
            .get(&(flags.as_raw(), u32::from(dword)))
            .copied()
    })?;
    let device = vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    let pipeline =
        super::water_raster_fixed::build_ortho(m, image, format, &device, &plan, &stages, enabled)?;
    let sets = super::water_raster_sets::write(
        &device,
        image,
        pipeline.layouts.set_layout,
        &plan,
        &inputs,
    )?;
    let size = super::water_scene_targets::extent(m, view)?;
    let packet = super::water_raster_draw::Packet {
        sets,
        pipeline,
        inputs,
        draw: super::water_raster_draw::Draw::Grid {
            count,
            target,
            format,
        },
    };
    packet.record(ctx, image, frame, &plan, &pushes, size)
}
