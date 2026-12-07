//! The title's recursive frame-ring lock pair inside the pinned PE image.
use sv_core::startup_title_memory::TitleLockOperation;

/// Returns `(lock, unlock, ring_lock_cell)` for the title image.
///
/// # Safety
/// `image` is the base of the pinned PE image.
pub unsafe fn frame_ring_lock(image: *mut u8) -> (TitleLockOperation, TitleLockOperation, *mut u8) {
    // The pinned PE has the original recursive lock and unlock at these RVAs.
    unsafe {
        (
            std::mem::transmute::<*mut u8, TitleLockOperation>(image.add(0x11050)),
            std::mem::transmute::<*mut u8, TitleLockOperation>(image.add(0x11000)),
            image.add((sv_core::sym!("FrameRingLockFrameRingLockImageOperand1") + 0x10000)),
        )
    }
}
