//! VS5146 reads two worker-selected frame rows, the current material
//! constant and the second rotating root. Only the CPU rows need uploading.
use super::*;
use crate::native_geometry::{mesh_route::mesh_frame_row, world_material::MaterialOp};
use crate::native_mainview::{job, services};
use crate::startup_post_default_roots::PostDefaultRoot;
use crate::startup_reader_draws::SlotView;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};

fn validate(original: u32, key: SlotKey) -> Result<()> {
    let expected = match original {
        10 => (Table::A, 286, 1, 6),
        12 => (Table::A, 144, 0, 64),
        13 => (Table::F, 162, 2, 1),
        16 => (Table::A, 147, 0, 46),
        _ => bail!("unknown VS5146 row binding {original}"),
    };
    ensure!(
        (key.table, key.slot, key.stage, key.dword) == expected,
        "VS5146 row {original} expected {expected:?}, got {key:?}"
    );
    Ok(())
}

fn cpu_row<const N: usize>(mem: &dyn TitleMemory, tls: usize, key: SlotKey) -> Result<[u8; N]> {
    let Some(SlotView::Cpu { ptr, len }) = mesh_frame_row::resolve(mem, tls, key)? else {
        bail!("missing VS5146 frame row {key:?}");
    };
    ensure!(
        ptr != 0 && len == N && ptr.checked_add(len).is_some(),
        "VS5146 {key:?} expected {N:#x} bytes, got {ptr:#x}+{len:#x}"
    );
    let mut bytes = [0; N];
    mem.read(ptr, &mut bytes)?;
    Ok(bytes)
}

fn upload<const N: usize>(
    ctx: &mut JobCtx<'_>,
    frame: FrameGeneration,
    bytes: [u8; N],
) -> Result<BufferSlice> {
    // The job owner compares the frame key before allocating from the ring.
    let uploaded = job::upload_depth_material_rows(ctx, frame, &[bytes])?;
    let [receipt] = uploaded.as_slice() else {
        bail!("expected a single VS5146 row upload");
    };
    ensure!(
        receipt.generation != 0 && receipt.range == N as u64,
        "VS5146 row upload generation={} range={} expected={N}",
        receipt.generation,
        receipt.range
    );
    Ok(receipt.buffer_slice())
}

pub(super) fn resolve(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    frame: FrameGeneration,
    ops: &[MaterialOp],
    original: u32,
    key: SlotKey,
) -> Result<BufferSlice> {
    validate(original, key)?;
    let slice = match original {
        10 => upload(
            ctx,
            frame,
            cpu_row::<0x120>(mem, services::job_env()?.tls, key)?,
        )?,
        12 => upload(
            ctx,
            frame,
            cpu_row::<0x7fc>(mem, services::job_env()?.tls, key)?,
        )?,
        13 => upload(ctx, frame, depth_extras::constant(ops)?)?,
        16 => {
            // The serial selects this lane independently of the frame ring.
            // The root owner verifies the current allocation generation.
            let root = super::super::acquire_second_root(mem)?;
            ensure!(
                root.range == PostDefaultRoot::Second.layout().byte_len() as u64,
                "VS5146 A147 range {}",
                root.range
            );
            root
        }
        _ => unreachable!("checked row binding"),
    };
    ensure!(
        slice.buffer != vk::Buffer::null() && slice.offset.checked_add(slice.range).is_some(),
        "invalid VS5146 buffer slice for {key:?}"
    );
    Ok(slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    #[test]
    fn shadow_rows_require_the_selected_block_field_and_slot() -> Result<()> {
        for (original, table, slot, stage, dword) in [
            (10, Table::A, 286, 1, 6),
            (12, Table::A, 144, 0, 64),
            (13, Table::F, 162, 2, 1),
            (16, Table::A, 147, 0, 46),
        ] {
            let key = SlotKey {
                stage,
                table,
                slot,
                dword,
            };
            validate(original, key)?;
            assert!(validate(9, key).is_err());
            assert!(
                validate(
                    original,
                    SlotKey {
                        slot: slot + 1,
                        ..key
                    }
                )
                .is_err()
            );
            assert!(
                validate(
                    original,
                    SlotKey {
                        stage: stage ^ 1,
                        ..key
                    }
                )
                .is_err()
            );
            assert!(
                validate(
                    original,
                    SlotKey {
                        table: Table::B,
                        ..key
                    }
                )
                .is_err()
            );
            assert!(
                validate(
                    original,
                    SlotKey {
                        dword: dword + 1,
                        ..key
                    }
                )
                .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn shadow_projection_follows_live_lane_and_rejects_ambient_alias() -> Result<()> {
        const TLS: usize = 0x20000;
        let mut mem = FakeMemory::default();
        let key = SlotKey {
            stage: 1,
            table: Table::A,
            slot: 286,
            dword: 6,
        };
        assert!(cpu_row::<0x120>(&mem, TLS, key).is_err());
        mem.write(mem.g(0x0c03_6a9e), &(key.slot << 2).to_le_bytes())?;
        mem.put_u8(TLS - tls::LANE, 1)?;
        mem.put_u8(TLS - tls::STACK, 2)?;
        let start = mem.g(0x0c03_6140) + 3 * 0x120;
        mem.put_u8(start + 0x11f, 0xaa)?;
        assert_eq!(cpu_row::<0x120>(&mem, TLS, key)?[0x11f], 0xaa);
        mem.write(mem.g(0x0c03_6a9e), &[0, 0])?;
        mem.write(mem.g(0x0c03_6a96), &(key.slot << 2).to_le_bytes())?;
        assert!(cpu_row::<0x120>(&mem, TLS, key).is_err());
        Ok(())
    }
}
