//! Checked reads of title (guest) memory through the Win32 process-memory API.
use anyhow::{Context, Result, ensure};
use std::sync::atomic::Ordering;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

/// Copies `output.len()` bytes of title memory at `address` into `output`.
/// Returns `false` when any byte of the span is unreadable; the OS validates the source, so no
/// Rust reference to the foreign span is formed. Callers attach their own error context.
pub fn copy_title_span(address: usize, output: &mut [u8]) -> bool {
    let mut read = 0;
    // SAFETY: ReadProcessMemory checks readability of the source; `output` is writable for its length.
    let success = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    success != 0 && read == output.len()
}

pub fn read_title_memory(address: *const u8, output: &mut [u8]) -> Result<()> {
    ensure!(
        copy_title_span(address as usize, output),
        "unreadable title span at {address:p}"
    );
    Ok(())
}

pub unsafe fn title_path(pointer: *const u8, capacity: usize) -> Result<String> {
    let end = (0..capacity)
        .find(|&index| unsafe { pointer.add(index).read() } == 0)
        .context("unterminated FXDB path")?;
    let bytes = unsafe { std::slice::from_raw_parts(pointer, end) };
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

pub unsafe fn app_title_mode(image: *const u8) -> [u32; 2] {
    unsafe { image.add(crate::sym!("RendererConfiguredAdapterIndex") + 0x10000).cast::<[u32; 2]>().read_unaligned() }
}

pub unsafe fn regular_frame_admitted(image: *const u8) -> bool {
    use std::sync::atomic::AtomicU32;

    // ELF 0x0AFAEDF0, as used by the stock acquire and false-release CAS.
    let admission = unsafe { AtomicU32::from_ptr(image.add(crate::sym!("g_retailRegularRendererAdmissionState") + 0x10000).cast_mut().cast()) };
    admission.load(Ordering::Acquire) == 4
}

pub fn read_camera_float(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub type ReadTitleTick = unsafe extern "sysv64" fn(*mut u64);

pub type SampleTitleTick = unsafe extern "sysv64" fn() -> u64;

pub type TitleLockOperation = unsafe extern "sysv64" fn(*mut u8);
