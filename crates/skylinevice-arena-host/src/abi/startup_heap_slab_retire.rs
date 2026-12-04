//! Export facade for the engine heap slab destructor.

/// # Safety
/// The verified retail destructor passes its exclusive, writable receiver
/// and mapped PE base. Its callers must have quiesced the slab consumers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_engine_heap_slabs(
    image: usize,
    receiver: *mut usize,
) -> u32 {
    // SAFETY: the callee checks receiver identity before accessing the object.
    unsafe { sv_core::startup_heap_slab::retire::retire_engine_heap_slabs(image, receiver) }
}
