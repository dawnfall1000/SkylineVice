//! Native APR reservations for stock batched RPF9 mounts.

use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::engine_streaming::open_registered_apr_file;
use crate::startup_apr_bank::{
    BankError, CompletionDependency, LaneToken, MAX_OPERATIONS, OperationFailure, OperationReceipt,
};
use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadOutcome, RequestId};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::Poll;

const BYTE_BUDGET: u64 = 0x1000_0000;
const PENDING: u8 = 0;
const COMPLETE: u8 = 1;
const FAILED: u8 = 2;

type StockRead = unsafe extern "sysv64-unwind" fn(u32, *mut u8, u64, u64) -> bool;

struct Payload {
    stock: StockRead,
    file_id: u32,
    backing_bytes: u64,
    offset: u64,
    destination: *mut u8,
    bytes: u32,
}

struct Scope {
    lane: LaneToken,
    device: usize,
    credits: usize,
    bytes: u64,
    invalid: bool,
    rows: Vec<Payload>,
}

struct Receipt(Arc<AtomicU8>);

// IOCP owns host staging through reaping. A successful receipt becomes
// observable only after publication into the original mount destination.
unsafe impl CompletionDependency for Receipt {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self.0.load(Ordering::Acquire) {
            PENDING => Poll::Pending,
            COMPLETE => Poll::Ready(Ok(())),
            _ => Poll::Ready(Err(OperationFailure(1))),
        }
    }
}

thread_local! {
    static MOUNT_SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

fn valid_mount_scope(credits: u32, estimate: u64, flush: u32, wait: u32) -> bool {
    // The title selects this branch for at least two rows and reserves two
    // credits per row at 0403C9D6. Only recorded reads spend those credits.
    (4..=MAX_OPERATIONS).contains(&(credits as usize))
        && credits.is_multiple_of(2)
        && (estimate, flush, wait) == (BYTE_BUDGET, 1, 1)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_startup_mount_payloads(
    credits: u32,
    estimate: u64,
    flush: u32,
    wait: u32,
) -> bool {
    if !valid_mount_scope(credits, estimate, flush, wait) {
        eprintln!(
            "SkylineVice rejected startup mount scope: {credits} credits, {estimate:#x} bytes, flush {flush}, wait {wait}"
        );
        return false;
    }
    catch_unwind(|| {
        MOUNT_SCOPE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return false;
            }
            let mut rows = Vec::new();
            if rows.try_reserve_exact(credits as usize).is_err() {
                return false;
            }
            let (lane, device) = loop {
                let (progress, epoch) = {
                    let Ok(mut owner) = ARCHIVE_STARTUP.lock() else {
                        return false;
                    };
                    let Some(owner) = owner.as_mut() else {
                        return false;
                    };
                    let bank = &mut owner.bank;
                    let progress = bank.progress();
                    if progress.source_failed() {
                        return false;
                    }
                    let epoch = progress.snapshot();
                    match bank.reserve_shared_lane() {
                        Ok(lane) => break (lane, owner.device.get()),
                        Err(BankError::Busy) if !bank.active_is_current_producer() => {}
                        Err(BankError::Full) if !bank.head_needs_current_producer() => {}
                        Err(error) => {
                            eprintln!("SkylineVice startup mount reservation failed: {error:?}");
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
            *slot = Some(Scope {
                lane,
                device,
                credits: credits as usize,
                bytes: 0,
                invalid: false,
                rows,
            });
            true
        })
    })
    .unwrap_or(false)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_mount_payload_device() -> usize {
    MOUNT_SCOPE.with(|slot| slot.borrow().as_ref().map_or(0, |scope| scope.device))
}

/// Negative selects the original leaf, zero rejects the row, and one records
/// an actual read for the scope's flush-and-wait.
///
/// # Safety
/// The checked RPF9 constructor passes its physical archive descriptor and
/// original mount destination, which stays writable through finish.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_append_startup_mount_payload(
    image: *const u8,
    file: *const u8,
    offset: u64,
    destination: *mut u8,
    destination_offset: u64,
    bytes: u64,
) -> i32 {
    catch_unwind(|| {
        MOUNT_SCOPE.with(|slot| {
            let mut slot = slot.borrow_mut();
            let Some(scope) = slot.as_mut() else {
                return -1;
            };
            let request = (|| {
                if scope.invalid
                    || scope.rows.len() >= scope.credits
                    || image.is_null()
                    || file.is_null()
                    || destination.is_null()
                {
                    return None;
                }
                let file_id = unsafe { file.cast::<u32>().read_unaligned() };
                let backing_bytes = unsafe { file.add(0x10).cast::<u64>().read_unaligned() };
                let total = scope.bytes.checked_add(bytes)?;
                if file_id == u32::MAX
                    || bytes == 0
                    || total > BYTE_BUDGET
                    || offset.checked_add(bytes)? > backing_bytes
                {
                    return None;
                }
                let displacement = usize::try_from(destination_offset).ok()?;
                let end = displacement.checked_add(bytes as usize)?;
                if end > isize::MAX as usize || (destination as usize).checked_add(end).is_none() {
                    return None;
                }
                let stock =
                    unsafe { std::mem::transmute::<*const u8, StockRead>(image.add(0x084096F0)) };
                scope.bytes = total;
                Some(Payload {
                    stock,
                    file_id,
                    backing_bytes,
                    offset,
                    destination: unsafe { destination.add(displacement) },
                    bytes: u32::try_from(bytes).ok()?,
                })
            })();
            if let Some(request) = request {
                scope.rows.push(request);
                1
            } else {
                scope.invalid = true;
                0
            }
        })
    })
    .unwrap_or(0)
}

type Backing = (u32, u64, Option<Archive>);

fn resolve_backing(
    reader: &IocpReader<Vec<u8>>,
    archives: &mut Vec<Backing>,
    row: &Payload,
) -> Option<Archive> {
    if let Some((_, _, archive)) = archives
        .iter()
        .find(|(id, size, _)| (*id, *size) == (row.file_id, row.backing_bytes))
    {
        return archive.clone();
    }
    let archive = open_registered_apr_file(row.file_id, row.backing_bytes)
        .and_then(|file| unsafe { reader.register_overlapped(file) })
        .ok();
    archives.push((row.file_id, row.backing_bytes, archive.clone()));
    archive
}

fn read_stock(row: &Payload) -> bool {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        (row.stock)(
            row.file_id,
            row.destination,
            row.offset,
            u64::from(row.bytes),
        )
    }))
    .unwrap_or(false)
}

#[derive(Default)]
struct BackendCounts {
    iocp: usize,
    provider: usize,
}

fn perform_reads(
    mut reader: Option<IocpReader<Vec<u8>>>,
    rows: &[Payload],
    backings: &[Option<Archive>],
    statuses: &[Arc<AtomicU8>],
    counts: &mut BackendCounts,
) -> Result<bool, ()> {
    let trace_rows = std::env::var_os("SKYLINEVICE_TRACE_STARTUP_HEADER_ROWS").is_some();
    let mut pending = Vec::<(RequestId, usize)>::with_capacity(rows.len());
    for (index, ((row, archive), status)) in rows.iter().zip(backings).zip(statuses).enumerate() {
        let (Some(reader), Some(archive)) = (reader.as_mut(), archive) else {
            counts.provider += 1;
            let success = read_stock(row);
            status.store(if success { COMPLETE } else { FAILED }, Ordering::Release);
            if trace_rows || !success {
                eprintln!(
                    "SkylineVice startup mount provider APR file {} offset {:#x} bytes {:#x} success {success}",
                    row.file_id, row.offset, row.bytes
                );
            }
            continue;
        };
        counts.iocp += 1;
        let mut staging = Vec::new();
        if staging.try_reserve_exact(row.bytes as usize).is_err() {
            eprintln!(
                "SkylineVice startup mount IOCP staging failed for APR file {} offset {:#x} bytes {:#x}",
                row.file_id, row.offset, row.bytes
            );
            status.store(FAILED, Ordering::Release);
            continue;
        }
        staging.resize(row.bytes as usize, 0);
        match reader.read_into(archive, row.offset, row.bytes as usize, staging) {
            Ok(id) => pending.push((id, index)),
            Err(error) => {
                eprintln!(
                    "SkylineVice startup mount IOCP submission failed: {}",
                    error.error
                );
                status.store(FAILED, Ordering::Release);
            }
        }
    }

    if let Some(reader) = reader.as_mut() {
        while !pending.is_empty() {
            let completion = match reader.wait_completion() {
                Ok(Some(completion)) => completion,
                Ok(None) => {
                    eprintln!("SkylineVice startup mount IOCP ended with pending reads");
                    break;
                }
                Err(error) => {
                    eprintln!("SkylineVice startup mount IOCP reap failed: {error}");
                    break;
                }
            };
            let Some(position) = pending.iter().position(|&(id, _)| id == completion.id) else {
                eprintln!("SkylineVice startup mount IOCP returned an unknown receipt");
                break;
            };
            let (_, index) = pending.swap_remove(position);
            let row = &rows[index];
            let success = matches!(completion.outcome, ReadOutcome::Complete)
                && completion.offset == row.offset
                && completion.requested == row.bytes
                && completion.transferred == row.bytes
                && completion.destination.len() == row.bytes as usize;
            if success {
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        completion.destination.as_ptr(),
                        row.destination,
                        row.bytes as usize,
                    );
                }
            }
            statuses[index].store(if success { COMPLETE } else { FAILED }, Ordering::Release);
            if trace_rows || !success {
                eprintln!(
                    "SkylineVice startup mount IOCP APR file {} offset {:#x} bytes {:#x} transferred {:#x} outcome {:?}",
                    row.file_id, row.offset, row.bytes, completion.transferred, completion.outcome
                );
            }
        }
    }

    // The port worker keeps unreaped file and staging allocations. A
    // lost completion leaves that receipt pending and closes admission.
    if !pending.is_empty() {
        return Err(());
    }
    Ok(statuses
        .iter()
        .all(|status| status.load(Ordering::Acquire) == COMPLETE))
}

fn finish(scope: Scope, wait: u32) -> i32 {
    let mut counts = BackendCounts::default();
    let result = finish_reads(&scope, wait, &mut counts);
    let summary = if result == 1 {
        "retired startup mount batch"
    } else {
        "startup mount batch"
    };
    eprintln!(
        "SkylineVice {summary} serial {}, {} credits, {} reads, {:#x} bytes, success {} ({} IOCP, {} provider)",
        scope.lane.serial(),
        scope.credits,
        scope.rows.len(),
        scope.bytes,
        result == 1,
        counts.iocp,
        counts.provider,
    );
    result
}

fn finish_reads(scope: &Scope, wait: u32, counts: &mut BackendCounts) -> i32 {
    let valid = !scope.invalid && wait == 1;
    let reader = if valid && !scope.rows.is_empty() {
        IocpReader::new(Limits {
            max_requests: scope.rows.len(),
            max_bytes: scope.bytes as usize,
        })
        .ok()
    } else {
        None
    };
    let mut archives = Vec::with_capacity(scope.rows.len());
    let backings: Vec<_> = scope
        .rows
        .iter()
        .map(|row| {
            reader
                .as_ref()
                .and_then(|reader| resolve_backing(reader, &mut archives, row))
        })
        .collect();
    let mut statuses = Vec::with_capacity(scope.rows.len());
    let progress = {
        let Ok(mut owner) = ARCHIVE_STARTUP.lock() else {
            return 0;
        };
        let Some(owner) = owner.as_mut() else {
            return 0;
        };
        let bank = &mut owner.bank;
        if !valid || scope.rows.is_empty() {
            let cancelled = bank.cancel_empty(scope.lane).is_ok();
            return i32::from(valid && cancelled);
        }
        for row in &scope.rows {
            let status = Arc::new(AtomicU8::new(PENDING));
            let admitted = bank.admit_operation(scope.lane, u64::from(row.bytes), |key| {
                let receipt = unsafe {
                    OperationReceipt::registered(key, Box::new(Receipt(Arc::clone(&status))))
                };
                Ok::<_, std::convert::Infallible>((receipt, ()))
            });
            if let Err(error) = admitted {
                eprintln!("SkylineVice startup mount operation admission failed: {error:?}");
                break;
            }
            statuses.push(status);
        }
        if statuses.is_empty() {
            let _ = bank.cancel_empty(scope.lane);
            return 0;
        }
        if bank.submit(scope.lane).is_err() {
            return 0;
        }
        bank.progress()
    };

    let success = if statuses.len() == scope.rows.len() {
        match perform_reads(reader, &scope.rows, &backings, &statuses, counts) {
            Ok(success) => success,
            Err(()) => {
                progress.fail_source();
                return 0;
            }
        }
    } else {
        for status in &statuses {
            status.store(FAILED, Ordering::Release);
        }
        false
    };
    progress.notify();
    let serial = scope.lane.serial();
    loop {
        let epoch = progress.snapshot();
        {
            let Ok(mut owner) = ARCHIVE_STARTUP.lock() else {
                return 0;
            };
            let Some(owner) = owner.as_mut() else {
                return 0;
            };
            if owner.bank.advance_completed_through(serial) {
                return i32::from(success);
            }
            if owner.bank.head_needs_current_producer() {
                eprintln!("SkylineVice startup mount wait would block its own FIFO producer");
                return 0;
            }
        }
        if progress.source_failed() {
            return 0;
        }
        progress.wait(epoch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_scope_uses_stock_row_credits_and_wait_policy() {
        for credits in [4, 22, 32, 2 * (MAX_OPERATIONS as u32 / 2)] {
            assert!(valid_mount_scope(credits, BYTE_BUDGET, 1, 1));
        }
        for credits in [0, 2, 23, MAX_OPERATIONS as u32 + 1] {
            assert!(!valid_mount_scope(credits, BYTE_BUDGET, 1, 1));
        }
        assert!(!valid_mount_scope(22, BYTE_BUDGET - 1, 1, 1));
        assert!(!valid_mount_scope(22, BYTE_BUDGET, 0, 1));
        assert!(!valid_mount_scope(22, BYTE_BUDGET, 1, 0));
    }
}

/// Negative selects stock cleanup. One authorizes the original
/// RPF9 parser and result publication only after the actual FIFO wait.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_mount_payloads(wait: u32) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        MOUNT_SCOPE
            .with(|slot| slot.borrow_mut().take())
            .map_or(-1, |scope| finish(scope, wait))
    }))
    .unwrap_or(0)
}
