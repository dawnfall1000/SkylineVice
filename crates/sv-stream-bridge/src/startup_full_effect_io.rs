//! Borrowed reader for the stock mode-one full FXDB member.
//!
//! r152: the bytes arrive through the title's own mounted device read
//! (vtable slot +0x58, ReadMountedFxdbDeviceMember), which runs stock on the
//! base's AppApr lanes. The native catalog decode consumes the returned copy.

use sv_core::startup_title_memory::title_path;
use anyhow::{Context, Result, ensure};

const FULL_FXDB_LIMIT: usize = 256 * 1024 * 1024;

/// Zero-initialised read destination. `alloc_zeroed` takes fresh zero pages
/// from the OS lazily, where `resize` would write every byte (0.4 s for the
/// 0xE900DBF member in an unoptimised build) before the title overwrites it.
fn zeroed_buffer(length: usize) -> Result<Vec<u8>> {
    let layout = std::alloc::Layout::array::<u8>(length)?;
    ensure!(layout.size() != 0, "empty full FXDB buffer");
    // SAFETY: non-zero size; a u8 allocation with this layout is exactly what
    // Vec<u8> frees with, and all `length` bytes are initialised to zero.
    unsafe {
        let ptr = std::alloc::alloc_zeroed(layout);
        ensure!(!ptr.is_null(), "full FXDB buffer allocation failed");
        Ok(Vec::from_raw_parts(ptr, length, length))
    }
}

/// Borrowed view of the stock mode-one member. Its caller owns the live
/// guest stream and its path locals, and closes the stream after the read.
pub struct MountedEffectReader {
    stream: *const usize,
    opened: *const u8,
    basename: *const u8,
    expected_vtable: usize,
}

impl MountedEffectReader {
    /// # Safety
    /// The pinned loader's guest stream, vtable and path spans must remain
    /// valid for every read of this handle, including during guest reentry.
    pub unsafe fn new(
        stream: *const usize,
        opened: *const u8,
        basename: *const u8,
        expected_vtable: usize,
    ) -> Self {
        Self { stream, opened, basename, expected_vtable }
    }

    /// The stock read leaf may reenter Rust. Do not hold the archive or renderer lock.
    pub fn read(&self, length: i32) -> Result<Vec<u8>> {
        let Self { stream, opened, basename, expected_vtable } = *self;
        type ReadMember = unsafe extern "sysv64-unwind" fn(usize, usize, *mut u8, u32) -> i32;

        let length = usize::try_from(length).context("negative full FXDB length")?;
        ensure!(
            (1..=FULL_FXDB_LIMIT).contains(&length),
            "full FXDB exceeds read budget"
        );
        let opened = unsafe { title_path(opened, 0x100) }?;
        let basename = unsafe { title_path(basename, 0x40) }?;
        ensure!(
            (basename == "sga_ps5" || basename.starts_with("sga_ps5_"))
                && !basename.ends_with("_init")
                && basename
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                && opened == format!("platform:/shaders/v2/fxdb/{basename}.fxdb"),
            "unexpected full FXDB mounted path {opened}"
        );
        let (device, handle) = unsafe { (stream.read(), stream.add(1).read()) };
        ensure!(
            device != 0 && handle != usize::MAX,
            "missing full FXDB mounted handle"
        );
        let vtable = unsafe { (device as *const usize).read() };
        ensure!(
            vtable == expected_vtable,
            "unexpected full FXDB mounted class"
        );
        let image = expected_vtable
            .checked_sub(sv_core::sym!("ArenaAttachGlobal231") + 0x10000)
            .context("invalid retail mount table")?;
        let slot = unsafe { (vtable as *const usize).add(0x58 / 8).read() };
        ensure!(
            slot == image + sv_core::sym!("ReadMountedFxdbDeviceMember") + 0x10000,
            "unexpected full FXDB read slot"
        );
        let read: ReadMember = unsafe { std::mem::transmute(slot) };
        let mut buffer = zeroed_buffer(length)?;
        eprintln!(
            "SkylineVice full FXDB mounted {opened}, handle {handle:#x}, {length:#x} bytes on {:?}",
            std::thread::current().id()
        );
        // The title reader keeps its own logical cursor, limits, transform
        // selection and physical reads (stock AppApr lanes on the base).
        let returned = unsafe { read(device, handle, buffer.as_mut_ptr(), length as u32) };
        ensure!(
            usize::try_from(returned).ok() == Some(length),
            "incomplete full FXDB read {returned:#x} of {length:#x}"
        );
        eprintln!(
            "SkylineVice full FXDB handed off {:#x} mounted bytes from {opened}",
            buffer.len()
        );
        Ok(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::zeroed_buffer;

    #[test]
    fn zeroed_buffer_matches_the_resized_vector() {
        for length in [1usize, 7, 4096, (1 << 20) + 3] {
            let mut fast = zeroed_buffer(length).unwrap();
            let mut slow = Vec::new();
            slow.try_reserve_exact(length).unwrap();
            slow.resize(length, 0);
            assert_eq!(fast, slow);
            assert_eq!((fast.len(), fast.capacity()), (length, length));
            fast[length - 1] = 0xA5;
            slow[length - 1] = 0xA5;
            assert_eq!(fast, slow);
        }
        assert!(zeroed_buffer(0).is_err());
    }
}
