//! Range 54 and MV-07 component draws. The caller selected the attachments and camera
//! before entering the list. Retain all sets and plan every packet first.
use super::{depth_commands, depth_reads, depth_techniques::Packet};
use crate::native_geometry::{mesh_route, vk_record, world_scissor::ScissorRect};
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{self as draws, DescriptorResource, DrawCall, NativeDraw};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

pub(crate) fn validate_targets(views: &[(u64, NativeBinding)]) -> Result<()> {
    mesh_route::cascade_extent(&mesh_route::cascade_targets(views)?)?;
    Ok(())
}

#[derive(Debug)]
pub(crate) struct MissingDraw(pub String);

impl std::fmt::Display for MissingDraw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for MissingDraw {}

struct Rendering<'a>(&'a ash::Device, vk::CommandBuffer);
impl Drop for Rendering<'_> {
    fn drop(&mut self) {
        // SAFETY: created only after begin on the same live job segment.
        unsafe { self.0.cmd_end_rendering(self.1) };
    }
}

pub(crate) fn record(
    image: usize,
    command: vk::CommandBuffer,
    packets: &mut [Packet],
    views: &[(u64, NativeBinding)],
    raw: [f32; 6],
) -> Result<(usize, u64)> {
    record_instances(image, command, packets, views, raw, 1)
}

pub(crate) fn record_instances(
    image: usize,
    command: vk::CommandBuffer,
    packets: &mut [Packet],
    views: &[(u64, NativeBinding)],
    raw: [f32; 6],
    instances: u32,
) -> Result<(usize, u64)> {
    ensure!(instances != 0, "empty cascade instance batch");
    ensure!(!packets.is_empty(), "no cascade packets");
    let targets = mesh_route::cascade_targets(views)?;
    let size = mesh_route::cascade_extent(&targets)?;
    let [x, y, width, height] = [raw[0], raw[1], raw[2], raw[3]].map(|f| f as i32);
    let (viewport, scissor) =
        crate::startup_reader_pipelines::rectangles(raw, [x, y, width, height], size)?;
    ensure!(
        scissor.extent.width > 0 && scissor.extent.height > 0,
        "empty cascade viewport"
    );
    let (device, enabled, instance) = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing cascade renderer")?;
        (
            pool.device.handle(),
            pool.enabled_shader_features,
            pool.owner.instance.clone(),
        )
    };
    let caps = enabled.mesh_shader()?;
    let mut groups = 0;
    crate::native_mainview::services::with_job_recording(&mut |rec| {
        ensure!(
            rec.device.handle() == device
                && rec.command == command
                && command != vk::CommandBuffer::null(),
            "cascade segment changed"
        );
        let mut plans = Vec::with_capacity(packets.len());
        let attached = |binding: &NativeBinding| {
            let NativeBinding::Image { image, .. } = binding else {
                return false;
            };
            views.iter().any(|(_, b)| {
                matches!(b, NativeBinding::Image { image: other, .. } if image == other)
            })
        };
        for packet in packets.iter_mut() {
            packet.scissor = Some(ScissorRect {
                x,
                y,
                width,
                height,
            });
            let pipeline = packet
                .pipeline
                .as_ref()
                .context("incomplete cascade pipeline")?;
            let storage = packet
                .storage
                .as_ref()
                .context("incomplete cascade bindings")?;
            ensure!(
                packet.plan.image == image && rec.key == Some(storage.frame),
                "cascade frame changed"
            );
            for w in &storage.writes {
                let conflict = match &w.resource {
                    DescriptorResource::Image { binding, .. } => attached(binding),
                    DescriptorResource::ImageArray(bank) => bank.iter().any(attached),
                    _ => false,
                };
                ensure!(!conflict, "cascade attachment feedback at {}", w.binding);
            }
            let mesh = packet.mesh.as_ref().context("missing cascade mesh")?;
            let draw = NativeDraw {
                pipeline: pipeline.pipeline,
                layout: pipeline.layouts.pipeline_layout,
                set_layouts: pipeline.set_layouts(),
                immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
                descriptors: storage.writes.clone(),
                vertex: vec![],
                index: None,
                call: DrawCall::Auto {
                    vertex_count: mesh.blocks,
                    first_vertex: 0,
                    instances,
                },
                viewport,
                scissor,
                push: storage.push.clone(),
                leases: vec![pipeline.clone()],
            };
            // SAFETY: the set layout and every resource are from this pipeline
            // and active frame. The recording retains the pool and all leases.
            let sets = unsafe { draws::prepare_draw_sets(rec, &draw) }?;
            let [set] = sets.as_slice() else {
                bail!("cascade requires one set")
            };
            let plan = depth_commands::plan_instances(packet, *set, &caps, size, instances)?;
            ensure!(
                plan.scissor == scissor && plan.groups != 0,
                "invalid cascade mesh rectangle or group count"
            );
            plans.push((draw, plan));
        }
        depth_reads::prepare_roots(image, rec, packets, 0..packets.len())?;
        for (draw, _) in &plans {
            // SAFETY: execute barriers before opening dynamic rendering.
            unsafe { draws::prepare_mesh_reads(rec, image, draw)? };
        }
        let loader = ash::ext::mesh_shader::Device::new(&instance, rec.device);
        // SAFETY: the same targets supplied the pipeline formats and extent.
        // No other scope is open on this job segment.
        unsafe { chokes::begin_selected_mesh_rendering(rec, image, &targets)? };
        let _scope = Rendering(rec.device, command);
        for (draw, plan) in plans {
            // SAFETY: direct calls reference the retained pipeline and set.
            unsafe {
                rec.device.cmd_set_viewport(command, 0, &[draw.viewport]);
                rec.device.cmd_set_scissor(command, 0, &[draw.scissor]);
                vk_record::execute(rec.device, Some(&loader), command, &plan.calls)?;
            }
            groups += plan.groups;
        }
        Ok(())
    })?;
    Ok((packets.len(), groups))
}
