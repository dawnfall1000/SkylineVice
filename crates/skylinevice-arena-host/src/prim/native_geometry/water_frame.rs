//! 062DA439, WMG_RasterizeHW. Resolve absent read-only A bindings on the
//! current title worker. Keep the selected child's lease or the row upload
//! with the draw, never the CPU pointer or the previous frame's selection.
use super::{depth_lists::depth_first_root, mesh_route::mesh_frame_row, title_mem::TitleMemory};
use crate::{startup_native_pass_slots::engine_semantic_id, startup_reader_draws as draws};
use anyhow::{Result, bail, ensure};
use ash::vk;

const PROJECTION_BYTES: usize = 0x120;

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
    let (slice, expected) = match (matches(0x6E87_25E4), matches(0x314B_8C17)) {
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
