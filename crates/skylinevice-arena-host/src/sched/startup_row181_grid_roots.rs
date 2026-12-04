//! Row 181 terrain grid ring (`0C36BA50` shell): native root records and the CPU readback gate.
//!
//! Static evidence (r51-s1, ELF VAs; PE = VA + 0x10000; target/handoff-r51-s1.md):
//! * `0643DB2D call 025D3360(shell, 2, 0x200, 4, 2, &{0C36BA68, 0x800, 0}; 2, 0x2D, 0, 0)` builds the same 0x78-byte
//!   ring shell as the C08 triple (`startup_row180_c08_triple.rs`): roots `+0/+8/+10h` (`025D58D0` typed-grid
//!   records, options `0x88`, flags `0x1692`), ring stamps `+40h..`, read cursor `+4Ch`, write cursor `+50h`,
//!   flags `+54h = 2` (three slots), views `+58h..`. Only count/stride differ (0x200 x 4 = 0x800 bytes).
//! * The native grid owner (`startup_row181_rest.rs`) skips the three console roots and the views.
//! * Per frame, `0354AE19` (native ComputeFeedbackList, `startup_row181_terrain_feedback.rs`) writes the slot at the
//!   write cursor; `0354B085 call 0133CA50` locks the slot stamped at least two serials earlier and `0133D230`
//!   returns `[root+18h]`; `0354B08E` reads `[[shell]+8]`/`[[shell]+0Ch]`; `0354B0BE` copies 0x800 bytes into the CPU
//!   grid `0C36BA68`, consumed by `06445EB0` at `0354B0D2`. Teardown `0643E86E call 053B9DD0` destroys the roots
//!   through their vtable (`00C95770`), exactly as for the C08 records.
//!
//! Native service: when the grid's alias arm admits, publish one engine-allocated record per slot (layout shared
//! with the C08 owner, `root_record`) whose `+18h` is the persistent coherent host mapping of that slot's native
//! buffer. The stock lock, size read, memcpy and destroy then run unchanged. No console pool slot, descriptor or
//! registry id is created (id 0: the `0023F890` bookkeeping guard skips). The readback gate maps the stock lock
//! result back to "not ready" while the selected slot's native writer is still retained by an unretired recording.
use crate::startup_row180_c08_triple::{
    ALLOC_ENTRY, AUX_VTABLE_ELF, ELF_TO_PE, FREE_SIZED, ROOT_RECORD, ROOT_VTABLE_ELF, root_record,
};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) const SLOTS: usize = 3;
pub(crate) const GRID_COUNT: u32 = 0x200;
pub(crate) const GRID_STRIDE: u16 = 4;
const RECORD_ALIGN: usize = 8;
const SH_FLAGS: usize = 0x54;
const SHELL_FLAGS: u32 = 2;

/// Engine record of one native grid slot: the C08 typed-grid layout with the grid's count/stride.
pub(crate) fn grid_record(rec: usize, image: usize, host: usize) -> [u8; ROOT_RECORD] {
    let mut r = root_record(
        rec,
        image + ELF_TO_PE + ROOT_VTABLE_ELF,
        image + ELF_TO_PE + AUX_VTABLE_ELF,
        host,
    );
    r[8..12].copy_from_slice(&GRID_COUNT.to_le_bytes());
    r[0xc..0xe].copy_from_slice(&GRID_STRIDE.to_le_bytes());
    r
}

unsafe fn alloc(image: usize) -> usize {
    // SAFETY: the pinned retail allocator `005D0100(size, align)` used by `025D58D0` for the root record.
    let f: unsafe extern "sysv64" fn(usize, usize) -> usize =
        unsafe { std::mem::transmute(image + ELF_TO_PE + ALLOC_ENTRY as usize) };
    unsafe { f(ROOT_RECORD, RECORD_ALIGN) }
}

unsafe fn free(image: usize, rec: usize) {
    // SAFETY: the pinned sized free `003A4CA0(ptr, size)` of the same allocator.
    let f: unsafe extern "sysv64" fn(usize, usize) =
        unsafe { std::mem::transmute(image + ELF_TO_PE + FREE_SIZED as usize) };
    unsafe { f(rec, ROOT_RECORD) }
}

/// Publish the three records into `[shell+8*i]`. Called by the grid owner on its admitted alias arm, after it
/// verified the cold shell (roots and views null). Returns the records (owned by the shell from here on: the
/// stock teardown destroys them).
/// # Safety
/// `image` is the live PE base, `shell` the just-built grid shell, `hosts` the persistent coherent mappings
/// (0x800 bytes each) of buffers that outlive the shell's roots.
pub(crate) unsafe fn publish_roots(image: usize, shell: usize, hosts: [usize; SLOTS]) -> Result<[usize; SLOTS]> {
    let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
    ensure!(
        unsafe { ((shell + SH_FLAGS) as *const u32).read_unaligned() } == SHELL_FLAGS,
        "terrain grid ring is not the three-slot shell"
    );
    ensure!(
        (0..SLOTS).all(|i| word(shell + 8 * i) == 0),
        "terrain grid shell already holds roots"
    );
    ensure!(
        hosts.iter().all(|&h| h != 0 && h % 16 == 0),
        "terrain grid slots have no host mapping"
    );
    let mut records = [0usize; SLOTS];
    for i in 0..SLOTS {
        let rec = unsafe { alloc(image) };
        if rec == 0 || rec % RECORD_ALIGN != 0 {
            for &r in records.iter().filter(|&&r| r != 0) {
                unsafe { free(image, r) };
            }
            anyhow::bail!("terrain grid root record allocation failed (slot {i})");
        }
        let bytes = grid_record(rec, image, hosts[i]);
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), rec as *mut u8, ROOT_RECORD) };
        records[i] = rec;
    }
    for (i, &rec) in records.iter().enumerate() {
        unsafe { ((shell + 8 * i) as *mut usize).write_unaligned(rec) };
    }
    Ok(records)
}

/// Snapshot of the native ring for the readback gate (see `startup_row181_rest::grid_ring`).
pub(crate) struct GridRing {
    pub(crate) shell: usize,
    pub(crate) hosts: [usize; SLOTS],
    pub(crate) records: Option<[usize; SLOTS]>,
    /// The slot's native buffer is still retained by an unretired recording (its GPU writer).
    pub(crate) busy: [bool; SLOTS],
}

fn report(site: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("[arena] row 181 terrain grid readback {site}: {error:#}");
            2
        }
    }
}

/// Pre-lock gate at `0354B085`. 0 = no native grid (stock roots), 1 = native ring with its records live in the
/// shell (run the stock lock), 2 = native ring without records (the stock lock would fault at `0133D256`).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_grid_readback(image: usize, shell: usize) -> u32 {
    report("lock", || {
        let Some(ring) = crate::startup_row181_rest::grid_ring(image)? else {
            return Ok(0);
        };
        ensure!(ring.shell == shell, "terrain grid live shell changed");
        let records = ring
            .records
            .context("native terrain grid ring has no root records (alias arm not admitted)")?;
        for (i, &rec) in records.iter().enumerate() {
            let live = unsafe { ((shell + 8 * i) as *const usize).read_unaligned() };
            ensure!(live == rec, "terrain grid root {i} is not the native record");
        }
        Ok(1)
    })
}

static NOT_READY: AtomicU64 = AtomicU64::new(0);

/// Post-lock gate. Returns the stock lock result (`locked & 0xff`), or 0 ("slot not ready", the stock failure
/// result whose ring-cursor store `0133CC7B` is identical) while the selected slot's native writer is unretired.
/// # Safety
/// Called only from the `0354B085` thunk with the stock out-pointer value `[rbp-760h]`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_grid_readback_locked(
    image: usize,
    shell: usize,
    host: usize,
    locked: u32,
) -> u32 {
    report("result", || {
        let locked = locked & 0xff != 0;
        let Some(ring) = crate::startup_row181_rest::grid_ring(image)? else {
            return Ok(u32::from(locked));
        };
        if !locked {
            return Ok(0);
        }
        ensure!(ring.shell == shell, "terrain grid live shell changed");
        let records = ring.records.context("terrain grid records vanished during the lock")?;
        let slot = ring
            .hosts
            .iter()
            .position(|&h| h == host)
            .context("terrain grid lock returned a pointer outside the native ring")?;
        let live = unsafe { ((shell + 8 * slot) as *const usize).read_unaligned() };
        ensure!(live == records[slot], "terrain grid root {slot} changed during the lock");
        if ring.busy[slot] {
            let n = NOT_READY.fetch_add(1, Ordering::Relaxed);
            if n == 0 || n.is_power_of_two() {
                eprintln!(
                    "[arena] row 181 terrain grid readback: slot {slot} writer not retired; kept the previous CPU grid ({} times)",
                    n + 1
                );
            }
            return Ok(0);
        }
        Ok(1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_record_keeps_the_c08_layout_with_grid_geometry() {
        let rec = 0x5000_0000usize;
        let r = grid_record(rec, 0x1000_0000, 0x7000_0000);
        assert_eq!(u32::from_le_bytes(r[8..12].try_into().unwrap()), 0x200);
        assert_eq!(u16::from_le_bytes(r[0xc..0xe].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(r[0x10..0x12].try_into().unwrap()) & 0x1f80, 0x1680);
        assert_eq!(u16::from_le_bytes(r[0x12..0x14].try_into().unwrap()), 0);
        assert_eq!(u64::from_le_bytes(r[0x18..0x20].try_into().unwrap()), 0x7000_0000);
        assert_eq!(u64::from_le_bytes(r[0x28..0x30].try_into().unwrap()) as usize, rec + 0x40);
    }
}
