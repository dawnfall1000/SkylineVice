//! Bounds for the original archive copy and freelist writes into the mode-two arena.

use crate::startup_geometry_arena::RangeBank;
use crate::startup_mode2_geometry::mode2_geometry;
use std::mem::size_of;
use std::ptr;

const PE_SHIFT: usize = 0x10000;
const ARCHIVE_ORIGIN: usize = 0x0E63_9D48;
static ARCHIVE_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryArchiveInstanceSpan"));
const ARCHIVE_CAPACITY: usize = 0x0E63_9E98;
static FREELIST_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryFreeListSpan"));
const FINAL_BASE: usize = 0x0E63_9E18;
const FINAL_CAPACITY: usize = 0x0E63_9E20;
static FREELIST_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180ArenaConsumersFreelistReturn"));
const PARENT_AUX_BYTES: usize = 0x1528;
const RECORD_BYTES: usize = 48;

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ptr::read_unaligned((base + offset) as *const T) }
}

fn within(base: usize, capacity: usize, address: usize, bytes: usize) -> bool {
    address
        .checked_sub(base)
        .and_then(|offset| offset.checked_add(bytes))
        .is_some_and(|end| end <= capacity)
}

fn aligned_from(origin: usize, address: usize, stride: usize) -> bool {
    stride != 0
        && address
            .checked_sub(origin)
            .is_some_and(|offset| offset.is_multiple_of(stride))
}

unsafe fn on_freelist_route(image: usize, frame: usize) -> bool {
    unsafe { read::<usize>(frame, 8) == image + PE_SHIFT + (*FREELIST_RETURN) }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_freelist_origin(
    image: usize,
    frame: usize,
) -> usize {
    let Some(arena) = mode2_geometry(image) else {
        return 0;
    };
    if unsafe { on_freelist_route(image, frame) } {
        arena.base(RangeBank::First)
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_row180_archive_copy(
    image: usize,
    destination: usize,
    bytes: usize,
    row: usize,
) -> bool {
    let Some(arena) = mode2_geometry(image) else {
        return true;
    };
    let mapped = image + PE_SHIFT;
    let base = unsafe { read::<usize>(mapped, *ARCHIVE_BASE) };
    let capacity = unsafe { read::<u32>(mapped, ARCHIVE_CAPACITY) } as usize;
    let origin = unsafe { read::<usize>(mapped, ARCHIVE_ORIGIN) };
    let width = unsafe { read::<u32>(row, 0x14) } as usize;
    let height = unsafe { read::<u32>(row, 0x18) } as usize;
    let source = unsafe { read::<usize>(row, 0) };
    let expected = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(RECORD_BYTES));
    let second = arena.base(RangeBank::Second);
    let empty_span = bytes == 0 && base == 0 && capacity == 0 && destination == 0;
    let in_span = empty_span
        || (origin >= second
            && base >= origin
            && aligned_from(origin, destination, RECORD_BYTES)
            && within(base, capacity, destination, bytes));
    let valid = expected == Some(bytes)
        && in_span
        && (bytes == 0 || (source != 0 && arena.resolve(destination, bytes as u64).is_ok()));
    if !valid {
        eprintln!(
            "SkylineVice rejected row 180 archive copy: {width}×{height}, {destination:#x}+{bytes:#x} in {base:#x}+{capacity:#x}"
        );
    }
    valid
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_row180_freelist(
    image: usize,
    address: usize,
    count: u32,
    stride: u32,
    final_list: bool,
    frame: usize,
) -> bool {
    let Some(arena) = mode2_geometry(image) else {
        return true;
    };
    if !unsafe { on_freelist_route(image, frame) } {
        return true;
    }
    let mapped = image + PE_SHIFT;
    let stride = stride as usize;
    // Stock places a terminating u32 even when the configured count is zero.
    let bytes = (count.saturating_sub(1) as usize) * stride + size_of::<u32>();
    let in_span = if final_list {
        let base = unsafe { read::<usize>(mapped, FINAL_BASE) };
        let capacity = unsafe { read::<u32>(mapped, FINAL_CAPACITY) } as usize;
        base < arena.base(RangeBank::Second) && within(base, capacity, address, bytes)
    } else {
        let base = unsafe { read::<usize>(mapped, *FREELIST_BASE) };
        let parent = unsafe { read::<usize>(frame, 0) };
        let capacity = unsafe { read::<usize>(parent - PARENT_AUX_BYTES, 0) };
        base >= arena.base(RangeBank::Second) && within(base, capacity, address, bytes)
    };
    let valid = in_span
        && aligned_from(arena.base(RangeBank::First), address, stride)
        && arena.resolve(address, bytes as u64).is_ok();
    if !valid {
        eprintln!(
            "SkylineVice rejected row 180 freelist write: {address:#x}+{bytes:#x}, count {count}, stride {stride}, final {final_list}"
        );
    }
    valid
}
