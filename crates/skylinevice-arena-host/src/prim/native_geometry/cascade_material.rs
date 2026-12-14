//! 05C4E0A8 shares 0031CB40 with the ordinary model path. Retain the
//! mounted pass, mesh and resource requests for the cascade attachment owner.
use super::{TitleMemory, cascade_items, depth_bindings, depth_programs, depth_techniques};
use super::{depth_extras, depth_storage, depth_transforms};
use crate::native_mainview::job;
use anyhow::{Context, Result, ensure};

pub(crate) struct Draws {
    pub(crate) packets: Vec<depth_techniques::Packet>,
    summary: String,
}

impl std::fmt::Debug for Draws {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} packets={}", self.summary, self.packets.len())
    }
}

pub(crate) fn prepare(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    m: &dyn TitleMemory,
    tls: usize,
    proxy: usize,
    drawable: usize,
    lod: u8,
    group: usize,
    view: u32,
) -> Result<Draws> {
    let worker = m.u32_at(tls - 0xd74)?;
    ensure!(
        worker != 5 && m.u8_at(tls - 0xd47)? == 0,
        "00329180 alternate component worker={worker}"
    );
    let state = sv_frame::thread_render_state::current().context("cascade render state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let image = crate::native_mainview::services::job_env()?.image;
    let items = cascade_items::select(m, tls, proxy, drawable, lod, group, view)?;
    let mut list = depth_techniques::List::cascade(image, profile);
    let mut summary = format!("003235F0 worker={worker} items={}", items.len());
    for (item, kind) in items {
        list.capture_kind(m, item, kind);
    }
    list.describe(&mut summary);
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if packets.is_empty() {
        return Ok(Draws { packets, summary });
    }
    let camera = m.u64_at(tls - 0x20)? as usize;
    ensure!(camera != 0, "missing active cascade camera");
    let frame = projection.map(|p| p.frame);
    let transforms = depth_transforms::Batch::capture_cascade(m, camera, &packets);
    let extras = packets
        .iter()
        .any(|p| p.requires_upload())
        .then(|| depth_extras::Capture::new(m));
    let mut banks = depth_storage::Banks::resolve(m, &mut packets);
    let mut packets =
        depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
    let uploaded = transforms.upload(&mut packets, |bytes| {
        job::upload_depth_transforms(ctx, bytes)
    });
    summary.push_str(&uploaded.describe());
    summary.push_str(&depth_programs::prepare(&mut packets).describe());
    summary.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    let rows = depth_extras::upload(ctx, frame, extras, &packets);
    banks.upload(ctx, frame, &packets);
    let storage = depth_storage::prepare(m, projection, &mut packets, &rows, banks);
    summary.push_str(&storage.describe());
    Ok(Draws { packets, summary })
}
