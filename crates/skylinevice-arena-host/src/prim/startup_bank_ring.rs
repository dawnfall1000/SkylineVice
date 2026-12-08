//! Decoder for the shared structured/typed bank ring builder `02F3FB60`
//! (ELF VAs; PE RVA = VA + 0x10000). Static evidence only (r54-q1).
//!
//! Stock contract (original ELF `02F3FB60..02F3FCEE`):
//! `02F3FB60(RDI=shell, ESI=mode, EDX=count, ECX=stride, R8B=kind,
//! R9=source span*; stack: [rbp+10] flags, [rbp+18] tag byte, [rbp+20] alt tag)`.
//! * Releases the three prior lanes `shell+0/8/10` through `00C95770`.
//! * Spills its inputs to `[rbp-34]` count, `[rbp-38]` stride, `[rbp-39]` kind,
//!   `[rbp-48]` source, and stores the constant mode byte `[rbp-49] = 1`.
//! * Builds an eight-pointer closure record at `[rbp-90]` (stores
//!   `02F3FBF2..02F3FC25` / `02F3FC36..02F3FC69`):
//!   `+00 &count, +08 &stride, +10 &kind, +18 &source, +20 &flags, +28 &one,
//!   +30 &tag, +38 &alt`.
//! * Flags bit 7 (`02F3FBE9 test r13b,r13b; js`) selects the lane constructor:
//!   set -> `053260E0` (`call 025D58D0` at `05326129`, typed grid root),
//!   clear -> `05326140` (`call 014C9990` at `05326189`, structured child).
//!   Both thunks pass `(count, stride, kind, source, flags, 1; tag, alt, 0)`.
//! * `02F3FC79 call 08541E80(shell, mode, &closure, thunk)`: stores
//!   `shell+0x18 = mode`, builds `3` lanes when `mode & 2`, else `2`, into
//!   `shell+0/8/10`; on any null lane destroys the built ones and returns 0.
//!   `02F3FC7E` maps the result to AL; failure reaches the stock assertion
//!   at `02F3FCAE`.
//!
//! The shared factory cut at `02F3FC79` (attach_ps5_row188_189) hands this
//! decoder its live `RDX` closure, `RCX` thunk and the builder's `RBP`. Every
//! pointer of the closure is checked against the exact frame slot, so a
//! caller only reaches a native owner with the stock argument contract.
//! The wrapper `0394FF90` (30 static callers) always forces `kind = 1`,
//! `flags |= 8`, tag `0x2D`, alt `0`.

use anyhow::{Result, ensure};

const SHIFT: usize = 0x10000;
/// Closure thunk calling `025D58D0` (flags bit 7 set).
pub(crate) static GRID_THUNK_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("BankRingLaneClosure_CreateGridRoot"));
/// Closure thunk calling `014C9990` (flags bit 7 clear).
pub(crate) static CHILD_THUNK_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AdaptRetailRootChildCountAndStride"));

/// Which stock lane constructor the closure selects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LaneConstructor {
    /// `053260E0 -> 025D58D0` (typed grid root, served by `startup_prim_grid_roots`
    /// through the admitted closure return `0532612E`).
    Grid,
    /// `05326140 -> 014C9990` (structured child, view cut owned by `startup_prim_misc`).
    Child,
}

/// One decoded `02F3FB60` request (the arguments every lane receives).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BankRingRequest {
    pub(crate) shell: usize,
    pub(crate) mode: u32,
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) kind: u8,
    pub(crate) source: usize,
    pub(crate) flags: u32,
    /// The constant `[rbp-49] = 1` passed as the lane constructor's mode.
    pub(crate) lane_mode: u8,
    pub(crate) tag: u8,
    pub(crate) alt_tag: u8,
    pub(crate) constructor: LaneConstructor,
}

impl BankRingRequest {
    /// `08541E80`: three lanes when `mode & 2`, else two.
    pub(crate) fn lanes(&self) -> usize {
        if self.mode & 2 != 0 { 3 } else { 2 }
    }

    /// The `0394FF90` wrapper shape: kind 1, flags `|8`, tag `0x2D`, alt 0,
    /// lane mode 1. `flags` is the wrapper's `R9D | 8`.
    pub(crate) fn is_wrapper_shape(&self) -> bool {
        self.kind == 1 && self.flags & 8 != 0 && self.tag == 0x2d && self.alt_tag == 0 && self.lane_mode == 1
    }

    /// Lane inputs as the `025D58D0` contract decodes them (grid-root owner).
    #[allow(dead_code)]
    pub(crate) fn grid_inputs(&self) -> crate::startup_prim_grid_roots::Inputs {
        crate::startup_prim_grid_roots::Inputs {
            count: self.count,
            stride: self.stride,
            kind: u32::from(self.kind),
            source: self.source,
            flags: self.flags,
            mode: u32::from(self.lane_mode),
            tag: self.tag,
            alt_tag: self.alt_tag,
            prior: 0,
        }
    }
}

unsafe fn word<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// Decode and verify the closure at the `02F3FC79` cut.
///
/// # Safety
/// `frame` is `02F3FB60`'s live RBP, `closure` its `[rbp-90]` record (RDX at
/// the cut) and `thunk` the RCX at the cut. All are read only after the
/// pointer identities are checked against `frame`.
pub(crate) unsafe fn decode(
    image: usize,
    frame: usize,
    shell: usize,
    mode: u32,
    closure: usize,
    thunk: usize,
) -> Result<BankRingRequest> {
    ensure!(image != 0 && frame != 0 && closure != 0, "bank ring cut without frame or closure");
    ensure!(closure == frame.wrapping_sub(0x90), "bank ring closure is not the builder's [rbp-90] record");
    let slot = |index: usize| unsafe { word::<usize>(closure + index * 8) };
    let expected = [
        frame - 0x34,
        frame - 0x38,
        frame - 0x39,
        frame - 0x48,
        frame + 0x10,
        frame - 0x49,
        frame + 0x18,
        frame + 0x20,
    ];
    ensure!(
        (0..8).all(|index| slot(index) == expected[index]),
        "bank ring closure fields do not point at the 02F3FB60 spill slots"
    );
    let flags = unsafe { word::<u32>(frame + 0x10) };
    let constructor = if thunk == image + SHIFT + (*GRID_THUNK_ELF) {
        LaneConstructor::Grid
    } else if thunk == image + SHIFT + (*CHILD_THUNK_ELF) {
        LaneConstructor::Child
    } else {
        anyhow::bail!("bank ring closure thunk {thunk:#x} is neither 053260E0 nor 05326140");
    };
    ensure!(
        (flags & 0x80 != 0) == (constructor == LaneConstructor::Grid),
        "bank ring flags {flags:#x} disagree with the selected lane constructor"
    );
    Ok(BankRingRequest {
        shell,
        mode,
        count: unsafe { word::<u32>(frame - 0x34) },
        stride: unsafe { word::<u32>(frame - 0x38) },
        kind: unsafe { word::<u8>(frame - 0x39) },
        source: unsafe { word::<usize>(frame - 0x48) },
        flags,
        lane_mode: unsafe { word::<u8>(frame - 0x49) },
        tag: unsafe { word::<u8>(frame + 0x18) },
        alt_tag: unsafe { word::<u8>(frame + 0x20) },
        constructor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_wrapper_frame() {
        // Fake 02F3FB60 frame: 0x100 bytes below RBP, 0x28 above.
        let mut stack = vec![0u8; 0x200];
        let base = stack.as_mut_ptr() as usize;
        let frame = base + 0x180;
        let image = 0x4000_0000usize;
        unsafe {
            ((frame - 0x34) as *mut u32).write_unaligned(0x200);
            ((frame - 0x38) as *mut u32).write_unaligned(0x58c);
            ((frame - 0x39) as *mut u8).write(1);
            ((frame - 0x48) as *mut usize).write_unaligned(0);
            ((frame - 0x49) as *mut u8).write(1);
            ((frame + 0x10) as *mut u32).write_unaligned(8);
            ((frame + 0x18) as *mut u8).write(0x2d);
            ((frame + 0x20) as *mut u8).write(0);
            let closure = frame - 0x90;
            let slots = [
                frame - 0x34, frame - 0x38, frame - 0x39, frame - 0x48,
                frame + 0x10, frame - 0x49, frame + 0x18, frame + 0x20,
            ];
            for (index, value) in slots.iter().enumerate() {
                ((closure + index * 8) as *mut usize).write_unaligned(*value);
            }
            let request = decode(image, frame, 0x1234, 2, closure, image + SHIFT + (*CHILD_THUNK_ELF)).unwrap();
            assert_eq!((request.count, request.stride, request.flags), (0x200, 0x58c, 8));
            assert!(request.is_wrapper_shape());
            assert_eq!(request.lanes(), 3);
            assert_eq!(request.constructor, LaneConstructor::Child);
            // The grid thunk with bit 7 clear is a contract violation.
            assert!(decode(image, frame, 0x1234, 2, closure, image + SHIFT + (*GRID_THUNK_ELF)).is_err());
            // A record not at [rbp-90] is refused.
            assert!(decode(image, frame, 0x1234, 2, closure + 8, image + SHIFT + (*CHILD_THUNK_ELF)).is_err());
        }
        drop(stack);
    }

    /// Engine startup slot table, ELF `05C5B5A7 call 02F3FB60`: RDI = shell
    /// (cell `0B10CAD8`), ESI = 3, EDX = R14D = 600 << 9, ECX = 1, R8D = 1,
    /// R9 = `[rbp-50]` source record; pushes 8 (flags), 0xFF (tag), 0x3E (alt).
    #[test]
    fn decodes_the_startup_slot_table_frame() {
        let mut stack = vec![0u8; 0x200];
        let base = stack.as_mut_ptr() as usize;
        let frame = base + 0x180;
        let image = 0x4000_0000usize;
        let source_record = 0x7000_1000usize;
        unsafe {
            ((frame - 0x34) as *mut u32).write_unaligned(0x4b000);
            ((frame - 0x38) as *mut u32).write_unaligned(1);
            ((frame - 0x39) as *mut u8).write(1);
            ((frame - 0x48) as *mut usize).write_unaligned(source_record);
            ((frame - 0x49) as *mut u8).write(1);
            ((frame + 0x10) as *mut u32).write_unaligned(8);
            ((frame + 0x18) as *mut u8).write(0xff);
            ((frame + 0x20) as *mut u8).write(0x3e);
            let closure = frame - 0x90;
            let slots = [
                frame - 0x34, frame - 0x38, frame - 0x39, frame - 0x48,
                frame + 0x10, frame - 0x49, frame + 0x18, frame + 0x20,
            ];
            for (index, value) in slots.iter().enumerate() {
                ((closure + index * 8) as *mut usize).write_unaligned(*value);
            }
            let shell = 0x7000_2000usize;
            let request = decode(image, frame, shell, 3, closure, image + SHIFT + (*CHILD_THUNK_ELF)).unwrap();
            assert_eq!(
                request,
                BankRingRequest {
                    shell,
                    mode: 3,
                    count: 600 << 9,
                    stride: 1,
                    kind: 1,
                    source: source_record,
                    flags: 8,
                    lane_mode: 1,
                    tag: 0xff,
                    alt_tag: 0x3e,
                    constructor: LaneConstructor::Child,
                }
            );
            // Mode 3 has bit 1: three lanes (shell+0/8/10), one per rotation slot.
            assert_eq!(request.lanes(), 3);
            // Not the 0394FF90 wrapper (tag 0x2D, alt 0): the 02F3FC79 cut keys on that
            // wrapper's return and replays stock for this caller.
            assert!(!request.is_wrapper_shape());
            // Flags bit 7 clear: the grid-root closure 053260E0 would be a contract violation.
            assert!(decode(image, frame, shell, 3, closure, image + SHIFT + (*GRID_THUNK_ELF)).is_err());
        }
        drop(stack);
    }
}
