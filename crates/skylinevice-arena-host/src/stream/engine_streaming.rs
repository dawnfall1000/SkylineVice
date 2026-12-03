//! Engine archive requests and FIFO publication. IOCP reaps each read independently.

use std::collections::VecDeque;
use std::io;
use std::os::windows::io::FromRawHandle;
#[cfg(test)]
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::task::Poll;
use std::time::Instant;

use skylinevice_native_streaming::{
    Archive, IocpReader, Limits, ReadCompletion, ReadOutcome, RequestId,
};

use crate::startup_apr_bank::{
    AdmissionError, BankError, BankProgress, CompletionDependency, OperationFailure,
    OperationReceipt, StartupAprBank,
};
use crate::stream_decode::{CpuDecoder, GDeflateTile};

const PENDING: u8 = 0;
const READY: u8 = 1;
const FAILED: u8 = 2;

#[derive(Clone, Debug)]
pub struct MountedArchive {
    pub file_id: u32,
    bytes: u64,
    handle: Archive,
}

/// Loader lookup for the provider bridge. Declared locally so this module
/// depends on no sibling system; the signatures match the host shims.
mod kernel32 {
    use std::ffi::{c_char, c_void};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub(super) fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        pub(super) fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
    }
}

/// Open the provider's actual loose APR backing. Supply both fields from the
/// same live mounted source and retain its generation through consumption.
/// The returned file is freshly opened with FILE_FLAG_OVERLAPPED.
pub(crate) fn open_registered_apr_file(file_id: u32, bytes: u64) -> io::Result<std::fs::File> {
    type OpenRegistered = unsafe extern "system" fn(u32, u64) -> *mut std::ffi::c_void;
    let provider = unsafe { kernel32::GetModuleHandleA(c"libkernel.prx".as_ptr()) };
    if provider.is_null() {
        return Err(io::Error::other("missing APR provider"));
    }
    let symbol = unsafe {
        kernel32::GetProcAddress(
            provider,
            c"skylinevice_open_registered_apr_backing_nid_no_patch".as_ptr(),
        )
    };
    if symbol.is_null() {
        return Err(io::Error::other(
            "APR provider lacks physical backing bridge",
        ));
    }
    let open: OpenRegistered = unsafe { std::mem::transmute(symbol) };
    let raw = unsafe { open(file_id, bytes) };
    if raw.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "provider refused loose APR backing or its mounted length changed",
        ));
    }
    // The bridge transfers a fresh handle and checks its length in place.
    Ok(unsafe { std::fs::File::from_raw_handle(raw) })
}

#[derive(Debug)]
pub enum Codec {
    Raw,
    /// Validated independent GDeflate 1.0 tiles from the producer's format.
    GDeflate(Vec<GDeflateTile>),
}

impl Codec {
    fn valid(&self, encoded: u64, decoded: u64) -> bool {
        let Self::GDeflate(tiles) = self else {
            return encoded == decoded;
        };
        let mut input_end = 0;
        let mut output_end = 0_u64;
        for tile in tiles {
            let Some(source_end) = tile.source_offset.checked_add(tile.compressed_size) else {
                return false;
            };
            let Some(destination_end) = output_end.checked_add(tile.decompressed_size) else {
                return false;
            };
            if tile.source_offset < input_end
                || source_end > encoded
                || tile.destination_offset != output_end
                || destination_end > decoded
                || tile.compressed_size == 0
                || !(1..=65536).contains(&tile.decompressed_size)
            {
                return false;
            }
            input_end = source_end;
            output_end = destination_end;
        }
        decoded != 0 && output_end == decoded
    }

    fn decode(self, bytes: Vec<u8>, decoded_bytes: usize) -> anyhow::Result<Vec<u8>> {
        let Self::GDeflate(tiles) = self else {
            return Ok(bytes);
        };
        let mut decoded = Vec::new();
        decoded.try_reserve_exact(decoded_bytes)?;
        decoded.resize(decoded_bytes, 0);
        let mut decoder = CpuDecoder::new()?;
        for tile in tiles {
            let source = tile.source_offset as usize;
            let destination = tile.destination_offset as usize;
            decoder.decode_tile(
                &bytes[source..source + tile.compressed_size as usize],
                &mut decoded[destination..destination + tile.decompressed_size as usize],
            )?;
        }
        Ok(decoded)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Layout {
    LinearBytes,
}

#[derive(Debug)]
pub struct CpuDestination {
    pub generation: u64,
    bytes: Vec<u8>,
}

impl CpuDestination {
    pub fn new(generation: u64, bytes: Vec<u8>) -> Self {
        Self { generation, bytes }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

#[derive(Debug)]
pub struct ReadRequest {
    pub archive: MountedArchive,
    pub offset: u64,
    pub stored_bytes: usize,
    pub decoded_bytes: usize,
    pub codec: Codec,
    pub layout: Layout,
    pub priority: u8,
    pub first_use: Instant,
    pub dependencies: Vec<ReadTicket>,
    pub destination: CpuDestination,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    #[test]
    fn shared_bank_retirement_keeps_each_read_result_for_its_owner() -> anyhow::Result<()> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("skylinevice-shared-{}-{stamp}", std::process::id()));
        fs::write(&path, b"abcd")?;
        let result = (|| -> anyhow::Result<()> {
            let mut bank = StartupAprBank::initialize().unwrap();
            let limits = Limits {
                max_requests: 2,
                max_bytes: 16,
            };
            let mut first = EngineStreaming::new(limits)?;
            let mut second = EngineStreaming::new(limits)?;
            let request = |archive, offset| ReadRequest {
                archive,
                offset,
                stored_bytes: 2,
                decoded_bytes: 2,
                codec: Codec::Raw,
                layout: Layout::LinearBytes,
                priority: 1,
                first_use: Instant::now(),
                dependencies: vec![],
                destination: CpuDestination::new(offset, vec![0; 2]),
            };
            let archive = first.mount(1, &path, 4)?;
            let next_archive = second.mount(1, &path, 4)?;
            let first_ticket = first.enqueue(&mut bank, request(archive, 0)).unwrap();
            let second_ticket = second.enqueue(&mut bank, request(next_archive, 2)).unwrap();
            second.pump()?;
            while second_ticket.status.load(Ordering::Acquire) == PENDING {
                assert!(second.wait_for_io()?);
            }
            assert!(second.retire(&mut bank).is_none());
            assert_eq!(bank.completed_serial(), 0);

            first.pump()?;
            while first_ticket.status.load(Ordering::Acquire) == PENDING {
                assert!(first.wait_for_io()?);
            }
            let later = second.retire(&mut bank).unwrap();
            assert_eq!(later.destination.into_bytes(), b"cd");
            assert_eq!(bank.completed_serial(), second_ticket.serial());
            assert_eq!(first.charged_bytes, 2);
            let earlier = first.retire(&mut bank).unwrap();
            assert_eq!(earlier.destination.into_bytes(), b"ab");
            assert_eq!(first.charged_bytes, 0);
            assert_eq!(bank.in_flight_bytes(), 0);
            Ok(())
        })();
        fs::remove_file(path)?;
        result
    }

    #[test]
    fn schedules_by_priority_and_retires_dependency_results_in_fifo() -> anyhow::Result<()> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("skylinevice-stream-{}-{stamp}", std::process::id()));
        fs::write(&path, b"abcdefgh")?;
        let result = (|| -> anyhow::Result<()> {
            let mut bank = StartupAprBank::initialize().unwrap();
            let mut engine = EngineStreaming::new(Limits {
                max_requests: 4,
                max_bytes: 64,
            })?;
            let archive = engine.mount(1, &path, 8)?;
            let now = Instant::now();
            let request = |offset, priority, first_use, dependencies| ReadRequest {
                archive: archive.clone(),
                offset,
                stored_bytes: 2,
                decoded_bytes: 2,
                codec: Codec::Raw,
                layout: Layout::LinearBytes,
                priority,
                first_use,
                dependencies,
                destination: CpuDestination::new(offset, vec![0; 2]),
            };
            let first = engine
                .enqueue(&mut bank, request(0, 1, now, vec![]))
                .unwrap();
            let second = engine
                .enqueue(
                    &mut bank,
                    request(2, 2, now + Duration::from_secs(1), vec![]),
                )
                .unwrap();
            let third = engine
                .enqueue(&mut bank, request(4, 2, now, vec![]))
                .unwrap();
            let fourth = engine
                .enqueue(&mut bank, request(6, 3, now, vec![second.clone()]))
                .unwrap();
            engine.pump()?;
            assert_eq!(
                engine
                    .active
                    .iter()
                    .map(|job| job.ticket.serial())
                    .collect::<Vec<_>>(),
                [third.serial(), second.serial(), first.serial()]
            );
            assert!(engine.cancel(&second));
            for ticket in [&first, &second, &third, &fourth] {
                let receipt = loop {
                    engine.pump()?;
                    if let Some(receipt) = engine.retire(&mut bank) {
                        break receipt;
                    }
                    assert!(engine.wait_for_io()?);
                };
                assert_eq!(receipt.serial, ticket.serial());
                match ticket.serial() {
                    serial if serial == first.serial() => {
                        assert_eq!(receipt.destination.into_bytes(), b"ab")
                    }
                    serial if serial == second.serial() => assert!(matches!(
                        receipt.status,
                        ReadStatus::Io(ReadOutcome::Cancelled)
                    )),
                    serial if serial == third.serial() => {
                        assert_eq!(receipt.destination.into_bytes(), b"ef")
                    }
                    _ => assert!(matches!(receipt.status, ReadStatus::DependencyFailed)),
                }
            }
            assert_eq!(bank.in_flight_bytes(), 0);
            Ok(())
        })();
        fs::remove_file(path)?;
        result
    }
}

#[derive(Clone, Debug)]
pub struct ReadTicket {
    serial: u64,
    status: Arc<AtomicU8>,
    progress: Arc<BankProgress>,
}

impl ReadTicket {
    pub fn serial(&self) -> u64 {
        self.serial
    }
}

struct Dependency(ReadTicket);

// The bank polls this only after the platform owns the operation. Status is
// released after IOCP returns the destination and its final status.
unsafe impl CompletionDependency for Dependency {
    fn poll_completion(&mut self) -> Poll<Result<(), OperationFailure>> {
        match self.0.status.load(Ordering::Acquire) {
            PENDING => Poll::Pending,
            READY => Poll::Ready(Ok(())),
            _ => Poll::Ready(Err(OperationFailure(1))),
        }
    }
}

struct Queued {
    ticket: ReadTicket,
    request: ReadRequest,
}

struct Active {
    ticket: ReadTicket,
    io_id: RequestId,
    generation: u64,
    codec: Codec,
    decoded_bytes: usize,
    cancelled: bool,
}

#[derive(Debug)]
pub enum ReadStatus {
    Io(ReadOutcome),
    DependencyFailed,
    CancelledBeforeSubmission,
    SubmissionFailed(io::Error),
    DecodeFailed(anyhow::Error),
}

pub struct RetiredRead {
    pub serial: u64,
    pub destination: CpuDestination,
    pub transferred: u32,
    pub status: ReadStatus,
    pub io_reaped_at: Option<Instant>,
    pub ready_at: Instant,
}

#[derive(Debug)]
pub enum QueueError {
    InvalidRange,
    Backpressure,
    WrongBank,
    Bank(BankError),
}

pub struct EngineStreaming {
    reader: IocpReader<Vec<u8>>,
    limits: Limits,
    waiting: Vec<Queued>,
    active: Vec<Active>,
    completed: Vec<RetiredRead>,
    order: VecDeque<(u64, usize)>,
    charged_bytes: usize,
    bank_id: Option<u64>,
}

impl EngineStreaming {
    pub fn new(limits: Limits) -> io::Result<Self> {
        Ok(Self {
            reader: IocpReader::new(limits)?,
            limits,
            waiting: Vec::new(),
            active: Vec::new(),
            completed: Vec::new(),
            order: VecDeque::new(),
            charged_bytes: 0,
            bank_id: None,
        })
    }

    /// The caller resolves the exact backing from the mounted stream before
    /// opening it, and supplies the registered size for that backing.
    #[cfg(test)]
    pub fn mount(&self, file_id: u32, path: &Path, bytes: u64) -> io::Result<MountedArchive> {
        if path.metadata()?.len() != bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "archive size changed",
            ));
        }
        Ok(MountedArchive {
            file_id,
            bytes,
            handle: self.reader.open(path)?,
        })
    }

    /// Open the pinned provider's actual loose APR backing. Supply the ID and
    /// length from the same live mounted source, retaining that source and its
    /// generation through the read. Offsets must remain the stock raw offsets.
    pub fn mount_registered_apr(&self, file_id: u32, bytes: u64) -> io::Result<MountedArchive> {
        let file = open_registered_apr_file(file_id, bytes)?;
        // The provider transfers sole control of an unassociated handle.
        let handle = unsafe { self.reader.register_overlapped(file) }?;
        Ok(MountedArchive {
            file_id,
            bytes,
            handle,
        })
    }

    /// Use the same command bank for admit and retire. A caller returns its
    /// destination on admission failure, and sees accepted output in FIFO order.
    pub fn enqueue(
        &mut self,
        bank: &mut StartupAprBank,
        request: ReadRequest,
    ) -> Result<ReadTicket, Box<(QueueError, ReadRequest)>> {
        let bytes = request.stored_bytes;
        if self.bank_id.is_some_and(|id| id != bank.identity()) {
            return Err(Box::new((QueueError::WrongBank, request)));
        }
        if bytes == 0
            || u32::try_from(bytes).is_err()
            || !request
                .codec
                .valid(bytes as u64, request.decoded_bytes as u64)
            || request.destination.bytes.len() < bytes
            || request
                .offset
                .checked_add(bytes as u64)
                .is_none_or(|end| end > request.archive.bytes)
        {
            return Err(Box::new((QueueError::InvalidRange, request)));
        }
        let request_charge = request.destination.bytes.capacity().checked_add(
            if matches!(request.codec, Codec::GDeflate(_)) {
                request.decoded_bytes
            } else {
                0
            },
        );
        let charge = request_charge.and_then(|charge| self.charged_bytes.checked_add(charge));
        let Some(charge) = charge.filter(|charge| *charge <= self.limits.max_bytes) else {
            return Err(Box::new((QueueError::Backpressure, request)));
        };
        if self.order.len() == self.limits.max_requests {
            return Err(Box::new((QueueError::Backpressure, request)));
        }
        let lane = match bank.reserve_shared_lane() {
            Ok(lane) => lane,
            Err(error) => return Err(Box::new((QueueError::Bank(error), request))),
        };
        let ticket = ReadTicket {
            serial: lane.serial(),
            status: Arc::new(AtomicU8::new(PENDING)),
            progress: bank.progress(),
        };
        let admission = bank.admit_operation(lane, bytes as u64, |key| {
            let receipt =
                unsafe { OperationReceipt::registered(key, Box::new(Dependency(ticket.clone()))) };
            Ok::<_, std::convert::Infallible>((receipt, ()))
        });
        if let Err(AdmissionError::Bank(error)) = admission {
            bank.cancel_empty(lane)
                .expect("failed engine read admission has no receipts");
            return Err(Box::new((QueueError::Bank(error), request)));
        }
        bank.submit(lane)
            .expect("engine read was admitted to its reserved lane");
        self.bank_id = Some(bank.identity());
        self.order
            .push_back((ticket.serial, charge - self.charged_bytes));
        self.charged_bytes = charge;
        self.waiting.push(Queued {
            ticket: ticket.clone(),
            request,
        });
        Ok(ticket)
    }

    pub fn pump(&mut self) -> io::Result<()> {
        loop {
            let completion = self.reader.poll();
            let Some(done) = self.check_completion_source(completion)? else {
                break;
            };
            self.complete_io(done);
        }
        while let Some(index) = self
            .waiting
            .iter()
            .enumerate()
            .filter(|(_, job)| {
                job.request
                    .dependencies
                    .iter()
                    .all(|dep| dep.status.load(Ordering::Acquire) != PENDING)
            })
            .min_by_key(|(_, job)| {
                (
                    std::cmp::Reverse(job.request.priority),
                    job.request.first_use,
                    job.ticket.serial,
                )
            })
            .map(|(index, _)| index)
        {
            let Queued {
                ticket,
                mut request,
            } = self.waiting.swap_remove(index);
            if request
                .dependencies
                .iter()
                .any(|dep| dep.status.load(Ordering::Acquire) == FAILED)
            {
                self.finish(ticket, request.destination, 0, ReadStatus::DependencyFailed);
                continue;
            }
            match self.reader.read_into(
                &request.archive.handle,
                request.offset,
                request.stored_bytes,
                std::mem::take(&mut request.destination.bytes),
            ) {
                Ok(io_id) => self.active.push(Active {
                    ticket,
                    io_id,
                    generation: request.destination.generation,
                    codec: request.codec,
                    decoded_bytes: request.decoded_bytes,
                    cancelled: false,
                }),
                Err(error) if error.error.kind() == io::ErrorKind::WouldBlock => {
                    request.destination.bytes = error.destination;
                    self.waiting.push(Queued { ticket, request });
                    break;
                }
                Err(error) => {
                    request.destination.bytes = error.destination;
                    self.finish(
                        ticket,
                        request.destination,
                        0,
                        ReadStatus::SubmissionFailed(error.error),
                    );
                }
            }
        }
        Ok(())
    }

    /// Block for one platform receipt after submitting eligible work.
    /// Only synchronous startup callers may use this method.
    pub fn wait_for_io(&mut self) -> io::Result<bool> {
        let completion = self.reader.wait_completion();
        let Some(done) = self.check_completion_source(completion)? else {
            return Ok(false);
        };
        self.complete_io(done);
        Ok(true)
    }

    fn check_completion_source(
        &self,
        completion: io::Result<Option<ReadCompletion<Vec<u8>>>>,
    ) -> io::Result<Option<ReadCompletion<Vec<u8>>>> {
        if completion.is_err()
            && let Some(operation) = self.active.first()
        {
            operation.ticket.progress.fail_source();
        }
        completion
    }

    fn complete_io(&mut self, done: ReadCompletion<Vec<u8>>) {
        let io_reaped_at = Instant::now();
        let index = self
            .active
            .iter()
            .position(|active| active.io_id == done.id)
            .expect("IOCP operation belongs to this scheduler");
        let active = self.active.swap_remove(index);
        let (bytes, status) = if active.cancelled {
            (done.destination, ReadStatus::Io(ReadOutcome::Cancelled))
        } else if matches!(done.outcome, ReadOutcome::Complete) {
            match active.codec.decode(done.destination, active.decoded_bytes) {
                Ok(bytes) => (bytes, ReadStatus::Io(ReadOutcome::Complete)),
                Err(error) => (Vec::new(), ReadStatus::DecodeFailed(error)),
            }
        } else {
            (done.destination, ReadStatus::Io(done.outcome))
        };
        self.finish_at(
            active.ticket,
            CpuDestination::new(active.generation, bytes),
            done.transferred,
            status,
            Some(io_reaped_at),
        );
    }

    pub fn cancel(&mut self, ticket: &ReadTicket) -> bool {
        if let Some(index) = self
            .waiting
            .iter()
            .position(|job| Arc::ptr_eq(&job.ticket.status, &ticket.status))
        {
            let job = self.waiting.swap_remove(index);
            self.finish(
                job.ticket,
                job.request.destination,
                0,
                ReadStatus::CancelledBeforeSubmission,
            );
            return true;
        }
        let Some(job) = self
            .active
            .iter_mut()
            .find(|job| Arc::ptr_eq(&job.ticket.status, &ticket.status))
        else {
            return false;
        };
        job.cancelled = true;
        self.reader.cancel(job.io_id);
        true
    }

    /// Pending lanes keep their byte budget until the FIFO consumer can reap them.
    pub fn retire(&mut self, bank: &mut StartupAprBank) -> Option<RetiredRead> {
        if self.bank_id != Some(bank.identity()) {
            return None;
        }
        let &(serial, bytes) = self.order.front()?;
        let index = self
            .completed
            .iter()
            .position(|read| read.serial == serial)?;
        if !bank.advance_completed_through(serial) {
            return None;
        }
        self.order.pop_front();
        self.charged_bytes -= bytes;
        Some(self.completed.swap_remove(index))
    }

    fn finish(
        &mut self,
        ticket: ReadTicket,
        destination: CpuDestination,
        transferred: u32,
        status: ReadStatus,
    ) {
        self.finish_at(ticket, destination, transferred, status, None);
    }

    fn finish_at(
        &mut self,
        ticket: ReadTicket,
        destination: CpuDestination,
        transferred: u32,
        status: ReadStatus,
        io_reaped_at: Option<Instant>,
    ) {
        let value = if matches!(status, ReadStatus::Io(ReadOutcome::Complete)) {
            READY
        } else {
            FAILED
        };
        self.completed.push(RetiredRead {
            serial: ticket.serial,
            destination,
            transferred,
            status,
            io_reaped_at,
            ready_at: Instant::now(),
        });
        ticket.status.store(value, Ordering::Release);
        ticket.progress.notify();
    }
}
