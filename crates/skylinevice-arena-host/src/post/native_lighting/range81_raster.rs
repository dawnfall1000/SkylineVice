//! MV-15 raster draws on the range-81 attachments (brief O3): the horizon-lights indirect draw
//! (prelude P9/P10) and the per-record `im` pass-93 draws (R4).
//!
//! Both draw into what range 81 bound at 036B6A0F/036B6A89 ([`Range81Targets`]): color0
//! `[0BF1A3A0]` (load/store) and depth `[0D6663E0]` with depth flag 1, i.e. read-only depth:
//! `DEPTH_STENCIL_READ_ONLY_OPTIMAL`, `storeOp = NONE`, depth writes disabled in the pipeline
//! (VUID-vkCmdDraw-None-06886), barriers for `EARLY|LATE_FRAGMENT_TESTS` read only.
//!
//! Each draw owns its descriptor set (written from the S3 tables at record time, so a later
//! publication, e.g. the next im record's T block, never changes an earlier draw) and retains
//! it, its pipeline, the inputs and the geometry leases on the recording through its fence.
use crate::{
    native_mainview::{
        job::{log_once, services},
        range81_targets::Range81Targets,
        services::with_job_recording,
        water_raster_access,
        water_raster_resources::Inputs,
        water_raster_sets::{self, Sets},
    },
    startup_effect_readiness::{EffectReadiness, PassStages},
    startup_native_pass_slots::{engine_semantic_id, link_graphics_pass},
    startup_reader_chokes::{self as chokes, ImageRole, Lease, NativeBinding},
    startup_reader_draws::{BufferSlice, Table},
    startup_sv_pixel_binding::{
        binder::{self, BindPlan, PassUserData, SvPipeline},
        lower_stage,
    },
    vk_device::EnabledShaderFeatures,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};
use sv_prim::bind_tables::{Bound, SlotClass, resolve::transient_binding};
use sv_shader::{Options, fxdb::pass_stage_input};

/// A linked graphics pass: its bind plan and lowered VS/PS.
pub(crate) struct Program {
    pub(crate) plan: BindPlan,
    pub(crate) stages: Vec<binder::LoweredStage>,
}

/// Lower and link pass `ordinal` of effect `name` (a VS/PS pair).
pub(super) fn program(
    image: usize,
    db: &EffectReadiness,
    name: &'static str,
    ordinal: usize,
    enabled: EnabledShaderFeatures,
) -> Result<Program> {
    linked_program(db, name, ordinal, enabled, false, TileComponents::default(), &mut |class, hash| {
        engine_semantic_id(image, class, hash)
    })
}

/// Component choices for tiled fragment inputs whose selected view can change.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TileComponents {
    pub indexed_uint: bool,
    pub history_uint: bool,
    pub secondary_uint: bool,
    pub aux_uint: bool,
}

fn pixel_reflection(tiled: bool, components: TileComponents) -> sv_shader::reflect::ReflectOptions {
    let mut views = sv_shader::reflect::ReflectOptions::default();
    if tiled {
        // All 240 mounted recipes have SPI_SHADER_COL_FORMAT 0x14.
        // EXP MRT1.x supplies the raw word for scene 10 (R32_UINT).
        views.uint32_color_targets = 1 << 1;
        // The same side table as CS2705, relocated to USER2 in these draws.
        // 5414EF43 and 4A536606 are integer texel views. A60170D6 and
        // BC851C9B are R8_UINT and R16_UINT images. PS6175 shifts the
        // result of the +40 load (0B04) by 17 at 0B18.
        // City94 also binds A490 (+D0 placed) and A163 (+290 misc) as
        // R32_UINT, and B12 (+D00 texfamily) as R16_UINT. B395 (+FE0)
        // samples the active R16_UINT water image also used by CS289.
        // 00928B84 and 00928BDA publish the R32_UINT and R8_UINT
        // scene pair at USER2+9E0 and USER2+D60 from 041FF191/041FF0B9.
        // City111 resolved the exact indexed records for E6E82359
        // (R32_UINT) and F6EA1860 (R8_UINT) through 009289C0.
        for byte in [0x40, 0xc0, 0xd0, 0x290, 0x3a0, 0x4c0, 0x9e0, 0xc40, 0xd00, 0xd60, 0xf40, 0xfe0] {
            views.comp_hints.insert(sv_shader::ResourcePath::user(2, byte).key(), sv_shader::Comp::Uint);
        }
        // 041FD97D creates B95E05A2 as a 13-slice R32_UINT volume.
        // The fragment shader reads this view through table 1 (USER4).
        views.comp_hints.insert(sv_shader::ResourcePath::user(4, 0x100).key(), sv_shader::Comp::Uint);
        // 06300961 selects the C07 R16_UINT bank for B780 when enabled.
        // The opaque black fallback uses the default float component.
        if components.indexed_uint {
            views.comp_hints.insert(sv_shader::ResourcePath::user(4, 0xe0).key(), sv_shader::Comp::Uint);
        }
        // 0092D11C selects R32_UINT history for 812844E6 only when
        // B3EFE0C and B3EFEC0 are both 1. The direct texture reads as float.
        if components.history_uint {
            views.comp_hints.insert(sv_shader::ResourcePath::user(2, 0xce0).key(), sv_shader::Comp::Uint);
        }
        // FC3BDE55 uses the opposite R32_UINT bank from 063003E4 only
        // when enabled and populated. Its fallback reads as float.
        if components.secondary_uint {
            views.comp_hints.insert(sv_shader::ResourcePath::user(2, 0x360).key(), sv_shader::Comp::Uint);
        }
        // 28F6C2DF independently selects the R32_UINT image from 06328498.
        if components.aux_uint {
            views.comp_hints.insert(sv_shader::ResourcePath::user(2, 0x440).key(), sv_shader::Comp::Uint);
        }
    }
    views
}

/// MV-14 and MV-15 use the same paired VS/PS lowering and stride relocation.
pub(crate) fn linked_program(
    db: &EffectReadiness,
    name: &'static str,
    ordinal: usize,
    enabled: EnabledShaderFeatures,
    tiled: bool,
    components: TileComponents,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<Program> {
    let stages = lower_pair(db, name, ordinal, enabled, tiled, components)?;
    link_pair(db, name, ordinal, tiled, stages, semantic)
}

/// Pure mounted shader work. Guest semantic lookups stay on the renderer thread.
pub(crate) fn lower_pair(
    db: &EffectReadiness,
    name: &'static str,
    ordinal: usize,
    enabled: EnabledShaderFeatures,
    tiled: bool,
    components: TileComponents,
) -> Result<Vec<binder::LoweredStage>> {
    let effect = db.effect(name).with_context(|| format!("{name}: effect not in the mounted readiness"))?;
    let pass = effect.passes.get(ordinal).with_context(|| format!("{name}: no pass {ordinal}"))?;
    let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = pass.stages else {
        bail!("{name} pass {ordinal} is not a VS/PS pair")
    };
    let v = pass_stage_input(db, &pass.stages, vertex)?;
    let p = pass_stage_input(db, &pass.stages, pixel)?;
    let defaults = Options::default();
    let mut vertex_views = sv_shader::reflect::ReflectOptions::default();
    let pixel_views = pixel_reflection(tiled, components);
    if tiled {
        // VS6348 tests the group and material bit masks with v_and_b32 at
        // 017C and 0198. The third image participates in a float comparison.
        ensure!(vertex.ordinal == 6348 && sv_shader::fnv1a64(v.code) == 0x1af98648138fbbd0,
            "unexpected tile vertex program");
        for byte in [0x60, 0x80] {
            vertex_views.comp_hints.insert(sv_shader::ResourcePath::user(4, byte).key(), sv_shader::Comp::Uint);
        }
    }
    let (vs, ps) = lower_stage(&p, &defaults, enabled, |pixel, opts|
        sv_shader::lower_graphics_pair_with_reflection(&v, pixel, &defaults, opts, &vertex_views, &pixel_views))
        .with_context(|| format!("{name} pass {ordinal} {vertex:?}/{pixel:?}"))?;
    let mut stages = Vec::with_capacity(2);
    for (id, flags, shader) in [(vertex, vk::ShaderStageFlags::VERTEX, vs), (pixel, vk::ShaderStageFlags::FRAGMENT, ps)] {
        let reflection = &db
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .with_context(|| format!("{name}: missing stage header {id:?}"))?
            .reflection;
        stages.push(binder::LoweredStage {
            flags,
            lowered: Arc::new(shader),
            user_end: reflection.user_data_dwords.end,
            vertex_tables: [8usize, 10].iter().filter_map(|&k| reflection.direct_user_dwords[k]).collect(),
        });
    }
    Ok(stages)
}

pub(crate) fn link_pair(
    db: &EffectReadiness,
    name: &'static str,
    ordinal: usize,
    tiled: bool,
    stages: Vec<binder::LoweredStage>,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<Program> {
    let effect = db.effect(name).with_context(|| format!("{name}: effect not in the mounted readiness"))?;
    let link = link_graphics_pass(db, effect, name, ordinal, semantic)?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let programs = stages.iter().map(binder::LoweredStage::program).collect::<Vec<_>>();
    let plan = if tiled {
        binder::graphics_stride_plan(&user, &link.keys(), &programs, true)?
    } else {
        binder::range81_plan(&user, &link.keys(), &programs)?
    };
    Ok(Program { plan, stages })
}

#[cfg(test)]
#[test]
fn tiled_pixel_uint_hints_are_scoped_to_the_verified_user2_views() {
    use sv_shader::{Comp, ResourcePath};
    let tiled = pixel_reflection(true, TileComponents::default());
    for byte in [0x40, 0xc0, 0xd0, 0x290, 0x3a0, 0x4c0, 0x9e0, 0xc40, 0xd00, 0xd60, 0xf40, 0xfe0] {
        assert_eq!(tiled.comp_hints.get(&ResourcePath::user(2, byte).key()), Some(&Comp::Uint));
        assert!(!tiled.comp_hints.contains_key(&ResourcePath::user(0, byte).key()));
    }
    for byte in [0xe0, 0x280, 0x2a0, 0xce0, 0xd20, 0xfc0, 0x1000] {
        assert!(!tiled.comp_hints.contains_key(&ResourcePath::user(2, byte).key()));
    }
    assert!(pixel_reflection(false, TileComponents::default()).comp_hints.is_empty());
}

#[cfg(test)]
#[test]
fn tiled_pixel_views_have_independent_uint_hints() {
    use sv_shader::{Comp, ResourcePath};
    let tiled = pixel_reflection(true, TileComponents::default());
    let bank = ResourcePath::user(4, 0xe0).key();
    let history = ResourcePath::user(2, 0xce0).key(); // Fragment table zero is relocated to USER2.
    let secondary = ResourcePath::user(2, 0x360).key();
    let aux = ResourcePath::user(2, 0x440).key();
    let volume = ResourcePath::user(4, 0x100).key();
    for mask in 0..16 {
        let components = TileComponents {
            indexed_uint: mask & 1 != 0,
            history_uint: mask & 2 != 0,
            secondary_uint: mask & 4 != 0,
            aux_uint: mask & 8 != 0,
        };
        let mut hints = pixel_reflection(true, components).comp_hints;
        assert_eq!(hints.remove(&bank), components.indexed_uint.then_some(Comp::Uint));
        assert_eq!(hints.remove(&history), components.history_uint.then_some(Comp::Uint));
        assert_eq!(hints.remove(&secondary), components.secondary_uint.then_some(Comp::Uint));
        assert_eq!(hints.remove(&aux), components.aux_uint.then_some(Comp::Uint));
        assert_eq!(hints, tiled.comp_hints);
        assert!(pixel_reflection(false, components).comp_hints.is_empty());
    }
    assert_eq!(tiled.comp_hints.get(&volume), Some(&Comp::Uint));
    assert!(!tiled.comp_hints.contains_key(&ResourcePath::user(4, 0xa0).key()));
    assert!(!tiled.comp_hints.contains_key(&ResourcePath::user(2, 0x100).key()));
}

/// Formats the pipeline renders into: the range-81 color and depth views.
pub(super) fn target_formats(targets: &Range81Targets) -> Result<(vk::Format, vk::Format)> {
    let format = |b: &NativeBinding, role| match b {
        NativeBinding::Image { format, role: r, .. } if *r == role => Ok(*format),
        other => bail!("range-81 {role:?} target is {other:?}"),
    };
    Ok((format(&targets.color, ImageRole::Color)?, format(&targets.depth, ImageRole::Depth)?))
}

pub(super) fn has_stencil(format: vk::Format) -> bool {
    matches!(format, vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT)
}

/// The blend state may not read the context blend-constant register (no native owner of it).
pub(super) fn check_blend(blend: &vk::PipelineColorBlendAttachmentState, what: &str) -> Result<()> {
    use vk::BlendFactor as F;
    let constant = |f: F| matches!(f, F::CONSTANT_COLOR | F::ONE_MINUS_CONSTANT_COLOR | F::CONSTANT_ALPHA | F::ONE_MINUS_CONSTANT_ALPHA);
    ensure!(
        blend.blend_enable == vk::FALSE
            || ![blend.src_color_blend_factor, blend.dst_color_blend_factor, blend.src_alpha_blend_factor, blend.dst_alpha_blend_factor]
                .into_iter()
                .any(constant),
        "{what}: blend {blend:?} reads the context blend constants (no native owner)"
    );
    Ok(())
}

/// The resources the planned bindings name, resolved from the job's graphics tables now.
pub(super) fn acquire(ctx: &mut JobCtx<'_>, image: usize, program: &Program) -> Result<Inputs> {
    let plan = &program.plan;
    let stages = program.stages.iter().map(binder::LoweredStage::program).collect::<Vec<_>>();
    let (binds, _) = services(ctx).context("MV-15 draw: no job bind tables")?;
    let tables = &binds.tables;
    let mut native = BTreeMap::new();
    let mut errors = Vec::new();
    for b in &plan.bindings {
        if b.immutable.is_some() {
            continue;
        }
        let result = (|| -> Result<NativeBinding> {
            let k = b.slot.context("planned binding without an engine slot")?;
            let class = match k.table {
                Table::A | Table::B => SlotClass::C0,
                Table::C => SlotClass::C12,
                Table::F => SlotClass::C3,
                other => bail!("MV-15 draw resource in table {other:?}"),
            };
            let bound = tables.gfx.get(class, k.slot.into()).context("slot not bound")?;
            let n = match bound {
                Bound::Transient(t) => transient_binding(t),
                Bound::NativeSampledImage(f) | Bound::NativeBuffer(f) => f()?,
                Bound::NativeStorage(storage) => storage.binding(),
                Bound::Record(p) => {
                    let inline = if k.table == Table::A && binder::read_only_storage_buffer(plan, &stages, k) {
                        crate::native_geometry::mesh_route::resolve_bound_temporal(image, k, p.get())?
                    } else {
                        None
                    };
                    match inline {
                        Some(binding) => binding,
                        None => chokes::resolve_binding(image, p.get())?.with_context(|| format!("unresolved record {p:?}"))?,
                    }
                }
                other => bail!("unresolved input {other:?}"),
            };
            binder::check_native(b, &n)?;
            Ok(n)
        })();
        match result {
            Ok(n) => {
                native.insert(b.binding, n);
            }
            Err(e) => errors.push(format!("{:?}: {e:#}", b.slot)),
        }
    }
    ensure!(errors.is_empty(), "bindings {errors:?} (resolved {:?})", native.keys());
    Ok(Inputs::direct(native))
}

/// What one draw consumes besides its descriptor set.
pub(super) enum Kind {
    /// `RendererDrawIndexed(ctx, count, 0, 0)` of a row-180 unit mesh (24-byte vertices, UINT16).
    Indexed { vertex: vk::Buffer, index: vk::Buffer, count: u32 },
    /// `DrawIndirect` from GPU-written `{vertexCount, instanceCount, firstVertex, firstInstance}`.
    Indirect { args: BufferSlice },
}

/// Retained through the recording's fence (descriptor pool before layout and views).
pub(super) struct Packet {
    pub(super) sets: Sets,
    pub(super) pipeline: Arc<SvPipeline>,
    pub(super) inputs: Inputs,
    pub(super) leases: Vec<Lease>,
}

/// Write the draw's descriptor set from `inputs`.
pub(super) fn packet(image: usize, pipeline: Arc<SvPipeline>, plan: &BindPlan, inputs: Inputs, leases: Vec<Lease>) -> Result<Packet> {
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    let sets = water_raster_sets::write(&device, image, pipeline.layouts.set_layout, plan, &inputs)?;
    Ok(Packet { sets, pipeline, inputs, leases })
}

/// Record one draw on the range-81 attachments.
pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    image: usize,
    targets: &Range81Targets,
    packet: Packet,
    plan: &BindPlan,
    kind: Kind,
    label: &'static str,
) -> Result<()> {
    let command = *ctx.segment().with_context(|| format!("{label}: no job command segment"))?;
    let pushes = binder::range81_push(plan, &packet.inputs.native)?;
    let NativeBinding::Image { image: color_image, view: color_view, extent: color_extent, role: ImageRole::Color, .. } = &targets.color else {
        bail!("{label}: range-81 color is not a color attachment")
    };
    let NativeBinding::Image {
        image: depth_image,
        view: depth_view,
        format: depth_format,
        dimensions: depth_dims,
        extent: depth_extent,
        lease: depth_lease,
        role: ImageRole::Depth,
        ..
    } = &targets.depth
    else {
        bail!("{label}: range-81 depth is not a depth attachment")
    };
    let extent = vk::Extent2D { width: targets.viewport.width as u32, height: targets.viewport.height as u32 };
    ensure!(
        color_extent.width >= extent.width
            && color_extent.height >= extent.height
            && depth_extent.width >= extent.width
            && depth_extent.height >= extent.height,
        "{label}: attachments {color_extent:?} / {depth_extent:?} smaller than the viewport {extent:?}"
    );
    let v = targets.viewport;
    let stock_scissor = match targets.scissor {
        Some(r) => [r.offset.x, r.offset.y, r.extent.width as i32, r.extent.height as i32],
        None => {
            log_once("mv15-scissor-inherited", || {
                "MV-15: range-81 scissor gate not taken (stock inherits the context scissor); the native job has no \
                 scissor owner, so the full target rect is used"
                    .into()
            });
            [0, 0, extent.width as i32, extent.height as i32]
        }
    };
    let (viewport, scissor) =
        crate::startup_reader_pipelines::rectangles([v.x, v.y, v.width, v.height, v.min_depth, v.max_depth], stock_scissor, extent)?;
    let packet = Arc::new(packet);
    let depth_attachment = vk::RenderingAttachmentInfo::default()
        .image_view(*depth_view)
        .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::NONE);
    let color_attachment = vk::RenderingAttachmentInfo::default()
        .image_view(*color_view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE);
    let stencil = has_stencil(*depth_format);
    with_job_recording(&mut |rec| {
        ensure!(rec.command == command && rec.dynamic_rendering, "{label}: job segment changed");
        (rec.retain)(packet.clone())?;
        for lease in &packet.leases {
            (rec.retain)(lease.clone())?;
        }
        let args = match &kind {
            Kind::Indirect { args } => {
                (rec.retain)(args.lease.clone())?;
                Some(args)
            }
            Kind::Indexed { .. } => None,
        };
        // Input dependencies (storage written by the cull, sampled views) and alias refusal.
        water_raster_access::prepare(rec, image, &packet.inputs, plan, &[targets.color.clone(), targets.depth.clone()], args)?;
        chokes::drain_first_init_of(rec, image, *color_image)?;
        chokes::begin_color_image_attachment(rec, image, &targets.color)?;
        chokes::drain_first_init_of(rec, image, *depth_image)?;
        ensure!(
            chokes::tracked_runs(image, *depth_image)?
                .iter()
                .any(|(_, mips, _, layers, state)| *mips > 0 && *layers > 0 && state.is_some_and(|l| l != vk::ImageLayout::UNDEFINED)),
            "{label}: read-only depth {depth_image:?} has no initialized contents to test against"
        );
        chokes::apply_image_access(
            rec,
            image,
            *depth_image,
            *depth_format,
            Some(*depth_dims),
            None,
            Want::State(AccessState {
                layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
                stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
            }),
            depth_lease,
        )?;
        let colors = [color_attachment];
        let info = vk::RenderingInfo::default()
            .render_area(vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent })
            .layer_count(1)
            .color_attachments(&colors)
            .depth_attachment(&depth_attachment);
        let info = if stencil { info.stencil_attachment(&depth_attachment) } else { info };
        let d = rec.device;
        let layout = packet.pipeline.layouts.pipeline_layout;
        // SAFETY: the job's primary command buffer; every handle is retained above.
        unsafe {
            d.cmd_begin_rendering(command, &info);
            d.cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, packet.pipeline.pipeline);
            if packet.sets.set != vk::DescriptorSet::null() {
                d.cmd_bind_descriptor_sets(command, vk::PipelineBindPoint::GRAPHICS, layout, 0, &[packet.sets.set], &[]);
            }
            d.cmd_set_viewport(command, 0, &[viewport]);
            d.cmd_set_scissor(command, 0, &[scissor]);
            for (stage, offset, bytes) in &pushes {
                d.cmd_push_constants(command, layout, *stage, *offset, bytes);
            }
            match &kind {
                Kind::Indexed { vertex, index, count } => {
                    d.cmd_bind_vertex_buffers(command, 0, &[*vertex], &[0]);
                    d.cmd_bind_index_buffer(command, *index, 0, vk::IndexType::UINT16);
                    d.cmd_draw_indexed(command, *count, 1, 0, 0, 0);
                }
                Kind::Indirect { args } => d.cmd_draw_indirect(command, args.buffer, args.offset, 1, 16),
            }
            d.cmd_end_rendering(command);
        }
        crate::native_post::rsf_evidence::attachment(rec.key, rec.command, *color_image, *color_view, scissor, label);
        log_once(format!("{label}-recorded"), || {
            format!("{label}: recorded on {command:?} frame {:?} extent {extent:?} scissor {scissor:?}", rec.key)
        });
        Ok(())
    })
}
