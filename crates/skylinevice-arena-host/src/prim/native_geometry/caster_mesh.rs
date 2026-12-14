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

pub(crate) fn prepare(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    source: usize,
    view: u32,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
) -> Result<Option<String>> {
    let state = sv_frame::thread_render_state::current().context("caster state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let image = crate::native_mainview::services::job_env()?.image;
    let items = caster_items::select(m, tls, obj, source, view)?;
    if items.is_empty() {
        return Ok(None);
    }
    let mut list = depth_techniques::List::cascade(image, profile);
    let mut summary = format!(
        "source={source:x} bits={:x} profile={profile} items={}",
        m.u32_at(source + 0xa0)?,
        items.len()
    );
    for (item, column, _) in items {
        list.capture_kind(m, item, column);
    }
    write!(
        summary,
        " streams={:x?}",
        super::caster_sources::read(m, source)
    )?;
    list.describe(&mut summary);
    let complete = list.complete_caster();
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if packets.is_empty() && complete {
        return Ok(None);
    }
    summary.push_str(&depth_programs::prepare_casters(&mut packets).describe());
    summary.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    let (device, enabled) = depth_pipeline::renderer()?;
    let mut built = 0;
    for packet in &mut packets {
        depth_fixed::advance(fixed, &packet.plan.fixed);
        let result = (|| -> Result<_> {
            let linked = packet.linked.as_ref().context("caster link")?;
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
            mesh_route::cascade_pipeline(
                &device,
                enabled,
                program,
                &linked.plan,
                interned,
                std::slice::from_ref(target),
            )
        })();
        match result {
            Ok(pipeline) => {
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
            }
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
    Ok(Some(summary))
}
