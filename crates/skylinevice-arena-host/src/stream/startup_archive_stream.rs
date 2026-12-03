//! Streaming state shared by startup reads and arena publication.
use crate::engine_streaming::{EngineStreaming, MountedArchive};
use crate::startup_apr_bank::StartupAprBank;
use crate::streaming_memory::{Reservation, StartupStreamingMemory};
use std::convert::Infallible;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

pub(crate) static STREAMING_MEMORY: Mutex<StartupStreamingMemory<Infallible>> =
    Mutex::new(StartupStreamingMemory::new());

// The arena supplies its publication sidecar through the same mutex so that
// catalog publication, backing retirement and FIFO updates remain atomic.
pub(crate) type ArchiveSlot<S> = Mutex<Option<ArchiveStream<S>>>;

pub(crate) struct ArchiveStream<S> {
    pub(crate) device: NonZeroUsize,
    pub(crate) worker: std::thread::ThreadId,
    pub(crate) bank: StartupAprBank,
    // The pinned cold publication lends no CPU view or raw slab address.
    // Mounted reads and catalogs allocate their own destinations.
    pub(crate) backing: Option<Reservation>,
    pub(crate) mounted: Option<MountedStartupMember>,
    pub(crate) native_fxdb_archive: Option<(EngineStreaming, MountedArchive)>,
    pub(crate) composition: S,
}

pub(crate) struct MountedStartupMember {
    pub(crate) stream: usize,
    pub(crate) device: usize,
    pub(crate) handle: usize,
    pub(crate) expected_path: String,
    pub(crate) opened_path: String,
    pub(crate) logical_len: usize,
}

pub(crate) static MOUNTED_EFFECT_READ: AtomicBool = AtomicBool::new(false);

pub(crate) const STARTUP_ARCHIVE_BYTES: u64 = 0x1900_0000;
