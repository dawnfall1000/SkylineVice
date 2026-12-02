use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{addr_of, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak, mpsc};
use std::thread;

use windows_sys::Win32::Foundation::{
    ERROR_HANDLE_EOF, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile};
use windows_sys::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED, OVERLAPPED_0_0,
    PostQueuedCompletionStatus,
};

/// Exclusive ownership of a destination that Windows can write into.
///
/// # Safety
///
/// `writable_ptr` must address at least `writable_len` contiguous writable bytes.
/// Those bytes must remain addressable and exclusively available for Windows to
/// write until the destination is returned in a completion or dropped. Moving
/// ownership, including between threads, must preserve this guarantee. A mapped
/// buffer implementation must own its mapping or lease and prevent concurrent
/// CPU/GPU access to the region for the duration of the request. The reader
/// obtains the pointer once and only exposes the destination after I/O ends.
pub unsafe trait ReadDestination: Send + 'static {
    fn writable_len(&self) -> usize;
    fn writable_ptr(&mut self) -> *mut u8;
}

// The Vec owns its heap allocation, and the reader never changes its length
// or capacity while Windows is using the pointer.
unsafe impl ReadDestination for Vec<u8> {
    fn writable_len(&self) -> usize {
        self.len()
    }

    fn writable_ptr(&mut self) -> *mut u8 {
        self.as_mut_ptr()
    }
}

// The boxed slice owns its heap allocation. It stays in the same boxed
// operation from pointer acquisition until Windows is done with it.
unsafe impl ReadDestination for Box<[u8]> {
    fn writable_len(&self) -> usize {
        self.len()
    }

    fn writable_ptr(&mut self) -> *mut u8 {
        self.as_mut().as_mut_ptr()
    }
}

/// A persistent overlapped handle associated with the reader that opened it.
#[derive(Clone, Debug)]
pub struct Archive {
    file: Arc<File>,
    port: Weak<Port>,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_requests: usize,
    pub max_bytes: usize,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RequestId(u64);

#[derive(Debug)]
pub struct SubmitError<D> {
    pub error: io::Error,
    pub destination: D,
}

#[derive(Debug)]
pub enum ReadOutcome {
    Complete,
    ShortRead,
    EndOfFile,
    Cancelled,
    Failed(io::Error),
}

#[derive(Debug)]
pub struct ReadCompletion<D> {
    pub id: RequestId,
    pub offset: u64,
    pub requested: u32,
    /// Length of the valid prefix on a complete or short read.
    pub transferred: u32,
    pub outcome: ReadOutcome,
    pub destination: D,
}

#[derive(Clone, Copy, Debug)]
pub enum Shutdown {
    Drain,
    Cancel,
}

/// One submission and completion owner backed by a dedicated I/O thread.
///
/// Admission counts requested bytes and includes queued, in-flight, and
/// uncollected completions. File opens and port setup belong off the frame path.
/// Submission, polling, cancellation, and shutdown never wait for disk I/O.
pub struct IocpReader<D: ReadDestination> {
    port: Arc<Port>,
    commands: Option<mpsc::Sender<Command<D>>>,
    completions: mpsc::Receiver<io::Result<ReadCompletion<D>>>,
    limits: Limits,
    admitted: HashMap<RequestId, bool>,
    admitted_bytes: usize,
    next_id: u64,
}

impl<D: ReadDestination> IocpReader<D> {
    pub fn new(limits: Limits) -> io::Result<Self> {
        if limits.max_requests == 0 || limits.max_bytes == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "zero IOCP limit",
            ));
        }
        let handle = unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, null_mut(), 0, 1) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let port = Arc::new(Port {
            handle: unsafe { OwnedHandle::from_raw_handle(handle) },
            wake_pending: AtomicBool::new(false),
        });
        let (commands, command_rx) = mpsc::channel();
        let (completion_tx, completions) = mpsc::channel();
        let worker_port = Arc::clone(&port);
        thread::Builder::new()
            .name("archive-iocp".into())
            .spawn(move || {
                if let Err(error) = worker(&worker_port, command_rx, &completion_tx) {
                    let _ = completion_tx.send(Err(error));
                }
            })?;
        Ok(Self {
            port,
            commands: Some(commands),
            completions,
            limits,
            admitted: HashMap::new(),
            admitted_bytes: 0,
            next_id: 0,
        })
    }

    /// Open once at mount time and reuse the returned handle for positional reads.
    pub fn open(&self, path: impl AsRef<Path>) -> io::Result<Archive> {
        if self.commands.is_none() {
            return Err(closed());
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)?;
        // This is a freshly opened, privately owned overlapped file.
        unsafe { self.register_overlapped(file) }
    }

    /// Associate a provider-opened file with this reader, consuming the handle.
    ///
    /// # Safety
    /// The caller must pass a dedicated file handle opened with
    /// `FILE_FLAG_OVERLAPPED`, with no outstanding I/O, port association or
    /// completion notification mode changes. The caller must transfer sole
    /// control of I/O on the handle to this reader.
    pub unsafe fn register_overlapped(&self, file: File) -> io::Result<Archive> {
        if self.commands.is_none() {
            return Err(closed());
        }
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "archive must be a file",
            ));
        }
        let result = unsafe {
            CreateIoCompletionPort(file.as_raw_handle(), self.port.handle.as_raw_handle(), 0, 0)
        };
        if result.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Archive {
            file: Arc::new(file),
            port: Arc::downgrade(&self.port),
        })
    }

    /// Queue a read into the first `len` bytes of the destination. On admission
    /// failure the caller gets the destination back. WouldBlock means polling
    /// a completion can free admission capacity.
    pub fn read_into(
        &mut self,
        archive: &Archive,
        offset: u64,
        len: usize,
        destination: D,
    ) -> Result<RequestId, SubmitError<D>> {
        let (len, new_total, id, next_id) = match self.admit(archive, offset, len, &destination) {
            Ok(admission) => admission,
            Err(error) => return Err(SubmitError { error, destination }),
        };
        let request = Request {
            id,
            file: Arc::clone(&archive.file),
            offset,
            len,
            destination,
        };
        let commands = self.commands.as_ref().expect("admission checks shutdown");
        if let Err(mpsc::SendError(Command::Read(request))) = commands.send(Command::Read(request))
        {
            return Err(SubmitError {
                error: closed(),
                destination: request.destination,
            });
        }
        self.next_id = next_id;
        self.admitted.insert(id, false);
        self.admitted_bytes = new_total;
        self.port.wake();
        Ok(id)
    }

    fn admit(
        &self,
        archive: &Archive,
        offset: u64,
        len: usize,
        destination: &D,
    ) -> io::Result<(u32, usize, RequestId, u64)> {
        if self.commands.is_none() {
            return Err(closed());
        }
        if !archive.port.ptr_eq(&Arc::downgrade(&self.port)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "archive belongs to another port",
            ));
        }
        let count = u32::try_from(len)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "read exceeds Win32 size"))?;
        if len > destination.writable_len()
            || len > self.limits.max_bytes
            || offset > i64::MAX as u64 - u64::from(count)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid archive read range",
            ));
        }
        let new_total = self.admitted_bytes.checked_add(len);
        let Some(new_total) = new_total.filter(|&total| {
            total <= self.limits.max_bytes && self.admitted.len() < self.limits.max_requests
        }) else {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "IOCP admission is full",
            ));
        };
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| io::Error::other("IOCP request IDs exhausted"))?;
        Ok((count, new_total, RequestId(self.next_id), next_id))
    }

    /// Request best-effort cancellation. True means the request was queued for
    /// cancellation. The final completion still determines the read outcome.
    pub fn cancel(&mut self, id: RequestId) -> bool {
        let (Some(commands), Some(cancel_requested)) = (&self.commands, self.admitted.get_mut(&id))
        else {
            return false;
        };
        if *cancel_requested || commands.send(Command::Cancel(id)).is_err() {
            return false;
        }
        *cancel_requested = true;
        self.port.wake();
        true
    }

    /// Get the next available completion without waiting. There is one receipt
    /// per admitted request, delivered as the I/O thread observes completion.
    pub fn poll(&mut self) -> io::Result<Option<ReadCompletion<D>>> {
        match self.completions.try_recv() {
            Ok(event) => self.collect_completion(event),
            Err(mpsc::TryRecvError::Disconnected) if !self.admitted.is_empty() => Err(closed()),
            Err(_) => Ok(None),
        }
    }

    /// Wait for the next completion when there are outstanding reads. With
    /// no outstanding reads, return immediately with the same result as
    /// [Self::poll]. Use this only from callers that can wait for disk I/O.
    pub fn wait_completion(&mut self) -> io::Result<Option<ReadCompletion<D>>> {
        if self.admitted.is_empty() {
            return self.poll();
        }
        let event = self.completions.recv().map_err(|_| closed())?;
        self.collect_completion(event)
    }

    fn collect_completion(
        &mut self,
        event: io::Result<ReadCompletion<D>>,
    ) -> io::Result<Option<ReadCompletion<D>>> {
        let completion = event?;
        self.admitted.remove(&completion.id);
        self.admitted_bytes -= completion.requested as usize;
        Ok(Some(completion))
    }

    /// Stop admission immediately. Collect completions until `outstanding()` reaches
    /// zero to recover every destination. Drop requests cancellation and
    /// leaves the I/O thread to reap all remaining operations.
    pub fn begin_shutdown(&mut self, mode: Shutdown) {
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Shutdown(mode));
            self.port.wake();
        }
    }

    /// Number of accepted reads whose completion has yet to be collected.
    pub fn outstanding(&self) -> usize {
        self.admitted.len()
    }
}

impl<D: ReadDestination> Drop for IocpReader<D> {
    fn drop(&mut self) {
        self.begin_shutdown(Shutdown::Cancel);
    }
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "archive I/O is closed")
}

#[derive(Debug)]
struct Port {
    handle: OwnedHandle,
    wake_pending: AtomicBool,
}

impl Port {
    fn wake(&self) {
        if self.wake_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let posted =
            unsafe { PostQueuedCompletionStatus(self.handle.as_raw_handle(), 0, 0, null_mut()) };
        if posted == 0 {
            // The worker also polls commands on a finite timeout.
            self.wake_pending.store(false, Ordering::Release);
        }
    }
}

struct Request<D> {
    id: RequestId,
    file: Arc<File>,
    offset: u64,
    len: u32,
    destination: D,
}

enum Command<D> {
    Read(Request<D>),
    Cancel(RequestId),
    Shutdown(Shutdown),
}

#[repr(C)]
struct Operation<D> {
    overlapped: OVERLAPPED,
    request: Request<D>,
}

// Owns the allocation through its raw pointer while Windows can access it.
// Only finish reconstructs the Box. If the worker panics or loses the port,
// leaking the operation also retains the file and destination safely.
struct Pending<D>(*mut Operation<D>);

impl<D> Pending<D> {
    fn cancel(&self) {
        // The file field is disjoint from all storage Windows can write.
        unsafe {
            let file = &*addr_of!((*self.0).request.file);
            CancelIoEx(file.as_raw_handle(), addr_of!((*self.0).overlapped));
        }
    }

    /// Windows has released both pointers, or the operation never started.
    unsafe fn finish(self, transferred: u32, error: Option<io::Error>) -> ReadCompletion<D> {
        let operation = unsafe { Box::from_raw(self.0) };
        complete(operation.request, transferred, error)
    }
}

fn complete<D>(
    request: Request<D>,
    transferred: u32,
    error: Option<io::Error>,
) -> ReadCompletion<D> {
    let (transferred, outcome) = match error {
        Some(error) => (
            0,
            match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_HANDLE_EOF) => ReadOutcome::EndOfFile,
                Some(ERROR_OPERATION_ABORTED) => ReadOutcome::Cancelled,
                _ => ReadOutcome::Failed(error),
            },
        ),
        None if transferred == request.len => (transferred, ReadOutcome::Complete),
        None if transferred == 0 => (0, ReadOutcome::EndOfFile),
        None => (transferred, ReadOutcome::ShortRead),
    };
    ReadCompletion {
        id: request.id,
        offset: request.offset,
        requested: request.len,
        transferred,
        outcome,
        destination: request.destination,
    }
}

fn start<D: ReadDestination>(
    request: Request<D>,
    pending: &mut HashMap<RequestId, Pending<D>>,
) -> Option<ReadCompletion<D>> {
    if request.len == 0 {
        return Some(complete(request, 0, None));
    }
    let id = request.id;
    let len = request.len;
    let handle = request.file.as_raw_handle();
    let mut overlapped = OVERLAPPED::default();
    overlapped.Anonymous.Anonymous = OVERLAPPED_0_0 {
        Offset: request.offset as u32,
        OffsetHigh: (request.offset >> 32) as u32,
    };
    let operation = Box::into_raw(Box::new(Operation {
        overlapped,
        request,
    }));
    pending.insert(id, Pending(operation));
    let result = unsafe {
        let buffer = (*operation).request.destination.writable_ptr();
        // repr(C) puts OVERLAPPED at the beginning of the operation.
        ReadFile(handle, buffer, len, null_mut(), operation.cast())
    };
    if result != 0 {
        // Synchronous success also posts a packet on this port.
        return None;
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_IO_PENDING as i32) {
        return None;
    }
    // A synchronous error other than IO_PENDING produces no completion packet.
    Some(unsafe { pending.remove(&id).unwrap().finish(0, Some(error)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::{ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    struct TestFile(PathBuf);

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn fixture(label: &str) -> io::Result<(TestFile, File)> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "skylinevice-iocp-{label}-{}-{stamp}",
            std::process::id()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok((TestFile(path), file))
    }

    fn collect<D: ReadDestination>(
        reader: &mut IocpReader<D>,
    ) -> io::Result<HashMap<RequestId, ReadCompletion<D>>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut reads = HashMap::new();
        while reader.outstanding() != 0 {
            if let Some(read) = reader.poll()? {
                assert!(reads.insert(read.id, read).is_none());
            } else {
                assert!(Instant::now() < deadline, "timed out draining IOCP");
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(reader.poll()?.is_none());
        Ok(reads)
    }

    #[test]
    fn independent_positional_reads_and_drain() -> io::Result<()> {
        let (archive_path, mut file) = fixture("drain")?;
        file.write_all(b"abcdefghij")?;
        drop(file);

        let mut reader = IocpReader::new(Limits {
            max_requests: 3,
            max_bytes: 10,
        })?;
        assert!(reader.wait_completion()?.is_none());
        let archive = reader.open(&archive_path.0)?;
        let first = reader
            .read_into(&archive, 6, 3, vec![0; 5].into_boxed_slice())
            .unwrap();
        let second = reader
            .read_into(&archive, 8, 4, vec![0; 4].into_boxed_slice())
            .unwrap();
        let rejected = reader
            .read_into(&archive, 0, 4, vec![9; 4].into_boxed_slice())
            .unwrap_err();
        assert_eq!(rejected.error.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(&*rejected.destination, &[9; 4]);
        let eof = reader
            .read_into(&archive, 1 << 32, 1, vec![0; 1].into_boxed_slice())
            .unwrap();
        let rejected = reader
            .read_into(&archive, 0, 1, vec![0; 1].into_boxed_slice())
            .unwrap_err();
        assert_eq!(rejected.error.kind(), io::ErrorKind::WouldBlock);
        let invalid = reader
            .read_into(&archive, u64::MAX, 1, vec![0; 1].into_boxed_slice())
            .unwrap_err();
        assert_eq!(invalid.error.kind(), io::ErrorKind::InvalidInput);

        let reads = collect(&mut reader)?;
        assert!(matches!(reads[&first].outcome, ReadOutcome::Complete));
        assert_eq!(reads[&first].transferred, 3);
        assert_eq!(&*reads[&first].destination, b"ghi\0\0");
        assert!(matches!(reads[&second].outcome, ReadOutcome::ShortRead));
        assert_eq!(reads[&second].transferred, 2);
        assert_eq!(&*reads[&second].destination, b"ij\0\0");
        assert!(matches!(reads[&eof].outcome, ReadOutcome::EndOfFile));
        assert_eq!(reads[&eof].transferred, 0);

        let destination = vec![0; 10].into_boxed_slice();
        let address = destination.as_ptr();
        let last = reader.read_into(&archive, 0, 10, destination).unwrap();
        assert!(reader.cancel(last));
        assert!(!reader.cancel(last));
        // Wait for the worker to reap the operation without collecting its receipt.
        let completion = reader
            .completions
            .recv_timeout(Duration::from_secs(5))
            .expect("worker must reap the cancelled or completed read")?;
        assert_eq!(reader.outstanding(), 1);
        let rejected = reader
            .read_into(&archive, 0, 1, vec![9; 1].into_boxed_slice())
            .unwrap_err();
        assert_eq!(rejected.error.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(&*rejected.destination, &[9]);
        let read = reader.collect_completion(Ok(completion))?.unwrap();
        assert_eq!(read.id, last);
        assert_eq!(read.destination.as_ptr(), address);
        eprintln!("best-effort cancellation receipt: {:?}", read.outcome);
        match read.outcome {
            ReadOutcome::Complete => assert_eq!(&*read.destination, b"abcdefghij"),
            ReadOutcome::Cancelled => assert_eq!(read.transferred, 0),
            ref outcome => panic!("unexpected outcome: {outcome:?}"),
        }
        let retry = reader
            .read_into(&archive, 0, 1, rejected.destination)
            .unwrap();
        reader.begin_shutdown(Shutdown::Drain);
        let rejected = reader
            .read_into(&archive, 0, 1, vec![0; 1].into_boxed_slice())
            .unwrap_err();
        assert_eq!(rejected.error.kind(), io::ErrorKind::BrokenPipe);
        drop(archive);
        let reads = collect(&mut reader)?;
        assert_eq!(&*reads[&retry].destination, b"a");
        assert_eq!(reader.outstanding(), 0);
        assert!(reader.wait_completion()?.is_none());
        Ok(())
    }

    #[test]
    fn reads_overlapping_sparse_ranges_above_four_gib() -> io::Result<()> {
        const OFFSET: u64 = (1 << 32) + 17;
        // winioctl.h; only the test needs this control code.
        const FSCTL_SET_SPARSE: u32 = 0x0009_00c4;
        let (archive_path, mut file) = fixture("sparse")?;
        let mut returned = 0;
        // Synchronous fixture handle, no input or output buffer. Mark sparse
        // before extending the file so an unsupported filesystem stays small.
        if unsafe {
            DeviceIoControl(
                file.as_raw_handle(),
                FSCTL_SET_SPARSE,
                std::ptr::null(),
                0,
                null_mut(),
                0,
                &mut returned,
                null_mut(),
            )
        } == 0
        {
            let error = io::Error::last_os_error();
            if matches!(
                error.raw_os_error().map(|code| code as u32),
                Some(ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED)
            ) {
                eprintln!("skipped sparse IOCP fixture: {error}");
                return Ok(());
            }
            return Err(error);
        }
        // A truncated offset would read distinct bytes, not just a sparse hole.
        file.seek(SeekFrom::Start(17))?;
        file.write_all(b"LOWBYTES")?;
        file.seek(SeekFrom::Start(OFFSET))?;
        file.write_all(b"abcdefgh")?;
        drop(file);

        let mut reader = IocpReader::new(Limits {
            max_requests: 2,
            max_bytes: 12,
        })?;
        let handle = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(&archive_path.0)?;
        // Like the provider handoff, this is a fresh, dedicated overlapped handle.
        let archive = unsafe { reader.register_overlapped(handle) }?;
        let first = reader.read_into(&archive, OFFSET, 6, vec![0; 6]).unwrap();
        let destination = vec![b'!'; 6];
        let address = destination.as_ptr();
        let second = reader
            .read_into(&archive, OFFSET + 5, 6, destination)
            .unwrap();
        assert_eq!(reader.outstanding(), 2);
        drop(archive);

        // Raw IOCP returns completion order, not engine FIFO order.
        let reads = collect(&mut reader)?;
        assert_eq!(reads.len(), 2);
        let full = &reads[&first];
        assert_eq!(
            (full.offset, full.requested, full.transferred),
            (OFFSET, 6, 6)
        );
        assert!(matches!(full.outcome, ReadOutcome::Complete));
        assert_eq!(full.destination, b"abcdef");
        let short = &reads[&second];
        assert_eq!(
            (short.offset, short.requested, short.transferred),
            (OFFSET + 5, 6, 3)
        );
        assert!(matches!(short.outcome, ReadOutcome::ShortRead));
        assert_eq!(short.destination.as_ptr(), address);
        assert_eq!(short.destination, b"fgh!!!");
        eprintln!("verified overlapping sparse reads at offset {OFFSET}");
        Ok(())
    }
}

fn worker<D: ReadDestination>(
    port: &Port,
    commands: mpsc::Receiver<Command<D>>,
    completions: &mpsc::Sender<io::Result<ReadCompletion<D>>>,
) -> io::Result<()> {
    const COMMANDS_PER_BATCH: usize = 64;
    const WAKE_FALLBACK_MS: u32 = 50;

    let mut pending = HashMap::new();
    let mut closing = false;
    let mut process_commands = true;

    loop {
        if process_commands && !closing {
            for _ in 0..COMMANDS_PER_BATCH {
                match commands.try_recv() {
                    Ok(Command::Read(request)) => {
                        if let Some(completion) = start(request, &mut pending) {
                            let _ = completions.send(Ok(completion));
                        }
                    }
                    Ok(Command::Cancel(id)) => {
                        if let Some(operation) = pending.get(&id) {
                            operation.cancel();
                        }
                    }
                    Ok(Command::Shutdown(Shutdown::Drain)) => {
                        closing = true;
                        break;
                    }
                    Ok(Command::Shutdown(Shutdown::Cancel))
                    | Err(mpsc::TryRecvError::Disconnected) => {
                        closing = true;
                        for operation in pending.values() {
                            operation.cancel();
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        process_commands = false;
                        break;
                    }
                }
            }
        }
        if closing && pending.is_empty() {
            return Ok(());
        }

        let timeout = if process_commands && !closing {
            0
        } else {
            WAKE_FALLBACK_MS
        };
        let mut transferred = 0;
        let mut key = 0;
        let mut overlapped = null_mut();
        let result = unsafe {
            GetQueuedCompletionStatus(
                port.handle.as_raw_handle(),
                &mut transferred,
                &mut key,
                &mut overlapped,
                timeout,
            )
        };
        let error = (result == 0).then(io::Error::last_os_error);
        if !overlapped.is_null() {
            // Each native packet carries the pointer from start. The ID is
            // in a disjoint field of that allocation, after the OVERLAPPED.
            let id = unsafe { addr_of!((*overlapped.cast::<Operation<D>>()).request.id).read() };
            let operation = pending.remove(&id).expect("one packet per registered read");
            let completion = unsafe { operation.finish(transferred, error) };
            let _ = completions.send(Ok(completion));
        } else if let Some(error) = error {
            if error.raw_os_error() != Some(WAIT_TIMEOUT as i32) {
                for operation in pending.values() {
                    operation.cancel();
                }
                return Err(error);
            }
            process_commands = true;
        } else {
            port.wake_pending.store(false, Ordering::Release);
            process_commands = true;
        }
    }
}
