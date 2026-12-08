//! Native APR reservations for stock batched RPF9 mounts.

use sv_stream_bridge::startup_archive_stream::ArchiveSlot;
use crate::startup_apr_bank::{BankError, LaneToken, MAX_OPERATIONS, OperationReceipt};
use sv_stream_bridge::startup_payload_reads::{
    BackendCounts, PayloadBatch, PayloadRead as Payload, PayloadStatus, StockRead,
};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

const BYTE_BUDGET: u64 = 0x1000_0000;

struct Scope {
    lane: LaneToken,
    device: usize,
    credits: usize,
    bytes: u64,
    invalid: bool,
    rows: Vec<Payload>,
}

thread_local! {
    static MOUNT_SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

/// r125: the mapped scope shape (two credits per row at 0403C9D6, the 256 MiB
/// estimate, flush and wait set). Observed only: the native lane bounds its own
/// memory (rows reserved up to MAX_OPERATIONS, append refuses rows past
/// MAX_OPERATIONS, and BYTE_BUDGET bounds the native payload batch that
/// `PayloadBatch::open` sizes from the recorded bytes).
fn mapped_mount_scope(credits: u32, estimate: u64, flush: u32, wait: u32) -> bool {
    (4..=2 * MAX_OPERATIONS).contains(&(credits as usize))
        && credits.is_multiple_of(2)
        && (estimate, flush, wait) == (BYTE_BUDGET, 1, 1)
}

/// Exported as `skylinevice_begin_startup_mount_payloads` by the arena wrapper, which
/// supplies its archive slot.
pub fn begin_startup_mount_payloads<S>(
    archive_slot: &ArchiveSlot<S>,
    credits: u32,
    estimate: u64,
    flush: u32,
    wait: u32,
) -> bool {
    if !mapped_mount_scope(credits, estimate, flush, wait) {
        sv_core::startup_guard_log::observe_once(
            "startup mount scope shape",
            (u64::from(credits) << 32) ^ estimate ^ (u64::from(flush) << 1) ^ u64::from(wait),
            || format!("{credits} credits, {estimate:#x} bytes, flush {flush}, wait {wait}; the native lane serves it"),
        );
    }
    catch_unwind(|| {
        MOUNT_SCOPE.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_some() {
                return false;
            }
            let mut rows = Vec::new();
            // Native memory: at most one row per lane operation (append's bound).
            if rows.try_reserve_exact((credits as usize).min(MAX_OPERATIONS)).is_err() {
                return false;
            }
            let (lane, device) = loop {
                let (progress, epoch) = {
                    let Ok(mut owner) = archive_slot.lock() else {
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

/// Exported as `skylinevice_startup_mount_payload_device` by the arena wrapper.
pub fn startup_mount_payload_device() -> usize {
    MOUNT_SCOPE.with(|slot| slot.borrow().as_ref().map_or(0, |scope| scope.device))
}

/// Negative selects the original leaf, zero rejects the row, and one records
/// an actual read for the scope's flush-and-wait.
///
/// # Safety
/// The checked RPF9 constructor passes its physical archive descriptor and
/// original mount destination, which stays writable through finish.
/// Exported as `skylinevice_append_startup_mount_payload` by the arena wrapper.
pub unsafe fn append_startup_mount_payload(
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
                    || scope.rows.len() >= MAX_OPERATIONS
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
                    unsafe { std::mem::transmute::<*const u8, StockRead>(image.add((sv_core::sym!("ReadLegacyAppAprRangeFallback") + 0x10000))) };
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

fn finish<S>(archive_slot: &ArchiveSlot<S>, scope: Scope, wait: u32) -> i32 {
    let mut counts = BackendCounts::default();
    let result = finish_reads(archive_slot, &scope, wait, &mut counts);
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

fn finish_reads<S>(archive_slot: &ArchiveSlot<S>, scope: &Scope, wait: u32, counts: &mut BackendCounts) -> i32 {
    // r125: the native scope always completes and waits for its reads; a
    // no-wait request is served by the same (stronger) completion.
    if wait != 1 {
        sv_core::startup_guard_log::observe_once("startup mount finish wait", u64::from(wait), || {
            format!("finish wait {wait} (mapped 1); the native scope still waits for its reads")
        });
    }
    let valid = !scope.invalid;
    let batch = PayloadBatch::open(valid, &scope.rows, scope.bytes);
    let mut statuses = Vec::with_capacity(scope.rows.len());
    let progress = {
        let Ok(mut owner) = archive_slot.lock() else {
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
            let status = PayloadStatus::new();
            let admitted = bank.admit_operation(scope.lane, u64::from(row.bytes), |key| {
                let receipt = unsafe {
                    OperationReceipt::registered(key, Box::new(status.receipt()))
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
        match batch.perform(&scope.rows, &statuses, counts) {
            Ok(success) => success,
            Err(()) => {
                progress.fail_source();
                return 0;
            }
        }
    } else {
        for status in &statuses {
            status.fail();
        }
        false
    };
    progress.notify();
    let serial = scope.lane.serial();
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
    fn mount_scope_shape_is_only_observed() {
        // r125: the mapped shape is described, never required (begin admits).
        for credits in [4, 22, 32, 7194, 2 * MAX_OPERATIONS as u32] {
            assert!(mapped_mount_scope(credits, BYTE_BUDGET, 1, 1));
        }
        for (credits, estimate, flush, wait) in
            [(0, BYTE_BUDGET, 1, 1), (23, BYTE_BUDGET, 1, 1), (22, BYTE_BUDGET - 1, 1, 1), (22, BYTE_BUDGET, 0, 1), (22, BYTE_BUDGET, 1, 0)]
        {
            assert!(!mapped_mount_scope(credits, estimate, flush, wait));
        }
    }
}

/// Negative selects stock cleanup. One authorizes the original
/// RPF9 parser and result publication only after the actual FIFO wait.
/// Exported as `skylinevice_finish_startup_mount_payloads` by the arena wrapper.
pub fn finish_startup_mount_payloads<S>(archive_slot: &ArchiveSlot<S>, wait: u32) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        MOUNT_SCOPE
            .with(|slot| slot.borrow_mut().take())
            .map_or(-1, |scope| finish(archive_slot, scope, wait))
    }))
    .unwrap_or(0)
}
