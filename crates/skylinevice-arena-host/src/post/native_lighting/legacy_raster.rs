//! MV-06 linked raster draws. Freeze each descriptor set before the next
//! child publication replaces its constants.
use super::{
    legacy::{self, LegacyTarget, LegacyTargetId::*},
    legacy_link, legacy_uniforms,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::{
        services::{self, ArenaBindTables},
        water_raster_draw::{Draw, Packet},
        water_raster_fixed,
        water_raster_resources::Inputs,
        water_raster_sets,
    },
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_reader_draws::{self as draws, Table},
    startup_sv_pixel_binding::binder::{self, BindPlan},
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, SlotClass, resolve::transient_binding};

struct Prepared {
    packet: Packet,
    plan: BindPlan,
    size: [f32; 2],
}

fn acquire(
    ctx: &mut JobCtx<'_>,
    image: usize,
    plan: &BindPlan,
    m: &dyn TitleMemory,
    wind: Option<usize>,
) -> Result<Inputs> {
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("ripple tables")?
        .tables;
    let mut native = BTreeMap::new();
    let mut errors = Vec::new();
    for b in &plan.bindings {
        if b.immutable.is_some() {
            continue;
        }
        let result = (|| -> Result<NativeBinding> {
            let k = b.slot.context("missing ripple slot")?;
            let class = match k.table {
                Table::A | Table::B => SlotClass::C0,
                Table::F => SlotClass::C3,
                _ => bail!("unexpected ripple resource {k:?}"),
            };
            let bound = tables
                .gfx
                .get(class, k.slot.into())
                .context("missing ripple entry")?;
            let n = match bound {
                Bound::Transient(t) => transient_binding(t),
                Bound::NativeSampledImage(f) | Bound::NativeBuffer(f) => f()?,
                Bound::Record(p) if wind.is_some() && k.table == Table::B => {
                    // 03868439 resolves A8744D78 through 038680F0. The dictionary
                    // publishes texture + record + view token as one generation.
                    let child = wind.context("missing wind child")?;
                    let semantic = m.u16_at(child + 0x7ff0)?;
                    let texture = m.u64_at(child + 0x8038)? as usize;
                    ensure!(
                        semantic != 0
                            && semantic >> 2 == u16::from(k.slot)
                            && texture != 0
                            && m.u64_at(texture + 0x28)? as usize == p.get(),
                        "wind texture publication changed for {k:?} semantic={semantic:#x} record={p:?}"
                    );
                    crate::native_mainview::water_txd::acquire(m, texture)?
                }
                Bound::Record(p) => chokes::resolve_binding(image, p.get())?
                    .with_context(|| format!("unresolved record {p:?}"))?,
                other => bail!("unresolved ripple input {other:?}"),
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
    ensure!(
        errors.is_empty(),
        "ripple bindings {errors:?} resolved {:?}",
        native.keys()
    );
    Ok(Inputs::direct(native))
}

fn prepare(
    ctx: &mut JobCtx<'_>,
    m: &dyn TitleMemory,
    image: usize,
    child: usize,
    arm: usize,
    target: &LegacyTarget,
    bytes: &[u8],
) -> Result<Prepared> {
    let selector = usize::from(m.u8_at(child + 0x7ff4 + arm)?);
    ensure!(
        selector == arm,
        "unknown ripple arm {arm} selector {selector}"
    );
    // The installed 02529B57 producer stores the original interning request
    // under the address of the destination slot. Guest pointers stay empty.
    let slot = child + [0x8020, 0x8000, 0x8008, 0x8010, 0x8018][arm];
    let (color_id, raster_id) =
        if let Some(recipe) = crate::startup_deferred_cpu_recipes::deferred_recipe(image, slot)? {
            let (_, pass) = recipe.pass().context("missing mounted ripple recipe")?;
            let state = recipe.state;
            ensure!(
                recipe.selector == Some(selector as u8)
                    && recipe.variation == 0
                    && pass.ordinal == selector
                    && state.formats[2] == [0x1c, 0x1c, 0x31, 0x3d, 0x31][arm]
                    && state.formats[1] == if arm == 4 { 0x11 } else { 4 },
                "ripple configuration mismatch arm {arm} selector {:?} state {state:?}",
                recipe.selector
            );
            (state.blend, state.rasterizer)
        } else {
            let cfg = m.u64_at(slot)? as usize;
            ensure!(
                cfg != 0,
                "absent native and guest ripple state for {arm} child={child:#x}"
            );
            let (color, _, raster) = water_raster_fixed::record_ids(m, cfg)?;
            (color, raster)
        };
    let (color, raster) = water_raster_fixed::color_and_raster(image, color_id, raster_id)?;
    let (_, enabled) = vk_device::required_shader_device().context("ripple device")?;
    let legacy_link::Prepared { plan, stages, .. } =
        legacy_link::plan(image, m.global_ptr(0x0b3e_f9d0)?, selector, enabled)?;
    let inputs = acquire(ctx, image, &plan, m, (arm == 0).then_some(child))?;
    let NativeBinding::Image { format, extent, .. } = &target.attachment else {
        bail!("missing ripple attachment")
    };
    let fetches = &stages[0].lowered.vertex_fetches;
    let widths: &[u8] = match arm {
        0 => &[],
        1 => &[3, 4],
        2 => &[4, 4],
        3 => &[4, 4, 1],
        4 => &[2],
        _ => unreachable!(),
    };
    ensure!(
        fetches
            .iter()
            .map(|f| f.components)
            .eq(widths.iter().copied()),
        "unexpected ripple fetches {fetches:?}"
    );
    let mut bindings = Vec::new();
    let mut attrs = Vec::new();
    let (vertex, vertices) = if arm == 0 {
        ensure!(bytes.is_empty(), "unexpected wind vertices");
        (None, 3)
    } else {
        let stride = if arm == 4 { 24 } else { 48 };
        ensure!(
            !bytes.is_empty()
                && bytes.len() % (6 * stride) == 0
                && (arm != 4 || bytes.len() == 576),
            "invalid ripple upload {}",
            bytes.len()
        );
        bindings.push(vk::VertexInputBindingDescription::default().stride(stride as u32));
        for (i, fetch) in fetches.iter().enumerate() {
            let fmt = match fetch.components {
                1 => vk::Format::R32_SFLOAT,
                2 => vk::Format::R32G32_SFLOAT,
                3 => vk::Format::R32G32B32_SFLOAT,
                4 => vk::Format::R32G32B32A32_SFLOAT,
                _ => unreachable!(),
            };
            attrs.push(
                vk::VertexInputAttributeDescription::default()
                    .location(fetch.location)
                    .format(fmt)
                    .offset(16 * i as u32),
            );
        }
        (
            Some(draws::upload(
                image,
                bytes,
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?),
            u32::try_from(bytes.len() / stride)?,
        )
    };
    let depth = vk::PipelineDepthStencilStateCreateInfo::default();
    let fixed = binder::FixedGraphics {
        vertex_bindings: &bindings,
        vertex_attributes: &attrs,
        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        raster: binder::FixedGraphics::fill(raster.cull_mode, raster.front_face),
        blend: &[color.attachment(0)],
        blend_constants: [1.; 4],
        depth: &depth,
        color_formats: &[*format],
        depth_format: vk::Format::UNDEFINED,
        stencil_format: vk::Format::UNDEFINED,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    let device = vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    // The acquired device, linked shader pair and selected attachment share the frame owner.
    let pipeline = unsafe { binder::build_graphics(&device, &plan, &stages, &fixed, enabled) }?;
    let sets =
        water_raster_sets::write(&device, image, pipeline.layouts.set_layout, &plan, &inputs)?;
    let draw = Draw::Direct {
        target: target.attachment.clone(),
        format: *format,
        vertices,
        vertex,
    };
    let packet = Packet {
        sets,
        pipeline,
        inputs,
        draw,
    };
    Ok(Prepared {
        packet,
        plan,
        size: [extent.width as f32, extent.height as f32],
    })
}

enum Step {
    Raster(Prepared),
    Mips(usize),
}

pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    image: usize,
    settings: usize,
    child: usize,
    first: bool,
    third: bool,
    latch: bool,
    targets: &[LegacyTarget],
    streams: &[Vec<[u32; 12]>],
    border: &[u8],
    summary: &str,
) -> Result<()> {
    let mut steps = Vec::new();
    let mut failures = Vec::new();
    let mut frame = None;
    let cmd = *ctx.segment().context("missing ripple segment")?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            cmd == rec.command && rec.dynamic_rendering,
            "ripple command owner mismatch"
        );
        frame = rec.key;
        Ok(())
    })?;
    let frame = frame.context("missing ripple generation")?;
    for (i, t) in targets.iter().enumerate() {
        let arm = match t.id {
            First7fe8 => 1,
            Second8028 => 2,
            Optional8030 => 3,
        };
        if arm == 3 && !third {
            continue;
        }
        if arm == 1 {
            match legacy_uniforms::publish(ctx, m, settings, child, true)
                .and_then(|_| prepare(ctx, m, image, child, 0, t, &[]))
            {
                Ok(packet) => steps.push(Step::Raster(packet)),
                Err(e) => failures.push(format!("wind: {e:#}")),
            }
        } else {
            legacy_uniforms::project(ctx, m, child, arm == 3)?;
        }
        // The helper publishes before checking the item count, even for an empty list.
        legacy_uniforms::publish(ctx, m, settings, child, false)?;
        for chunk in streams[arm - 1].chunks(1024 * 6) {
            let bytes = chunk
                .iter()
                .flatten()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>();
            match prepare(ctx, m, image, child, arm, t, &bytes) {
                Ok(packet) => steps.push(Step::Raster(packet)),
                Err(e) => failures.push(format!("stream {arm}: {e:#}")),
            }
        }
        if arm == 2 {
            match prepare(ctx, m, image, child, 4, t, border) {
                Ok(packet) => steps.push(Step::Raster(packet)),
                Err(e) => failures.push(format!("border: {e:#}")),
            }
        }
        if arm == 1 {
            steps.push(Step::Mips(i));
        }
    }
    let second = targets
        .iter()
        .position(|t| t.id == Second8028)
        .context("missing second ripple target")?;
    steps.push(Step::Mips(second));
    ensure!(failures.is_empty(), "ripple preparation {failures:?}");
    let pool = vk_device::lock_renderer_pool()?;
    {
        let renderer = pool.as_ref().context("missing ripple device")?;
        for t in targets.iter().filter(|t| t.id != Optional8030) {
            let NativeBinding::Image { format, .. } = t.attachment else {
                unreachable!()
            };
            let props = unsafe {
                renderer
                    .owner
                    .instance
                    .get_physical_device_format_properties(renderer.physical, format)
            };
            ensure!(
                props.optimal_tiling_features.contains(
                    vk::FormatFeatureFlags::BLIT_SRC
                        | vk::FormatFeatureFlags::BLIT_DST
                        | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR
                ),
                "unsupported ripple mip format {format:?}"
            );
        }
    }
    drop(pool);
    let [_, sampled, _] = crate::startup_deferred_lighting_targets::sampled_inputs(image, child)?;
    let Bound::NativeSampledImage(resolve) = &sampled else {
        bail!("missing ripple sampling owner")
    };
    ensure!(
        legacy::same_view(&resolve()?, &targets[second].sampled),
        "ripple bank changed before recording"
    );
    let mut draws = 0;
    let mut levels = 0;
    for step in steps {
        match step {
            Step::Raster(p) => {
                let pushes = p.plan.push(|_, _| None)?;
                p.packet
                    .record(ctx, image, frame, &p.plan, &pushes, p.size)?;
                draws += 1;
            }
            Step::Mips(i) => {
                services::with_job_recording(&mut |rec| {
                    ensure!(
                        rec.key == Some(frame) && rec.command == cmd,
                        "ripple mip segment changed"
                    );
                    levels += legacy::mips(rec, image, &targets[i])?;
                    Ok(())
                })?;
                if targets[i].id == First7fe8 {
                    m.put_u8(child + 0x7fe1, u8::from(latch))?;
                }
            }
        }
    }
    if !first {
        m.put_u8(child + 0x7fe1, u8::from(latch))?;
    }
    legacy_uniforms::restore(ctx, m, child)?;
    // 01986652 declares +8030 for sampling even when no vehicle items drew.
    use sv_frame::resource_access::{AccessState, Want};
    {
        let t = targets
            .iter()
            .find(|t| t.id == Optional8030)
            .context("missing third target")?;
        let NativeBinding::Image {
            image: handle,
            format,
            dimensions,
            lease,
            ..
        } = &t.sampled
        else {
            unreachable!()
        };
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.key == Some(frame) && rec.command == cmd,
                "ripple read segment changed"
            );
            chokes::drain_first_init_of(rec, image, *handle)?;
            chokes::apply_image_access(
                rec,
                image,
                *handle,
                *format,
                Some(*dimensions),
                None,
                Want::State(AccessState {
                    layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    stage: vk::PipelineStageFlags2::ALL_GRAPHICS
                        | vk::PipelineStageFlags2::COMPUTE_SHADER,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                }),
                lease,
            )?;
            Ok(())
        })?;
    }
    let semantic = m.u16_at(child + 0x7ff2)?;
    if semantic != 0 {
        ctx.services
            .binds
            .as_deref_mut()
            .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
            .context("ripple output tables")?
            .tables
            .bind(
                sv_prim::bind_tables::Route::GraphicsOnly,
                SlotClass::C0,
                semantic,
                sampled,
            )?;
    }
    crate::native_mainview::job::log_once("ripple-recorded", || {
        format!("{summary} recorded frame={frame:?} command={cmd:?} draws={draws} blits={levels}")
    });
    Ok(())
}
