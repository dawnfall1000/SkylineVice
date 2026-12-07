use crate::startup_archive_stream::{ArchiveSlot, MOUNTED_EFFECT_READ};
use sv_core::startup_title_memory::title_path;
use crate::engine_streaming::{
    Codec, CpuDestination, EngineStreaming, Layout, MountedArchive, ReadRequest, ReadStatus,
};
use anyhow::{Context, Result, ensure};
use skylinevice_native_streaming::{Limits, ReadOutcome};
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Instant;

const FULL_FXDB_LIMIT: usize = 256 * 1024 * 1024;
static FULL_ARCHIVE: Mutex<Option<(EngineStreaming, MountedArchive)>> = Mutex::new(None);

struct JobRead {
    bytes: Option<Vec<u8>>,
    destination: usize,
    extent: usize,
}

thread_local! {
    static FULL_READ: RefCell<Option<JobRead>> = const { RefCell::new(None) };
}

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

struct ReadScope;

impl Drop for ReadScope {
    fn drop(&mut self) {
        FULL_READ.with(|slot| {
            slot.borrow_mut().take();
        });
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

    /// The raw read leaf may reenter Rust. Do not hold the archive or renderer lock.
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
        let destination = buffer.as_mut_ptr();
        FULL_READ.with(|slot| -> Result<()> {
            let mut slot = slot.borrow_mut();
            ensure!(slot.is_none(), "nested full FXDB read");
            *slot = Some(JobRead {
                bytes: Some(buffer),
                destination: destination as usize,
                extent: length,
            });
            Ok(())
        })?;
        let _scope = ReadScope;
        eprintln!(
            "SkylineVice full FXDB mounted {opened}, handle {handle:#x}, {length:#x} bytes on {:?}",
            std::thread::current().id()
        );
        // The title reader keeps its own logical cursor, limits, and transform
        // selection. Direct IOCP can replace a matching physical leaf below it.
        let returned = unsafe { read(device, handle, destination, length as u32) };
        ensure!(
            usize::try_from(returned).ok() == Some(length),
            "incomplete full FXDB read {returned:#x} of {length:#x}"
        );
        let bytes = FULL_READ
            .with(|slot| slot.borrow_mut().take().and_then(|job| job.bytes))
            .context("full FXDB read lost destination ownership")?;
        eprintln!(
            "SkylineVice full FXDB handed off {:#x} mounted bytes from {opened}",
            bytes.len()
        );
        Ok(bytes)
    }
}

/// Return None if the original physical helper must execute. This happens
/// before native acceptance and leaves the borrowed title destination live.
fn read_raw_leaf<S>(
    archive_slot: &ArchiveSlot<S>,
    file_id: u32,
    destination: *mut u8,
    offset: u64,
    bytes: usize,
    backing_bytes: u64,
) -> Option<bool> {
    let matched = FULL_READ.with(|slot| {
        slot.borrow().as_ref().is_some_and(|job| {
            job.destination == destination as usize && job.extent == bytes && job.bytes.is_some()
        })
    });
    if !matched
        || offset
            .checked_add(bytes as u64)
            .is_none_or(|end| end > backing_bytes)
    {
        return None;
    }
    let mut platform = FULL_ARCHIVE.lock().ok()?;
    if platform.is_none() {
        match open_effect_archive(file_id, backing_bytes, FULL_FXDB_LIMIT) {
            Ok(archive) => *platform = Some(archive),
            Err(error) => {
                eprintln!("SkylineVice full FXDB retained mounted helper: {error:#}");
                return None;
            }
        }
    }
    let (engine, backing) = platform.as_mut()?;
    if backing.file_id != file_id {
        return None;
    }
    let ticket = {
        let mut owner = archive_slot.lock().ok()?;
        let archive = owner.as_mut()?;
        if archive.bank.in_flight_count() != 0 || archive.backing.is_none() {
            return None;
        }
        let destination = FULL_READ.with(|slot| slot.borrow_mut().as_mut()?.bytes.take())?;
        let generation = archive.bank.completed_serial();
        let request = ReadRequest {
            archive: backing.clone(),
            offset,
            stored_bytes: bytes,
            decoded_bytes: bytes,
            codec: Codec::Raw,
            layout: Layout::LinearBytes,
            priority: 2,
            first_use: Instant::now(),
            dependencies: Vec::new(),
            destination: CpuDestination::new(generation, destination),
        };
        match engine.enqueue(&mut archive.bank, request) {
            Ok(ticket) => ticket,
            Err(error) => {
                restore_destination(error.1.destination.into_bytes());
                return None;
            }
        }
    };
    let complete = (|| -> Result<bool> {
        engine.pump()?;
        loop {
            let retired = {
                let mut owner = archive_slot
                    .lock()
                    .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
                engine.retire(&mut owner.as_mut().context("missing archive bank")?.bank)
            };
            if let Some(read) = retired {
                let valid = read.serial == ticket.serial()
                    && read.transferred as usize == bytes
                    && matches!(read.status, ReadStatus::Io(ReadOutcome::Complete));
                restore_destination(read.destination.into_bytes());
                if valid {
                    eprintln!(
                        "SkylineVice full FXDB IOCP serial {} APR file {file_id} physical {offset:#x}+{bytes:#x} into {destination:p}",
                        read.serial
                    );
                } else {
                    eprintln!(
                        "SkylineVice full FXDB IOCP failed: {:?}, {} bytes",
                        read.status, read.transferred
                    );
                }
                return Ok(valid);
            }
            ensure!(engine.wait_for_io()?, "missing full FXDB IOCP completion");
        }
    })();
    match complete {
        Ok(valid) => Some(valid),
        Err(error) => {
            engine.cancel(&ticket);
            eprintln!("SkylineVice full FXDB IOCP failed: {error:#}");
            Some(false)
        }
    }
}

fn restore_destination(bytes: Vec<u8>) {
    FULL_READ.with(|slot| {
        if let Some(job) = slot.borrow_mut().as_mut() {
            job.bytes = Some(bytes);
        }
    });
}

fn open_effect_archive(
    file_id: u32,
    backing_bytes: u64,
    budget: usize,
) -> Result<(EngineStreaming, MountedArchive)> {
    let engine = EngineStreaming::new(Limits { max_requests: 16, max_bytes: budget })?;
    let backing = engine.mount_registered_apr(file_id, backing_bytes)?;
    eprintln!("SkylineVice opened mounted FXDB APR file {file_id}, {backing_bytes:#x} backing bytes");
    Ok((engine, backing))
}

/// # Safety
/// The ABI adapter supplies the verified live physical read arguments.
pub unsafe fn read_mounted_startup_effect<S>(
    archive_slot: &ArchiveSlot<S>,
    file_id: u32,
    destination: *mut u8,
    offset: u64,
    bytes: usize,
    backing_bytes: u64,
) -> i32 {
    const FXDB_PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    std::panic::catch_unwind(|| {
        if let Some(result) = read_raw_leaf(archive_slot, file_id, destination, offset, bytes, backing_bytes) {
            return i32::from(result);
        }
        if !MOUNTED_EFFECT_READ.load(Ordering::Acquire) {
            return -1;
        }
        let Ok(mut owner) = archive_slot.lock() else { return -1 };
        let Some(archive) = owner.as_mut() else { return -1 };
        if archive.worker != std::thread::current().id() {
            return -1;
        }
        let Some(mounted) = archive.mounted.as_ref() else { return -1 };
        if mounted.opened_path != FXDB_PATH
            || destination.is_null()
            || bytes != mounted.logical_len
            || offset.checked_add(bytes as u64).is_none_or(|end| end > backing_bytes)
        {
            return -1;
        }
        let stream = mounted.stream as *const usize;
        if unsafe { (stream.read(), stream.add(1).read(), stream.add(2).read()) }
            != (mounted.device, mounted.handle, destination as usize)
        {
            return -1;
        }

        if archive.native_fxdb_archive.is_none() {
            match open_effect_archive(file_id, backing_bytes, 32 * 1024 * 1024) {
                Ok(mount) => archive.native_fxdb_archive = Some(mount),
                Err(error) => {
                    eprintln!("SkylineVice retained stock FXDB read: {error:#}");
                    return -1;
                }
            }
        }
        let Some((engine, backing)) = archive.native_fxdb_archive.as_mut() else { return -1 };
        if backing.file_id != file_id || archive.bank.in_flight_count() != 0 {
            return -1;
        }
        let mut staging = Vec::new();
        if staging.try_reserve_exact(bytes).is_err() {
            return -1;
        }
        staging.resize(bytes, 0);
        let generation = archive.bank.completed_serial();
        let ticket = match engine.enqueue(&mut archive.bank, ReadRequest {
            archive: backing.clone(),
            offset,
            stored_bytes: bytes,
            decoded_bytes: bytes,
            codec: Codec::Raw,
            layout: Layout::LinearBytes,
            priority: 2,
            first_use: Instant::now(),
            dependencies: Vec::new(),
            destination: CpuDestination::new(generation, staging),
        }) {
            Ok(ticket) => ticket,
            Err(error) => {
                eprintln!("SkylineVice retained stock FXDB read: {:?}", error.0);
                return -1;
            }
        };
        // The original producer is synchronous and the caller retains this
        // title allocation until the mounted read returns.
        if let Err(error) = engine.pump() {
            eprintln!("SkylineVice FXDB IOCP failed: {error}");
            return 0;
        }
        loop {
            if let Some(read) = engine.retire(&mut archive.bank) {
                if read.serial != ticket.serial()
                    || read.transferred as usize != bytes
                    || !matches!(read.status, ReadStatus::Io(ReadOutcome::Complete))
                {
                    eprintln!("SkylineVice FXDB receipt failed: {:?}, {} bytes", read.status, read.transferred);
                    return 0;
                }
                let bytes_read = read.destination.into_bytes();
                unsafe { std::ptr::copy_nonoverlapping(bytes_read.as_ptr(), destination, bytes) };
                eprintln!("SkylineVice reaped FXDB IOCP serial {} APR file {file_id} physical {offset:#x}+{bytes:#x} into {destination:p}", read.serial);
                return 1;
            }
            match engine.wait_for_io() {
                Ok(true) => {}
                Ok(false) => return 0,
                Err(error) => {
                    eprintln!("SkylineVice FXDB IOCP failed: {error}");
                    return 0;
                }
            }
        }
    }).unwrap_or(0)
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
