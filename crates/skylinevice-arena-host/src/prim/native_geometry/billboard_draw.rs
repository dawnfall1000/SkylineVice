//! 0634A296 calls 0650A540 with the job and slice from DrawParams.
//! The classic path consumes a GPU-updated row from this source's +58 array.
use super::*;
use crate::sched::startup_instance_culling::billboard_row;

fn segment(job: u32, slice: i32, stride: u32, variant: bool) -> Result<u32> {
    ensure!(stride >= 2, "missing billboard pair");
    let group = if matches!(job, 22..=28 | 48 | 85) {
        u32::try_from(slice)?
    } else {
        0
    };
    group
        .checked_mul(stride)
        .and_then(|n| n.checked_add(stride - 2 + u32::from(variant)))
        .context("billboard segment overflow")
}

pub(crate) fn record(
    image: usize,
    m: &dyn TitleMemory,
    source: usize,
    variant: bool,
    job: u32,
    slice: i32,
    target: &(u64, NativeBinding),
    raw: [f32; 6],
    prepared: &Prepared,
) -> Result<()> {
    let shell = prepared.shell;
    let root = m.u64_at(shell.checked_add(16).context("index field")?)? as usize;
    ensure!(
        root != 0 && root.checked_add(16).is_some(),
        "missing billboard index root"
    );
    let count = m.u32_at(root + 8)?;
    let width = m.u16_at(root + 12)? & 0xfff;
    let ty = match width {
        2 => vk::IndexType::UINT16,
        4 => vk::IndexType::UINT32,
        _ => bail!("index width {width}"),
    };
    let index = inline_vertex::acquire(image, root, u64::from(count) * u64::from(width))?;
    ensure!(index.offset % u64::from(width) == 0, "unaligned index root");
    let record = m.u64_at(source)? as usize;
    ensure!(
        record != 0 && record.checked_add(0x44).is_some(),
        "invalid source record"
    );
    let row = segment(job, slice, m.u32_at(record + 0x40)?, variant)?;
    let table = m.u64_at(source.checked_add(0x80).context("billboard table field")?)? as usize;
    let targets = cascade_targets(std::slice::from_ref(target))?;
    let size = cascade_extent(&targets)?;
    let [x, y, w, h] = [raw[0], raw[1], raw[2], raw[3]].map(|v| v as i32);
    let (viewport, scissor) = state::rectangles(raw, [x, y, w, h], size)?;
    ensure!(
        scissor.extent.width > 0 && scissor.extent.height > 0,
        "empty billboard rectangle"
    );
    let pipeline = &prepared.pipeline;
    for b in &prepared.plan.bindings {
        ensure!(
            prepared
                .writes
                .iter()
                .filter(|v| v.set == 0 && v.binding == b.binding && v.ty == b.ty)
                .count()
                == usize::from(b.immutable.is_none()),
            "billboard binding {}",
            b.binding
        );
    }
    let NativeBinding::Image { image: depth, .. } = &target.1 else {
        bail!("missing depth image")
    };
    let attached = |v: &NativeBinding| matches!(v,NativeBinding::Image{image,..} if image==depth);
    for write in &prepared.writes {
        let feedback = match &write.resource {
            DescriptorResource::Image { binding, .. } => attached(binding),
            DescriptorResource::ImageArray(bank) => bank.iter().any(attached),
            _ => false,
        };
        ensure!(!feedback, "billboard depth feedback");
    }
    let device = {
        let pool = vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing billboard device")?;
        ensure!(
            pool.enabled_shader_features.draw_indirect_first_instance(),
            "billboard first instance"
        );
        pool.device.handle()
    };
    let draw = draws::NativeDraw {
        pipeline: pipeline.pipeline,
        layout: pipeline.layouts.pipeline_layout,
        set_layouts: pipeline.set_layouts(),
        immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
        descriptors: prepared.writes.clone(),
        vertex: vec![],
        index: Some((index.clone(), ty)),
        call: DrawCall::Indexed {
            index_count: count,
            first_index: 0,
            vertex_offset: 0,
            instances: 1,
        },
        viewport,
        scissor,
        push: prepared.push.clone(),
        leases: vec![pipeline.clone()],
    };
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(prepared.frame) && rec.device.handle() == device,
            "billboard frame changed"
        );
        let args = billboard_row(image, rec, table, source, row).with_context(|| {
            format!("billboard job={job} slice={slice} table={table:x} source={source:x} row={row}")
        })?;
        (rec.retain)(args.lease.clone())?;
        (rec.retain)(index.lease.clone())?;
        // SAFETY: all descriptors belong to this layout and frame. The GPU culling
        // receipt covers the compute/transfer to indirect-read barrier before this scope.
        unsafe {
            let sets = draws::prepare_draw_sets(rec, &draw)?;
            draws::prepare_reads(rec, image, &draw)?;
            let _extent = chokes::begin_selected_mesh_rendering(rec, image, &targets)?;
            let d = rec.device;
            let cb = rec.command;
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, draw.pipeline);
            d.cmd_set_viewport(cb, 0, &[viewport]);
            d.cmd_set_scissor(cb, 0, &[scissor]);
            d.cmd_bind_descriptor_sets(
                cb,
                vk::PipelineBindPoint::GRAPHICS,
                draw.layout,
                0,
                &sets,
                &[],
            );
            for (stages, offset, bytes) in &draw.push {
                d.cmd_push_constants(cb, draw.layout, *stages, *offset, bytes);
            }
            d.cmd_bind_index_buffer(cb, index.buffer, index.offset, ty);
            d.cmd_draw_indexed_indirect(
                cb,
                args.buffer,
                args.offset,
                1,
                std::mem::size_of::<vk::DrawIndexedIndirectCommand>() as u32,
            );
            d.cmd_end_rendering(cb);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn billboard_slice_selects_last_pair() -> Result<()> {
        for job in [22, 23, 28, 48, 85] {
            assert_eq!(segment(job, 2, 7, false)?, 19);
            assert_eq!(segment(job, 2, 7, true)?, 20);
        }
        assert_eq!(segment(29, -1, 7, true)?, 6);
        assert!(segment(23, -1, 7, true).is_err());
        assert!(segment(23, 1, 1, false).is_err());
        assert!(segment(23, 2, u32::MAX, true).is_err());
        Ok(())
    }
}
