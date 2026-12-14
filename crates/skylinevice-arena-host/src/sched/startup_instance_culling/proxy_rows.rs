//! 024A2BE9 indexes 16-byte argument rows. CS671 leaves Y=1, Z=0,
//! so copy just X into native 12-byte [X,1,1] commands on the GPU.
use super::{batch::Prepared, meshlet_queue, storage::{self, Storage}};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_reader_chokes::Recording;
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::FrameGeneration;

#[path = "private_rows.rs"]
mod private_rows;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProxyArguments {
    Shared(u32),
    Private { owner: usize, record: usize, segment: u32 },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ProxyCommand {
    Indirect { buffer: vk::Buffer, offset: u64 },
    Direct(u32),
}

pub(crate) struct ProxyRows {
    pub selection: vk::DescriptorBufferInfo,
    pub lease: crate::startup_reader_chokes::Lease,
    pub output: vk::DescriptorBufferInfo,
    pub bank_count: u32,
    pub output_lease: crate::startup_reader_chokes::Lease,
    pub command: ProxyCommand,
    pub mapped: bool,
    pub pipeline: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct QueueKey {
    pipeline: usize,
    counter: vk::Buffer,
    output: vk::Buffer,
}

impl QueueKey {
    fn new(index: usize, queue: &meshlet_queue::Queue) -> Self {
        Self { pipeline: index, counter: queue.counter.buffer, output: queue.output.buffer }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Scope {
    image: usize,
    frame: FrameGeneration,
    device: vk::Device,
    table: usize,
}

enum Source {
    Flushed(QueueKey),
    Simple { pipeline: usize, output: Arc<OwnedBuffer> },
}

fn simple(capacity: u32, records: bool, triples: Option<&[u32]>) -> bool {
    capacity == 0 && !records && triples.is_some_and(|words|
        words.chunks(3).all(|row| matches!(row, [0, _, 0])))
}

pub(super) struct Receipt {
    scope: Scope,
    queue: Source,
    indirect: OwnedBuffer,
    private: Result<private_rows::PrivateRows>,
    max_groups: u32,
}

pub(super) fn pipeline(table: usize) -> Result<usize> {
    Ok(ImageMemory::live()?.u32_at(table.checked_add(4).context("proxy table overflow")?)? as usize)
}

// Each successful flush must use the same live output bank. acquire retains
// both native views, so a replacement cannot recycle a handle during this frame.
pub(super) fn capture(
    image: usize,
    rec: &mut Recording<'_>,
    batch: &Prepared,
    index: Result<usize>,
    prior: Option<Result<QueueKey>>,
) -> Result<QueueKey> {
    let prior = prior.transpose()?;
    let index = index?;
    ensure!(pipeline(batch.table)? == index, "proxy pipeline changed during flush");
    let queue = meshlet_queue::acquire(image, rec, batch.work, index)?;
    let key = QueueKey::new(index, &queue);
    ensure!(prior.is_none_or(|old| old == key), "proxy queue replaced between flushes");
    Ok(key)
}

fn region(row: u32) -> vk::BufferCopy {
    vk::BufferCopy::default()
        .src_offset(u64::from(row) * 16)
        .dst_offset(u64::from(row) * 12)
        .size(4)
}

fn address(row: u32, count: u32, map: &[u32]) -> Result<(u64, bool)> {
    ensure!(row < count, "proxy row {row} outside {count} arguments");
    Ok((region(row).dst_offset, map.iter().any(|packed| packed & 0x1fff_ffff == row)))
}

// PC 1E8 reads the output queue through a uniform texel buffer. Selection
// uses storage reads and the converted commands feed the indirect stage.
fn draw_barrier() -> vk::MemoryBarrier2<'static> {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    vk::MemoryBarrier2::default()
        .src_stage_mask(S::COMPUTE_SHADER | S::ALL_TRANSFER)
        .src_access_mask(A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE)
        .dst_stage_mask(S::DRAW_INDIRECT | S::MESH_SHADER_EXT)
        .dst_access_mask(A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_READ | A::SHADER_SAMPLED_READ)
}

pub(super) fn publish(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    enabled: EnabledShaderFeatures,
    queue: Option<Result<QueueKey>>,
) -> Result<vk::Buffer> {
    let batch = &storage.prepared;
    let frame = rec.key.context("missing proxy frame")?;
    let scope = Scope { image, frame, device: rec.device.handle(), table: batch.table };
    ensure!(storage.proxy.get().is_none(), "proxy rows already recorded");
    let count = batch.argument_rows;
    let args = storage.writable_layout.arguments;
    ensure!(count > 0 && args.offset == 0 && u64::from(args.bytes) == u64::from(count) * 16
        && args.bytes <= storage.writable_layout.bytes, "invalid proxy argument range {args:?}");
    let src = storage.writable.as_ref().context("missing proxy arguments")?.handle();
    let selection = storage.selection.as_ref().context("missing proxy selection")?.handle();
    let (queue, output) = match queue.transpose()? {
        Some(key) => {
            let live = meshlet_queue::acquire(image, rec, batch.work, key.pipeline)?;
            ensure!(QueueKey::new(key.pipeline, &live) == key, "proxy queue changed after flush");
            (Source::Flushed(key), live.output)
        }
        None => {
            ensure!(simple(batch.capacity, storage.work_records.is_some(),
                batch.mesh_lists.as_ref().map(|m| m.triples.as_slice())),
                "missing required meshlet queue flush");
            let pipeline = pipeline(batch.table)?;
            ensure!(meshlet_queue::absent_output(image, pipeline)?,
                "simple list bank {pipeline} has a live or partial output");
            // select_image loads descriptor zero to query its size even for
            // an empty runtime array. Count zero predicates off all fetches.
            // Vulkan requires a positive view range, one R32_UINT element.
            // SAFETY: fresh, exclusively owned until retained by the receipt.
            let output = unsafe {
                let mut allocation = OwnedBuffer::allocate(rec.device, memory, 4,
                    vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
                allocation.zero()?;
                Arc::new(allocation)
            };
            crate::startup_texel_views::mark_texel_capable(output.handle(), Arc::downgrade(&output) as std::sync::Weak<dyn Send + Sync>);
            let info = vk::DescriptorBufferInfo::default().buffer(output.handle()).range(4);
            (Source::Simple { pipeline, output }, info)
        }
    };
    ensure!(selection != vk::Buffer::null() && output.offset == 0
        && output.range.max(u64::from(count) * 4) <= u64::from(limits.max_storage_buffer_range),
        "proxy storage descriptor exceeds available range");
    let caps = enabled.mesh_shader()?;
    // Pass 19 clamps counts to 17 bits before applying the packed row shift.
    ensure!(caps.max_work_group_count[0].min(caps.max_work_group_total_count) >= 0x1ffff,
        "mesh task limits below finalized proxy count");
    let mut copies = Vec::new();
    copies.try_reserve_exact(count as usize)?;
    copies.extend((0..count).map(region));
    let bytes = u64::from(count) * 12;
    // SAFETY: this recording's device owns the memory properties. Storage is
    // retained before preparation and owns this receipt until frame retirement.
    let indirect = unsafe {
        OwnedBuffer::allocate(rec.device, memory, bytes,
            vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::INDIRECT_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL)?
    };
    let dst = indirect.handle();
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let producers = S::COMPUTE_SHADER | S::ALL_TRANSFER;
    let written = A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE;
    let before = [vk::MemoryBarrier2::default()
        .src_stage_mask(producers).src_access_mask(written)
        .dst_stage_mask(S::ALL_TRANSFER).dst_access_mask(A::TRANSFER_READ)];
    let filled = [vk::MemoryBarrier2::default()
        .src_stage_mask(S::ALL_TRANSFER).src_access_mask(A::TRANSFER_WRITE)
        .dst_stage_mask(S::ALL_TRANSFER).dst_access_mask(A::TRANSFER_WRITE)];
    let after = [draw_barrier()];
    // Retain independently until the receipt is published after all commands.
    // The CPU job has completed both private banks by this point. Only a
    // consumer of that branch depends on their snapshot.
    let private = ImageMemory::live().and_then(|mem| private_rows::capture(&mem, batch.work, batch.table));
    sv_core::startup_guard_log::observe_once("private proxy batch", batch.table as u64, || {
        let spans = private.as_ref().map(|rows| rows.len());
        format!("frame={frame:?} phase={} work={:#x} table={:#x} spans={spans:?}",
            batch.phase, batch.work, batch.table)
    });
    let max_groups = caps.max_work_group_count[0].min(caps.max_work_group_total_count);
    let receipt = Arc::new(Receipt { scope, queue, indirect, private, max_groups });
    (rec.retain)(receipt.clone())?;
    // SAFETY: disjoint, aligned, in-range X words. The new allocation has no
    // readers until the fill and every X copy are visible to the draw.
    unsafe {
        let dev = rec.device;
        let cmd = rec.command;
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&before));
        dev.cmd_fill_buffer(cmd, dst, 0, bytes, 1);
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&filled));
        dev.cmd_copy_buffer(cmd, src, dst, &copies);
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&after));
    }
    ensure!(storage.proxy.set(receipt).is_ok(), "duplicate proxy row publication");
    Ok(dst)
}

fn finalized(image: usize, rec: &Recording<'_>, table: usize) -> Result<(Arc<Storage>, Arc<Receipt>)> {
    let frame = rec.key.context("missing proxy draw frame")?;
    let storage = storage::lookup(frame, table)
        .with_context(|| format!("no culling storage for {frame:?} table={table:#x}"))?;
    let receipt = storage.proxy.get().context("proxy rows not finalized")?.clone();
    let scope = Scope { image, frame, table, device: rec.device.handle() };
    ensure!(receipt.scope == scope, "proxy receipt scope mismatch");
    Ok((storage, receipt))
}

fn billboard_index(batch: &Prepared, owner: usize, table: usize) -> Result<usize> {
    let mut matches = batch.records.iter().enumerate().filter(|(_, row)| row.owner == owner);
    let (index, _) = matches.next().with_context(|| format!("no billboard owner {owner:#x} in {table:#x}"))?;
    ensure!(matches.next().is_none(), "ambiguous billboard owner {owner:#x} in {table:#x}");
    Ok(index)
}

// The fifth output is source+48. Its guest address identifies a GPU
// destination, so consume the native batch's rebased dwords instead.
pub(crate) fn billboard_lanes(
    image: usize, rec: &mut Recording<'_>, table: usize, owner: usize,
    slice: u32, count: u32, alignment: u64, memory: &vk::PhysicalDeviceMemoryProperties,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    use crate::startup_reader_draws::BufferSlice;
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let (storage, _) = finalized(image, rec, table)?;
    let batch = &storage.prepared;
    let index = billboard_index(batch, owner, table)?;
    let lanes = batch.inputs.as_ref().and_then(|i| i.lane_outputs.as_ref())
        .context("missing billboard culling outputs")?;
    let relative = *lanes.offsets.chunks_exact(5).nth(index).and_then(|a| a.last())
        .context("missing billboard lane slot")?;
    let total = *lanes.counts.get(index).context("missing billboard lane count")?;
    let region = storage.writable_layout.lanes;
    let range = u64::from(count) * 4;
    let first = u64::from(slice) * u64::from(count);
    ensure!(count > 0 && first + u64::from(count) <= u64::from(total)
        && u64::from(relative) + u64::from(total) * 4 <= u64::from(region.bytes),
        "billboard lane slice={slice} count={count} total={total} slot={relative}");
    let offset = u64::from(region.offset) + u64::from(relative) + first * 4;
    let buffer = storage.writable.as_ref().context("missing billboard lanes")?.handle();
    if offset % alignment.max(1) == 0 {
        return Ok(BufferSlice { buffer, offset, range, lease: storage });
    }
    // A subrange can start on a dword that is not a storage descriptor
    // boundary. Copy on the recording queue and keep the original layout.
    // SAFETY: the batch and destination are retained through frame retirement.
    unsafe {
        let copy = Arc::new(OwnedBuffer::allocate(rec.device, memory, range,
            vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL)?);
        (rec.retain)(storage)?;
        (rec.retain)(copy.clone())?;
        let barrier = [vk::MemoryBarrier2::default()
            .src_stage_mask(S::COMPUTE_SHADER | S::ALL_TRANSFER)
            .src_access_mask(A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE)
            .dst_stage_mask(S::COPY).dst_access_mask(A::TRANSFER_READ)];
        rec.device.cmd_pipeline_barrier2(rec.command,
            &vk::DependencyInfo::default().memory_barriers(&barrier));
        rec.device.cmd_copy_buffer(rec.command, buffer, copy.handle(),
            &[vk::BufferCopy { src_offset: offset, dst_offset: 0, size: range }]);
        // prepare_reads supplies the transfer to vertex dependency.
        Ok(BufferSlice { buffer: copy.handle(), offset: 0, range, lease: copy })
    }
}

fn billboard_offset(base: u32, bytes: u32, relative: u32, count: u32, segment: u32) -> Result<u64> {
    // 028C7274 copies 24-byte rows, including a final sentinel at count - 1.
    const STRIDE: u32 = 24;
    ensure!(segment < count.saturating_sub(1), "billboard segment {segment} outside {count} rows");
    let length = count.checked_mul(STRIDE).context("billboard span overflow")?;
    ensure!(base % 4 == 0 && relative % STRIDE == 0
        && relative.checked_add(length).is_some_and(|end| end <= bytes)
        && base.checked_add(bytes).is_some(), "invalid billboard span {relative}+{length} in {base}+{bytes}");
    // The full span fits including the sentinel, so every selected row fits.
    Ok(u64::from(base + relative + segment * STRIDE))
}

/// 0650A540 mode 1 consumes the first five dwords of the owner+58h row.
/// Use the same device-local copy that culling updated in this frame.
pub(crate) fn billboard_row(
    image: usize,
    rec: &mut Recording<'_>,
    table: usize,
    owner: usize,
    segment: u32,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    let (storage, _) = finalized(image, rec, table)?;
    let batch = &storage.prepared;
    let index = billboard_index(batch, owner, table)?;
    let inputs = batch.inputs.as_ref().context("missing billboard culling inputs")?;
    let span = inputs.item_row_spans.chunks_exact(2).nth(index).context("missing billboard span")?;
    let rows = storage.writable_layout.item_rows;
    let offset = billboard_offset(rows.offset, rows.bytes, span[0], span[1], segment)?;
    let buffer = storage.writable.as_ref().context("missing billboard writable rows")?.handle();
    Ok(crate::startup_reader_draws::BufferSlice {
        buffer, offset, range: std::mem::size_of::<vk::DrawIndexedIndirectCommand>() as u64,
        lease: storage,
    })
}

pub(crate) fn proxy_rows(
    image: usize,
    rec: &mut Recording<'_>,
    table: usize,
    arguments: ProxyArguments,
) -> Result<ProxyRows> {
    let (storage, receipt) = finalized(image, rec, table)?;
    let frame = receipt.scope.frame;
    let batch = &storage.prepared;
    let (command, mapped) = match arguments {
        ProxyArguments::Shared(row) => {
            let (offset, mapped) = address(row, batch.argument_rows, &batch.rows)?;
            (ProxyCommand::Indirect { buffer: receipt.indirect.handle(), offset }, mapped)
        }
        ProxyArguments::Private { owner, record, segment } => {
            let groups = receipt.private.as_ref()
                .map_err(|why| anyhow::anyhow!("private proxy snapshot failed: {why:#}"))?
                .groups(owner, record, segment)
                .with_context(|| format!("private arguments phase={} work={:#x} table={table:#x} frame={frame:?}",
                    batch.phase, batch.work))?;
            ensure!(groups <= receipt.max_groups, "private mesh group count {groups} exceeds {}", receipt.max_groups);
            (ProxyCommand::Direct(groups), false)
        }
    };
    let (pipeline, output, output_lease, bank_count) = match &receipt.queue {
        Source::Flushed(key) => {
            let queue = meshlet_queue::acquire(image, rec, batch.work, key.pipeline)?;
            ensure!(QueueKey::new(key.pipeline, &queue) == *key, "proxy queue replaced before draw");
            (key.pipeline, queue.output, queue.output_lease, 1)
        }
        Source::Simple { pipeline: index, output } => {
            ensure!(pipeline(table)? == *index, "simple list bank changed");
            ensure!(meshlet_queue::absent_output(image, *index)?, "empty bank acquired a live queue");
            let lease: crate::startup_reader_chokes::Lease = output.clone();
            (*index, vk::DescriptorBufferInfo::default().buffer(output.handle()).range(4), lease, 0)
        }
    };
    let selection = vk::DescriptorBufferInfo::default()
        .buffer(storage.selection.as_ref().context("missing proxy selection")?.handle())
        .offset(0).range(u64::from(batch.argument_rows) * 4);
    let lease = storage.clone();
    (rec.retain)(storage)?;
    Ok(ProxyRows {
        selection, lease, output, output_lease, bank_count,
        command, mapped, pipeline,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn billboard_row_uses_relative_span_and_excludes_sentinel() {
        assert_eq!(billboard_offset(32, 96, 24, 3, 0).unwrap(), 56);
        assert_eq!(billboard_offset(32, 96, 24, 3, 1).unwrap(), 80);
        assert!(billboard_offset(32, 96, 24, 3, 2).is_err());
        assert!(billboard_offset(32, 96, 24, 1, 0).is_err());
        assert!(billboard_offset(32, 96, u32::MAX, 0, 0).is_err());
        assert!(billboard_offset(32, 95, 24, 3, 0).is_err());
    }

    #[test]
    fn billboard_row_rejects_misalignment_and_overflow() {
        assert!(billboard_offset(2, 96, 24, 3, 0).is_err());
        assert!(billboard_offset(32, 96, 4, 3, 0).is_err());
        assert!(billboard_offset(0, u32::MAX, 0, u32::MAX, 0).is_err());
        assert!(billboard_offset(0, u32::MAX, u32::MAX - 15, 2, 0).is_err());
        assert!(billboard_offset(u32::MAX - 3, 96, 24, 3, 0).is_err());
    }

    #[test]
    fn proxy_draw_barrier_covers_indirect_storage_and_uniform_texel_reads() {
        use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
        let barrier = draw_barrier();
        assert!(barrier.src_stage_mask.contains(S::COMPUTE_SHADER | S::ALL_TRANSFER));
        assert!(barrier.src_access_mask.contains(A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE));
        assert!(barrier.dst_stage_mask.contains(S::DRAW_INDIRECT | S::MESH_SHADER_EXT));
        assert!(barrier.dst_access_mask.contains(
            A::INDIRECT_COMMAND_READ | A::SHADER_STORAGE_READ | A::SHADER_SAMPLED_READ
        ));
    }

    #[test]
    fn proxy_command_copies_only_x_and_does_not_require_a_map_entry() {
        let copy = region(2517);
        assert_eq!((copy.src_offset, copy.dst_offset, copy.size), (40272, 30204, 4));
        assert_eq!(address(2517, 6238, &[0xe000_0000 | 2517]).unwrap(), (30204, true));
        assert_eq!(address(2517, 6238, &[]).unwrap(), (30204, false));
        assert_eq!(region(6237).dst_offset + 12, 6238 * 12);
        assert!(address(6238, 6238, &[]).is_err());
    }

    #[test]
    fn only_complete_zero_id_lists_can_publish_without_a_flush() {
        let rows = Some(&[0, 7, 0, 0, 8, 0][..]);
        assert!(simple(0, false, rows));
        assert!(!simple(1, false, rows));
        assert!(!simple(0, true, rows));
        assert!(!simple(0, false, None));
        for bad in [&[0, 1][..], &[0, 1, 3], &[1, 2, 0]] {
            assert!(!simple(0, false, Some(bad)));
        }
    }

    #[test]
    fn proxy_receipt_distinguishes_generation_device_and_queue_replacement() {
        let scope = Scope { image: 1, frame: FrameGeneration::synthetic(2, 3),
            table: 4, device: vk::Device::from_raw(5) };
        assert!(scope != Scope { frame: FrameGeneration::synthetic(2, 4), ..scope });
        assert!(scope != Scope { device: vk::Device::from_raw(6), ..scope });
        assert!(scope != Scope { table: 7, ..scope });
        let key = QueueKey { pipeline: 0, counter: vk::Buffer::from_raw(1), output: vk::Buffer::from_raw(2) };
        assert!(key != QueueKey { pipeline: 1, ..key });
        assert!(key != QueueKey { output: vk::Buffer::from_raw(3), ..key });
    }
}
