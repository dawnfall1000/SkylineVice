//! Inputs awaiting instance culling. Registration establishes storage lifetime
//! only. The GPU producer still owes the selection writes and their visibility.

#[path = "depth_params.rs"]
mod depth_params;
#[path = "projection.rs"]
mod projection;
#[path = "writable.rs"]
mod writable;

use super::{batch::Prepared, prop, read_only};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use sv_frame::FrameGeneration;

pub(crate) fn capture_depth_inputs() -> anyhow::Result<(usize, [u32; 5])> {
    let params = depth_params::capture()?;
    Ok((params.entry, params.words))
}

#[derive(Clone, Copy)]
pub(super) struct ReserveCaps {
    pub core: vk::PhysicalDeviceFeatures,
    pub texel: vk::FormatFeatureFlags2,
    pub subgroup_size: u32,
}

pub(crate) struct Storage {
    pub(super) proxy: std::sync::OnceLock<Arc<super::proxy_rows::Receipt>>,
    pub(crate) prepared: Prepared,
    pub(crate) depth_params: Option<OwnedBuffer>,
    pub(crate) projection: Option<OwnedBuffer>,
    pub(crate) writable: Option<OwnedBuffer>,
    pub(crate) writable_layout: writable::Layout,
    writable_upload: Option<OwnedBuffer>,
    pub(crate) selection: Option<OwnedBuffer>,
    pub(crate) work_records: Option<OwnedBuffer>,
    pub(crate) work_indices: Option<OwnedBuffer>,
    pub(crate) read_only: Option<OwnedBuffer>,
    pub(crate) read_layout: Option<read_only::Layout>,
    pub(crate) dispatch: Option<OwnedBuffer>,
    pub(crate) map: Option<OwnedBuffer>,
}

type Registry = HashMap<(FrameGeneration, usize), Weak<Storage>>;
static INPUTS: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) fn lookup(key: FrameGeneration, table: usize) -> Option<Arc<Storage>> {
    INPUTS.lock().ok()?.get(&(key, table))?.upgrade()
}

fn row_sizes(count: u32) -> (u64, u64) {
    (16 * u64::from(count), 4 * u64::from(count))
}

// 024A0F71/024A3436: table+58 holds one 32-byte record. Pass 10
// (CS 5-662 PC 18) writes only the first three dwords, leaving the tail alone.
const DISPATCH_BYTES: u64 = 32;
const DISPATCH_PREFIX: [u8; 12] = [0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];

// 024A0420 pass 11, CS 5-663 PC 0..28 writes one zero per enabled word.
fn selection_clear_bytes(words: u32, rows: u32) -> Result<u64> {
    ensure!(words <= rows, "instance culling clear of {words} words exceeds {rows} selection rows");
    Ok(4 * u64::from(words))
}

fn argument_template(size: u64) -> Result<Vec<u8>> {
    let len = usize::try_from(size)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len)?;
    bytes.resize(len, 0);
    for row in bytes.chunks_exact_mut(16) {
        row[4..8].copy_from_slice(&1u32.to_le_bytes());
    }
    Ok(bytes)
}

fn map_data(rows: &[u32], map_bytes: u32) -> Result<&[u8]> {
    let len = std::mem::size_of_val(rows);
    ensure!(
        len == map_bytes as usize,
        "instance culling row map requires {map_bytes} bytes, got {len}"
    );
    Ok(dword_bytes(rows))
}

fn dword_bytes(words: &[u32]) -> &[u8] {
    // SAFETY: u32 has no padding. The shared slice borrows exactly the initialized
    // dwords for the duration of the upload (little-endian host).
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), std::mem::size_of_val(words)) }
}

fn work_record_bytes(capacity: u32) -> u64 {
    u64::from(capacity) * 16
}

impl Storage {
    // SAFETY: memory must describe device and device must outlive the recording leases.
    unsafe fn allocate(device: &Device, memory: &vk::PhysicalDeviceMemoryProperties, prepared: Prepared) -> Result<Self> {
        use vk::{BufferUsageFlags as Usage, MemoryPropertyFlags as Memory};

        let rows = map_data(&prepared.rows, prepared.map_bytes)?;
        let (argument_size, selection_size) = row_sizes(prepared.argument_rows);
        let allocate = |size, usage, flags| {
            (size != 0)
                .then(|| unsafe { OwnedBuffer::allocate(device, memory, size, usage, flags) })
                .transpose()
        };
        let upload = |bytes: &[u8], usage| -> Result<Option<OwnedBuffer>> {
            let mut buffer = allocate(bytes.len() as u64, usage, Memory::HOST_VISIBLE)?;
            if let Some(buffer) = &mut buffer {
                // SAFETY: this exact-sized buffer is private until frame retention.
                unsafe { buffer.write_full(bytes)? };
            }
            Ok(buffer)
        };
        // One USER[2]+1150h binding. Only the argument and item rows have
        // initial content. The GPU produces the lane data in the same allocation.
        let inputs = prepared.inputs.as_ref();
        let item_rows = inputs.map(|i| i.item_row_data.as_slice()).unwrap_or_default();
        let lanes = inputs.and_then(|i| i.lane_outputs.as_ref());
        let writable_layout = writable::Layout::new(argument_size, item_rows.len(), lanes.map_or(0, |l| l.bytes))?;
        let writable = allocate(
            u64::from(writable_layout.bytes),
            Usage::STORAGE_BUFFER | Usage::INDIRECT_BUFFER | Usage::TRANSFER_DST | Usage::TRANSFER_SRC,
            Memory::DEVICE_LOCAL,
        )?;
        let writable_upload = upload(&writable_layout.prefix(item_rows)?, Usage::TRANSFER_SRC)?;
        let selection = allocate(
            selection_size,
            Usage::STORAGE_BUFFER | Usage::UNIFORM_TEXEL_BUFFER | Usage::STORAGE_TEXEL_BUFFER | Usage::TRANSFER_DST,
            Memory::DEVICE_LOCAL,
        )?;
        let dispatch = allocate(
            if prepared.dispatch_setup { DISPATCH_BYTES } else { 0 },
            Usage::STORAGE_BUFFER | Usage::INDIRECT_BUFFER | Usage::TRANSFER_DST,
            Memory::DEVICE_LOCAL,
        )?;
        // 024A0420: +68 holds the packed CPU row map in pair order.
        let map = upload(rows, Usage::UNIFORM_TEXEL_BUFFER)?;
        // 024A098D..024A0A55: +48 (0BF6EC58) holds capacity 16-byte work records.
        let work_records = allocate(work_record_bytes(prepared.capacity), Usage::STORAGE_BUFFER, Memory::DEVICE_LOCAL)?;
        // Keep setup transfers and their leases even when this batch cannot
        // supply the full read-only binding. Never expose a partial table.
        let packed = (|| -> Result<_> {
            let inputs = inputs.context("missing culling input records")?;
            let lanes = lanes.context("missing culling lane layout")?;
            let spans = writable_layout.row_spans(&inputs.item_row_spans)?;
            let offsets = writable_layout.lane_offsets(&lanes.offsets)?;
            let packed = read_only::build(&prepared, &spans, &offsets, writable_layout.arguments.offset)?;
            let blob = upload(&packed.bytes, Usage::STORAGE_BUFFER).context("upload culling read-only buffer")?;
            let list = upload(dword_bytes(&packed.indices), Usage::STORAGE_BUFFER).context("upload culling work offsets")?;
            Ok((blob, list, packed.layout))
        })();
        let (read_only, work_indices, read_layout) = match packed {
            Ok((blob, list, layout)) => (blob, list, Some(layout)),
            Err(error) => {
                sv_core::startup_guard_log::observe_once("instance culling read-only unavailable", u64::from(prepared.phase), || {
                    format!("table {:#x} phase {}: {error:#}", prepared.table, prepared.phase)
                });
                (None, None, None)
            }
        };
        let depth_params = depth_params::capture().and_then(|params| {
            let buffer = upload(dword_bytes(&params.words), Usage::STORAGE_BUFFER)?
                .context("missing depth parameter upload")?;
            sv_core::startup_guard_log::observe_once("instance culling depth parameters", u64::from(prepared.phase), || {
                let [width, height, x, y, product] = params.words;
                format!("phase={} index={} entry={:#x} extent={width}x{height} pair=({:?},{:?}) scale={:?} product={:?} uploaded=20",
                    prepared.phase, params.index, params.entry, f32::from_bits(x), f32::from_bits(y),
                    params.scale, f32::from_bits(product))
            });
            Ok(buffer)
        }).inspect_err(|error| {
            sv_core::startup_guard_log::observe_once("instance culling depth parameters unavailable", u64::from(prepared.phase), || {
                format!("phase={} error={error:#}", prepared.phase)
            });
        }).ok();
        let projection = projection::capture(prepared.phase, prepared.work).and_then(|params| {
            let buffer = upload(&params.bytes, Usage::STORAGE_BUFFER)?
                .context("missing projection upload")?;
            sv_core::startup_guard_log::observe_once("instance culling projection", u64::from(prepared.phase), || {
                format!("phase={} table={:#x} work={:#x} {}",
                    prepared.phase, prepared.table, prepared.work, params.summary())
            });
            Ok(buffer)
        }).inspect_err(|error| {
            sv_core::startup_guard_log::observe_once("instance culling projection unavailable", u64::from(prepared.phase), || {
                format!("phase={} table={:#x} work={:#x} error={error:#}",
                    prepared.phase, prepared.table, prepared.work)
            });
        }).ok();
        Ok(Self {
            proxy: std::sync::OnceLock::new(),
            prepared,
            depth_params,
            projection,
            writable,
            writable_layout,
            writable_upload,
            selection,
            dispatch,
            map,
            work_records,
            work_indices,
            read_only,
            read_layout,
        })
    }
}

pub(crate) fn publish(image: usize, prepared: Prepared) -> Result<bool> {
    // Release the renderer pool lock before entering the frame recorder.
    let (device, memory, limits, enabled, caps) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing instance culling renderer device")?;
        let instance = &pool.owner.instance;
        // SAFETY: the pool owns this instance and physical device.
        let memory = unsafe { instance.get_physical_device_memory_properties(pool.physical) };
        let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
        let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup);
        unsafe { instance.get_physical_device_properties2(pool.physical, &mut props) };
        let limits = props.properties.limits;
        let mut format = vk::FormatProperties3::default();
        // CS664 reads and updates the +50 selection buffer as R32_UINT.
        // SAFETY: query this pool's physical device while the owner is locked.
        unsafe {
            instance.get_physical_device_format_properties2(
                pool.physical,
                vk::Format::R32_UINT,
                &mut vk::FormatProperties2::default().push_next(&mut format),
            );
        }
        let caps = ReserveCaps {
            core: pool.core_features,
            texel: format.buffer_features,
            subgroup_size: subgroup.subgroup_size,
        };
        (pool.device.handle(), memory, limits, pool.enabled_shader_features, caps)
    };
    let mut pending = Some(prepared);
    crate::startup_reader_chokes::try_with_recording(image, &mut |rec| {
        let key = rec.key.context("instance culling requires a frame generation")?;
        let prepared = pending.take().context("instance culling batch already consumed")?;
        let id = (key, prepared.table);
        {
            let mut registry = INPUTS.lock().ok().context("instance culling registry poisoned")?;
            registry.retain(|_, entry| entry.strong_count() != 0);
            // A failed replacement must never return the previous batch. Its
            // existing GPU users keep their original lease until retirement.
            registry.remove(&id);
        }
        ensure!(rec.device.handle() == device, "instance culling recording device mismatch");
        let clear_bytes = selection_clear_bytes(prepared.selection_clear_words, prepared.argument_rows)?;
        // SAFETY: the recording uses the queried device and owns the lease through its fence.
        let storage = Arc::new(unsafe { Storage::allocate(rec.device, &memory, prepared)? });
        let clear = (clear_bytes != 0)
            .then(|| storage.selection.as_ref().context("instance culling clear missing selection buffer"))
            .transpose()?;
        (rec.retain)(storage.clone())?;
        let mut registry = INPUTS.lock().ok().context("instance culling registry poisoned")?;
        let transfer_barriers = |buffer: &OwnedBuffer, bytes: u64| {
            [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::DRAW_INDIRECT)
                .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ
                    | vk::AccessFlags2::SHADER_STORAGE_WRITE
                    | vk::AccessFlags2::INDIRECT_COMMAND_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer.handle())
                .offset(0)
                .size(bytes)]
        };
        if let Some(source) = &storage.writable_upload {
            let buffer = storage.writable.as_ref().context("missing culling writable destination")?;
            let bytes = u64::from(storage.writable_layout.initialized());
            let barriers = transfer_barriers(buffer, bytes);
            let dependency = vk::DependencyInfo::default().buffer_memory_barriers(&barriers);
            // SAFETY: both buffers are retained through the frame fence. The
            // nonempty copy covers exactly the source, excluding all lane data.
            unsafe {
                rec.device.cmd_copy_buffer(rec.command, source.handle(), buffer.handle(),
                    &[vk::BufferCopy::default().size(bytes)]);
                rec.device.cmd_pipeline_barrier2(rec.command, &dependency);
            }
        }
        sv_core::startup_guard_log::observe_once("instance culling writable layout", 0, || {
            format!("table {:#x} phase {} key {key:?} {:?} initialized={} GPU cull pending",
                storage.prepared.table, storage.prepared.phase,
                storage.writable_layout, storage.writable_layout.initialized())
        });
        if let Some(layout) = &storage.read_layout {
            sv_core::startup_guard_log::observe_once("instance culling read-only packed", u64::from(storage.prepared.phase), || {
                format!("table {:#x} phase {} records={} list_count={} bytes={} views={} descriptors={} sections={:?}",
                    storage.prepared.table, storage.prepared.phase, layout.records, layout.list_count,
                    layout.bytes, layout.views.len(), layout.descriptors, layout.sections)
            });
        }
        if let Some(buffer) = &storage.dispatch {
            let barriers = transfer_barriers(buffer, DISPATCH_PREFIX.len() as u64);
            let dependency = vk::DependencyInfo::default().buffer_memory_barriers(&barriers);
            // SAFETY: outside rendering, storage retained through the frame fence.
            // The aligned update fits the new, private TRANSFER_DST allocation.
            unsafe {
                rec.device.cmd_update_buffer(rec.command, buffer.handle(), 0, &DISPATCH_PREFIX);
                rec.device.cmd_pipeline_barrier2(rec.command, &dependency);
            }
            sv_core::startup_guard_log::observe_once("instance culling pass 10 setup recorded", 0, || {
                format!(
                    "vkCmdUpdateBuffer [0,1,1] table {:#x} phase {} key {key:?}, GPU cull pending",
                    storage.prepared.table, storage.prepared.phase,
                )
            });
        }
        if let Some(buffer) = clear {
            let barriers = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer.handle())
                .offset(0)
                .size(clear_bytes)];
            let dependency = vk::DependencyInfo::default().buffer_memory_barriers(&barriers);
            // SAFETY: recording outside rendering, retained TRANSFER_DST buffer,
            // nonempty dword-aligned prefix bounded by the selection allocation.
            unsafe {
                rec.device.cmd_fill_buffer(rec.command, buffer.handle(), 0, clear_bytes, 0);
                rec.device.cmd_pipeline_barrier2(rec.command, &dependency);
            }
            sv_core::startup_guard_log::observe_once("instance culling pass 11 clear recorded", 0, || {
                format!(
                    "vkCmdFillBuffer {clear_bytes} bytes table {:#x} phase {} key {key:?}, GPU cull pending",
                    storage.prepared.table, storage.prepared.phase,
                )
            });
        }
        registry.insert(id, Arc::downgrade(&storage));
        drop(registry);
        // Keep the completed setup transfers even if a later group cannot bind.
        prop::prepare(image, rec, &storage, &memory, &limits, enabled, caps);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_setup_writes_only_three_words_of_one_record() {
        assert_eq!(DISPATCH_BYTES, 32);
        let mut record = [0xa5; DISPATCH_BYTES as usize];
        record[..DISPATCH_PREFIX.len()].copy_from_slice(&DISPATCH_PREFIX);
        for (word, expected) in record[..12].chunks_exact(4).zip([0u32, 1, 1]) {
            assert_eq!(word, expected.to_le_bytes());
        }
        assert_eq!(&record[12..], &[0xa5; 20]);
    }

    #[test]
    fn selection_clear_is_a_bounded_word_prefix() {
        assert_eq!(selection_clear_bytes(0, 0).unwrap(), 0);
        assert_eq!(selection_clear_bytes(0, 8).unwrap(), 0);
        assert_eq!(selection_clear_bytes(3, 8).unwrap(), 12);
        assert_eq!(selection_clear_bytes(8, 8).unwrap(), 32);
        assert_eq!(selection_clear_bytes(u32::MAX, u32::MAX).unwrap(), 0x3_ffff_fffc);
        assert!(selection_clear_bytes(1, 0).is_err());
        assert!(selection_clear_bytes(9, 8).is_err());
    }

    #[test]
    fn work_records_use_capacity() {
        assert_eq!(work_record_bytes(0), 0);
        assert_eq!(work_record_bytes(3), 48);
        assert_eq!(work_record_bytes(u32::MAX), 0xffff_ffff0);
    }

    #[test]
    fn row_sizes_widen_before_scaling() {
        assert_eq!(row_sizes(0), (0, 0));
        assert_eq!(row_sizes(3), (48, 12));
        assert_eq!(row_sizes(u32::MAX), (0xffff_ffff0, 0x3_ffff_fffc));
    }

    #[test]
    fn arguments_start_with_one_instance_and_zero_counts() {
        assert!(argument_template(0).unwrap().is_empty());
        let bytes = argument_template(row_sizes(2).0).unwrap();
        assert_eq!(bytes.len(), 32);
        for row in bytes.chunks_exact(16) {
            assert_eq!(row, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn map_requires_exact_packed_dwords() {
        assert!(map_data(&[], 0).unwrap().is_empty());
        assert!(map_data(&[], 4).is_err());
        let rows = [0x1122_3344, 0x5566_7788];
        assert_eq!(map_data(&rows, 8).unwrap(), &[0x44, 0x33, 0x22, 0x11, 0x88, 0x77, 0x66, 0x55]);
        for bytes in [0, 4, 7, 9, 12] {
            assert!(map_data(&rows, bytes).is_err());
        }
    }
}
