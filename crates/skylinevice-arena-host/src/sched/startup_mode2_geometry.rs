//! Engine layout for the two mapped geometry banks used by mode-two startup.
//! The checked title splice supplies real mapped bases to the stock CPU loop.

use crate::startup_geometry_arena::{GeometryArena, RangeBank};
use crate::startup_geometry_rotation::GeometryRotation;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_reader_chokes::NativeBinding;
use sv_stream_bridge::startup_stream_nodes::startup_class_zero::verify_class_zero;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const PE: usize = 0x10000;
static MODE_TWO_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG1AncestrySite93") + PE);
static SLOT_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassSlots"));
static SIZE_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassCapacities"));
static REPLICAS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E639DB0"));
static BIAS_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassAlignmentBiases"));
static ROW_ITEMS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E639DE8"));
static ROW_ROOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E639DF8"));
static ROW_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E639E00"));
static ARCHIVE_SIZE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E639E98"));
static LEGACY_RANGES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Mode2GeometryGlobal0E63A760"));
const INSTANCE_BYTES: u64 = 48;
const CLASS_BANKS: [RangeBank; 5] = [
    RangeBank::Second,
    RangeBank::Second,
    RangeBank::Second,
    RangeBank::First,
    RangeBank::First,
];
const REFUSED: usize = usize::MAX;

struct RowPlan {
    class_zero: usize,
    logical_instance_bytes: u32,
    sizes: [u32; 6],
    replicas: [u32; 6],
    rows: Vec<VariableRow>,
    variable_bytes: u64,
    template_bytes: u64,
    archive_bytes: u64,
    aux_bytes: u64,
    bitmap_bytes: u64,
    extra_bytes: u64,
}

struct VariableRow {
    stride: u32,
    replicas: u32,
}

struct ClassLayout {
    offset: u64,
    relative: u32,
}

struct GeometryLayout {
    slots: [ClassLayout; 5],
    bounds: [u64; 2],
    template: u64,
    archive: u64,
    aux: u64,
    bitmap: u64,
    extra: u64,
}

impl GeometryLayout {
    /// 009349A4..00934A05 publishes only the complete 48-byte records.
    fn instance_range(&self, archive_bytes: u64, logical: u32, published: u32) -> Result<(u64, u64)> {
        let start = self.slots[2].offset;
        let capacity = self.archive.checked_add(archive_bytes)
            .and_then(|end| end.checked_sub(start))
            .context("invalid mode-two instance extent")?;
        let bytes = u64::from(published);
        ensure!(
            published == logical && (INSTANCE_BYTES..=capacity).contains(&bytes),
            "mode-two instance capacity {capacity:#x}, logical {logical:#x}, published {published:#x}"
        );
        Ok((start, bytes / INSTANCE_BYTES * INSTANCE_BYTES))
    }
}

/// 064D33C5..064D33F1 consumes the raw class-three capacity. 064D341F
/// separately rounds each replica for allocation and cursor accounting.
fn class_three_bytes(raw: u32, replicas: u32, variable: u32, template: u32, archive: u32) -> Result<u32> {
    raw.checked_mul(replicas)
        .and_then(|n| n.checked_add(variable))
        .and_then(|n| n.checked_add(template))
        .and_then(|n| n.checked_add(archive))
        .context("geometry class-three receipt exceeds a dword")
}

fn align(value: u64, unit: u64) -> Result<u64> {
    value
        .checked_next_multiple_of(unit)
        .context("geometry alignment overflow")
}

impl RowPlan {
    fn layout(&self, second_bias: u64) -> Result<GeometryLayout> {
        let mut cursors = [0u64; 2];
        let mut slots = std::array::from_fn(|_| ClassLayout {
            offset: 0,
            relative: 0,
        });
        let mut template = 0;
        let mut archive = 0;
        let mut fixed_second = 0;
        for (index, bank) in CLASS_BANKS.into_iter().enumerate() {
            let class = index + 1;
            let cursor = &mut cursors[bank as usize];
            let bias = if bank == RangeBank::Second {
                second_bias
            } else {
                0
            };
            let previous = *cursor;
            let relative = align(
                previous
                    .checked_add(bias)
                    .context("geometry bank bias overflow")?,
                if class == 3 { INSTANCE_BYTES } else { 1 },
            )?;
            let start = relative - bias;
            slots[index] = ClassLayout {
                offset: start,
                relative: u32::try_from(relative)?,
            };
            let bytes = u64::from(self.sizes[class]) * u64::from(self.replicas[class]);
            *cursor = start + bytes;
            if bank == RangeBank::Second {
                fixed_second += bytes;
            }
            if class == 3 {
                template = *cursor + self.variable_bytes;
                archive = template + self.template_bytes;
                // 064D3AC8 cancels the class-three alignment pad before adding
                // one spare 48-byte instance and aligning the next span.
                *cursor = archive + self.archive_bytes + INSTANCE_BYTES - (start - previous);
            }
            *cursor = align(*cursor, 128)?;
        }
        let [bitmap, aux] = cursors;
        let mut extra = bitmap + self.bitmap_bytes;
        let first = if self.extra_bytes != 0 {
            extra = align(extra, INSTANCE_BYTES)?;
            align(extra + self.extra_bytes, 128)?
        } else {
            extra
        };
        // Stock reserves the worst alignment pad and one spare instance in its
        // second comparison. Actual placement is exact relative to mapped origin.
        let second_bulk =
            fixed_second + self.variable_bytes + self.template_bytes + self.archive_bytes;
        let second = (second_bulk + 0xaf) & !0x7f;
        ensure!(
            aux <= second,
            "geometry placement exceeds stock alignment budget"
        );
        Ok(GeometryLayout {
            slots,
            bounds: [first, second + self.aux_bytes],
            template,
            archive,
            aux,
            bitmap,
            extra,
        })
    }
}

struct Startup {
    image: usize,
    frame: usize,
    arena: Arc<GeometryArena>,
    plan: RowPlan,
    layout: GeometryLayout,
    rotation: Option<Arc<GeometryRotation>>,
    published: bool,
}

static STARTUP: Mutex<Option<Startup>> = Mutex::new(None);

pub(crate) fn mode2_geometry(image: usize) -> Option<Arc<GeometryArena>> {
    let active = STARTUP.lock().ok()?;
    let startup = active
        .as_ref()
        .filter(|startup| startup.image == image && startup.published)?;
    Some(Arc::clone(&startup.arena))
}

pub(crate) fn mode2_geometry_rotation(image: usize) -> Option<Arc<GeometryRotation>> {
    let active = STARTUP.lock().ok()?;
    let startup = active.as_ref().filter(|startup| startup.image == image && startup.published)?;
    startup.rotation.clone()
}

/// 00924D63 binds 63D679FF from class three replica zero. The same coherent
/// storage backs the CPU rows and the Vulkan read through draw retirement.
pub(crate) fn instance_records(image: usize, device: ash::vk::Device) -> Result<NativeBinding> {
    let active = STARTUP.lock().map_err(|_| anyhow::anyhow!("geometry startup lock poisoned"))?;
    let startup = active.as_ref()
        .filter(|s| s.image == image && s.published)
        .context("missing published mode-two instance arena")?;
    // The startup lock prevents teardown of these title publications.
    let base = unsafe { read::<usize>(image as *const u8, *SLOT_TABLE + 3 * 24) };
    let bytes = unsafe { read::<u32>(image as *const u8, *ROW_COUNT + 4) };
    let (offset, length) = startup.layout.instance_range(
        startup.plan.archive_bytes, startup.plan.logical_instance_bytes, bytes,
    )?;
    let span = startup.arena.slice(RangeBank::Second, offset, length)?;
    ensure!(span.address() == base, "mode-two instance base changed");
    let info = span.storage_info(device)?;
    let uses = startup.rotation.as_ref().context("missing instance rotation")?.instance_uses()?;
    Ok(NativeBinding::Buffer {
        owner: "mode-two instance records",
        buffer: info.buffer,
        offset: info.offset,
        range: info.range,
        shader_offset: 0,
        element_stride: Some(INSTANCE_BYTES as u32),
        format: None,
        lease: Arc::new((span, uses)),
    })
}

unsafe fn read<T: Copy>(image: *const u8, elf: usize) -> T {
    unsafe { image.add(elf + PE).cast::<T>().read_unaligned() }
}

unsafe fn stack<T: Copy>(frame: *const u8, offset: usize) -> T {
    unsafe { frame.sub(offset).cast::<T>().read_unaligned() }
}

unsafe fn engine_plan(image: *const u8, frame: *const u8) -> Result<RowPlan> {
    let class_zero = unsafe { verify_class_zero(image)? };
    let mut sizes: [u32; 6] = unsafe { read(image, (*SIZE_TABLE)) };
    ensure!(
        u64::from(sizes[0]) == class_zero.bytes as u64,
        "class-zero size changed"
    );
    let raw_instance_capacity = sizes[3];
    for size in &mut sizes[1..] {
        *size = size
            .checked_next_multiple_of(128)
            .context("geometry class size overflow")?;
        ensure!(*size != 0, "unsupported empty geometry class");
    }
    let replicas: [u32; 6] = unsafe { read(image, (*REPLICAS)) };
    ensure!(
        replicas == [1, 2, 3, 3, 1, 2],
        "geometry replica contract changed"
    );

    let count = usize::from(unsafe { read::<u16>(image, (*ROW_COUNT)) });
    ensure!(
        count != 0 && unsafe { stack::<u8>(frame, 0x1514) } == 0,
        "unsupported empty geometry row table"
    );
    let rows = unsafe { stack::<*const [u32; 2]>(frame, 0x14c8) };
    let copied_items = unsafe { read::<*const u32>(image, (*ROW_ITEMS)) };
    ensure!(
        !rows.is_null() && !copied_items.is_null(),
        "missing stock geometry row copy"
    );
    let mut variable_bytes = 0u32;
    let mut template_bytes = 0;
    let mut row_plan = Vec::new();
    row_plan.try_reserve_exact(count)?;
    for index in 0..count {
        let [items, copies] = unsafe { rows.add(index).read_unaligned() };
        ensure!(
            items == unsafe { copied_items.add(index).read_unaligned() }
                && items != 0
                && copies != 0,
            "invalid geometry row {index}"
        );
        template_bytes = items
            .checked_mul(INSTANCE_BYTES as u32)
            .context("geometry row stride overflow")?;
        let bytes = template_bytes
            .checked_mul(copies)
            .context("geometry row span overflow")?;
        variable_bytes = variable_bytes
            .checked_add(bytes)
            .context("geometry row aggregate overflow")?;
        row_plan.push(VariableRow {
            stride: template_bytes,
            replicas: copies,
        });
    }
    ensure!(
        variable_bytes == unsafe { read::<u32>(image, sv_core::sym!("Mode2GeometryGlobal0E639F60")) },
        "geometry row receipt changed"
    );
    let archive_bytes = unsafe { read::<u32>(image, (*ARCHIVE_SIZE)) };
    let archive_count = unsafe { read::<u32>(image, sv_core::sym!("Mode2GeometryGlobal0C16B4B8")) };
    ensure!(
        archive_count.checked_mul(INSTANCE_BYTES as u32) == Some(archive_bytes),
        "geometry archive size changed"
    );
    let logical_instance_bytes = class_three_bytes(
        raw_instance_capacity, replicas[3], variable_bytes, template_bytes, archive_bytes,
    )?;
    let extra_items = unsafe { stack::<u64>(frame, 0x14c0) };
    let extra_bytes = u32::try_from(extra_items)?
        .checked_mul(INSTANCE_BYTES as u32)
        .context("geometry extra span overflow")?;
    let bitmap_kib = unsafe { stack::<i32>(frame, 0x14e0) };
    let bitmap_bytes = bitmap_kib
        .max(0)
        .checked_mul(1024)
        .context("geometry bitmap size overflow")?;
    let aux_bytes = align(unsafe { stack::<u64>(frame, 0x1528) }, 128)?;
    ensure!(
        aux_bytes <= u64::from(u32::MAX),
        "geometry callback span overflow"
    );
    Ok(RowPlan {
        class_zero: class_zero.base,
        logical_instance_bytes,
        sizes,
        replicas,
        rows: row_plan,
        variable_bytes: variable_bytes.into(),
        template_bytes: template_bytes.into(),
        archive_bytes: archive_bytes.into(),
        aux_bytes,
        bitmap_bytes: bitmap_bytes as u64,
        extra_bytes: extra_bytes.into(),
    })
}

impl Startup {
    fn capacity(&self, bank: RangeBank, actual: usize) -> Result<usize> {
        let expected = self.layout.bounds[bank as usize];
        ensure!(
            actual as u64 == expected,
            "geometry {bank:?} stock demand {actual:#x} changed from {expected:#x}"
        );
        Ok(self.arena.capacity(bank) as usize)
    }

    unsafe fn check_publication(&self, image: *const u8) -> Result<()> {
        let first = self.arena.base(RangeBank::First);
        let second = self.arena.base(RangeBank::Second);
        let pointer = |slot| unsafe { read::<usize>(image, slot) };
        ensure!(
            pointer((*SLOT_TABLE)) == self.plan.class_zero,
            "geometry class zero changed"
        );
        for (class, capacity) in self.plan.sizes.into_iter().enumerate() {
            let packed: u64 = unsafe { read(image, sv_core::sym!("Mode2GeometryGlobal0E639E60") + class * 8) };
            ensure!(
                packed == u64::from(capacity) << 32,
                "geometry class {class} cursor changed"
            );
        }
        for (index, bank) in CLASS_BANKS.into_iter().enumerate() {
            let class = index + 1;
            let layout = &self.layout.slots[index];
            let base = self.arena.base(bank);
            let size = u64::from(self.plan.sizes[class]);
            ensure!(
                pointer(sv_core::sym!("Mode2GeometryGlobal0E639E30") + class * 8) == base + layout.offset as usize
                    && unsafe { read::<u32>(image, (*BIAS_TABLE) + class * 4) } == layout.relative,
                "geometry class {class} publication changed"
            );
            for slot in 0..self.plan.replicas[class] as usize {
                let offset = layout.offset + slot as u64 * size;
                ensure!(
                    pointer((*SLOT_TABLE) + class * 24 + slot * 8) == base + offset as usize,
                    "geometry class {class} slot {slot} changed"
                );
                self.arena.slice(bank, offset, size)?;
            }
        }
        let rows: *const *const u8 = unsafe { read(image, (*ROW_ROOTS)) };
        ensure!(
            !rows.is_null()
                && usize::from(unsafe { read::<u16>(image, (*ROW_COUNT)) }) == self.plan.rows.len(),
            "geometry CPU row ownership changed"
        );
        let mut offset = self.layout.template - self.plan.variable_bytes;
        for (index, row) in self.plan.rows.iter().enumerate() {
            let bytes = u64::from(row.stride) * u64::from(row.replicas);
            self.arena.slice(RangeBank::Second, offset, bytes)?;
            let root = unsafe { rows.add(index).read_unaligned() };
            if !root.is_null() {
                for (field, expected) in [
                    (0x10, second + offset as usize),
                    (0x18, row.replicas as usize),
                    (0x20, row.replicas as usize),
                    (0x28, row.stride as usize),
                    (0x30, second + offset as usize),
                ] {
                    let value = unsafe { root.add(field).cast::<usize>().read_unaligned() };
                    ensure!(
                        value == expected,
                        "geometry CPU row {index} field {field:#x} changed"
                    );
                }
            }
            offset += bytes;
        }
        ensure!(
            unsafe { read::<u32>(image, sv_core::sym!("Mode2GeometryGlobal0E639E20")) } as u64 == self.plan.extra_bytes,
            "extra geometry byte count changed"
        );
        for (slot, bank, offset, bytes) in [
            (
                sv_core::sym!("Mode2GeometryGlobal0E639E08"),
                RangeBank::Second,
                self.layout.template,
                self.plan.template_bytes,
            ),
            (
                sv_core::sym!("Mode2GeometryGlobal0E639E90"),
                RangeBank::Second,
                self.layout.archive,
                self.plan.archive_bytes,
            ),
            (
                sv_core::sym!("Mode2GeometryGlobal0E639EB0"),
                RangeBank::Second,
                self.layout.aux,
                self.plan.aux_bytes,
            ),
            (
                sv_core::sym!("Mode2GeometryGlobal0E639EA0"),
                RangeBank::First,
                self.layout.bitmap,
                self.plan.bitmap_bytes,
            ),
            (
                sv_core::sym!("Mode2GeometryGlobal0E639E18"),
                RangeBank::First,
                self.layout.extra,
                self.plan.extra_bytes,
            ),
        ] {
            if bytes != 0 {
                let base = if bank == RangeBank::First {
                    first
                } else {
                    second
                };
                ensure!(
                    pointer(slot) == base + offset as usize,
                    "geometry auxiliary publication {slot:#x} changed"
                );
                self.arena.slice(bank, offset, bytes)?;
            }
        }
        Ok(())
    }

    unsafe fn detach_cpu_pointers(&self, image: *mut u8) {
        let start = self.arena.base(RangeBank::First);
        let end =
            self.arena.base(RangeBank::Second) + self.arena.capacity(RangeBank::Second) as usize;
        // Stock already released its row wrappers and is clearing the slot
        // table. Its cached current/auxiliary aliases also borrow our mapping.
        let slots = (3..18).map(|index| (*SLOT_TABLE) + index * 8);
        let aliases = slots
            .chain((1..=5).map(|class| sv_core::sym!("Mode2GeometryGlobal0E639E30") + class * 8))
            .chain([
                sv_core::sym!("Mode2GeometryGlobal0E639E08"),
                sv_core::sym!("Mode2GeometryGlobal0E639E18"),
                sv_core::sym!("Mode2GeometryGlobal0E639E90"),
                sv_core::sym!("Mode2GeometryGlobal0E639EA0"),
                sv_core::sym!("Mode2GeometryGlobal0E639EB0"),
            ]);
        for slot in aliases {
            let field = unsafe { image.add(slot + PE).cast::<usize>() };
            if (start..end).contains(&unsafe { field.read_unaligned() }) {
                unsafe { field.write_unaligned(0) };
            }
        }
    }
}

/// Called from pinned title instruction gateways while stock owns the CPU loop.
/// Zero replays stock, usize::MAX stops, and other values supply the exact operand.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_mode2_geometry_operand(
    image: *const u8,
    site: u32,
    frame: *const u8,
    operand: usize,
) -> usize {
    effect_bridge_result("mode-two geometry arena", || {
        ensure!(!image.is_null() && !frame.is_null(), "missing geometry invocation");
        let mut state = STARTUP.lock().map_err(|_| anyhow::anyhow!("geometry startup lock poisoned"))?;
        if site == (sv_core::sym!("ClearRetailModeTwoGeometrySlotsAfterStockTeardown") as u32) {
            if let Some(active) = state.as_ref() {
                ensure!(active.image == image.addr(), "geometry retirement image changed");
                if let Some(rotation) = &active.rotation {
                    rotation.retire()?;
                }
                unsafe { active.detach_cpu_pointers(image.cast_mut()) };
                state.take();
            }
            return Ok(0);
        }
        let caller = unsafe { frame.add(8).cast::<usize>().read_unaligned() };
        if caller.checked_sub(image.addr()) != Some((*MODE_TWO_RETURN)) {
            return Ok(0);
        }
        if site == (sv_core::sym!("ReadRetailModeTwoGeometryFirstBankBase") as u32) {
            let legacy: [usize; 4] = unsafe { read(image, (*LEGACY_RANGES)) };
            if legacy != [0; 4] {
                ensure!(state.is_none(), "geometry stock and native banks overlap");
                return Ok(0);
            }
            ensure!(state.is_none(), "geometry arena already staged");
            let plan = unsafe { engine_plan(image, frame) }?;
            let arena = GeometryArena::open()?;
            let base = arena.base(RangeBank::First);
            let bias = arena.base(RangeBank::Second).checked_sub(base).context("geometry banks out of order")?;
            ensure!(bias as u64 == arena.capacity(RangeBank::First), "nonadjacent geometry banks");
            let layout = plan.layout(bias as u64)?;
            *state = Some(Startup { image: image.addr(), frame: frame.addr(), arena, plan, layout, rotation: None, published: false });
            return Ok(base);
        }
        let Some(active) = state.as_mut() else { return Ok(0); };
        ensure!(active.image == image.addr() && active.frame == frame.addr() && !active.published,
            "geometry startup identity changed");
        match site {
            _ if site == (sv_core::sym!("ReadRetailModeTwoGeometrySharedOrigin") as u32) => Ok(active.arena.base(RangeBank::First)),
            _ if site == (sv_core::sym!("legacy_consumer_read_second_post_device_range_base") as u32) => Ok(active.arena.base(RangeBank::Second)),
            _ if site == (sv_core::sym!("CheckRetailModeTwoGeometryFirstBankCapacity") as u32) => active.capacity(RangeBank::First, operand),
            _ if site == (sv_core::sym!("CheckRetailModeTwoGeometrySecondBankCapacity") as u32) => active.capacity(RangeBank::Second, operand),
            _ if site == (sv_core::sym!("ResumeRetailAfterModeTwoGeometryArenaPublication") as u32) => {
                unsafe { active.check_publication(image) }?;
                active.rotation = Some(unsafe { GeometryRotation::register(image.addr(), &active.arena)? });
                active.published = true;
                eprintln!("SkylineVice retained mode-two geometry generation {}: demands {:#x}/{:#x} bytes",
                    active.arena.generation(), active.layout.bounds[0], active.layout.bounds[1]);
                Ok(1)
            }
            _ => anyhow::bail!("unknown geometry instruction site {site:#x}"),
        }
    }).unwrap_or(REFUSED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_mode_two_sizes_keep_stock_bounds_and_alignment() {
        let plan = RowPlan {
            class_zero: 0,
            logical_instance_bytes: class_three_bytes(0xa00020, 3, 0x18c9f0, 0x2fd0, 0x970500).unwrap(),
            sizes: [0x300000, 0x1200000, 0x280000, 0xa00080, 0x1000000, 0x100000],
            replicas: [1, 2, 3, 3, 1, 2],
            rows: Vec::new(),
            variable_bytes: 0x18c9f0,
            template_bytes: 0x2fd0,
            archive_bytes: 0x970500,
            aux_bytes: 0xb7c180,
            bitmap_bytes: 0x1200000,
            extra_bytes: 0xea600,
        };
        let layout = plan.layout(0x2f00000).unwrap();
        assert_eq!(layout.bounds, [0x24ea600, 0x5ffc200]);
        assert_eq!(layout.slots[2].relative % 48, 0);
        assert_eq!(layout.slots[2].offset, 0x2b80010);
        assert_eq!(layout.template, 0x4b0cb80);
        assert_eq!(layout.archive, 0x4b0fb50);
        assert_eq!(layout.aux, 0x5480080);
        assert_eq!(layout.bitmap, 0x1200000);
        assert_eq!(layout.extra, 0x2400000);
        let logical = plan.logical_instance_bytes;
        assert_eq!(logical, 0x28fff20);
        assert_eq!(layout.archive + plan.archive_bytes - layout.slots[2].offset, 0x2900040);
        assert_eq!(
            layout.instance_range(plan.archive_bytes, logical, 0x28fff20).unwrap(),
            (0x2b80010, 895654 * INSTANCE_BYTES)
        );
        assert!(layout.instance_range(plan.archive_bytes, logical, 0x2900040).is_err());
        assert!(layout.instance_range(u64::MAX, logical, logical).is_err());
        assert!(class_three_bytes(u32::MAX, 2, 0, 0, 0).is_err());
        assert!(class_three_bytes(u32::MAX, 1, 0, 0, 1).is_err());
    }

    #[test]
    fn instance_range_excludes_partial_records_and_rejects_empty_views() {
        let mut layout = GeometryLayout {
            slots: std::array::from_fn(|_| ClassLayout { offset: 128, relative: 0 }),
            bounds: [0; 2],
            template: 128,
            archive: 128,
            aux: 256,
            bitmap: 0,
            extra: 0,
        };
        assert_eq!(layout.instance_range(96, 96, 96).unwrap(), (128, 96));
        assert_eq!(layout.instance_range(95, 95, 95).unwrap(), (128, 48));
        assert!(layout.instance_range(95, 95, 48).is_err());
        assert!(layout.instance_range(95, 96, 96).is_err());
        assert!(layout.instance_range(47, 47, 47).is_err());
        layout.archive = 127;
        assert!(layout.instance_range(0, 0, 0).is_err());
    }
}
