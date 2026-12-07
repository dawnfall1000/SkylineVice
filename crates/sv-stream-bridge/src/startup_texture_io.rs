//! Raw mounted TXD transfer at the engine's ordered scatter producer.

use crate::startup_archive_stream::ArchiveSlot;
use crate::startup_stream_scratch::pin_scratch_read;
use crate::engine_streaming::open_registered_apr_file;
use crate::startup_apr_bank::{
    BankError, CompletionDependency, OperationFailure, OperationReceipt,
};
use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadDestination, ReadOutcome};
use std::panic::catch_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::Poll;

const PENDING: u8 = 0;
const COMPLETE: u8 = 1;
const FAILED: u8 = 2;
const MAX_SCRATCH_SPANS: usize = 4;

// PE RVAs for the live tables used by the stock stream enumerator and producer.
const STREAM_MOUNT_TOKENS: usize = 0x0e7d_3600;
static STREAM_STORE_RANGES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailStreamingStoreRangeTable") + 0x10000);
const STREAM_STORE_COUNT: usize = 0x0e7d_4270;
const MOUNT_MANAGER: usize = 0x0e76_8088;
static TXD_STORE_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TextureIoTxdStoreVtable"));

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TextureScatterSpan {
    address: usize,
    bytes: u64,
}

unsafe fn title_field<T: Copy>(record: *const u8, offset: usize) -> T {
    unsafe { record.wrapping_add(offset).cast::<T>().read_unaligned() }
}

struct TxdTitleTables {
    ranges: *const u8,
    count: u16,
    txd_vtable: *const u8,
    tokens: *const u8,
    mounts: *const u8,
}

/// Recheck the live stream-to-store, member-to-mount and mount-to-backing links
/// before borrowing a destination. The hook supplies the selected raw job.
unsafe fn selected_txd_member(
    tables: &TxdTitleTables,
    stream_id: u32,
    job: *const u8,
    file: *const u8,
) -> Option<u32> {
    if tables.ranges.is_null() {
        return None;
    }
    // Stock range rows are ordered by exclusive stream ID end (ELF 0069C152).
    let index = (0..usize::from(tables.count))
        .find(|&index| stream_id < unsafe { title_field(tables.ranges, index * 0x10 + 8) })?;
    let store: *const u8 = unsafe { title_field(tables.ranges, index * 0x10) };
    if store.is_null()
        || unsafe { title_field::<*const u8>(store, 0) } != tables.txd_vtable
        || stream_id < unsafe { title_field(store, 8) }
    {
        return None;
    }

    let token: u32 = unsafe { title_field(job, 4) };
    let slot = (token >> 16) as usize;
    if tables.tokens.is_null()
        || token as u16 == u16::MAX
        || slot >= 0x3e8
        || token != unsafe { title_field::<u32>(tables.tokens, stream_id as usize * 4) }
    {
        return None;
    }
    // The title resolves primary mount slots through manager +0x10 before
    // enqueueing the raw job. The mounted wrapper names the physical record.
    let manager = tables.mounts;
    if manager.is_null() || slot >= usize::from(unsafe { title_field::<u16>(manager, 0) }) {
        return None;
    }
    let slots: *const u8 = unsafe { title_field(manager, 0x10) };
    if slots.is_null() {
        return None;
    }
    let wrapper: *const u8 = unsafe { title_field(slots, slot * 8) };
    let mount: *const u8 = unsafe { title_field(job, 0x58) };
    if wrapper.is_null()
        || mount.is_null()
        || unsafe { title_field::<*const u8>(wrapper, 0x58) } != mount
        || unsafe { title_field::<*const u8>(mount, 8) } != wrapper
        || unsafe { title_field::<*const u8>(wrapper, 0x18) } != file
    {
        return None;
    }
    Some(token)
}

unsafe fn scatter_span_count(
    node: *const u8,
    job: *const u8,
    spans: *const TextureScatterSpan,
) -> Option<usize> {
    let count = unsafe { title_field::<u32>(job, 0x60) } as usize;
    let first = usize::from(unsafe { title_field::<u8>(node, 8) });
    let second = usize::from(unsafe { title_field::<u8>(node, 9) });
    if !(1..=MAX_SCRATCH_SPANS).contains(&count)
        || count != first + second
        || unsafe { title_field::<u16>(node, 0xa) } != 0
        || job.wrapping_add(0x68).cast::<TextureScatterSpan>() != spans
    {
        return None;
    }
    Some(count)
}

unsafe fn scatter_span_bytes(
    node: *const u8,
    spans: &[TextureScatterSpan],
    offset: u64,
    file_bytes: u64,
) -> Option<u64> {
    let mut total = 0_u64;
    for (index, span) in spans.iter().enumerate() {
        let row = 0x18 + index * 0x18;
        if span.address == 0
            || span.bytes == 0
            || span.bytes > u64::from(u32::MAX)
            || span.address != unsafe { title_field::<usize>(node, row + 8) }
            || span.bytes != unsafe { title_field::<u64>(node, row + 16) }
        {
            return None;
        }
        total = total.checked_add(span.bytes)?;
    }
    (offset.checked_add(total)? <= file_bytes).then_some(total)
}

struct TextureReceipt(Arc<AtomicU8>);

// The registered dependency only becomes terminal after the read lease is
// returned by IOCP or when no operation was accepted for the rejected span.
unsafe impl CompletionDependency for TextureReceipt {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self.0.load(Ordering::Acquire) {
            PENDING => Poll::Pending,
            COMPLETE => Poll::Ready(Ok(())),
            _ => Poll::Ready(Err(OperationFailure(1))),
        }
    }
}

#[derive(Debug)]
struct TransferFailure {
    error: String,
    unreaped: bool,
}

fn read_ordered<D: ReadDestination>(
    reader: &mut IocpReader<D>,
    archive: &Archive,
    mut offset: u64,
    destinations: Vec<(usize, D)>,
) -> Result<(), TransferFailure> {
    // Keep later destinations private until the predecessor has read its
    // full span. A short read can modify only its own valid prefix.
    let mut completed = Vec::with_capacity(destinations.len());
    for (bytes, destination) in destinations {
        let id = reader
            .read_into(archive, offset, bytes, destination)
            .map_err(|error| TransferFailure {
                error: format!("offset {offset:#x}, {bytes:#x} bytes: {}", error.error),
                unreaped: false,
            })?;
        let completion = match reader.wait_completion() {
            Ok(Some(completion)) if completion.id == id => completion,
            receipt => {
                reader.cancel(id);
                let cause = match receipt {
                    Err(error) => error.to_string(),
                    _ => "completion ID missing or mismatched".into(),
                };
                return Err(TransferFailure {
                    error: format!("lost IOCP receipt at offset {offset:#x}: {cause}"),
                    unreaped: true,
                });
            }
        };
        if !matches!(completion.outcome, ReadOutcome::Complete)
            || completion.offset != offset
            || completion.requested as usize != bytes
            || completion.transferred as usize != bytes
        {
            return Err(TransferFailure {
                error: format!(
                    "offset {offset:#x}: {:?}, {:#x}/{bytes:#x} bytes",
                    completion.outcome, completion.transferred
                ),
                unreaped: false,
            });
        }
        completed.push(completion.destination);
        offset += bytes as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::Mutex, time::SystemTime};

    #[test]
    fn first_txd_uses_runtime_store_token_backing_and_span_metadata() {
        const STREAM: u32 = 0x3a508;
        const SLOT: usize = 0x107;
        const TOKEN: u32 = ((SLOT as u32) << 16) | 2;
        let tag = 0_u8;
        let store = [(&raw const tag).expose_provenance() as u64, 0x3a4a1];
        let ranges = [
            0,
            0x3a4a1,
            store.as_ptr().expose_provenance() as u64,
            0x3c7c9,
        ];
        let mut tokens = vec![0_u32; STREAM as usize + 1];
        tokens[STREAM as usize] = TOKEN;
        let file = [37_u64, 0, 0x2000_0000];
        let mut mount = [0_u64; 2];
        let mut wrapper = [0_u64; 12];
        wrapper[3] = file.as_ptr().expose_provenance() as u64;
        wrapper[0xb] = mount.as_ptr().expose_provenance() as u64;
        mount[1] = wrapper.as_ptr().expose_provenance() as u64;
        let mut slots = [0_u64; SLOT + 1];
        slots[SLOT] = wrapper.as_ptr().expose_provenance() as u64;
        let manager = [
            (SLOT + 1) as u64,
            0,
            slots.as_ptr().expose_provenance() as u64,
        ];
        let tables = TxdTitleTables {
            ranges: ranges.as_ptr().cast(),
            count: 2,
            txd_vtable: &raw const tag,
            tokens: tokens.as_ptr().cast(),
            mounts: manager.as_ptr().cast(),
        };
        let mut job = [0_u64; 17];
        job[0] = u64::from(TOKEN) << 32;
        job[0xb] = mount.as_ptr().expose_provenance() as u64;
        job[0xc..].copy_from_slice(&[2, 0x10000, 0x4c00, 0x20000, 0xba0000]);
        let node = [
            u64::from(STREAM),
            0x101,
            0,
            0,
            0x10000,
            0x4c00,
            0,
            0x20000,
            0xba0000,
        ];
        let job = job.as_ptr().cast::<u8>();
        let node = node.as_ptr().cast::<u8>();
        let spans = job.wrapping_add(0x68).cast::<TextureScatterSpan>();
        let file_record = file.as_ptr().cast();
        unsafe {
            assert_eq!(
                selected_txd_member(&tables, STREAM, job, file_record),
                Some(TOKEN)
            );
            assert_eq!(
                selected_txd_member(&tables, STREAM, job, file_record.add(8)),
                None
            );
            assert_eq!(scatter_span_count(node, job, spans), Some(2));
            assert_eq!(scatter_span_count(node, job, spans.add(1)), None);
            let spans = std::slice::from_raw_parts(spans, 2);
            assert_eq!(
                scatter_span_bytes(node, spans, 0x14af2530, file[2]),
                Some(0xba4c00)
            );
            assert_eq!(scatter_span_bytes(node, spans, file[2], file[2]), None);
        }
    }

    struct Probe {
        index: usize,
        bytes: Box<[u8]>,
        observed: Arc<Mutex<[[u8; 2]; 3]>>,
    }

    // The box pins the write storage and only its owner reads it on drop.
    unsafe impl ReadDestination for Probe {
        fn writable_len(&self) -> usize {
            self.bytes.len()
        }

        fn writable_ptr(&mut self) -> *mut u8 {
            self.bytes.as_mut_ptr()
        }
    }

    impl Drop for Probe {
        fn drop(&mut self) {
            self.observed.lock().unwrap()[self.index].copy_from_slice(&self.bytes);
        }
    }

    #[test]
    fn texture_scatter_keeps_exact_prefix_and_stops_after_short_read() -> anyhow::Result<()> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "skylinevice-texture-{}-{stamp}",
            std::process::id()
        ));
        fs::write(&path, [1, 2, 3])?;
        let result = (|| -> anyhow::Result<()> {
            let mut reader = IocpReader::new(Limits {
                max_requests: 1,
                max_bytes: 6,
            })?;
            let archive = reader.open(&path)?;
            let observed = Arc::new(Mutex::new([[0; 2]; 3]));
            let destinations = (0..3)
                .map(|index| {
                    (
                        2,
                        Probe {
                            index,
                            bytes: Box::new([0xff; 2]),
                            observed: Arc::clone(&observed),
                        },
                    )
                })
                .collect();
            let error = read_ordered(&mut reader, &archive, 0, destinations).unwrap_err();
            assert!(!error.unreaped);
            assert!(error.error.contains("ShortRead"));
            assert_eq!(*observed.lock().unwrap(), [[1, 2], [3, 0xff], [0xff; 2]]);
            Ok(())
        })();
        fs::remove_file(path)?;
        result
    }
}

/// Returns -1 for the original mounted path, 0 for an admitted-path error,
/// or the actual number of complete scatter spans after FIFO retirement.
///
/// # Safety
/// The byte-checked raw scatter arm supplies the live node and job, physical
/// record, final translated offset, ordered job rows and relocated title image.
/// The referenced title tables, node and job must stay valid through
/// validation. The caller owns destination writes and publishes the original
/// completion only on success.
pub unsafe fn read_startup_texture_scatter<S>(
    archive_slot: &ArchiveSlot<S>,
    node: *const u8,
    file: *const u8,
    offset: u64,
    job: *const u8,
    spans: *const TextureScatterSpan,
    image: *const u8,
) -> i32 {
    catch_unwind(|| {
        if node.is_null() || file.is_null() || job.is_null() || image.is_null() {
            return -1;
        }
        let stream_id = unsafe { title_field(node, 0) };
        let tables = TxdTitleTables {
            ranges: unsafe { title_field(image, (*STREAM_STORE_RANGES)) },
            count: unsafe { title_field(image, STREAM_STORE_COUNT) },
            txd_vtable: image.wrapping_add((*TXD_STORE_VTABLE)),
            tokens: unsafe { title_field(image, STREAM_MOUNT_TOKENS) },
            mounts: unsafe { title_field(image, MOUNT_MANAGER) },
        };
        let Some(token) = (unsafe { selected_txd_member(&tables, stream_id, job, file) }) else {
            return -1;
        };
        let Some(count) = (unsafe { scatter_span_count(node, job, spans) }) else {
            return -1;
        };
        let spans = unsafe { std::slice::from_raw_parts(spans, count) };
        let file_id = unsafe { title_field(file, 0) };
        let file_bytes = unsafe { title_field(file, 0x10) };
        let Some(total) = (unsafe { scatter_span_bytes(node, spans, offset, file_bytes) }) else {
            return -1;
        };
        let file = match open_registered_apr_file(file_id, file_bytes) {
            Ok(file) => file,
            Err(error) => {
                eprintln!("SkylineVice retained mounted TXD provider for {stream_id:#x}: {error}");
                return -1;
            }
        };
        let reader = IocpReader::new(Limits {
            max_requests: 1,
            max_bytes: total as usize,
        });
        let Ok(mut reader) = reader else {
            eprintln!("SkylineVice startup TXD {stream_id:#x}: IOCP setup failed");
            return -1;
        };
        // The resolver transfers a new dedicated overlapped handle.
        let archive = match unsafe { reader.register_overlapped(file) } {
            Ok(archive) => archive,
            Err(error) => {
                eprintln!("SkylineVice startup TXD {stream_id:#x}: IOCP registration failed: {error}");
                return -1;
            }
        };

        let mut destinations = Vec::with_capacity(count);
        for (index, span) in spans.iter().enumerate() {
            let bytes = span.bytes as usize;
            let Some(lease) = (unsafe { pin_scratch_read(node, span.address, bytes) }) else {
                eprintln!("SkylineVice startup TXD {stream_id:#x}: stale or unavailable scatter span {index}");
                return 0;
            };
            destinations.push((bytes, lease));
        }

        let status = Arc::new(AtomicU8::new(PENDING));
        let (serial, progress) = loop {
            let (progress, epoch) = {
                let Ok(mut archive) = archive_slot.lock() else { return 0 };
                let Some(archive) = archive.as_mut() else { return 0 };
                let bank = &mut archive.bank;
                let progress = bank.progress();
                let epoch = progress.snapshot();
                if progress.source_failed() {
                    return 0;
                }
                match bank.reserve_shared_lane() {
                    Ok(lane) => {
                        let admission = bank.admit_operation(lane, total, |key| {
                            let dependency = TextureReceipt(Arc::clone(&status));
                            let receipt = unsafe { OperationReceipt::registered(key, Box::new(dependency)) };
                            Ok::<_, std::convert::Infallible>((receipt, ()))
                        });
                        if admission.is_err() {
                            let _ = bank.cancel_empty(lane);
                            return 0;
                        }
                        if bank.submit(lane).is_err() {
                            return 0;
                        }
                        break (lane.serial(), progress);
                    }
                    Err(BankError::Busy) if !bank.active_is_current_producer() => {}
                    Err(BankError::Full) if !bank.head_needs_current_producer() => {}
                    Err(_) => return 0,
                }
                (progress, epoch)
            };
            progress.wait(epoch);
        };
        let result = read_ordered(&mut reader, &archive, offset, destinations);
        if result.as_ref().is_err_and(|failure| failure.unreaped) {
            progress.fail_source();
        } else {
            status.store(if result.is_ok() { COMPLETE } else { FAILED }, Ordering::Release);
            progress.notify();
        }
        if let Err(failure) = &result {
            eprintln!("SkylineVice startup TXD {stream_id:#x} serial {serial}: {}", failure.error);
            if failure.unreaped {
                return 0;
            }
        }
        loop {
            let epoch = progress.snapshot();
            {
                let Ok(mut archive) = archive_slot.lock() else { return 0 };
                let Some(archive) = archive.as_mut() else { return 0 };
                if archive.bank.advance_completed_through(serial) {
                    break;
                }
                if archive.bank.head_needs_current_producer() || progress.source_failed() {
                    return 0;
                }
            }
            progress.wait(epoch);
        }
        if result.is_err() {
            return 0;
        }
        eprintln!(
            "SkylineVice startup TXD IOCP serial {serial} ID {stream_id:#x} APR file {file_id} offset {offset:#x}, {count} spans, {total:#x} bytes, token {token:#x}"
        );
        count as i32
    }).unwrap_or(0)
}
