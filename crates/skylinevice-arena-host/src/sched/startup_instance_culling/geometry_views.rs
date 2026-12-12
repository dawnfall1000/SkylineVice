//! Instance culling reads geometry inputs from byte zero. The packed 76-byte row
//! may start at an unaligned address, so upload the exact CPU ranges into
//! separate frame-owned storage buffers rather than exposing arena offsets.
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_geometry_arena::GeometryArena;
use crate::startup_mode2_geometry::mode2_geometry;
use crate::startup_reader_chokes::Recording;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_core::startup_title_memory::read_title_memory;

const LOD_TABLE: u32 = 0x0BF8_F380;
const LOD_TABLE_BYTES: u64 = 125 * 16;
const EXTRA: u32 = 0x0E63_9E18;
const EXTRA_BYTES: u32 = 0x0E63_9E20;
const ROW_OWNERS: u32 = 0x0BF8_F478 + 8;

// 009248CF..0092494B indexes the semantic (09E1F270), capacity key
// (09E1F150) and qword stride (09E1F1B0) tables with the same ordinal.
#[derive(Clone, Copy)]
struct Row {
    ordinal: u32,
    semantic: u32,
    key: u32,
    stride: u32,
}

const CS624_ROW: Row = Row {
    ordinal: 20,
    semantic: 0x9EA6_D244,
    key: 0xBDD1_2C78,
    stride: 76,
};

fn lod_layout(ordinal: usize) -> Result<Row> {
    match ordinal {
        7 => Ok(Row {
            ordinal: 7,
            semantic: 0xA6EF_772F,
            key: 0x19E7_60AA,
            stride: 64,
        }),
        16 => Ok(Row {
            ordinal: 16,
            semantic: 0x8540_E9C4,
            key: 0xF632_DB1E,
            stride: 912,
        }),
        _ => anyhow::bail!("unsupported LOD geometry ordinal {ordinal}"),
    }
}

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

// 0653BD90 publishes the owner with a record count, unlike the byte capacity of the extra span.
fn row(mem: &dyn TitleMemory, layout: Row) -> Result<Span> {
    let ordinal = layout.ordinal;
    let owner = mem.global_ptr(ROW_OWNERS + ordinal * 8)?;
    ensure!(
        owner != 0 && owner.checked_add(0x2b).is_some(),
        "invalid row {ordinal} owner={owner:#x}"
    );
    let address = mem.u64_at(owner + 8)? as usize;
    let stride = mem.u32_at(owner + 0x20)?;
    let count = mem.u32_at(owner + 0x24)?;
    let key = mem.u32_at(owner + 0x28)?;
    ensure!(
        address != 0
            && stride == layout.stride
            && (1..=0x1ffff).contains(&count)
            && key == layout.key,
        "invalid row {ordinal} owner={owner:#x} address={address:#x} stride={stride} count={count} key={key:08X}"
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

fn title(image: usize) -> Result<ImageMemory> {
    let mem = ImageMemory::live()?;
    ensure!(
        mem.global(0).checked_sub(PE_BIAS) == Some(image),
        "geometry title image mismatch"
    );
    Ok(mem)
}

fn source(image: usize) -> Result<(ImageMemory, Arc<GeometryArena>)> {
    Ok((
        title(image)?,
        mode2_geometry(image).context("missing mode-two arena")?,
    ))
}

fn upload(
    arena: &Arc<GeometryArena>,
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    span: &Span,
) -> Result<OwnedBuffer> {
    let slice = arena.resolve(span.address, span.bytes)?;
    let data = snapshot(
        slice.address(),
        slice.length(),
        limits.max_storage_buffer_range,
        read_title_memory,
    )?;
    storage(device, memory, &data)
}

fn storage(
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    data: &[u8],
) -> Result<OwnedBuffer> {
    // SAFETY: memory belongs to the recording device. The fresh buffer
    // has no users and the snapshot spans its entire logical size.
    unsafe {
        let mut buffer = OwnedBuffer::allocate(
            device,
            memory,
            data.len() as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(data)?;
        Ok(buffer)
    }
}

// 0149CD41..7A publishes a separate 2000-byte allocation. 00925BF1
// reads the selected copy as 125 rows of 16 bytes, not an arena ordinal.
fn table_snapshot(
    mem: &dyn TitleMemory,
    limit: u32,
    read: impl FnOnce(*const u8, &mut [u8]) -> Result<()>,
) -> Result<(usize, Vec<u8>)> {
    let address = mem.global_ptr(LOD_TABLE)?;
    ensure!(address != 0, "missing 4F7B90DF table");
    let bytes = snapshot(address, LOD_TABLE_BYTES, limit, read)
        .with_context(|| format!("4F7B90DF table address={address:#x}"))?;
    Ok((address, bytes))
}

pub(super) fn lod_table(
    image: usize,
    rec: &mut Recording<'_>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<vk::Buffer> {
    let mem = title(image)?;
    let (address, data) = table_snapshot(&mem, limits.max_storage_buffer_range, read_title_memory)?;
    let buffer = storage(rec.device, memory, &data).context("4F7B90DF table upload")?;
    let handle = buffer.handle();
    (rec.retain)(Arc::new(buffer)).context("4F7B90DF table frame retention")?;
    sv_core::startup_guard_log::observe_once("LOD table snapshot", 0x4F7B90DF, || {
        format!(
            "b7 4F7B90DF address={address:#x} bytes={LOD_TABLE_BYTES} rows=125 stride=16 buffer={handle:?} offset=0 retained frame={:?}",
            rec.key
        )
    });
    Ok(handle)
}

pub(super) fn lod_row(
    image: usize,
    rec: &mut Recording<'_>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
    ordinal: usize,
) -> Result<vk::Buffer> {
    let layout = lod_layout(ordinal)?;
    let (mem, arena) = source(image)?;
    let span = row(&mem, layout)?;
    let buffer = upload(&arena, rec.device, memory, limits, &span)
        .with_context(|| format!("LOD geometry ordinal={ordinal} {span:?}"))?;
    let handle = buffer.handle();
    (rec.retain)(Arc::new(buffer)).context("LOD geometry frame retention")?;
    sv_core::startup_guard_log::observe_once("LOD geometry snapshot", ordinal as u64, || {
        format!(
            "ordinal={ordinal} semantic={:08X} owner={:#x} address={:#x} bytes={} stride={} mode2 generation={} buffer={handle:?} offset=0 retained frame={:?}",
            layout.semantic,
            span.owner,
            span.address,
            span.bytes,
            span.stride,
            arena.generation(),
            rec.key
        )
    });
    Ok(handle)
}

pub(super) fn buffers(
    image: usize,
    rec: &mut Recording<'_>,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<[vk::Buffer; 2]> {
    let (mem, arena) = source(image)?;
    let spans = [
        extra(&mem).context("CS624 b3 E9DA8713")?,
        row(&mem, CS624_ROW).context("CS624 b4 9EA6D244")?,
    ];
    let buffers = [
        upload(&arena, rec.device, memory, limits, &spans[0])
            .with_context(|| format!("CS624 b3 E9DA8713 {:?}", spans[0]))?,
        upload(&arena, rec.device, memory, limits, &spans[1])
            .with_context(|| format!("CS624 b4 9EA6D244 {:?}", spans[1]))?,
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
    fn lod_table_requires_readable_published_copy_of_exactly_125_rows() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(table_snapshot(&mem, 2000, |_, _| unreachable!()).is_err());
        mem.put_u64(mem.g(0x0BF8_F380), 0x60000)?;
        assert!(table_snapshot(&mem, 1999, |_, _| unreachable!()).is_err());
        assert!(table_snapshot(&mem, 2000, |_, _| anyhow::bail!("unreadable")).is_err());
        let (address, bytes) = table_snapshot(&mem, 2000, |ptr, dst| {
            assert_eq!(ptr as usize, 0x60000);
            assert_eq!(dst.len(), 2000);
            dst[1999] = 0x5a;
            Ok(())
        })?;
        assert_eq!((address, bytes.len(), bytes[1999]), (0x60000, 2000, 0x5a));
        Ok(())
    }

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
        assert!(row(&mem, CS624_ROW).is_err());
        for length in [0, 47, 49] {
            mem.put_u32(mem.g(EXTRA_BYTES), length)?;
            assert!(extra(&mem).is_err());
        }
        Ok(())
    }

    #[test]
    fn lod_ordinals_select_distinct_owners_and_require_their_own_key_and_stride() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (ordinal, slot, owner, key, stride) in [
            (7, 0x0BF8_F4B8, 0x30000, 0x19E7_60AA, 64),
            (16, 0x0BF8_F500, 0x40000, 0xF632_DB1E, 912),
        ] {
            let layout = lod_layout(ordinal)?;
            mem.put_u64(mem.g(slot), owner as u64)?;
            mem.put_u64(owner + 8, 0x50000)?;
            mem.put_u32(owner + 0x24, 3)?;
            mem.put_u32(owner + 0x20, stride)?;
            mem.put_u32(owner + 0x28, CS624_ROW.key)?;
            assert!(row(&mem, layout).is_err());
            mem.put_u32(owner + 0x28, key)?;
            let span = row(&mem, layout)?;
            assert_eq!(
                (span.owner, span.stride, span.bytes),
                (owner, stride, 3 * u64::from(stride))
            );
            mem.put_u32(owner + 0x20, CS624_ROW.stride)?;
            assert!(row(&mem, layout).is_err());
        }
        assert!(lod_layout(20).is_err());
        assert!(lod_layout(usize::MAX).is_err());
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
        mem.put_u32(owner + 0x28, CS624_ROW.key)?;
        let span = row(&mem, CS624_ROW)?;
        assert_eq!(
            (span.owner, span.address, span.bytes),
            (owner, 0x40000, 76 * 0x1ffff)
        );
        assert!(extra(&mem).is_err());
        for (offset, bad, good) in [
            (0x20, 48, 76),
            (0x24, 0, 1),
            (0x24, 0x20000, 1),
            (0x28, 0, CS624_ROW.key),
        ] {
            mem.put_u32(owner + offset, bad)?;
            assert!(row(&mem, CS624_ROW).is_err());
            mem.put_u32(owner + offset, good)?;
            assert!(row(&mem, CS624_ROW).is_ok());
        }
        mem.put_u64(mem.g(ROW_OWNERS + CS624_ROW.ordinal * 8), u64::MAX)?;
        assert!(row(&mem, CS624_ROW).is_err());
        Ok(())
    }
}
