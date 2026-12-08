//! Bounds for the original freelist writes into the mode-two arena.
//! r152: the archive instance copy (call memcpy at ELF 06996412) runs stock.

use crate::startup_geometry_arena::RangeBank;
use crate::startup_mode2_geometry::mode2_geometry;
use std::mem::size_of;
use std::ptr;

const PE_SHIFT: usize = 0x10000;
static FREELIST_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryFreeListSpan"));
const FINAL_BASE: usize = 0x0E63_9E18;
const FINAL_CAPACITY: usize = 0x0E63_9E20;
static FREELIST_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180ArenaConsumersFreelistReturn"));
const PARENT_AUX_BYTES: usize = 0x1528;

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
