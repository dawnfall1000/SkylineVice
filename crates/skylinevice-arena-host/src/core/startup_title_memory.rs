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

pub(crate) fn read_title_memory(address: *const u8, output: &mut [u8]) -> Result<()> {
    let mut read = 0;
    let success = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    ensure!(
        success != 0 && read == output.len(),
        "unreadable title span at {address:p}"
    );
    Ok(())
}

pub(crate) unsafe fn title_path(pointer: *const u8, capacity: usize) -> Result<String> {
    let end = (0..capacity)
        .find(|&index| unsafe { pointer.add(index).read() } == 0)
        .context("unterminated FXDB path")?;
    let bytes = unsafe { std::slice::from_raw_parts(pointer, end) };
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

pub(crate) unsafe fn app_title_mode(image: *const u8) -> [u32; 2] {
    unsafe { image.add(0x0e7c_bae0).cast::<[u32; 2]>().read_unaligned() }
}

pub(crate) unsafe fn regular_frame_admitted(image: *const u8) -> bool {
    use std::sync::atomic::AtomicU32;

    // ELF 0x0AFAEDF0, as used by the stock acquire and false-release CAS.
    let admission = unsafe { AtomicU32::from_ptr(image.add(0x0afb_edf0).cast_mut().cast()) };
    admission.load(Ordering::Acquire) == 4
}

pub(crate) fn read_camera_float(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub(crate) type ReadTitleTick = unsafe extern "sysv64" fn(*mut u64);

pub(crate) type SampleTitleTick = unsafe extern "sysv64" fn() -> u64;

pub(crate) type TitleLockOperation = unsafe extern "sysv64" fn(*mut u8);
