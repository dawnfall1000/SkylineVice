//! Native owner of the acceleration-bucket pointer slot popped at `0148C511` (ELF VA; PE RVA = VA + 0x10000).
//!
//! Static evidence only (original ELF in a private IDA copy, r54-p11; nothing observed live yet).
//!
//! # Stock contract
//!
//! `0148C4D0 CreateRetailPointerSlotAuxRecord(RDI = backing)` has exactly one direct caller,
//! `014A2C8E` inside `014A2AA0 ProvisionAccelerationBucketStorage`. It builds a stock 0x20-byte aux
//! record on the CPU heap (`[+0] = RetailTextureSampledAuxiliaryVtable 0A398DE0`, `[+0x10] = 0x2C4`,
//! `[+0x12] = -1`, `[+0x16] = -1`, R14 = aux, RBX = backing, R15 = 0) and then does
//!
//! ```text
//! 0148C511  call PopLegacyDescriptorPoolSlot   ; 0011FFF0, pool 0E3BEC80 (never initialised on PC:
//!                                              ;   INT 41 at 00120072)
//! 0148C516  mov  [r14+18h], rax                ; aux slot
//! 0148C51A  mov  [rax], rbx                    ; slot[0] = backing pointer
//! 0148C51D  mov  [rax+8], r15                  ; slot[1] = 0
//! ```
//!
//! The slot therefore never carries V# words. It is a 16-byte engine cell `{backing pointer, 0}`:
//! the backing is the 256-aligned allocation returned by `02C22B80` (the `E7911C0` allocator, which
//! succeeds on PC), sized by `01375AE0 -> 013666F0 / 01365FF0`. Only the pop is console state (the
//! legacy descriptor pool). The stock stores after it are plain CPU stores of engine meaning.
//!
//! # The cut
//!
//! One thunk on the single call at `0148C511` (no per-caller arm; every route to the constructor
//! goes through it). Admitted aux records get a 16-byte host cell from a registry keyed by the
//! aux (engine object identity); the stock stores at `0148C516..0148C51D` then fill it exactly as
//! on console. Anything else replays the stock call (so an unrecognised caller keeps the original
//! empty-pool INT 41 instead of a silent fake).
//!
//! The cell is not a legacy pool slot. Pool release paths range-check a slot against
//! `AgcAggregateDescriptorTableBase` (`00C891E0`, `01BCBB7E`); that this aux class never reaches
//! them is NOT verified (inference: aux vtable slot 0, `08516AE0`, only swaps the vptr per r51-s8).
//! The registry never frees, and the lane count at `owner+0x10C` bounds the cells needed.
//!
//! # What this does not do
//!
//! It does not make a Vulkan acceleration structure. The lane records written next
//! (`014A2CA9`: `[owner+0x18] + 0x68*lane`) and the BLAS/TLAS builders that read them
//! (`BuildRetailBlasConfigurationAndCompaction 01366FC0`, `UpdateRetailRtSceneInstances 063F6350`,
//! `RegisterRetailRtGeometrySet 064060F0`) are ray-tracing paths. They are reached only when the
//! application ray-tracing knob (`C167119 | C16711A`, written only by `041BC090` from app settings
//! `+0x548`; constructor default 0) is nonzero, which on a base console is off. Those consumers
//! are the remaining cut and stay with the native ray-tracing work.

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// ELF VA of `RetailTextureSampledAuxiliaryVtable`.
static AUX_VTABLE_VA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable"));
const PE_SHIFT: usize = 0x1_0000;
/// Aux `+0x10` kind word written by `0148C4FB`.
const AUX_KIND: u16 = 0x2C4;
/// Lane records are `[owner+0x268]` entries; a title bank has a handful of lanes.
const CELLS: usize = 256;

#[repr(C, align(16))]
struct Cell(UnsafeCell<[u64; 2]>);

// The guest owns the content of a handed-out cell; the registry only hands each cell out once.
unsafe impl Sync for Cell {}

struct Slab {
    cells: Box<[Cell]>,
    next: AtomicUsize,
    owners: Mutex<HashMap<usize, usize>>,
}

static SLAB: OnceLock<Slab> = OnceLock::new();

fn slab() -> &'static Slab {
    SLAB.get_or_init(|| Slab {
        cells: (0..CELLS).map(|_| Cell(UnsafeCell::new([0; 2]))).collect(),
        next: AtomicUsize::new(0),
        owners: Mutex::new(HashMap::new()),
    })
}

/// Pure admission of an aux record: vptr, kind and a nonzero backing pointer.
fn admitted(vptr: usize, kind: u16, image: usize, backing: usize) -> bool {
    vptr == image + (*AUX_VTABLE_VA) + PE_SHIFT && kind == AUX_KIND && backing != 0
}

/// Hand out the cell for `aux`; the same aux always gets the same cell. `None` when exhausted.
fn lease(aux: usize) -> Option<*mut u64> {
    let slab = slab();
    let mut owners = slab.owners.lock().ok()?;
    if let Some(&index) = owners.get(&aux) {
        return Some(slab.cells[index].0.get().cast());
    }
    let index = slab.next.fetch_add(1, Ordering::Relaxed);
    if index >= CELLS {
        slab.next.store(CELLS, Ordering::Relaxed);
        return None;
    }
    owners.insert(aux, index);
    let cell: *mut u64 = slab.cells[index].0.get().cast();
    // SAFETY: the cell is owned by this slab and not yet visible to the guest.
    unsafe {
        cell.write(0);
        cell.add(1).write(0);
    }
    Some(cell)
}

/// Number of cells handed out so far (witness and tests).
pub(crate) fn leased() -> usize {
    SLAB.get().map_or(0, |slab| slab.owners.lock().map_or(0, |owners| owners.len()))
}

/// Entry cut at `0148C511` (`R14 = aux`, `RBX = backing`). Returns the slot pointer the stock
/// `call PopLegacyDescriptorPoolSlot` would have returned, or 0 to replay the stock call.
///
/// # Safety
/// Called only from the checked thunk with the stock live-ins; `aux` is the stock heap record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_accel_pointer_slot(
    image: usize,
    aux: usize,
    backing: usize,
) -> usize {
    let run = || -> usize {
        if aux == 0 {
            return 0;
        }
        // SAFETY: the stock constructor has just written these fields into a live heap record.
        let (vptr, kind) = unsafe {
            (
                (aux as *const usize).read_unaligned(),
                ((aux + 0x10) as *const u16).read_unaligned(),
            )
        };
        if !admitted(vptr, kind, image, backing) {
            eprintln!(
                "SkylineVice accel pointer slot: aux {aux:#x} not admitted (vptr {vptr:#x}, kind {kind:#x}); stock pop"
            );
            return 0;
        }
        let Some(cell) = lease(aux) else {
            eprintln!("SkylineVice accel pointer slot: host cells exhausted; stock pop");
            return 0;
        };
        crate::startup_witness_trace::emit(
            "p11",
            sv_core::sym!("PublishRetailAccelerationPointerAuxSlot") as u32,
            "accel_pointer_slot",
            format_args!("aux={aux:#x} backing={backing:#x} cell={:#x} leased={}", cell as usize, leased()),
        );
        cell as usize
    };
    match std::panic::catch_unwind(run) {
        Ok(slot) => slot,
        Err(_) => {
            eprintln!("SkylineVice accel pointer slot panicked; stock pop");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admission_is_vptr_kind_and_backing() {
        let image = 0x1000_0000usize;
        let vptr = image + (*AUX_VTABLE_VA) + PE_SHIFT;
        assert!(admitted(vptr, 0x2C4, image, 0x20_0000));
        assert!(!admitted(vptr, 0x2C4, image, 0));
        assert!(!admitted(vptr, 0x2C3, image, 0x20_0000));
        assert!(!admitted(vptr + 8, 0x2C4, image, 0x20_0000));
    }

    #[test]
    fn same_aux_same_cell_and_cells_are_zeroed() {
        let a = lease(0xA000).unwrap();
        let b = lease(0xB000).unwrap();
        assert_ne!(a, b);
        assert_eq!(lease(0xA000).unwrap(), a);
        unsafe {
            a.write(0x1234);
        }
        // A repeated lease must not clear what the stock stores wrote.
        assert_eq!(unsafe { lease(0xA000).unwrap().read() }, 0x1234);
        assert_eq!(a as usize % 16, 0);
    }
}
