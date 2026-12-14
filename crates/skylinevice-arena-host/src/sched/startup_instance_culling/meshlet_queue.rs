//! 02E334BF..02E35786 resets the populated meshlet queues before the
//! depth lists. Pass 18 CS670 stores one zero dword (02E356B5).
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_prim_grid_roots as grid;
use crate::startup_reader_chokes::{Recording, try_with_recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use sv_core::startup_guard_log::observe_once;
use sv_frame::FrameGeneration;
use sv_prim::startup_prim_rawview::{self as raw, NativeRawView};

const SLOTS: usize = 8;
const COUNTERS: u32 = 0x0B3F_59C0;
const COUNTER_ROOTS: u32 = 0x0B3F_5A00;
const OUTPUTS: u32 = 0x0B3F_5A50;
const OUTPUT_ROOTS: u32 = 0x0B3F_5980;
const CAPACITY: u32 = 0x09C8_FF80;
const MAX_RECORDS: u32 = 0x40000;

pub(crate) struct Queue {
    pub counter: vk::DescriptorBufferInfo,
    pub output: vk::DescriptorBufferInfo,
    pub output_lease: crate::startup_reader_chokes::Lease,
    pub capacity: u32,
}

struct Reset {
    generation: u64,
    buffer: vk::Buffer,
    view: Weak<NativeRawView>,
}

struct Receipt {
    frame: FrameGeneration,
    work: usize,
    counters: [Option<Reset>; SLOTS],
}

type Slot = Arc<OnceLock<Receipt>>;
static RECEIPTS: Mutex<BTreeMap<usize, Slot>> = Mutex::new(BTreeMap::new());

fn start(slots: &mut BTreeMap<usize, Slot>, image: usize) -> Slot {
    let slot = Slot::default();
    slots.insert(image, slot.clone());
    slot
}

impl Receipt {
    fn counter(&self, frame: FrameGeneration, work: usize, index: usize) -> Result<&Reset> {
        ensure!(
            self.frame == frame && work != 0 && self.work == work,
            "queue reset mismatch frame={frame:?} work={work:#x} recorded={:?}/{:#x}",
            self.frame,
            self.work
        );
        self.counters
            .get(index)
            .and_then(Option::as_ref)
            .with_context(|| format!("queue {index} has no recorded counter reset"))
    }
}

fn memory(image: usize) -> Result<ImageMemory> {
    let mem = ImageMemory::live()?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(mem.global(0)),
        "queue title image changed"
    );
    Ok(mem)
}

fn cell(mem: &dyn TitleMemory, base: u32, index: usize) -> Result<usize> {
    ensure!(index < SLOTS, "queue index {index} outside slot table");
    mem.global_ptr(base + 8 * index as u32)
}

fn view(image: usize, root: usize, alias: usize, bytes: u64) -> Result<Arc<NativeRawView>> {
    ensure!(
        root != 0 && alias != 0,
        "missing queue root {root:#x} or alias {alias:#x}"
    );
    let v = raw::acquire(image, alias)?
        .with_context(|| format!("missing queue alias {alias:#x} root {root:#x}"))?;
    // Dedicated grid create_store includes STORAGE_BUFFER and TRANSFER_DST.
    let live = grid::resolve_root(image, root).context("missing grid allocation")?;
    ensure!(
        grid::resolve_g5_root(image, root).is_none()
            && v.root == root
            && v.view_record == alias
            && live.buffer != vk::Buffer::null()
            && v.buffer == live.buffer
            && v.backing_generation == live.generation
            && live.base == 0
            && live.size == bytes
            && v.offset == 0
            && v.shader_offset == 0
            && v.range == bytes
            && v.shape.offset == 0
            && v.shape.range == bytes,
        "queue root={root:#x} alias={alias:#x} expected {bytes} bytes, grid {:?}/{} {}+{}, view root={:#x} {:?}/{} {}+{} bias={}",
        live.buffer,
        live.generation,
        live.base,
        live.size,
        v.root,
        v.buffer,
        v.backing_generation,
        v.offset,
        v.range,
        v.shader_offset
    );
    Ok(v)
}

fn barrier(buffer: vk::Buffer, before: bool) -> vk::BufferMemoryBarrier2<'static> {
    let compute = (
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
    );
    let transfer = (
        vk::PipelineStageFlags2::ALL_TRANSFER,
        vk::AccessFlags2::TRANSFER_WRITE,
    );
    let (src, dst) = if before {
        (compute, transfer)
    } else {
        (transfer, compute)
    };
    vk::BufferMemoryBarrier2::default()
        .buffer(buffer)
        .offset(0)
        .size(4)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(src.0)
        .src_access_mask(src.1)
        .dst_stage_mask(dst.0)
        .dst_access_mask(dst.1)
}

fn record(image: usize, phase: usize, slot: &Slot) -> Result<()> {
    let mem = memory(image)?;
    ensure!(phase != 0, "missing queue phase");
    let work = mem.u64_at(phase.checked_add(0x760).context("queue phase overflow")?)? as usize;
    ensure!(work != 0, "missing queue phase work");
    let mut selected = Vec::with_capacity(SLOTS);
    for i in 0..SLOTS {
        let alias = cell(&mem, COUNTERS, i)?;
        if alias == 0 {
            continue;
        }
        let root = cell(&mem, COUNTER_ROOTS, i)?;
        let counter = view(image, root, alias, 4).with_context(|| format!("queue {i} counter"))?;
        selected.push((i, counter));
    }
    if selected.is_empty() {
        return Ok(());
    }
    crate::startup_meshlet_tessellation::verify_queue_clear(image)?;
    let recorded = try_with_recording(image, &mut |rec| {
        let frame = rec.key.context("missing queue recording generation")?;
        let mut counters = std::array::from_fn(|_| None);
        for (i, counter) in &selected {
            (rec.retain)(counter.clone())?;
            counters[*i] = Some(Reset {
                generation: counter.backing_generation,
                buffer: counter.buffer,
                view: Arc::downgrade(counter),
            });
        }
        // Job entry precedes the first list rendering scope. dynamic_rendering
        // is the device capability, not a scope-open flag.
        for (_, counter) in &selected {
            let buffer = counter.buffer;
            let before = [barrier(buffer, true)];
            let after = [barrier(buffer, false)];
            // SAFETY: active primary outside rendering, exact retained dedicated
            // dword with TRANSFER_DST and zero aligned offset.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&before),
                );
                rec.device.cmd_fill_buffer(rec.command, buffer, 0, 4, 0);
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&after),
                );
            }
        }
        ensure!(
            slot.set(Receipt {
                frame,
                work,
                counters
            })
            .is_ok(),
            "duplicate queue reset recording"
        );
        observe_once("job65 CS670 queue reset", 1, || {
            format!(
                "image={image:#x} frame={frame:?} work={work:#x} counters(index,buffer,generation)={:?}",
                selected
                    .iter()
                    .map(|(i, c)| (*i, c.buffer, c.backing_generation))
                    .collect::<Vec<_>>()
            )
        });
        Ok(())
    })?;
    ensure!(recorded, "no primary recording for queue reset");
    Ok(())
}

pub(crate) fn reset(image: usize, phase: usize) {
    // Replace before all fallible work. A late prior job cannot republish.
    let slot = start(
        &mut RECEIPTS.lock().unwrap_or_else(|e| e.into_inner()),
        image,
    );
    if let Err(error) = record(image, phase, &slot) {
        observe_once("job65 CS670 queue reset", 0, || {
            format!("image={image:#x} phase={phase:#x} unavailable: {error:#}")
        });
    }
}

pub(super) fn absent_output(image: usize, index: usize) -> Result<bool> {
    let mem = memory(image)?;
    Ok(cell(&mem, OUTPUT_ROOTS, index)? == 0 && cell(&mem, OUTPUTS, index)? == 0)
}

fn output_view(image: usize, index: usize) -> Result<Arc<NativeRawView>> {
    let mem = memory(image)?;
    let output = view(
        image,
        cell(&mem, OUTPUT_ROOTS, index)?,
        cell(&mem, OUTPUTS, index)?,
        u64::from(MAX_RECORDS) * 4,
    )
    .with_context(|| format!("queue {index} output"))?;
    Ok(output)
}

pub(crate) fn acquire(
    image: usize,
    rec: &mut Recording<'_>,
    work: usize,
    index: usize,
) -> Result<Queue> {
    let frame = rec.key.context("missing culling recording generation")?;
    let slot = RECEIPTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&image)
        .cloned()
        .context("missing queue reset job")?;
    let reset = slot
        .get()
        .context("queue reset not recorded")?
        .counter(frame, work, index)?;
    let mem = memory(image)?;
    let counter = view(
        image,
        cell(&mem, COUNTER_ROOTS, index)?,
        cell(&mem, COUNTERS, index)?,
        4,
    )?;
    ensure!(
        counter.buffer == reset.buffer
            && counter.backing_generation == reset.generation
            && reset.view.ptr_eq(&Arc::downgrade(&counter)),
        "queue {index} counter replaced after reset"
    );
    let output = output_view(image, index)?;
    let capacity = mem.u32_at(mem.global(CAPACITY + 4 * index as u32))?;
    ensure!(
        capacity <= MAX_RECORDS,
        "queue {index} capacity {capacity} exceeds output size"
    );
    let queue = Queue {
        counter: counter.descriptor(),
        output: output.descriptor(),
        output_lease: output.clone(),
        capacity,
    };
    (rec.retain)(counter)?;
    (rec.retain)(output)?;
    ensure!(
        RECEIPTS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&image)
            .is_some_and(|s| Arc::ptr_eq(s, &slot)),
        "queue {index} reset job changed during acquisition"
    );
    observe_once("culling meshlet queue", index as u64, || {
        format!(
            "frame={frame:?} work={work:#x} index={index} counter={:?} output={:?} capacity={capacity}",
            queue.counter, queue.output
        )
    });
    Ok(queue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;

    #[test]
    fn queue_reset_is_scoped_to_job_frame_work_and_index() -> Result<()> {
        let mut slots = BTreeMap::new();
        let old = start(&mut slots, 1);
        let frame = FrameGeneration::synthetic(1, 7);
        let fresh = start(&mut slots, 1);
        let mut counters = std::array::from_fn(|_| None);
        counters[1] = Some(Reset {
            generation: 10,
            buffer: vk::Buffer::from_raw(1),
            view: Weak::new(),
        });
        assert!(
            old.set(Receipt {
                frame,
                work: 6,
                counters
            })
            .is_ok()
        );
        assert!(slots[&1].get().is_none() && Arc::ptr_eq(&slots[&1], &fresh));
        let receipt = old.get().unwrap();
        assert_eq!(receipt.counter(frame, 6, 1)?.generation, 10);
        assert!(
            receipt
                .counter(FrameGeneration::synthetic(2, 7), 6, 1)
                .is_err()
        );
        assert!(receipt.counter(frame, 7, 1).is_err());
        assert!(receipt.counter(frame, 6, 0).is_err());
        assert!(receipt.counter(frame, 6, 8).is_err());
        Ok(())
    }

    #[test]
    fn queue_tables_cover_eight_distinct_slots() -> Result<()> {
        let mut m = FakeMemory::default();
        for base in [COUNTERS, COUNTER_ROOTS, OUTPUTS, OUTPUT_ROOTS] {
            m.put_u64(m.g(base + 56), base as u64)?;
            assert_eq!(cell(&m, base, 0)?, 0);
            assert_eq!(cell(&m, base, 7)?, base as usize);
            assert!(cell(&m, base, 8).is_err());
        }
        Ok(())
    }

    #[test]
    fn queue_reset_orders_one_dword() {
        let buffer = vk::Buffer::from_raw(42);
        let before = barrier(buffer, true);
        let after = barrier(buffer, false);
        assert_eq!((before.buffer, before.offset, before.size), (buffer, 0, 4));
        assert_eq!((after.buffer, after.offset, after.size), (buffer, 0, 4));
        assert_eq!(before.dst_access_mask, vk::AccessFlags2::TRANSFER_WRITE);
        assert_eq!(after.src_access_mask, before.dst_access_mask);
        assert_eq!(
            after.dst_stage_mask,
            vk::PipelineStageFlags2::COMPUTE_SHADER
        );
        assert_eq!(after.dst_access_mask, before.src_access_mask);
    }
}
