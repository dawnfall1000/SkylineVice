//! Typed archive/range/receipt reads for batched mount payloads.
//!
//! The mount owner records rows (stock read callback, APR file id and size, byte range and
//! destination), opens one overlapped IOCP batch over the registered APR files, and receives
//! one `PayloadStatus` receipt per row. Rows are submitted in recorded order; completions are
//! matched by request id and published into the original destination only on exact success.
//! IOCP owns host staging until each completion is reaped, including after a failed or lost
//! completion; a lost completion leaves its receipt pending and the batch reports `Err(())`.
//! Rows without an archive backing (or without a reader) take the stock provider read.

use crate::engine_streaming::open_registered_apr_file;
use crate::startup_apr_bank::{CompletionDependency, OperationFailure};
use skylinevice_native_streaming::{Archive, IocpReader, Limits, ReadOutcome, RequestId};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::Poll;

const PENDING: u8 = 0;
const COMPLETE: u8 = 1;
const FAILED: u8 = 2;

/// Stock read used when a row has no archive backing.
pub type StockRead = unsafe extern "sysv64-unwind" fn(u32, *mut u8, u64, u64) -> bool;

/// One recorded archive range and its destination.
pub struct PayloadRead {
    pub stock: StockRead,
    pub file_id: u32,
    pub backing_bytes: u64,
    pub offset: u64,
    pub destination: *mut u8,
    pub bytes: u32,
}

/// Row completion state shared between the reader and the bank receipt.
#[derive(Clone)]
pub struct PayloadStatus(Arc<AtomicU8>);

impl PayloadStatus {
    pub fn new() -> Self {
        Self(Arc::new(AtomicU8::new(PENDING)))
    }

    /// Bank completion dependency observing this row.
    pub fn receipt(&self) -> PayloadReceipt {
        PayloadReceipt(Arc::clone(&self.0))
    }

    pub fn fail(&self) {
        self.0.store(FAILED, Ordering::Release);
    }

    fn complete(&self, success: bool) {
        self.0
            .store(if success { COMPLETE } else { FAILED }, Ordering::Release);
    }

    fn is_complete(&self) -> bool {
        self.0.load(Ordering::Acquire) == COMPLETE
    }
}

impl Default for PayloadStatus {
    fn default() -> Self {
        Self::new()
    }
}

pub struct PayloadReceipt(Arc<AtomicU8>);

// IOCP owns host staging through reaping. A successful receipt becomes
// observable only after publication into the original mount destination.
unsafe impl CompletionDependency for PayloadReceipt {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self.0.load(Ordering::Acquire) {
            PENDING => Poll::Pending,
            COMPLETE => Poll::Ready(Ok(())),
            _ => Poll::Ready(Err(OperationFailure(1))),
        }
    }
}

#[derive(Default)]
pub struct BackendCounts {
    pub iocp: usize,
    pub provider: usize,
}

type Backing = (u32, u64, Option<Archive>);

/// One IOCP batch with its resolved archive backings, one per row in order.
pub struct PayloadBatch {
    reader: Option<IocpReader<Vec<u8>>>,
    backings: Vec<Option<Archive>>,
}

impl PayloadBatch {
    /// Opens the reader only when `enabled` and `rows` is non-empty, then resolves each
    /// row's registered APR file once per (file id, backing size).
    pub fn open(enabled: bool, rows: &[PayloadRead], byte_budget: u64) -> Self {
        let reader = if enabled && !rows.is_empty() {
            IocpReader::new(Limits {
                max_requests: rows.len(),
                max_bytes: byte_budget as usize,
            })
            .ok()
        } else {
            None
        };
        let mut archives = Vec::with_capacity(rows.len());
        let backings = rows
            .iter()
            .map(|row| {
                reader
                    .as_ref()
                    .and_then(|reader| resolve_backing(reader, &mut archives, row))
            })
            .collect();
        Self { reader, backings }
    }

    /// Submits rows in recorded order, then reaps completions. `Err(())` means a
    /// receipt is still pending after the port ended or failed.
    pub fn perform(
        self,
        rows: &[PayloadRead],
        statuses: &[PayloadStatus],
        counts: &mut BackendCounts,
    ) -> Result<bool, ()> {
        perform_reads(self.reader, rows, &self.backings, statuses, counts)
    }
}

fn resolve_backing(
    reader: &IocpReader<Vec<u8>>,
    archives: &mut Vec<Backing>,
    row: &PayloadRead,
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

fn read_stock(row: &PayloadRead) -> bool {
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

fn perform_reads(
    mut reader: Option<IocpReader<Vec<u8>>>,
    rows: &[PayloadRead],
    backings: &[Option<Archive>],
    statuses: &[PayloadStatus],
    counts: &mut BackendCounts,
) -> Result<bool, ()> {
    let trace_rows = std::env::var_os("SKYLINEVICE_TRACE_STARTUP_HEADER_ROWS").is_some();
    let mut pending = Vec::<(RequestId, usize)>::with_capacity(rows.len());
    for (index, ((row, archive), status)) in rows.iter().zip(backings).zip(statuses).enumerate() {
        let (Some(reader), Some(archive)) = (reader.as_mut(), archive) else {
            counts.provider += 1;
            let success = read_stock(row);
            status.complete(success);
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
            status.fail();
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
                status.fail();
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
            statuses[index].complete(success);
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
    Ok(statuses.iter().all(PayloadStatus::is_complete))
}
