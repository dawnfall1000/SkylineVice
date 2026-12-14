//! Range 54 VS5146, one validated material pass. 000AEA35..6B selects a
//! 32-byte bin. CS674 already projected the three indirect dwords at +16.
use super::{depth_bindings::ShadowBins, depth_reads};
use crate::native_geometry::{mesh_route, model_pass::Bins};
use crate::native_mainview::services;
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{self as draws, DescriptorResource, DrawCall, NativeDraw};
use crate::startup_sv_pixel_binding::binder::SvPipeline;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

type Push = (vk::ShaderStageFlags, u32, Vec<u8>);

fn checked_commands(
    base: u64,
    range: u64,
    commands: &[(u32, u64)],
    pushes: &[Vec<Push>],
) -> Result<Bins> {
    let &(first_word, _) = commands.first().context("empty shadow bin span")?;
    let span = Bins::new(first_word / 6, u32::try_from(commands.len())?)?;
    ensure!(commands.len() == pushes.len(), "shadow bin/push count mismatch");
    ensure!(base % 4 == 0, "unaligned shadow indirect bank");
    for ((&(word, offset), push), (expected, relative)) in
        commands.iter().zip(pushes).zip(span.commands())
    {
        let end = relative.checked_add(12).context("shadow indirect range")?;
        ensure!(
            end <= range && base.checked_add(end).is_some()
                && offset == base + relative && word == expected,
            "invalid shadow indirect word {word:#x} offset {offset}"
        );
        let [(flags, at, bytes)] = push.as_slice() else {
            bail!("expected a single VS5146 push block");
        };
        ensure!(
            *flags == vk::ShaderStageFlags::MESH_EXT && *at == 0 && bytes.len() == 15 * 4
                && bytes[40..44] == word.to_le_bytes(),
            "mismatched VS5146 push at indirect offset {offset}"
        );
    }
    Ok(span)
}

pub(super) fn record(
    image: usize,
    command: vk::CommandBuffer,
    view: &(u64, NativeBinding),
    raw: [f32; 6],
    bins: &ShadowBins,
    pipeline: Arc<SvPipeline>,
    roots: &[(usize, vk::Buffer)],
) -> Result<usize> {
    let targets = mesh_route::cascade_targets(std::slice::from_ref(view))?;
    let size = mesh_route::cascade_extent(&targets)?;
    let NativeBinding::Image { image: atlas, .. } = &view.1 else {
        bail!("missing VS5146 depth attachment");
    };
    let attached = |b: &NativeBinding| matches!(b, NativeBinding::Image { image, .. } if image == atlas);
    for write in &bins.writes {
        let feedback = match &write.resource {
            DescriptorResource::Image { binding, .. } => attached(binding),
            DescriptorResource::ImageArray(bank) => bank.iter().any(attached),
            _ => false,
        };
        ensure!(!feedback, "shadow attachment feedback at binding {}", write.binding);
    }
    let rect = [raw[0], raw[1], raw[2], raw[3]].map(|v| v as i32);
    let (viewport, scissor) = crate::startup_reader_pipelines::rectangles(raw, rect, size)?;
    ensure!(scissor.extent.width > 0 && scissor.extent.height > 0, "empty shadow viewport");
    let indirect = bins.indirect.binding();
    ensure!(indirect.buffer != vk::Buffer::null(), "missing shadow indirect bank");
    let span = checked_commands(indirect.offset, indirect.range, &bins.commands, &bins.pushes)?;
    let (device, instance) = {
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing shadow renderer")?;
        pool.enabled_shader_features.mesh_shader()?;
        (pool.device.handle(), pool.owner.instance.clone())
    };
    // The descriptor and read preparation helpers consume NativeDraw. The
    // indirect loop below owns all push constants and commands for this pass.
    let draw = NativeDraw {
        pipeline: pipeline.pipeline,
        layout: pipeline.layouts.pipeline_layout,
        set_layouts: pipeline.set_layouts(),
        immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
        descriptors: bins.writes.clone(),
        vertex: vec![],
        index: None,
        call: DrawCall::Auto { vertex_count: span.count, first_vertex: 0, instances: 1 },
        viewport,
        scissor,
        push: vec![],
        leases: vec![pipeline],
    };
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.device.handle() == device && rec.key == Some(bins.frame)
                && rec.command == command && command == bins.command
                && command != vk::CommandBuffer::null() && rec.dynamic_rendering,
            "shadow frame, device or segment changed"
        );
        // The caller checked the CS674 receipt. Its dispatch already orders
        // storage writes before subsequent mesh and indirect command reads.
        (rec.retain)(bins.indirect.clone())?;
        // SAFETY: the caller validated the complete pass layout. The recording
        // retains the descriptor pool, pipeline, inputs and indirect allocation.
        let sets = unsafe { draws::prepare_draw_sets(rec, &draw) }?;
        ensure!(sets.len() == 1, "VS5146 requires descriptor set zero");
        depth_reads::shadow_roots(image, rec, roots)?;
        // SAFETY: the job has not opened the rendering scope yet.
        unsafe { draws::prepare_mesh_reads(rec, image, &draw)? };
        let loader = ash::ext::mesh_shader::Device::new(&instance, rec.device);
        // SAFETY: the selected D16 atlas matches the pipeline. Every fallible
        // operation precedes the draw loop and each indirect range was checked.
        unsafe {
            chokes::begin_selected_mesh_rendering(rec, image, &targets)?;
            rec.device.cmd_set_viewport(command, 0, &[viewport]);
            rec.device.cmd_set_scissor(command, 0, &[scissor]);
            rec.device.cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, draw.pipeline);
            rec.device.cmd_bind_descriptor_sets(
                command, vk::PipelineBindPoint::GRAPHICS, draw.layout, 0, &sets, &[],
            );
            for (&(_, offset), push) in bins.commands.iter().zip(&bins.pushes) {
                for (flags, at, bytes) in push {
                    rec.device.cmd_push_constants(command, draw.layout, *flags, *at, bytes);
                }
                loader.cmd_draw_mesh_tasks_indirect(command, indirect.buffer, offset, 1, 12);
            }
            rec.device.cmd_end_rendering(command);
        }
        Ok(())
    })?;
    Ok(bins.commands.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_indirect_commands_require_the_paired_push_and_projected_xyz() -> Result<()> {
        let push = |word: u32| {
            let mut bytes = vec![0; 60];
            bytes[40..44].copy_from_slice(&word.to_le_bytes());
            vec![(vk::ShaderStageFlags::MESH_EXT, 0, bytes)]
        };
        let commands = [(12, 144), (18 | (1 << 21), 176)];
        let mut pushes = [push(commands[0].0), push(commands[1].0)];
        let span = checked_commands(64, 128, &commands, &pushes)?;
        assert_eq!((span.first, span.count), (2, 2));
        assert!(checked_commands(64, 123, &commands, &pushes).is_err());
        assert!(checked_commands(0, 256, &commands, &pushes).is_err());
        assert!(checked_commands(64, 128, &commands, &pushes[..1]).is_err());
        pushes.swap(0, 1);
        assert!(checked_commands(64, 128, &commands, &pushes).is_err());
        Ok(())
    }
}
