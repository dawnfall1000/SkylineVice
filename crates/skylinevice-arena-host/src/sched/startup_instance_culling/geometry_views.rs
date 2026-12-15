//! Instance culling reads geometry inputs from byte zero. The packed 76-byte row
//! may start at an unaligned address, so upload the exact CPU ranges into
//! separate frame-owned storage buffers rather than exposing arena offsets.
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use crate::startup_geometry_arena::GeometryArena;
use crate::startup_mode2_geometry::mode2_geometry;
use crate::startup_reader_chokes::{Lease, Recording};
use crate::startup_reader_draws::BufferSlice;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};
use sv_core::startup_title_memory::read_title_memory;
use sv_frame::FrameGeneration;

const LOD_TABLE: u32 = 0x0BF8_F380;
const LOD_TABLE_BYTES: u64 = 125 * 16;
const EXTRA: u32 = 0x0E63_9E18;
const EXTRA_BYTES: u32 = 0x0E63_9E20;
const EXTRA_SEMANTIC: u32 = 0x0E63_9EB8;
const SKIN_ID: u32 = 0x0C02_C040;
const SKIN_OWNER: u32 = 0x0C02_EF88;
const SKIN_DATA: u32 = 0x0C02_EF90;
const SKIN_COUNT: u32 = 0x0C02_EF98;
const SKIN_STRIDE: u32 = 0x0C02_EFA0;
const SKIN_BYTES: u32 = 0x500;
const ROW_OWNERS: u32 = 0x0BF8_F478 + 8;
const ROW_READ_IDS: u32 = 0x0BF8_F608 + 8;
const ROW_COUNT: usize = 24;
const ROW_SEMANTICS: u32 = 0x09E1_F270;
const ROW_KEYS: u32 = 0x09E1_F150;
const ROW_STRIDES: u32 = 0x09E1_F1B0;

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Span {
    owner: usize,
    address: usize,
    bytes: u64,
    stride: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SnapshotKey {
    image: usize,
    device: vk::Device,
    frame: FrameGeneration,
}

struct SnapshotReceipt {
    key: SnapshotKey,
    span: Span,
    generation: u64,
    buffer: vk::Buffer,
    lease: Weak<dyn Send + Sync>,
}

// CS624 b3 and VS6257 PC50C read the same 48-byte snapshot.
static EXTRA_RECEIPTS: Mutex<Vec<SnapshotReceipt>> = Mutex::new(Vec::new());
static SKIN_RECEIPTS: Mutex<Vec<SnapshotReceipt>> = Mutex::new(Vec::new());

// Both draw paths read the same free lists. PS2208 reads two rows in one
// pass, so keep receipts per ordinal. Unused rows allocate no storage.
static DRAW_RECEIPTS: [Mutex<Vec<SnapshotReceipt>>; ROW_COUNT] =
    [const { Mutex::new(Vec::new()) }; ROW_COUNT];

struct DrawRow {
    layout: Row,
    receipts: &'static Mutex<Vec<SnapshotReceipt>>,
}

// 0653BF90..0653BFC2 publishes the 24 read IDs. Resolve the current table-A
// slot before fetching the matching 009248CF..00924976 metadata and owner.
fn geometry_row(mem: &dyn TitleMemory, slot: u16) -> Result<Option<DrawRow>> {
    let mut ids = [0u8; 2 * ROW_COUNT];
    mem.read(mem.global(ROW_READ_IDS), &mut ids)?;
    let mut selected = None;
    for (index, bytes) in ids.chunks_exact(2).enumerate() {
        let word = u16::from_le_bytes([bytes[0], bytes[1]]);
        if word != 0 && word >> 2 == slot {
            ensure!(selected.is_none(), "ambiguous geometry slot A{slot}");
            selected = Some(index);
        }
    }
    let Some(index) = selected else { return Ok(None) };
    let ordinal = index as u32;
    let stride = u32::try_from(mem.u64_at(mem.global(ROW_STRIDES) + 8 * index)?)
        .with_context(|| format!("geometry row {ordinal} stride exceeds a dword"))?;
    ensure!(stride != 0, "geometry row {ordinal} has zero stride");
    let layout = Row {
        ordinal,
        semantic: mem.u32_at(mem.global(ROW_SEMANTICS) + 4 * index)?,
        key: mem.u32_at(mem.global(ROW_KEYS) + 4 * index)?,
        stride,
    };
    Ok(Some(DrawRow { layout, receipts: &DRAW_RECEIPTS[index] }))
}

fn publish(receipts: &mut Vec<SnapshotReceipt>, receipt: SnapshotReceipt) {
    receipts.retain(|r| r.key != receipt.key && r.lease.strong_count() != 0);
    receipts.push(receipt);
}

fn acquire(
    receipts: &[SnapshotReceipt],
    key: SnapshotKey,
    span: Span,
    generation: u64,
) -> Result<BufferSlice> {
    let receipt = receipts
        .iter()
        .find(|r| r.key == key)
        .with_context(|| format!("missing CS624 b3 E9DA8713 snapshot for {key:?}"))?;
    ensure!(
        receipt.span == span && receipt.generation == generation,
        "CS624 b3 E9DA8713 source changed for {key:?}: {:?} generation={} now {span:?} generation={generation}",
        receipt.span,
        receipt.generation
    );
    Ok(BufferSlice {
        buffer: receipt.buffer,
        offset: 0,
        range: span.bytes,
        lease: receipt
            .lease
            .upgrade()
            .context("expired CS624 b3 E9DA8713 snapshot")?,
    })
}

fn matches_slot(mem: &dyn TitleMemory, semantic: u32, slot: u16) -> Result<bool> {
    let word = mem.u16_at(mem.global(semantic))?;
    Ok(word != 0 && word >> 2 == slot)
}

fn row_snapshot(
    receipts: &mut Vec<SnapshotReceipt>,
    key: SnapshotKey,
    span: Span,
    generation: u64,
    create: impl FnOnce() -> Result<(vk::Buffer, Lease)>,
) -> Result<BufferSlice> {
    if let Some(receipt) = receipts
        .iter()
        .find(|r| r.key == key && r.span == span && r.generation == generation)
        && let Some(lease) = receipt.lease.upgrade()
    {
        return Ok(BufferSlice {
            buffer: receipt.buffer,
            offset: 0,
            range: span.bytes,
            lease,
        });
    }
    let (buffer, lease) = create()?;
    publish(
        receipts,
        SnapshotReceipt {
            key,
            span,
            generation,
            buffer,
            lease: Arc::downgrade(&lease),
        },
    );
    Ok(BufferSlice {
        buffer,
        offset: 0,
        range: span.bytes,
        lease,
    })
}

/// The returned lease goes to the draw recorder. Concurrent readers in
/// the same frame share the upload while that frame is in flight.
pub(crate) fn model_geometry_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<Option<BufferSlice>> {
    let mem = title(image)?;
    let Some(source) = geometry_row(&mem, slot)? else { return Ok(None) };
    draw_row(image, rec, slot, &mem, &source, memory, limits).map(Some)
}

// 038D757B..758E publishes the live class-zero ID of C77B9D70.
// 00925400 reads the same owner +10h and qword count/stride that
// 037C9790..9857 initializes. 0653C425..457 fills a full 0x500-byte record.
fn skin_span(mem: &dyn TitleMemory, slot: u16) -> Result<Option<Span>> {
    if !matches_slot(mem, SKIN_ID, slot)? {
        return Ok(None);
    }
    let owner = mem.global_ptr(SKIN_OWNER)?;
    ensure!(
        owner >= 0x10000 && owner.checked_add(0x30).is_some(),
        "invalid C77B9D70 owner {owner:#x}"
    );
    let address = usize::try_from(mem.u64_at(owner + 0x10)?)?;
    let aligned = mem.global_ptr(SKIN_DATA)?;
    let stride = mem.u64_at(mem.global(SKIN_STRIDE))?;
    let owner_stride = mem.u64_at(owner + 0x28)?;
    let count = mem.u64_at(mem.global(SKIN_COUNT))?;
    ensure!(
        address != 0 && address == aligned && count != 0
            && stride == u64::from(SKIN_BYTES) && owner_stride == stride,
        "C77B9D70 owner={owner:#x} data={address:#x} published={aligned:#x} count={count} stride={stride} owner_stride={owner_stride}"
    );
    let bytes = count.checked_mul(stride).context("C77B9D70 capacity overflow")?;
    address.checked_add(usize::try_from(bytes)?).context("C77B9D70 address overflow")?;
    Ok(Some(Span { owner, address, bytes, stride: SKIN_BYTES }))
}

pub(crate) fn caster_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
) -> Result<Option<(BufferSlice, u32)>> {
    if let Some(extra) = model_extra(image, rec, slot)? {
        return Ok(Some((extra, 48)));
    }
    let mem = title(image)?;
    if let Some(span) = skin_span(&mem, slot)? {
        let key = SnapshotKey {
            image,
            device: rec.device.handle(),
            frame: rec.key.context("missing caster C77B9D70 frame")?,
        };
        let arena = mode2_geometry(image).context("missing caster mode-two arena")?;
        // Check the whole pool against one bank before reusing a frame receipt.
        arena.resolve(span.address, span.bytes)
            .with_context(|| format!("caster C77B9D70 outside mode-two arena {span:?}"))?;
        let (memory, limits) = recording_properties(rec)?;
        let mut receipts = SKIN_RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
        let buffer = row_snapshot(&mut receipts, key, span, arena.generation(), || {
            let buffer = upload(&arena, rec.device, &memory, &limits, &span)
                .with_context(|| format!("caster C77B9D70 A{slot} {span:?}"))?;
            let handle = buffer.handle();
            sv_core::startup_guard_log::observe_once("caster skin snapshot", 0xC77B_9D70, || {
                format!("C77B9D70 A{slot} {span:?} mode2 generation={} buffer={handle:?} frame={:?}",
                    arena.generation(), key.frame)
            });
            Ok((handle, Arc::new(buffer)))
        })?;
        return Ok(Some((buffer, span.stride)));
    }
    let Some(source) = geometry_row(&mem, slot)? else { return Ok(None) };
    let (memory, limits) = recording_properties(rec)?;
    let buffer = draw_row(image, rec, slot, &mem, &source, &memory, &limits)?;
    Ok(Some((buffer, source.layout.stride)))
}

pub(crate) fn proxy_geometry_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
) -> Result<Option<BufferSlice>> {
    let mem = title(image)?;
    let Some(source) = geometry_row(&mem, slot)? else { return Ok(None) };
    let (memory, limits) = recording_properties(rec)?;
    draw_row(image, rec, slot, &mem, &source, &memory, &limits).map(Some)
}

// MV-09 CS137..154 USER2+0x30 reads row 9 through the live BF8F622
// publication. A slot selected by a different row cannot serve this read.
fn reveal_source(mem: &dyn TitleMemory, slot: u16) -> Result<Option<DrawRow>> {
    let Some(source) = geometry_row(mem, slot)? else { return Ok(None) };
    let Row { ordinal, semantic, stride, .. } = source.layout;
    ensure!(
        (ordinal, semantic, stride) == (9, 0x598E_AD6B, 32),
        "reveal A{slot} expected row 9 598EAD6B stride 32, got row {ordinal} {semantic:08X} stride {stride}"
    );
    Ok(Some(source))
}

pub(crate) fn reveal_geometry_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
) -> Result<Option<BufferSlice>> {
    let mem = title(image)?;
    let Some(source) = reveal_source(&mem, slot)? else { return Ok(None) };
    let (memory, limits) = recording_properties(rec)?;
    draw_row(image, rec, slot, &mem, &source, &memory, &limits).map(Some)
}

enum TileSource {
    Extra(Span),
    Row(DrawRow, Span),
}

// 000BA560 publishes a graphics inline window. Resolve its current semantic
// and owner before allowing either snapshot path to read or reuse any bytes.
fn tile_source(
    mem: &dyn TitleMemory,
    slot: u16,
    ptr: usize,
    bytes: u64,
    stride: u32,
) -> Result<Option<TileSource>> {
    let check = |span: Span| -> Result<Span> {
        ensure!(
            (ptr, bytes, stride) == (span.address, span.bytes, span.stride),
            "stale tile geometry A{slot} inline {ptr:#x}+{bytes} stride {stride}, live {span:?}"
        );
        Ok(span)
    };
    if matches_slot(mem, EXTRA_SEMANTIC, slot)? {
        // The extra binding follows the ordinal loop in 000BA560.
        return Ok(Some(TileSource::Extra(check(extra(mem)?)?)));
    }
    let Some(source) = geometry_row(mem, slot)? else { return Ok(None) };
    let span = check(row(mem, source.layout)?)?;
    Ok(Some(TileSource::Row(source, span)))
}

/// Keep the validated span through the snapshot lookup. Reading the owner
/// again here could redirect a previously published inline binding.
pub(crate) fn tile_geometry_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
    ptr: usize,
    bytes: u64,
    stride: u32,
) -> Result<Option<BufferSlice>> {
    let mem = title(image)?;
    match tile_source(&mem, slot, ptr, bytes, stride)? {
        None => Ok(None),
        Some(TileSource::Extra(span)) => extra_snapshot(image, rec, span).map(Some),
        Some(TileSource::Row(source, span)) => {
            let (memory, limits) = recording_properties(rec)?;
            draw_span(image, rec, slot, span, &source, &memory, &limits).map(Some)
        }
    }
}

fn recording_properties(
    rec: &Recording<'_>,
) -> Result<(vk::PhysicalDeviceMemoryProperties, vk::PhysicalDeviceLimits)> {
    crate::vk_device::with_startup_device(|instance, physical, device| {
        ensure!(device.handle() == rec.device.handle(), "geometry recording device mismatch");
        // SAFETY: this physical device belongs to the active recording device.
        Ok(unsafe {
            (
                instance.get_physical_device_memory_properties(physical),
                instance.get_physical_device_properties(physical).limits,
            )
        })
    })
}

fn draw_row(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
    mem: &dyn TitleMemory,
    source: &DrawRow,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<BufferSlice> {
    let Row { semantic, ordinal, .. } = source.layout;
    let span = row(mem, source.layout).with_context(|| format!("geometry {semantic:08X} row {ordinal}"))?;
    draw_span(image, rec, slot, span, source, memory, limits)
}

fn draw_span(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
    span: Span,
    source: &DrawRow,
    memory: &vk::PhysicalDeviceMemoryProperties,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<BufferSlice> {
    let Row { semantic, ordinal, .. } = source.layout;
    let key = SnapshotKey {
        image,
        device: rec.device.handle(),
        frame: rec.key.with_context(|| format!("missing geometry {semantic:08X} frame"))?,
    };
    let arena = mode2_geometry(image).context("missing draw mode-two arena")?;
    let mut receipts = source.receipts.lock().unwrap_or_else(|e| e.into_inner());
    row_snapshot(&mut receipts, key, span, arena.generation(), || {
        let buffer = upload(&arena, rec.device, memory, limits, &span)
            .with_context(|| format!("geometry {semantic:08X} row {ordinal} {span:?}"))?;
        let handle = buffer.handle();
        sv_core::startup_guard_log::observe_once("model geometry snapshot", semantic as u64, || {
            format!("{semantic:08X} slot={slot} row={ordinal} {span:?} mode2 generation={} buffer={handle:?} offset=0 frame={:?}", arena.generation(), key.frame)
        });
        Ok((handle, Arc::new(buffer)))
    })
}

/// Only claim the registered table-A semantic. Once selected, an expired
/// or stale snapshot cannot be replaced with a fresh CPU read.
pub(crate) fn model_extra(
    image: usize,
    rec: &Recording<'_>,
    slot: u16,
) -> Result<Option<BufferSlice>> {
    let mem = title(image)?;
    if !matches_slot(&mem, EXTRA_SEMANTIC, slot)? {
        return Ok(None);
    }
    extra_snapshot(image, rec, extra(&mem)?).map(Some)
}

fn extra_snapshot(image: usize, rec: &Recording<'_>, span: Span) -> Result<BufferSlice> {
    let key = SnapshotKey {
        image,
        device: rec.device.handle(),
        frame: rec.key.context("missing model E9DA8713 frame")?,
    };
    let arena = mode2_geometry(image).context("missing model mode-two arena")?;
    let receipts = EXTRA_RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
    acquire(&receipts, key, span, arena.generation())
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
    let lease: Lease = Arc::new(buffers);
    (rec.retain)(lease.clone()).context("CS624 geometry frame retention")?;
    if let Some(frame) = rec.key {
        let receipt = SnapshotReceipt {
            key: SnapshotKey {
                image,
                device: rec.device.handle(),
                frame,
            },
            span: spans[0],
            generation: arena.generation(),
            buffer: handles[0],
            lease: Arc::downgrade(&lease),
        };
        let mut receipts = EXTRA_RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
        publish(&mut receipts, receipt);
    }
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
    use ash::vk::Handle;

    fn skin_pool() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(SKIN_ID), &(87u16 << 2).to_le_bytes())?;
        mem.put_u64(mem.g(SKIN_OWNER), 0x20000)?;
        mem.put_u64(mem.g(SKIN_DATA), 0x40000)?;
        mem.put_u64(mem.g(SKIN_COUNT), 3)?;
        mem.put_u64(mem.g(SKIN_STRIDE), 0x500)?;
        mem.put_u64(0x20010, 0x40000)?;
        mem.put_u64(0x20028, 0x500)?;
        Ok(mem)
    }

    #[test]
    fn caster_skin_pool_uses_the_live_id_and_absolute_data_pointer() -> Result<()> {
        let mut mem = skin_pool()?;
        let span = Span { owner: 0x20000, address: 0x40000, bytes: 0xf00, stride: 0x500 };
        assert_eq!(skin_span(&mem, 87)?, Some(span));
        mem.write(mem.g(SKIN_ID), &(88u16 << 2).to_le_bytes())?;
        assert_eq!(skin_span(&mem, 87)?, None);
        assert_eq!(skin_span(&mem, 88)?, Some(span));
        mem.put_u64(0x20010, 0x40100)?;
        assert!(skin_span(&mem, 88).is_err());
        mem.write(mem.g(SKIN_ID), &[0, 0])?;
        assert_eq!(skin_span(&mem, 0)?, None);
        Ok(())
    }

    #[test]
    fn caster_skin_pool_checks_qword_strides_and_capacity_before_upload() -> Result<()> {
        let globals = FakeMemory::default();
        for (address, value) in [
            (0x20028, 0x1_0000_0500),
            (globals.g(SKIN_STRIDE), 0x1_0000_0500),
            (globals.g(SKIN_COUNT), 0),
            (globals.g(SKIN_COUNT), u64::MAX),
        ] {
            let mut mem = skin_pool()?;
            mem.put_u64(address, value)?;
            assert!(skin_span(&mem, 87).is_err());
        }
        let mut mem = skin_pool()?;
        mem.put_u64(mem.g(SKIN_DATA), u64::MAX - 0xeff)?;
        mem.put_u64(0x20010, u64::MAX - 0xeff)?;
        assert!(skin_span(&mem, 87).is_err());
        Ok(())
    }

    fn draw_rows() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0BF8_F610), &[0; 48])?;
        // VS6257 PC444/554, PS2208 PC9F8/A0C and PC88C/8A8, PS4329 PC27C.
        for (index, slot, semantic, key, stride) in [
            (0usize, 100u16, 0x9B65_BDAD, 0x8075_E6EB, 8),
            (9, 142, 0x598E_AD6B, 0x037D_22C8, 32),
            (11, 63, 0x9FC3_1AF3, 0x55A9_DE44, 8),
            (12, 72, 0x7543_300E, 0x698A_813B, 24),
        ] {
            mem.write(mem.g(0x0BF8_F610) + 2 * index, &(slot << 2).to_le_bytes())?;
            mem.put_u32(mem.g(0x09E1_F270) + 4 * index, semantic)?;
            mem.put_u32(mem.g(0x09E1_F150) + 4 * index, key)?;
            mem.put_u64(mem.g(0x09E1_F1B0) + 8 * index, stride)?;
        }
        Ok(mem)
    }

    #[test]
    fn reveal_geometry_requires_the_published_row_nine_identity() -> Result<()> {
        let mut mem = draw_rows()?;
        let source = reveal_source(&mem, 142)?.unwrap();
        assert!(std::ptr::eq(source.receipts, &DRAW_RECEIPTS[9]));
        mem.put_u32(mem.g(ROW_SEMANTICS) + 9 * 4, 0x9FC3_1AF3)?;
        assert!(reveal_source(&mem, 142).is_err());
        mem.put_u32(mem.g(ROW_SEMANTICS) + 9 * 4, 0x598E_AD6B)?;
        mem.put_u64(mem.g(ROW_STRIDES) + 9 * 8, 48)?;
        assert!(reveal_source(&mem, 142).is_err());
        mem.put_u64(mem.g(ROW_STRIDES) + 9 * 8, 32)?;
        mem.write(mem.g(0x0BF8_F622), &((153u16 << 2) | 3).to_le_bytes())?;
        assert!(reveal_source(&mem, 142)?.is_none());
        assert!(reveal_source(&mem, 153)?.is_some());
        // Even a duplicate layout on another ordinal has different receipts.
        mem.write(mem.g(ROW_READ_IDS) + 11 * 2, &(142u16 << 2).to_le_bytes())?;
        mem.put_u32(mem.g(ROW_SEMANTICS) + 11 * 4, 0x598E_AD6B)?;
        mem.put_u64(mem.g(ROW_STRIDES) + 11 * 8, 32)?;
        assert!(reveal_source(&mem, 142).is_err());
        Ok(())
    }

    #[test]
    fn tile_geometry_requires_the_live_owner_and_exact_inline_window() -> Result<()> {
        let mut mem = draw_rows()?;
        mem.put_u32(mem.g(EXTRA_SEMANTIC), (145 << 2) | 3)?;
        mem.put_u64(mem.g(EXTRA), 0x200000)?;
        mem.put_u32(mem.g(EXTRA_BYTES), 960_000)?;
        mem.put_u64(mem.g(ROW_OWNERS + 9 * 8), 0x30000)?;
        mem.put_u64(0x30008, 0x40000)?;
        mem.put_u32(0x30020, 32)?;
        mem.put_u32(0x30024, 14_000)?;
        mem.put_u32(0x30028, 0x037D_22C8)?;
        assert!(matches!(
            tile_source(&mem, 145, 0x200000, 960_000, 48)?,
            Some(TileSource::Extra(_))
        ));
        let Some(TileSource::Row(source, _)) = tile_source(&mem, 142, 0x40000, 448_000, 32)? else {
            panic!("missing geometry row");
        };
        assert_eq!(source.layout.ordinal, 9);
        for (slot, ptr, bytes, stride) in [(145, 0x200000, 960_000, 48), (142, 0x40000, 448_000, 32)] {
            assert!(tile_source(&mem, slot, ptr + 4, bytes, stride).is_err());
            assert!(tile_source(&mem, slot, ptr, bytes - u64::from(stride), stride).is_err());
            assert!(tile_source(&mem, slot, ptr, bytes, stride + 4).is_err());
        }
        mem.put_u32(mem.g(EXTRA_SEMANTIC), 155 << 2)?;
        mem.write(mem.g(ROW_READ_IDS) + 18, &((152u16 << 2) | 1).to_le_bytes())?;
        assert!(tile_source(&mem, 145, 0x200000, 960_000, 48)?.is_none());
        assert!(tile_source(&mem, 142, 0x40000, 448_000, 32)?.is_none());
        assert!(tile_source(&mem, 155, 0x200000, 960_000, 48)?.is_some());
        assert!(tile_source(&mem, 152, 0x40000, 448_000, 32)?.is_some());
        mem.put_u32(0x30028, 0)?;
        assert!(tile_source(&mem, 152, 0x40000, 448_000, 32).is_err());
        Ok(())
    }

    #[test]
    fn model_row_zero_uses_the_first_id_and_eight_byte_owner() -> Result<()> {
        let mut mem = draw_rows()?;
        mem.put_u32(mem.g(0x0BF8_F608), 1)?;
        assert!(geometry_row(&mem, 0)?.is_none());
        assert!(geometry_row(&mem, 101)?.is_none());
        let layout = geometry_row(&mem, 100)?.unwrap().layout;
        assert_eq!((layout.ordinal, layout.semantic), (0, 0x9B65_BDAD));
        mem.put_u64(mem.g(0x0BF8_F480), 0x30000)?;
        mem.put_u64(0x30008, 0x50000)?;
        mem.put_u32(0x30020, 8)?;
        mem.put_u32(0x30024, 3)?;
        mem.put_u32(0x30028, 0x8075_E6EB)?;
        let span = row(&mem, layout)?;
        assert_eq!(
            (span.owner, span.address, span.bytes, span.stride),
            (0x30000, 0x50000, 24, 8)
        );
        mem.put_u32(0x30028, CS624_ROW.key)?;
        assert!(row(&mem, layout).is_err());
        Ok(())
    }

    #[test]
    fn model_row_zero_proxy_slots_use_live_shifted_ids_and_separate_receipts() -> Result<()> {
        let mut mem = draw_rows()?;
        let zero = geometry_row(&mem, 100)?.unwrap();
        let twelve = geometry_row(&mem, 72)?.unwrap();
        for bits in 0u16..4 {
            mem.write(mem.g(0x0BF8_F622), &((142u16 << 2) | bits).to_le_bytes())?;
            mem.write(mem.g(0x0BF8_F626), &((63u16 << 2) | bits).to_le_bytes())?;
            let nine = geometry_row(&mem, 142)?.unwrap();
            let eleven = geometry_row(&mem, 63)?.unwrap();
            assert_eq!((nine.layout.ordinal, nine.layout.semantic), (9, 0x598E_AD6B));
            assert_eq!((eleven.layout.ordinal, eleven.layout.semantic), (11, 0x9FC3_1AF3));
            assert!(!std::ptr::eq(nine.receipts, eleven.receipts));
            assert!(!std::ptr::eq(eleven.receipts, twelve.receipts));
            assert!(!std::ptr::eq(zero.receipts, twelve.receipts));
            assert!(std::ptr::eq(geometry_row(&mem, 72)?.unwrap().receipts, twelve.receipts));
            assert!(geometry_row(&mem, 141)?.is_none());
        }
        mem.put_u32(mem.g(0x0BF8_F622), (63 << 2) | 1)?;
        assert!(geometry_row(&mem, 63).is_err());
        mem.put_u32(mem.g(0x0BF8_F622), 0)?;
        assert_eq!(geometry_row(&mem, 63)?.unwrap().layout.ordinal, 11);
        Ok(())
    }

    #[test]
    fn model_row_zero_uses_all_twenty_four_ids_and_only_selected_metadata() -> Result<()> {
        let mut mem = draw_rows()?;
        // Duplicate from the final ordinal, even with no metadata for that row.
        mem.write(mem.g(0x0BF8_F63E), &(72u16 << 2).to_le_bytes())?;
        assert!(geometry_row(&mem, 72).is_err());
        mem.write(mem.g(0x0BF8_F63E), &(73u16 << 2).to_le_bytes())?;
        assert!(geometry_row(&mem, 73).is_err()); // zero stride
        mem.put_u64(mem.g(0x09E1_F268), (1u64 << 32) + 24)?;
        assert!(geometry_row(&mem, 73).is_err()); // no truncation
        mem.put_u64(mem.g(0x09E1_F268), 24)?;
        assert_eq!(geometry_row(&mem, 73)?.unwrap().layout.ordinal, 23);
        mem.write(mem.g(0x0BF8_F640), &(72u16 << 2).to_le_bytes())?;
        let layout = geometry_row(&mem, 72)?.unwrap().layout;
        assert_eq!((layout.ordinal, layout.semantic, layout.key, layout.stride),
            (12, 0x7543_300E, 0x698A_813B, 24));
        mem.write(mem.g(0x0BF8_F628), &[0, 0])?;
        assert!(geometry_row(&mem, 72)?.is_none());
        assert!(geometry_row(&mem, 0)?.is_none());
        Ok(())
    }

    #[test]
    fn model_row_zero_proxy_rows_require_exact_owner_key_stride_and_count() -> Result<()> {
        let mut mem = draw_rows()?;
        for (slot, cell, owner, key, stride) in [
            (142, 0x0BF8_F4C8, 0x30000usize, 0x037D_22C8, 32u32),
            (63, 0x0BF8_F4D8, 0x40000, 0x55A9_DE44, 8),
            (72, 0x0BF8_F4E0, 0x60000, 0x698A_813B, 24),
        ] {
            let layout = geometry_row(&mem, slot)?.unwrap().layout;
            assert!(row(&mem, layout).is_err());
            mem.put_u64(mem.g(cell), owner as u64)?;
            mem.put_u64(owner + 8, 0x50000)?;
            mem.put_u32(owner + 0x20, stride)?;
            mem.put_u32(owner + 0x24, 3)?;
            mem.put_u32(owner + 0x28, key)?;
            assert_eq!(row(&mem, layout)?, Span {
                owner, address: 0x50000, bytes: 3 * u64::from(stride), stride,
            });
            for (offset, correct, wrong) in [
                (0x20, stride, stride * 2),
                (0x24, 3, 0),
                (0x24, 3, 0x20000),
                (0x28, key, key ^ 1),
            ] {
                mem.put_u32(owner + offset, wrong)?;
                assert!(row(&mem, layout).is_err());
                mem.put_u32(owner + offset, correct)?;
            }
        }
        Ok(())
    }

    #[test]
    fn model_row_zero_reuses_a_live_snapshot_only_for_the_same_frame_and_source() -> Result<()> {
        let key = SnapshotKey {
            image: 0x900000000,
            device: vk::Device::from_raw(1),
            frame: FrameGeneration::synthetic(2, 3),
        };
        let span = Span {
            owner: 0x30000,
            address: 0x50000,
            bytes: 24,
            stride: 8,
        };
        let mut receipts = Vec::new();
        let mut uploads = 0;
        let mut create = || -> Result<(vk::Buffer, Lease)> {
            uploads += 1;
            Ok((vk::Buffer::from_raw(uploads), Arc::new(())))
        };
        let first = row_snapshot(&mut receipts, key, span, 7, &mut create)?;
        let again = row_snapshot(&mut receipts, key, span, 7, || unreachable!())?;
        assert_eq!(
            (again.buffer, again.offset, again.range),
            (first.buffer, 0, 24)
        );
        assert!(Arc::ptr_eq(&again.lease, &first.lease));
        drop(first);
        drop(again);
        let renewed = row_snapshot(&mut receipts, key, span, 7, &mut create)?;
        let new_arena = row_snapshot(&mut receipts, key, span, 8, &mut create)?;
        let moved = Span {
            address: 0x60000,
            ..span
        };
        let new_source = row_snapshot(&mut receipts, key, moved, 8, &mut create)?;
        let next = SnapshotKey {
            frame: FrameGeneration::synthetic(2, 4),
            ..key
        };
        let new_frame = row_snapshot(&mut receipts, next, moved, 8, &mut create)?;
        assert_eq!(
            [renewed, new_arena, new_source, new_frame].map(|s| s.buffer.as_raw()),
            [2, 3, 4, 5]
        );
        Ok(())
    }

    #[test]
    fn model_extra_uses_registered_semantic_and_ignores_dirty_bits() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(!matches_slot(&mem, EXTRA_SEMANTIC, 0)?);
        for bits in 0..4 {
            mem.put_u32(mem.g(EXTRA_SEMANTIC), (145 << 2) | bits)?;
            assert!(matches_slot(&mem, EXTRA_SEMANTIC, 145)?);
            assert!(!matches_slot(&mem, EXTRA_SEMANTIC, 144)?);
        }
        Ok(())
    }

    #[test]
    fn model_extra_shares_only_the_live_frame_and_mode_two_snapshot() -> Result<()> {
        let key = SnapshotKey {
            image: 0x900000000,
            device: vk::Device::from_raw(1),
            frame: FrameGeneration::synthetic(2, 3),
        };
        let span = Span {
            owner: 0x90e639e18,
            address: 0x20000,
            bytes: 960000,
            stride: 48,
        };
        let buffer = vk::Buffer::from_raw(4);
        let receipt = |key, lease: &Lease| SnapshotReceipt {
            key,
            span,
            generation: 7,
            buffer,
            lease: Arc::downgrade(lease),
        };
        let mut receipts = Vec::new();
        let lease: Lease = Arc::new(());
        publish(&mut receipts, receipt(key, &lease));
        for other in [
            SnapshotKey { image: 1, ..key },
            SnapshotKey {
                device: vk::Device::from_raw(2),
                ..key
            },
            SnapshotKey {
                frame: FrameGeneration::synthetic(1, 3),
                ..key
            },
            SnapshotKey {
                frame: FrameGeneration::synthetic(2, 4),
                ..key
            },
        ] {
            assert!(acquire(&receipts, other, span, 7).is_err());
        }
        assert!(
            acquire(
                &receipts,
                key,
                Span {
                    address: 0x30000,
                    ..span
                },
                7
            )
            .is_err()
        );
        assert!(acquire(&receipts, key, Span { bytes: 48, ..span }, 7).is_err());
        assert!(acquire(&receipts, key, span, 8).is_err());
        let slice = acquire(&receipts, key, span, 7)?;
        assert_eq!(
            (slice.buffer, slice.offset, slice.range),
            (buffer, 0, span.bytes)
        );
        assert!(Arc::ptr_eq(&slice.lease, &lease));
        drop(lease);
        assert!(acquire(&receipts, key, span, 7).is_ok());
        drop(slice);
        assert!(acquire(&receipts, key, span, 7).is_err());
        let next = SnapshotKey {
            frame: FrameGeneration::synthetic(2, 4),
            ..key
        };
        let next_owner: Lease = Arc::new(());
        publish(&mut receipts, receipt(next, &next_owner));
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].key, next);
        Ok(())
    }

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
