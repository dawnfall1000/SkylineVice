//! Material and pipeline selection for 001A8C70 array casters.
use super::{
    TitleMemory, caster_items, depth_bindings, depth_fixed, depth_pipeline, depth_programs,
    depth_techniques,
};
use crate::{
    native_geometry::{mesh_route, world_material::FixedState},
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, ensure};
use std::fmt::Write;

pub(crate) use super::caster_sources::Layout;

pub(crate) enum Outcome {
    Empty,
    Recorded(usize),
    Pending(String),
}
pub(crate) fn prepare(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    camera: Option<&crate::native_mainview::job::DepthProjection>,
    raw: [f32; 6],
    slice: i32,
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    source: usize,
    view: u32,
    layout: Layout,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
) -> Result<Outcome> {
    let state = sv_frame::thread_render_state::current().context("caster state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let image = crate::native_mainview::services::job_env()?.image;
    let items = caster_items::select(m, tls, obj, source, view, layout)?;
    if items.is_empty() {
        return Ok(Outcome::Empty);
    }
    let mut list = depth_techniques::List::cascade(image, profile);
    let mut summary = format!(
        "source={source:x} bits={:x} profile={profile} items={}",
        m.u32_at(source + 0xa0)?,
        items.len()
    );
    let mut lanes = Vec::new();
    for (item, column, lane, base) in items {
        list.capture_kind(m, item, column);
        lanes.resize(list.packets().len(), (lane, base));
    }
    write!(
        summary,
        " streams={:x?}",
        super::caster_sources::read_layout(m, source, layout)
    )?;
    list.describe(&mut summary);
    let complete = list.complete_caster();
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if packets.is_empty() && complete {
        return Ok(Outcome::Empty);
    }
    summary.push_str(&depth_programs::prepare_casters(&mut packets).describe());
    summary.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    let (device, enabled) = depth_pipeline::renderer()?;
    let mut built = 0;
    let mut ready = 0;
    let mut commands = Vec::new();
    for (index, (lane, base)) in lanes.into_iter().enumerate() {
        let packet = &mut packets[index];
        depth_fixed::advance(fixed, &packet.plan.fixed);
        let result = (|| -> Result<_> {
            let program = packet.program.as_ref().context("caster shader")?;
            ensure!(m.u64_at(state + 0x121e0)? == 0, "caster fixed override");
            // SAFETY: active image and indices from the title pass and 011EF579.
            let interned = unsafe {
                crate::startup_reader_pipelines::interner_state_from_ids(
                    image,
                    fixed.color.context("color")?,
                    fixed.depth.context("depth")?,
                    fixed.raster.context("raster")?,
                    u64::MAX,
                    fixed.stencil.context("reference")?,
                    [1f32.to_bits(); 4],
                )?
            };
            let prepared = super::depth_storage::caster_storage::prepare(
                ctx,
                m,
                tls,
                obj,
                source,
                lane,
                slice,
                base,
                layout,
                packet,
                camera.context("missing projection")?,
            )?;
            let pipeline = mesh_route::cascade_pipeline(
                &device,
                enabled,
                program,
                &prepared.storage.plan,
                &prepared.storage.writes,
                interned,
                std::slice::from_ref(target),
            )?;
            Ok((pipeline, prepared))
        })();
        match result {
            Ok((pipeline, prepared)) => {
                match prepared.command {
                    Ok(cmd) => commands.push(cmd),
                    Err(e) => write!(summary, " inputs={e:#}")?,
                }
                packet.storage = Some(prepared.storage);
                if built == 0 {
                    write!(
                        summary,
                        " slots={:?}",
                        packet.linked.as_ref().unwrap().plan.slots
                    )?;
                }
                packet.fixed = Some(*fixed);
                packet.pipeline = Some(pipeline);
                built += 1;
                if commands.len() > ready {
                    packets.swap(ready, index);
                    ready += 1;
                }
            }
            Err(e) if e.is::<ash::vk::Result>() => return Err(e),
            Err(e) => {
                write!(summary, " pipeline={e:#}")?;
            }
        }
    }
    write!(
        summary,
        " built={built}/{} complete={complete}",
        packets.len()
    )?;
    if complete && ready != 0 {
        if ready != packets.len() {
            super::draw_break::skipped("cascade skipped array draws", slice as u64, || {
                format!("slice={slice} skipped={} {summary}", packets.len() - ready)
            });
        }
        let n = super::caster_draw::record(
            image,
            &mut packets[..ready],
            std::slice::from_ref(target),
            raw,
            &commands,
        )?;
        return Ok(Outcome::Recorded(n));
    }
    Ok(Outcome::Pending(summary))
}
