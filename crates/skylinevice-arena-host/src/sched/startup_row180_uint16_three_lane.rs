//! Row 180 primary UINT16 three-lane rotating buffer, shell cell ELF `0E4B53C8`
//! (not the stride-two siblings `0E4B5428`/`0E4B54B8`). ELF VAs; PE RVA = VA + 0x10000.
//!
//! r197: the root is created and served by the shared owners; this module only
//! keeps a log-once observation at the reader. Every site runs stock code:
//!
//! * Factory `025D1E02 call 02F3FB60(shell, mode 3, count 0x3598, stride 2, kind 1,
//!   source 0; flags 0x88, tag 0xFF, alt 0x39)`: stock. Flags bit 7 selects the lane
//!   thunk `053260E0`; `08541E80` builds three lanes into `shell+0/8/10` and stores
//!   `shell+0x18 = 3`. Each lane is `025D58D0` with return `0532612E`, admitted by
//!   `startup_prim_grid_roots`: a 0x60-byte stock-shaped record (word `+0x10` =
//!   `0x1C89`, kind `0x39` = R16_UINT) whose `+0x18` is the persistent HOST_COHERENT
//!   mapping of one native 0x6B30-byte `VkBuffer` (STORAGE, UNIFORM_TEXEL,
//!   STORAGE_TEXEL, TRANSFER usage). Vulkan exhaustion returns the lane
//!   constructor's null result, so `02F3FB60` returns AL = 0 to `025D1E07`.
//! * Views `025D1E59 call 03E8C1B0(shell)`: stock; three `0135DB40(lane, {0, ~0, 0})`
//!   stored at `shell+0x40/48/50`, published by the raw-view owner as Typed R16_UINT
//!   ranges of the lane buffer.
//! * Prewarm `025D3E87/97/A7 call 025DBE00(tmp, &cache 0E4B5418, view, 0)`: stock
//!   (the stride-two check at the `025DBE00` prologue passes other caches). The
//!   cache entry's packed alias is `0135DB40(lane, {0, ~0, 0xC}, prior)`, a Typed
//!   R16G16B16A16_UINT range (0xD66 texels) from the raw-view owner.
//! * Map `06AAD200 call 0133E600(shell, &mapcell 0E4B53D0)`: stock. Mode bit 0
//!   selects the per-root counter at `shell+0x20`; the plain-kind arm stores
//!   `mapcell+0 = lane+0x18` (the coherent mapping), `+0x18 = 0x6B30`,
//!   `+0x30 = lane`, `+0x3C = 2`. Writers store through it; no flush is needed.
//! * Unmap `0625AC17..0625AC33`: stock (coherent memory, no per-unmap action).
//! * Reader `025DAED6 call 0021EC00(shell)`: log-once observation, then stock.
//!   `025DAF01 call 025DBE00(batch+0x90, &cache, [shell+0x40+lane*8], 2*n)`
//!   copies `{view, packed alias, flags|offset}` into the batch record. No native
//!   consumer reads that record for any root yet (the stride-two siblings refuse
//!   at the `025DBE00` prologue), so the observation names the gap.
//! * Retire `064DFAAE` (ShutdownRetailCRenderer): stock. Views go through their
//!   vtable release; lanes through `00C95770`, whose `002F2630` cut retires the
//!   grid-root registry entries (`startup_prim_grid_roots::retire_post_shell`).

use crate::startup_prim_grid_roots::resolve_root;
use crate::startup_title_memory::read_title_memory;

const PE: usize = 0x10000;
/// Shell cell `[0E4B53C8]`, published at `025D1E39`.
pub(crate) const SHELL_CELL: usize = 0x0e4b_53c8;
pub(crate) const LANES: usize = 3;
pub(crate) const MODE: u32 = 3;
pub(crate) const ELEMENTS: u32 = 0x3598;
pub(crate) const STRIDE: u32 = 2;
pub(crate) const LANE_BYTES: u64 = ELEMENTS as u64 * STRIDE as u64;
/// `shell+0x40 + lane*8`: the lane's full raw view (`03E8C1B0`).
pub(crate) const VIEWS: usize = 0x40;

fn title_word(address: usize) -> Option<usize> {
    let mut bytes = [0u8; 8];
    read_title_memory(address as *const u8, &mut bytes).ok()?;
    Some(usize::from_le_bytes(bytes))
}

fn describe(image: usize, shell: usize) -> String {
    let field = |offset: usize| title_word(shell + offset);
    let mode = field(0x18).map(|word| word as u32);
    let mut text = format!(
        "shell {shell:#x} (cell {}) mode {mode:?}",
        if title_word(image + PE + SHELL_CELL) == Some(shell) { "match" } else { "other" }
    );
    for lane in 0..LANES {
        let root = field(lane * 8).unwrap_or(0);
        let view = field(VIEWS + lane * 8).unwrap_or(0);
        let backing = (root != 0).then(|| resolve_root(image, root)).flatten();
        let native_view = view != 0
            && crate::startup_prim_rawview::acquire(image, view).ok().flatten().is_some();
        text += &format!(
            "; lane {lane} root {root:#x} native {} view {view:#x} native {native_view}",
            backing.map_or("no".to_string(), |b| format!("{:#x} bytes", b.size)),
        );
    }
    text + "; stock 025DBE00 publishes {view, packed alias, offset} at batch+0x90 \
            with no native consumer yet"
}

/// Reader observation at `025DAED6`, before the stock `call 0021EC00`. Never
/// refuses: always returns 0 and the thunk replays the original call.
///
/// # Safety
/// `image` is the mapped title image and `shell` the original RDI (`[0E4B53C8]`).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_uint16_three_lane(image: usize, shell: usize) -> u32 {
    if image != 0 && shell != 0 {
        let _ = std::panic::catch_unwind(|| {
            sv_core::startup_guard_log::observe_once(
                "row 180 primary UINT16 reader 025DAED6",
                shell as u64,
                || describe(image, shell),
            );
        });
    }
    0
}

#[cfg(test)]
mod tests {
    //! GPU-free model of the stock path over the shared records. The lane
    //! `Vec`s stand in for the coherent mappings `create_store` publishes at
    //! `+0x18`; `stock_select` / `stock_lane` transcribe `0133E600` (plain-kind
    //! arm) and `0021EC00` from the ELF.
    use super::*;
    use crate::startup_bank_ring::{LaneConstructor, decode, GRID_THUNK_ELF};
    use crate::startup_prim_grid_roots::{ADMITTED_CALLS, BANK_RING_LANE_RETURN, root_record};

    unsafe fn rd<T: Copy>(address: usize) -> T {
        unsafe { (address as *const T).read_unaligned() }
    }
    unsafe fn wr<T>(address: usize, value: T) {
        unsafe { (address as *mut T).write_unaligned(value) }
    }

    /// `0133E600` for a root whose lanes are neither textures (`0x980`) nor
    /// structured (`0x1600`): `0133E62A..0133E6C1` plus the counter arm `0133E939`.
    unsafe fn stock_select(root: usize, mapcell: usize, serial: u32) -> bool {
        unsafe {
            let mode = rd::<u32>(root + 0x18);
            let mut ticket = serial;
            if mode & 1 != 0 {
                let counter = rd::<u64>(root + 0x20);
                let (mut lo, hi) = (counter as u32, (counter >> 32) as u32);
                if hi != serial {
                    lo = lo.wrapping_add(1);
                    wr(root + 0x20, (u64::from(serial) << 32) | u64::from(lo));
                }
                ticket = lo;
            }
            let lanes = if mode & 2 != 0 { 3 } else { 2 };
            let child = rd::<usize>(root + (ticket % lanes) as usize * 8);
            wr(mapcell + 0x30, child);
            wr(mapcell + 0x3c, 2u8);
            let bytes = u32::from(rd::<u16>(child + 0xc) & 0xfff).wrapping_mul(rd::<u32>(child + 8));
            wr(mapcell + 0x18, bytes);
            wr(mapcell + 8, 0u64);
            let flags = rd::<u16>(child + 0x10) & 0x1f80;
            assert!(flags != 0x980 && flags != 0x1600, "model covers the plain arm only");
            let data = rd::<usize>(child + 0x18);
            wr(mapcell, data);
            data != 0
        }
    }

    /// `0021EC00`: the lane the current frame mapped.
    unsafe fn stock_lane(root: usize, serial: u32) -> u32 {
        unsafe {
            let mode = rd::<u32>(root + 0x18);
            let lanes = if mode & 2 != 0 { 3 } else { 2 };
            let mut ticket = serial;
            if mode & 1 != 0 {
                let counter = rd::<u64>(root + 0x20);
                let (lo, hi) = (counter as u32, (counter >> 32) as u32);
                ticket = lo.wrapping_add(if hi > serial { lanes - 1 } else { 0 });
            }
            ticket % lanes
        }
    }

    struct Model {
        shell: Vec<u8>,
        records: Vec<Vec<u8>>,
        mappings: Vec<Vec<u8>>,
        mapcell: Vec<u8>,
    }

    /// The 025D1E02 request decoded at the shared 02F3FC79 cut, the three lane
    /// records `025D58D0` (return `0532612E`) gets from the grid-root owner, and
    /// the shell stores of `08541E80`.
    fn create() -> Model {
        let image = 0x4000_0000usize;
        let mut stack = vec![0u8; 0x200];
        let frame = stack.as_mut_ptr() as usize + 0x180;
        let mut model = Model {
            shell: vec![0; 0x58],
            records: Vec::new(),
            mappings: (0..LANES).map(|_| vec![0; LANE_BYTES as usize]).collect(),
            mapcell: vec![0; 0x48],
        };
        let shell = model.shell.as_mut_ptr() as usize;
        let request = unsafe {
            wr(frame - 0x34, ELEMENTS);
            wr(frame - 0x38, STRIDE);
            wr(frame - 0x39, 1u8);
            wr(frame - 0x48, 0usize);
            wr(frame - 0x49, 1u8);
            wr(frame + 0x10, 0x88u32);
            wr(frame + 0x18, 0xffu8);
            wr(frame + 0x20, 0x39u8);
            let closure = frame - 0x90;
            let slots = [
                frame - 0x34, frame - 0x38, frame - 0x39, frame - 0x48,
                frame + 0x10, frame - 0x49, frame + 0x18, frame + 0x20,
            ];
            for (index, value) in slots.iter().enumerate() {
                wr(closure + index * 8, *value);
            }
            decode(image, frame, shell, MODE, closure, image + PE + (*GRID_THUNK_ELF)).unwrap()
        };
        assert_eq!(request.constructor, LaneConstructor::Grid);
        assert_eq!(request.lanes(), LANES);
        let inputs = request.grid_inputs();
        assert!(ADMITTED_CALLS.contains(&BANK_RING_LANE_RETURN) && inputs.admitted());
        assert_eq!((inputs.bytes(), inputs.record_bytes()), (Some(LANE_BYTES), 0x60));
        for lane in 0..LANES {
            let host = model.mappings[lane].as_mut_ptr() as usize;
            let mut record = vec![0u8; 0x60];
            let at = record.as_mut_ptr() as usize;
            record.copy_from_slice(&root_record(at, 0x7000, 0x8000, &inputs, host));
            model.records.push(record);
        }
        for lane in 0..LANES {
            let record = model.records[lane].as_ptr() as usize;
            unsafe { wr(shell + lane * 8, record) };
        }
        unsafe { wr(shell + 0x18, MODE) };
        drop(stack);
        model
    }

    #[test]
    fn shell_is_stock_shaped_with_three_native_lane_records() {
        let model = create();
        let shell = model.shell.as_ptr() as usize;
        assert_eq!(LANE_BYTES, 0x6b30);
        unsafe {
            assert_eq!(rd::<u32>(shell + 0x18), MODE);
            for lane in 0..LANES {
                let record = rd::<usize>(shell + lane * 8);
                assert_eq!(record, model.records[lane].as_ptr() as usize);
                assert_eq!(rd::<u32>(record + 8), ELEMENTS);
                assert_eq!(rd::<u16>(record + 0xc), STRIDE as u16);
                assert_eq!(rd::<u16>(record + 0xe), 0x88);
                // tag 0xFF -> alt 0x39 (R16_UINT), lane mode 1, kind 1; owning flag 4 clear.
                assert_eq!(rd::<u16>(record + 0x10), (0x39 << 7) | (1 << 3) | 1);
                assert_eq!(rd::<u16>(record + 0x12), 0, "no legacy registry id");
                let host = rd::<usize>(record + 0x18);
                assert!(host != 0 && host == model.mappings[lane].as_ptr() as usize);
                assert_eq!(model.mappings[lane].len() as u64, LANE_BYTES);
                assert_eq!(rd::<usize>(record + 0x28), record + 0x40, "embedded aux, null descriptor");
                assert_eq!(rd::<usize>(record + 0x40 + 0x18), 0);
            }
            assert_eq!(rd::<u64>(shell + 0x20), 0, "fresh per-root counter");
        }
        // Raw-view formats of the lane: kind 0x39 full view and the 0xC packed alias.
        for (code, format, bytes) in [
            (0x39, ash::vk::Format::R16_UINT, 2),
            (0x0c, ash::vk::Format::R16G16B16A16_UINT, 8),
        ] {
            let mapped = sv_vkcore::vk_formats::engine_format_to_vk(code, 0).unwrap();
            assert_eq!((mapped.format, mapped.bytes_per_block), (format, bytes));
        }
        assert_eq!(LANE_BYTES / 8, 0xd66);
    }

    #[test]
    fn stock_select_rotates_lanes_and_maps_the_coherent_buffer() {
        let mut model = create();
        let shell = model.shell.as_mut_ptr() as usize;
        let mapcell = model.mapcell.as_mut_ptr() as usize;
        for serial in 0..6u32 {
            assert!(unsafe { stock_select(shell, mapcell, serial) });
            let lane = (serial % 3) as usize;
            unsafe {
                assert_eq!(rd::<usize>(mapcell + 0x30), model.records[lane].as_ptr() as usize);
                assert_eq!(rd::<u8>(mapcell + 0x3c), 2);
                assert_eq!(u64::from(rd::<u32>(mapcell + 0x18)), LANE_BYTES);
                assert_eq!(rd::<u64>(mapcell + 8), 0);
                assert_eq!(rd::<usize>(mapcell), model.mappings[lane].as_ptr() as usize);
                // A second map in the same frame keeps the lane (counter arm).
                assert!(stock_select(shell, mapcell, serial));
                assert_eq!(rd::<usize>(mapcell + 0x30), model.records[lane].as_ptr() as usize);
            }
        }
    }

    #[test]
    fn writes_through_the_mapcell_land_in_the_lane_mapping() {
        let mut model = create();
        let shell = model.shell.as_mut_ptr() as usize;
        let mapcell = model.mapcell.as_mut_ptr() as usize;
        for serial in 0..3u32 {
            assert!(unsafe { stock_select(shell, mapcell, serial) });
            let data = unsafe { rd::<usize>(mapcell) } as *mut u16;
            for index in [0usize, 1, 0x1234, ELEMENTS as usize - 1] {
                unsafe { data.add(index).write_unaligned((serial as u16) << 12 | index as u16 & 0xfff) };
            }
        }
        for (lane, mapping) in model.mappings.iter().enumerate() {
            for index in [0usize, 1, 0x1234, ELEMENTS as usize - 1] {
                let value = u16::from_le_bytes([mapping[index * 2], mapping[index * 2 + 1]]);
                assert_eq!(value, (lane as u16) << 12 | index as u16 & 0xfff);
            }
        }
    }

    #[test]
    fn reader_resolves_the_lane_the_frame_mapped() {
        let mut model = create();
        let shell = model.shell.as_mut_ptr() as usize;
        let mapcell = model.mapcell.as_mut_ptr() as usize;
        let views = [0x9000usize, 0x9100, 0x9200]; // 03E8C1B0 stores at +0x40/48/50
        for (lane, view) in views.iter().enumerate() {
            unsafe { wr(shell + VIEWS + lane * 8, *view) };
        }
        for serial in 0..6u32 {
            assert!(unsafe { stock_select(shell, mapcell, serial) });
            let mapped = unsafe { rd::<usize>(mapcell + 0x30) };
            let index = unsafe { stock_lane(shell, serial) } as usize;
            assert_eq!(index, (serial % 3) as usize);
            assert_eq!(unsafe { rd::<usize>(shell + index * 8) }, mapped);
            assert_eq!(unsafe { rd::<usize>(shell + VIEWS + index * 8) }, views[index]);
        }
    }

    #[test]
    fn observation_never_refuses() {
        assert_eq!(unsafe { skylinevice_row180_uint16_three_lane(0, 0) }, 0);
    }
}
