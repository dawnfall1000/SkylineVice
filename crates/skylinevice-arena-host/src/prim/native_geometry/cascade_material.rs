//! 05C4E0A8 shares 0031CB40 with the ordinary model path. Retain the
//! mounted pass, mesh and resource requests for the cascade attachment owner.
use super::{TitleMemory, cascade_items, depth_bindings, depth_programs, depth_techniques};
use super::{depth_storage::cascade_inputs, depth_transforms};
use crate::native_mainview::job;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

use crate::native_geometry::{mesh_route, world_material::FixedState};
use crate::startup_reader_chokes::NativeBinding;

pub(crate) struct SliceState {
    fixed: FixedState,
    override_ids: Option<(u16, u16, u8)>,
}

impl SliceState {
    pub(crate) fn read(mem: &dyn TitleMemory, state: usize) -> Result<Self> {
        // 0644FEB5..FEDB sets the prepass color, leaving the other
        // controls inherited until a pass row changes them.
        let index = mem.u8_at(mem.global(0x0be8_5ddc))? as usize;
        let fixed = FixedState {
            color: Some(mem.u16_at(mem.global(0x0be8_5dcc) + index * 2)?),
            depth: Some(mem.u16_at(state + 0x1221e)?),
            raster: Some(mem.u8_at(state + 0x1221c)?),
            stencil: Some(mem.u32_at(state + 0x12218)?),
        };
        let record = mem.u64_at(state + 0x121e0)? as usize;
        let override_ids = if record == 0 {
            None
        } else {
            record
                .checked_add(0x1c)
                .context("cascade state override overflow")?;
            Some((
                mem.u16_at(record + 0x18)?,
                mem.u16_at(record + 0x1a)?,
                mem.u8_at(record + 0x1c)?,
            ))
        };
        Ok(Self {
            fixed,
            override_ids,
        })
    }
}

pub(crate) struct Draws {
    pub(crate) packets: Vec<depth_techniques::Packet>,
    inputs: Vec<Result<cascade_inputs::Inputs>>,
    summary: String,
}

impl Draws {
    /// Range 54 inherits the preceding list's controls. The MV-07 override
    /// belongs to the later prepass and must not affect these draws.
    pub(crate) fn caster_pipelines(
        &mut self,
        fixed: &mut FixedState,
        targets: &[(u64, NativeBinding)],
    ) -> Result<BTreeMap<usize, anyhow::Error>> {
        let mut state = SliceState {
            fixed: *fixed,
            override_ids: None,
        };
        let failures = self.pipelines(&mut state, targets)?;
        *fixed = state.fixed;
        Ok(failures)
    }

    pub(crate) fn pipelines(
        &mut self,
        state: &mut SliceState,
        targets: &[(u64, NativeBinding)],
    ) -> Result<BTreeMap<usize, anyhow::Error>> {
        let (device, enabled) = super::depth_pipeline::renderer()?;
        let mut failures = BTreeMap::new();
        for (index, (packet, input)) in self.packets.iter_mut().zip(&self.inputs).enumerate() {
            super::depth_fixed::advance(&mut state.fixed, &packet.plan.fixed);
            let mut fixed = state.fixed;
            if let Some((c, d, r)) = state.override_ids {
                fixed.color = Some(c);
                fixed.depth = Some(d);
                fixed.raster = Some(r);
            }
            packet.fixed = Some(fixed);
            let result = (|| -> Result<_> {
                let input = input
                    .as_ref()
                    .map_err(|error| anyhow::anyhow!("{error:#}"))
                    .context("cascade input preparation")?;
                let program = packet.program.as_ref().context("missing cascade program")?;
                // Inputs retains individual binding failures behind the generic
                // "incomplete cascade inputs" error. Describe only failed storage.
                let storage = input
                    .storage(packet)
                    .with_context(|| format!("cascade storage {input:?}"))?;
                // SAFETY: live mounted image, checked IDs. 0644FF01 broadcasts
                // 1.0 at 09C7A2DC and 0644FF7C restores the full write mask.
                let interned = unsafe {
                    crate::startup_reader_pipelines::interner_state_from_ids(
                        packet.plan.image,
                        fixed.color.context("cascade interner missing color")?,
                        fixed.depth.context("cascade interner missing depth")?,
                        fixed.raster.context("cascade interner missing raster")?,
                        u64::MAX,
                        fixed.stencil.context("cascade interner missing reference")?,
                        [1f32.to_bits(); 4],
                    )
                }
                .context("cascade interner")?;
                let pipeline = mesh_route::cascade_pipeline(
                    &device,
                    enabled,
                    program,
                    &storage.plan,
                    &storage.writes,
                    interned,
                    targets,
                )
                .context("cascade pipeline")?;
                packet.storage = Some(storage);
                packet.pipeline = Some(pipeline);
                Ok(())
            })();
            if let Err(error) = result {
                if error.is::<ash::vk::Result>() {
                    return Err(error);
                }
                failures.insert(index, error);
            }
        }
        Ok(failures)
    }
}

impl std::fmt::Debug for Draws {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} packets={} inputs={:?}",
            self.summary,
            self.packets.len(),
            self.inputs
        )
    }
}

pub(crate) fn prepare(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    m: &dyn TitleMemory,
    tls: usize,
    proxy: usize,
    component: u32,
    drawable: usize,
    lod: u8,
    group: usize,
    view: u32,
) -> Result<Draws> {
    let state = sv_frame::thread_render_state::current().context("cascade render state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    prepare_component(
        ctx, projection, m, tls, proxy, component, drawable, lod, group, view, 0x160, profile, lod,
    )
}

/// 0637A2EF reaches the same 05C4E0A8 component path as the prepass.
/// 003E8B98 and 003E86BE select the first transform independently of
/// the second transform at +1E0 (003E9BDC).
pub(crate) fn prepare_component(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    m: &dyn TitleMemory,
    tls: usize,
    proxy: usize,
    component: u32,
    drawable: usize,
    lod: u8,
    group: usize,
    view: u32,
    first_offset: usize,
    profile: u8,
    requested_lod: u8,
) -> Result<Draws> {
    let worker = m.u32_at(tls - 0xd74)?;
    ensure!(
        worker != 5 && m.u8_at(tls - 0xd47)? == 0,
        "00329180 alternate component worker={worker}"
    );
    let image = crate::native_mainview::services::job_env()?.image;
    let items = cascade_items::select(m, tls, proxy, drawable, lod, group, view)?;
    let mut list = depth_techniques::List::cascade(image, profile);
    let mut summary = format!("003235F0 worker={worker} items={}", items.len());
    for (item, kind) in items {
        list.capture_kind(m, item, kind);
    }
    list.describe(&mut summary);
    ensure!(
        list.complete_cascade(),
        "incomplete cascade selection {summary}"
    );
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if packets.is_empty() {
        return Ok(Draws {
            packets,
            summary,
            inputs: Vec::new(),
        });
    }
    let camera = m.u64_at(tls - 0x20)? as usize;
    ensure!(camera != 0, "missing active cascade camera");
    let transforms = depth_transforms::Batch::capture_component(m, camera, &packets, first_offset);
    let uploaded = transforms.upload(&mut packets, |bytes| {
        job::upload_depth_transforms(ctx, bytes)
    });
    summary.push_str(&uploaded.describe());
    summary.push_str(&depth_programs::prepare(&mut packets).describe());
    summary.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    let inputs = packets
        .iter()
        .map(|packet| {
            let input =
                cascade_inputs::prepare(ctx, m, projection, packet, proxy, component, requested_lod);
            match input {
                Err(error) if error.is::<ash::vk::Result>() => {
                    Err(error.context("cascade input preparation"))
                }
                other => Ok(other),
            }
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Draws {
        packets,
        inputs,
        summary,
    })
}
