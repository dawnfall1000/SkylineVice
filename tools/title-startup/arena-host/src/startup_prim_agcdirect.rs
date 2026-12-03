//! Engine-side frontiers for the regular frame's CPU wrapper and flip pacing.

use crate::startup_worker_context::WORKER_CONTEXT;
use anyhow::{Result, ensure};

/// True replays stock; false traps before any unported cleanup/callback.
/// Do not require regular admission here: losing admission must not allow
/// legacy cleanup while the renderer still owns an active Vulkan recording.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_agcdirect_wrapper(_image: *const u8) -> bool {
    WORKER_CONTEXT.with(|context| {
        context.try_borrow().is_ok_and(|context| {
            !context
                .first_frame
                .as_ref()
                .is_some_and(|frame| frame.commands.active().is_some())
        })
    })
}

// Scheduler cleanup roots read by the retail wrapper at ELF 01A1E57A/01A1E586
// (PE RVA = ELF VA + 0x10000). Both are CPU engine scheduler objects; the
// stock cleanup `01A1E5E0` dereferences `[root + 0x5C]` before any null test.
const CLEANUP_CELL_FIRST: usize = 0x0af9_d9f0; // ELF AF8D9F0
const CLEANUP_CELL_SECOND: usize = 0x0af9_d9f8; // ELF AF8D9F8 (RetailFrameSchedulerCleanupRoot)
/// Vtables of the two statically proven classes (ELF A3E60E0 / A3E64A0).
/// A3E60E0 slots +0x118/+0xD0 are `lea rax,[rdi+9E88h]`/`[rdi+9DD0h]` leaves.
/// A3E64A0 +0x118 returns the static null-object `E7C1AA0` and +0xD0 returns 0.
const CLEANUP_KNOWN_VTABLES: [usize; 2] = [0x0a3f_60e0, 0x0a3f_64a0];

static CLEANUP_LIVE_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static CLEANUP_LAST_VTABLES: [std::sync::atomic::AtomicUsize; 2] = [
    std::sync::atomic::AtomicUsize::new(0),
    std::sync::atomic::AtomicUsize::new(0),
];

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(super) enum CleanupRoot {
    /// Stock would fault at `[0 + 0x5C]`; stop at the focused trap instead.
    NullWhileLive,
    /// Not a plausible engine pointer.
    Invalid,
    /// Live scheduler object. `known` says whether its vtable is one of the
    /// two statically resolved classes; unknown ones replay stock but are logged.
    Live { vtable: usize, known: bool },
}

/// `first` selects the AF8D9F0 call (01A1E581); otherwise AF8D9F8 (01A1E58D).
/// Pure so it is testable without a title image.
pub(super) fn classify_cleanup_root(root: usize, image_base: usize, vtable_of: impl Fn(usize) -> usize) -> CleanupRoot {
    if root == 0 {
        return CleanupRoot::NullWhileLive;
    }
    if root < 0x10000 || root & 7 != 0 {
        return CleanupRoot::Invalid;
    }
    let vtable = vtable_of(root);
    let known = CLEANUP_KNOWN_VTABLES.iter().any(|rva| image_base.wrapping_add(*rva) == vtable);
    CleanupRoot::Live { vtable, known }
}

/// Entry hook for the two stock cleanup loads. `which` is 0 for
/// `01A1E57A` (AF8D9F0 -> call 01A1E581) and 1 for `01A1E586` (AF8D9F8 ->
/// call 01A1E58D). True replays stock `01A1E5E0`, which is CPU-only: it
/// reaches no AGC/VideoOut/Ampr import and its retirement is frame-count
/// deferred. A null root is *not* a no-op in stock (it faults), so it traps
/// here with a diagnostic instead.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_agcdirect_cleanup(image: *const u8, which: u32) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if image.is_null() || which > 1 {
        return false;
    }
    let cell = |rva: usize| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    let root = cell(if which == 0 { CLEANUP_CELL_FIRST } else { CLEANUP_CELL_SECOND });
    let base = image as usize;
    let class = classify_cleanup_root(root, base, |p| unsafe { (p as *const usize).read() });
    match class {
        CleanupRoot::Live { vtable, known } => {
            CLEANUP_LIVE_CALLS.fetch_add(1, Relaxed);
            let previous = CLEANUP_LAST_VTABLES[which as usize].swap(vtable, Relaxed);
            if previous != vtable {
                eprintln!(
                    "[arena] scheduler cleanup root {which}: object {root:#x} vptr {vtable:#x} (rva {:#x}, {})",
                    vtable.wrapping_sub(base),
                    if known { "statically resolved class" } else { "UNRESOLVED class, stock replay" }
                );
            }
            true
        }
        other => {
            eprintln!("[arena] scheduler cleanup root {which} {other:?}: stock would fault; trapping");
            false
        }
    }
}

/// Decoded engine rates, not VideoOut's rate-minus-one argument.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(super) enum RegularPacing {
    Unchanged,
    Arm30Hz,
}

impl RegularPacing {
    pub(super) unsafe fn read(image: *mut u8) -> Result<Self> {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        ensure!(
            word(0x0e3c_e220) == 33_333 && byte(0x0e3c_e228) != 2,
            "unverified regular output pacing period/mode"
        );
        let request = byte(0x0e7c_bb08);
        ensure!(
            matches!(request, 2 | 0xff),
            "unverified regular output pacing request {request}"
        );
        // 0852222F/0852224E compare the request *before* translating FF;
        // the pinned 33333 us arm computes trunc(1e6f/33333) == 30.
        Ok(
            if u32::from(request) == word(0x0e3c_f2d4) && word(0x0e3c_f2d8) == 30 {
                Self::Unchanged
            } else {
                Self::Arm30Hz
            },
        )
    }

    /// Run only after native present returns an accepted receipt. On a host
    /// pacing error do not publish the two fields from stock's success arm.
    pub(super) unsafe fn after_present(
        self,
        image: *mut u8,
        set_pacing: impl FnOnce(u32, u32, u32) -> Result<()>,
    ) -> Result<()> {
        if self == Self::Unchanged {
            return Ok(());
        }
        unsafe {
            image
                .add(0x0e7c_ba8c)
                .cast::<u64>()
                .write_unaligned(0x1_0000_003c);
            image.add(0x0e7c_bb08).write(2);
            image.add(0x0e3c_f2d8).cast::<u32>().write_unaligned(30);
            image.add(0x0e3c_f1ac).cast::<u32>().write_unaligned(33_333);
            image.add(0x0e3c_f1a8).write(0);
        }
        set_pacing(2, 33_333, 60)?;
        unsafe {
            image.add(0x0e3c_f2d4).cast::<u32>().write_unaligned(2);
            image.add(0x0e3c_f2d0).cast::<u32>().write_unaligned(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_roots_null_invalid_live() {
        let base = 0x1_4000_0000usize;
        let vt = |p: usize| if p == 0x20008 { base + 0x0a3f_60e0 } else { 0x1234 };
        assert_eq!(classify_cleanup_root(0, base, vt), CleanupRoot::NullWhileLive);
        assert_eq!(classify_cleanup_root(0x20, base, vt), CleanupRoot::Invalid);
        assert_eq!(classify_cleanup_root(0x10003, base, vt), CleanupRoot::Invalid);
        assert_eq!(
            classify_cleanup_root(0x20008, base, vt),
            CleanupRoot::Live { vtable: base + 0x0a3f_60e0, known: true }
        );
        assert_eq!(
            classify_cleanup_root(0x30000, base, vt),
            CleanupRoot::Live { vtable: 0x1234, known: false }
        );
    }

    #[test]
    fn cleanup_export_reads_both_cells() {
        // Image large enough for the cells; objects live in the same buffer.
        let mut guest = vec![0u64; 0x0afa_0000 / 8];
        let image = guest.as_mut_ptr().cast::<u8>();
        let base = image as usize;
        let obj = guest.as_mut_ptr() as usize + 0x1000; // 8-aligned inside buffer
        unsafe {
            (obj as *mut usize).write(base + 0x0a3f_64a0);
            image.add(CLEANUP_CELL_SECOND).cast::<usize>().write_unaligned(obj);
        }
        // F0 null while F8 live: stock would fault, so trap.
        assert!(!skylinevice_guard_agcdirect_cleanup(image, 0));
        assert!(skylinevice_guard_agcdirect_cleanup(image, 1));
        unsafe { image.add(CLEANUP_CELL_FIRST).cast::<usize>().write_unaligned(obj) };
        assert!(skylinevice_guard_agcdirect_cleanup(image, 0));
        assert!(!skylinevice_guard_agcdirect_cleanup(image, 2));
    }

    #[test]
    fn arm_stock_order_and_steady_noop() {
        let mut guest = vec![0u8; 0x0e7c_bb09];
        let image = guest.as_mut_ptr();
        let word = |rva: usize| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let put =
            |rva: usize, value| unsafe { image.add(rva).cast::<u32>().write_unaligned(value) };
        unsafe {
            put(0x0e3c_e220, 33_333);
            put(0x0e3c_f2d4, 17);
            image.add(0x0e7c_bb08).write(0xff);
            assert_eq!(RegularPacing::read(image).unwrap(), RegularPacing::Arm30Hz);
            assert!(
                RegularPacing::Arm30Hz
                    .after_present(image, |rate, us, hz| {
                        assert_eq!((rate, us, hz), (2, 33_333, 60));
                        assert_eq!(word(0x0e3c_f2d4), 17);
                        assert_eq!(word(0x0e3c_f2d8), 30);
                        assert_eq!(word(0x0e3c_f1ac), 33_333);
                        anyhow::bail!("synthetic pacing failure");
                    })
                    .is_err()
            );
            assert_eq!(word(0x0e3c_f2d4), 17);
            assert_eq!(word(0x0e3c_f2d0), 0);
            RegularPacing::Arm30Hz
                .after_present(image, |_, _, _| Ok(()))
                .unwrap();
            assert_eq!(word(0x0e3c_f2d4), 2);
            assert_eq!(word(0x0e3c_f2d0), 1);
            assert_eq!(
                RegularPacing::read(image).unwrap(),
                RegularPacing::Unchanged
            );
            RegularPacing::Unchanged
                .after_present(image, |_, _, _| panic!("steady reset"))
                .unwrap();
            image.add(0x0e3c_e228).write(2);
            assert!(RegularPacing::read(image).is_err());
        }
    }
}
