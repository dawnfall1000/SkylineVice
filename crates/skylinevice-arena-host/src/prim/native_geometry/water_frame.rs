//! Shared frame inputs for 062DA439 WMG_RasterizeHW and job 82 CS280.
//! Keep the current worker's selected child lease or CPU row upload with
//! the operation, never a guest pointer or the previous frame's selection.
use super::{depth_lists::depth_first_root, mesh_route::mesh_frame_row, title_mem::TitleMemory};
use crate::{startup_native_pass_slots::engine_semantic_id, startup_reader_draws as draws};
use anyhow::{Result, bail, ensure};
use ash::vk;

const PROJECTION_BYTES: usize = 0x120;
const FIRST_ROOT: u32 = 0x6E87_25E4;

fn cpu_frame_row(
    mem: &dyn TitleMemory,
    tls: usize,
    key: draws::SlotKey,
) -> Result<Option<Vec<u8>>> {
    let Some(view) = mesh_frame_row::resolve(mem, tls, key)? else {
        return Ok(None);
    };
    let draws::SlotView::Cpu { ptr, len } = view else {
        bail!("expected a CPU frame row for {key:?}");
    };
    // The largest of the known five-lane frame rows is 0C032C40.
    ensure!((1..=0x7FC).contains(&len), "invalid frame row length {len:#x}");
    let mut bytes = vec![0; len];
    mem.read(ptr, &mut bytes)?;
    Ok(Some(bytes))
}

/// Caller has verified an empty read-only storage-buffer slot without pending data.
/// CS280 inherits the rotating root and lane-selected frame rows from the engine.
/// Match live semantic IDs, including the table, before taking any snapshot.
pub(crate) fn compute_frame_buffer(
    mem: &dyn TitleMemory,
    tls: usize,
    image: usize,
    key: draws::SlotKey,
) -> Result<Option<draws::BufferSlice>> {
    if !matches!(key.table, draws::Table::A | draws::Table::F) {
        return Ok(None);
    }
    let root = key.table == draws::Table::A && {
        let id = engine_semantic_id(image, 0, FIRST_ROOT);
        id != 0 && id >> 2 == key.slot
    };
    let (slice, expected) = match (root, cpu_frame_row(mem, tls, key)?) {
        (true, Some(_)) => bail!("ambiguous compute frame semantic {key:?}"),
        (true, None) => (depth_first_root::acquire(mem)?, 0x800),
        (false, Some(bytes)) => {
            let upload = draws::upload(image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
            (upload, bytes.len() as u64)
        }
        (false, None) => return Ok(None),
    };
    ensure!(
        slice.range == expected,
        "compute frame {key:?} has {:#x} bytes, expected {expected:#x}",
        slice.range
    );
    Ok(Some(slice))
}

fn projection(
    mem: &dyn TitleMemory,
    tls: usize,
    key: draws::SlotKey,
) -> Result<[u8; PROJECTION_BYTES]> {
    let Some(draws::SlotView::Cpu { ptr, len }) = mesh_frame_row::resolve(mem, tls, key)? else {
        bail!("missing water projection row for A{}", key.slot);
    };
    ensure!(len == PROJECTION_BYTES, "water projection row length {len:#x}");
    let mut bytes = [0; PROJECTION_BYTES];
    mem.read(ptr, &mut bytes)?;
    Ok(bytes)
}

/// Caller has verified a null read-only storage-buffer slot.
pub(crate) fn water_frame_buffer(
    mem: &dyn TitleMemory,
    tls: usize,
    image: usize,
    key: draws::SlotKey,
) -> Result<Option<draws::BufferSlice>> {
    if key.table != draws::Table::A {
        return Ok(None);
    }
    let matches = |hash| {
        let id = engine_semantic_id(image, 0, hash);
        id != 0 && id >> 2 == key.slot
    };
    // VS6764 +532C and PS6826 +58 share the rotating root. PS6826
    // +28 reads the projection selected by 00136D07/15/27.
    let (slice, expected) = match (matches(FIRST_ROOT), matches(0x314B_8C17)) {
        (true, false) => (depth_first_root::acquire(mem)?, 0x800),
        (false, true) => {
            let bytes = projection(mem, tls, key)?;
            let upload = draws::upload(image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
            (upload, PROJECTION_BYTES as u64)
        }
        (false, false) => return Ok(None),
        (true, true) => bail!("ambiguous water frame semantic A{}", key.slot),
    };
    ensure!(
        slice.range == expected,
        "water frame A{} has {:#x} bytes, expected {expected:#x}",
        key.slot,
        slice.range
    );
    Ok(Some(slice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    #[test]
    fn compute_frame_rows_follow_semantics_and_snapshot_exact_bytes() -> Result<()> {
        let tls = 0x20000;
        let mut mem = FakeMemory::default();
        mem.put_u8(tls - tls::LANE, 1)?;
        mem.put_u8(tls - tls::STACK, 2)?;
        for (table, slot, cell, source, len) in [
            (draws::Table::A, 144, 0x0C03_6A96, 0x0C03_2C40, 0x7FC),
            (draws::Table::A, 286, 0x0C03_6A9E, 0x0C03_6140, 0x120),
            (draws::Table::F, 75, 0x0C03_6B24, 0x0C03_5430, 0x290),
        ] {
            let key = draws::SlotKey { table, slot, stage: 5, dword: 0 };
            assert!(cpu_frame_row(&mem, tls, key)?.is_none());
            mem.write(mem.g(cell), &((slot << 2) | 3).to_le_bytes())?;
            let ptr = mem.g(source) + 3 * len;
            mem.write(ptr, &vec![0xA5; len])?;
            let snapshot = cpu_frame_row(&mem, tls, key)?.unwrap();
            mem.put_u8(ptr, 0)?;
            assert_eq!(snapshot, vec![0xA5; len]);
            assert!(cpu_frame_row(&mem, 0, key).is_err());
            mem.write(mem.g(cell), &0u16.to_le_bytes())?;
            assert!(cpu_frame_row(&mem, tls, key)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn water_projection_snapshots_selected_lane_and_stack() -> Result<()> {
        let tls = 0x20000;
        let mut mem = FakeMemory::default();
        let key = draws::SlotKey { table: draws::Table::A, slot: 286, stage: 1, dword: 10 };
        assert!(projection(&mem, tls, key).is_err());
        mem.write(mem.g(0x0C03_6A9E), &((key.slot << 2) | 1).to_le_bytes())?;
        mem.put_u8(tls - tls::LANE, 1)?;
        mem.put_u8(tls - tls::STACK, 2)?;
        let ptr = mem.g(0x0C03_6140) + 3 * PROJECTION_BYTES;
        mem.write(ptr, &[0xA5; PROJECTION_BYTES])?;
        let snapshot = projection(&mem, tls, key)?;
        mem.put_u8(tls - tls::STACK, 3)?;
        assert_eq!(projection(&mem, tls, key)?, [0; PROJECTION_BYTES]);
        assert_eq!(snapshot, [0xA5; PROJECTION_BYTES]);
        mem.put_u8(tls - tls::STACK, 4)?;
        assert!(projection(&mem, tls, key).is_err());
        Ok(())
    }
}
