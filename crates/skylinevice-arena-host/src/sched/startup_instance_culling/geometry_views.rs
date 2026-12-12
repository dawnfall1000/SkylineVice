//! CS624 reads both mode-two rows from byte zero. The packed 76-byte row
//! may start at an unaligned address, so upload the exact CPU ranges into
//! separate frame-owned storage buffers rather than exposing arena offsets.
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_mode2_geometry::mode2_geometry;
use crate::startup_reader_chokes::Recording;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_core::startup_title_memory::read_title_memory;

const EXTRA: u32 = 0x0E63_9E18;
const EXTRA_BYTES: u32 = 0x0E63_9E20;
const ROW_OWNER: u32 = 0x0BF8_F478 + 8 + 20 * 8;
const ROW_KEY: u32 = 0xBDD1_2C78;

#[derive(Debug)]
struct Span {
    owner: usize,
    address: usize,
    bytes: u64,
    stride: u32,
}

// 00924A16..2C uses the byte capacity published by the mode-two layout.
fn extra(mem: &dyn TitleMemory) -> Result<Span> {
    let address = mem.global_ptr(EXTRA)?;
    let bytes = mem.u32_at(mem.global(EXTRA_BYTES))?;
    ensure!(
        address != 0 && bytes != 0 && bytes % 48 == 0,
        "invalid mode-two extra address={address:#x} bytes={bytes}"
    );
    Ok(Span {
        owner: mem.global(EXTRA),
        address,
        bytes: bytes.into(),
        stride: 48,
    })
}

// 0092493F..4B selects ordinal 20 of 09E1F270. 0653BD90 publishes its
// owner with a record count, unlike the byte capacity of the extra span.
fn row(mem: &dyn TitleMemory) -> Result<Span> {
    let owner = mem.global_ptr(ROW_OWNER)?;
    ensure!(
        owner != 0 && owner.checked_add(0x2b).is_some(),
        "invalid row 20 owner={owner:#x}"
    );
    let address = mem.u64_at(owner + 8)? as usize;
    let stride = mem.u32_at(owner + 0x20)?;
    let count = mem.u32_at(owner + 0x24)?;
    let key = mem.u32_at(owner + 0x28)?;
    ensure!(
        address != 0 && stride == 76 && (1..=0x1ffff).contains(&count) && key == ROW_KEY,
        "invalid row 20 owner={owner:#x} address={address:#x} stride={stride} count={count} key={key:08X}"
    );
    Ok(Span {
        owner,
        address,
        bytes: u64::from(stride) * u64::from(count),
        stride,
    })
}

fn snapshot(
    address: usize,
    bytes: u64,
    limit: u32,
    read: impl FnOnce(*const u8, &mut [u8]) -> Result<()>,
) -> Result<Vec<u8>> {
    ensure!(
        bytes != 0 && bytes <= u64::from(limit),
        "geometry bytes={bytes} outside storage limit={limit}"
    );
    let size = usize::try_from(bytes)?;
    address
        .checked_add(size)
        .context("geometry snapshot overflow")?;
    let mut data = Vec::new();
    data.try_reserve_exact(size)?;
    data.resize(size, 0);
    read(address as *const u8, &mut data)?;
    Ok(data)
}

pub(super) fn buffers(
    image: usize,
    rec: &mut Recording<'_>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<[vk::Buffer; 2]> {
    let mem = ImageMemory::live()?;
    ensure!(
        mem.global(0).checked_sub(PE_BIAS) == Some(image),
        "mode-two title image mismatch"
    );
    let arena = mode2_geometry(image).context("CS624 missing mode-two arena")?;
    let spans = [
        extra(&mem).context("CS624 b3 E9DA8713")?,
        row(&mem).context("CS624 b4 9EA6D244")?,
    ];
    let upload = |span: &Span| -> Result<OwnedBuffer> {
        let slice = arena.resolve(span.address, span.bytes)?;
        let data = snapshot(
            slice.address(),
            slice.length(),
            limits.max_storage_buffer_range,
            read_title_memory,
        )?;
        // SAFETY: memory belongs to the recording device. The fresh buffer
        // has no users and the snapshot spans its entire logical size.
        unsafe {
            let mut buffer = OwnedBuffer::allocate(
                rec.device,
                memory,
                slice.length(),
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            buffer.write_full(&data)?;
            Ok(buffer)
        }
    };
    let buffers = [
        upload(&spans[0]).with_context(|| format!("CS624 b3 E9DA8713 {:?}", spans[0]))?,
        upload(&spans[1]).with_context(|| format!("CS624 b4 9EA6D244 {:?}", spans[1]))?,
    ];
    let handles = [buffers[0].handle(), buffers[1].handle()];
    (rec.retain)(Arc::new(buffers)).context("CS624 geometry frame retention")?;
    for (i, hash) in ["E9DA8713", "9EA6D244"].into_iter().enumerate() {
        let span = &spans[i];
        sv_core::startup_guard_log::observe_once("CS624 geometry snapshot", i as u64 + 3, || {
            format!(
                "b{} {hash} owner={:#x} address={:#x} bytes={} stride={} mode2 generation={} buffer={:?} offset=0 retained frame={:?}",
                i + 3,
                span.owner,
                span.address,
                span.bytes,
                span.stride,
                arena.generation(),
                handles[i],
                rec.key
            )
        });
    }
    Ok(handles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn snapshot_keeps_unaligned_row_origin_and_exact_bytes() -> Result<()> {
        let address = 0x10aaffaa9d8;
        let mut source = [0x55; 76];
        source[75] = 0xfe;
        let data = snapshot(address, 76, 76, |ptr, dst| {
            assert_eq!(ptr as usize, address);
            dst.copy_from_slice(&source);
            Ok(())
        })?;
        source.fill(0);
        assert_eq!(data.len(), 76);
        assert_eq!(data[0], 0x55);
        assert_eq!(data[75], 0xfe);
        Ok(())
    }

    #[test]
    fn snapshot_rejects_bad_ranges_before_read_and_propagates_read_failure() {
        for (address, bytes) in [(0x20000, 0), (0x20000, 77), (usize::MAX, 76)] {
            assert!(snapshot(address, bytes, 76, |_, _| unreachable!()).is_err());
        }
        assert!(snapshot(0x20000, 76, 76, |_, _| anyhow::bail!("unreadable")).is_err());
    }

    #[test]
    fn extra_capacity_is_bytes_and_independent_of_row_owner() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(EXTRA), 0x20000)?;
        mem.put_u32(mem.g(EXTRA_BYTES), 0xea600)?;
        let span = extra(&mem)?;
        assert_eq!(
            (span.address, span.bytes, span.stride),
            (0x20000, 0xea600, 48)
        );
        assert!(row(&mem).is_err());
        for length in [0, 47, 49] {
            mem.put_u32(mem.g(EXTRA_BYTES), length)?;
            assert!(extra(&mem).is_err());
        }
        Ok(())
    }

    #[test]
    fn row_twenty_uses_the_declared_key_stride_and_bounded_count() -> Result<()> {
        let mut mem = FakeMemory::default();
        let owner = 0x30000;
        mem.put_u64(mem.g(0x0BF8_F520), owner as u64)?;
        mem.put_u64(owner + 8, 0x40000)?;
        mem.put_u32(owner + 0x20, 76)?;
        mem.put_u32(owner + 0x24, 0x1ffff)?;
        mem.put_u32(owner + 0x28, ROW_KEY)?;
        let span = row(&mem)?;
        assert_eq!(
            (span.owner, span.address, span.bytes),
            (owner, 0x40000, 76 * 0x1ffff)
        );
        assert!(extra(&mem).is_err());
        for (offset, bad, good) in [
            (0x20, 48, 76),
            (0x24, 0, 1),
            (0x24, 0x20000, 1),
            (0x28, 0, ROW_KEY),
        ] {
            mem.put_u32(owner + offset, bad)?;
            assert!(row(&mem).is_err());
            mem.put_u32(owner + offset, good)?;
            assert!(row(&mem).is_ok());
        }
        mem.put_u64(mem.g(ROW_OWNER), u64::MAX)?;
        assert!(row(&mem).is_err());
        Ok(())
    }
}
