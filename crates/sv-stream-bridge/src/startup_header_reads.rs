//! Native ownership for the synchronous mounted startup header-read scope.

use crate::startup_archive_stream::ArchiveSlot;
use crate::startup_apr_bank::{
    BankError, CompletionDependency, LaneToken, MAX_OPERATIONS, OperationFailure, OperationReceipt,
};
use std::cell::RefCell;
use std::panic::catch_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::Poll;

#[path = "startup_header_io.rs"]
mod startup_header_io;

const HEADER_BYTES: u64 = 16;
const PENDING: u8 = 0;
const SUCCESS: u8 = 1;
const FAILURE: u8 = 2;

type ReadHeader = unsafe extern "sysv64-unwind" fn(u32, *mut u8, u64, u64) -> bool;

struct HeaderRead {
    read: ReadHeader,
    file_id: u32,
    backing_bytes: u64,
    offset: u64,
    destination: *mut u8,
}

struct HeaderScope {
    lane: LaneToken,
    maximum: usize,
    reads: Vec<HeaderRead>,
}

struct HeaderReceipt(Arc<AtomicU8>);

// The scope keeps each title destination live through the synchronous
// provider return. The bank can observe success only after that return.
unsafe impl CompletionDependency for HeaderReceipt {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self.0.load(Ordering::Acquire) {
            PENDING => Poll::Pending,
            SUCCESS => Poll::Ready(Ok(())),
            _ => Poll::Ready(Err(OperationFailure(1))),
        }
    }
}

thread_local! {
    static HEADER_SCOPE: RefCell<Option<HeaderScope>> = const { RefCell::new(None) };
}

pub fn begin_startup_header_reads<S>(
    archive_slot: &ArchiveSlot<S>,
    count: u32,
    estimate: u64,
    flush: u32,
    wait: u32,
) -> bool {
    if count == 0
        || count as usize > MAX_OPERATIONS
        || estimate != u64::from(count) * HEADER_BYTES
        || (flush, wait) != (1, 1)
    {
        eprintln!(
            "SkylineVice rejected startup header scope: {count} rows, {estimate:#x} bytes, flush {flush}, wait {wait}"
        );
        return false;
    }
    catch_unwind(|| {
        HEADER_SCOPE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return false;
            }
            let mut reads = Vec::new();
            if reads.try_reserve_exact(count as usize).is_err() {
                return false;
            }
            let lane = loop {
                let (progress, epoch) = {
                    let Ok(mut owner) = archive_slot.lock() else {
                        return false;
                    };
                    let Some(owner) = owner.as_mut() else {
                        return false;
                    };
                    let bank = &mut owner.bank;
                    let progress = bank.progress();
                    let epoch = progress.snapshot();
                    match bank.reserve_shared_lane() {
                        Ok(lane) => break lane,
                        Err(BankError::Busy) if !bank.active_is_current_producer() => {}
                        Err(BankError::Full) if !bank.head_needs_current_producer() => {}
                        Err(error) => {
                            eprintln!("SkylineVice startup header admission failed: {error:?}");
                            return false;
                        }
                    }
                    (progress, epoch)
                };
                if progress.source_failed() {
                    return false;
                }
                progress.wait(epoch);
            };
            *slot = Some(HeaderScope {
                lane,
                maximum: count as usize,
                reads,
            });
            true
        })
    })
    .unwrap_or(false)
}

/// # Safety
/// The byte-checked bridge passes the app archive file object and the existing
/// title-owned header destination. The file and destination remain live until
/// finish returns, as for the original queued read.
pub unsafe fn append_startup_header_read<S>(
    archive_slot: &ArchiveSlot<S>,
    image: *const u8,
    file: *const u8,
    offset: u64,
    destination: *mut u8,
    bytes: u64,
) -> bool {
    catch_unwind(|| {
        HEADER_SCOPE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let Some(scope) = slot.as_mut() else {
                return false;
            };
            let valid = !image.is_null()
                && !file.is_null()
                && !destination.is_null()
                && bytes == HEADER_BYTES
                && scope.reads.len() < scope.maximum;
            if valid {
                let file_id = unsafe { file.cast::<u32>().read_unaligned() };
                let length = unsafe { file.add(0x10).cast::<u64>().read_unaligned() };
                if file_id != u32::MAX && offset.checked_add(bytes).is_some_and(|end| end <= length)
                {
                    let entry = unsafe { image.add((sv_core::sym!("ReadLegacyAppAprRangeFallback") + 0x10000)) };
                    let read = unsafe { std::mem::transmute::<*const u8, ReadHeader>(entry) };
                    scope.reads.push(HeaderRead {
                        read,
                        file_id,
                        backing_bytes: length,
                        offset,
                        destination,
                    });
                    return true;
                }
            }
            if let Some(scope) = slot.take()
                && let Ok(mut owner) = archive_slot.lock()
                && let Some(owner) = owner.as_mut()
            {
                let _ = owner.bank.cancel_empty(scope.lane);
            }
            false
        })
    })
    .unwrap_or(false)
}

/// Negative means the title still owns the original scope. Zero means the
/// native scope failed. One means every admitted header was published and
/// its FIFO receipt retired.
pub fn finish_startup_header_reads<S>(
    archive_slot: &ArchiveSlot<S>,
) -> i32 {
    let result = catch_unwind(|| {
        let Some(scope) = HEADER_SCOPE.with(|slot| slot.borrow_mut().take()) else {
            return -1;
        };
        let mut statuses = Vec::new();
        let progress = {
            let Ok(mut owner) = archive_slot.lock() else {
                return 0;
            };
            let Some(owner) = owner.as_mut() else {
                return 0;
            };
            let bank = &mut owner.bank;
            if statuses.try_reserve_exact(scope.reads.len()).is_err() {
                let _ = bank.cancel_empty(scope.lane);
                return 0;
            }
            for _ in &scope.reads {
                let status = Arc::new(AtomicU8::new(PENDING));
                let admitted = bank.admit_operation(scope.lane, HEADER_BYTES, |key| {
                    let receipt = unsafe {
                        OperationReceipt::registered(
                            key,
                            Box::new(HeaderReceipt(Arc::clone(&status))),
                        )
                    };
                    Ok::<_, std::convert::Infallible>((receipt, ()))
                });
                if admitted.is_err() {
                    break;
                }
                statuses.push(status);
            }
            if statuses.is_empty() {
                let cancelled = bank.cancel_empty(scope.lane).is_ok();
                return i32::from(cancelled && scope.reads.is_empty());
            }
            if bank.submit(scope.lane).is_err() {
                return 0;
            }
            bank.progress()
        };
        let report = if statuses.len() == scope.reads.len() {
            startup_header_io::read(
                &scope.reads,
                std::env::var_os("SKYLINEVICE_TRACE_STARTUP_HEADER_ROWS").is_some(),
            )
        } else {
            startup_header_io::BatchReport {
                error: Some("partial bank admission".into()),
                ..Default::default()
            }
        };
        for (index, status) in statuses.iter().enumerate() {
            if index < report.published {
                status.store(SUCCESS, Ordering::Release);
            } else if !report.unreaped {
                status.store(FAILURE, Ordering::Release);
            }
        }
        let serial = scope.lane.serial();
        if report.unreaped {
            progress.fail_source();
        } else {
            progress.notify();
        }
        if let Some(error) = &report.error {
            eprintln!(
                "SkylineVice startup mounted header batch serial {serial} failed after {}/{} headers ({} bytes): {error}",
                report.published,
                scope.reads.len(),
                report.published as u64 * HEADER_BYTES
            );
        }
        if report.unreaped {
            return 0;
        }
        let success = report.error.is_none() && report.published == scope.reads.len();
        loop {
            let epoch = progress.snapshot();
            {
                let Ok(mut owner) = archive_slot.lock() else {
                    return 0;
                };
                let Some(owner) = owner.as_mut() else {
                    return 0;
                };
                if owner.bank.advance_completed_through(serial) {
                    if success {
                        eprintln!(
                            "SkylineVice retired startup mounted header batch serial {serial}, {} headers, {} bytes ({} IOCP, {} provider)",
                            report.published,
                            report.published as u64 * HEADER_BYTES,
                            report.native,
                            report.published - report.native
                        );
                    }
                    return i32::from(success);
                }
                if owner.bank.head_needs_current_producer() {
                    eprintln!("SkylineVice startup header wait would block its own FIFO producer");
                    return 0;
                }
            }
            if progress.source_failed() {
                return 0;
            }
            progress.wait(epoch);
        }
    });
    result.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_apr_bank::StartupAprBank;
    use crate::startup_archive_stream::ArchiveStream;
    use std::num::NonZeroUsize;
    use std::sync::Mutex;

    #[test]
    fn header_scope_reserves_and_retires_the_injected_bank_without_effects() {
        let slot: ArchiveSlot<()> = Mutex::new(None);
        assert!(!begin_startup_header_reads(&slot, 1, HEADER_BYTES, 1, 1));
        assert_eq!(finish_startup_header_reads(&slot), -1);
        *slot.lock().unwrap() = Some(ArchiveStream {
            device: NonZeroUsize::MIN,
            worker: std::thread::current().id(),
            bank: StartupAprBank::initialize().unwrap(),
            backing: None,
            mounted: None,
            native_fxdb_archive: None,
            composition: (),
        });
        let available = || slot.lock().unwrap().as_ref().unwrap().bank.available_count();
        let cold = available();
        assert!(begin_startup_header_reads(&slot, 1, HEADER_BYTES, 1, 1));
        assert_eq!(available() + 1, cold);
        assert!(!begin_startup_header_reads(&slot, 1, HEADER_BYTES, 1, 1));
        assert_eq!(finish_startup_header_reads(&slot), 1);
        assert_eq!(available(), cold);
        assert_eq!(finish_startup_header_reads(&slot), -1);
    }
}
