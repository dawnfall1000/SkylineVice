//! Streaming state shared by startup reads and arena publication.
use crate::engine_streaming::{EngineStreaming, MountedArchive};
use crate::startup_apr_bank::StartupAprBank;
use crate::streaming_memory::{Reservation, StartupStreamingMemory};
use std::convert::Infallible;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

pub static STREAMING_MEMORY: Mutex<StartupStreamingMemory<Infallible>> =
    Mutex::new(StartupStreamingMemory::new());

// The arena supplies its publication sidecar through the same mutex so that
// catalog publication, backing retirement and FIFO updates remain atomic.
pub type ArchiveSlot<S> = Mutex<Option<ArchiveStream<S>>>;

pub struct ArchiveStream<S> {
    pub device: NonZeroUsize,
    pub worker: std::thread::ThreadId,
    pub bank: StartupAprBank,
    // The pinned cold publication lends no CPU view or raw slab address.
    // Mounted reads and catalogs allocate their own destinations.
    pub backing: Option<Reservation>,
    pub mounted: Option<MountedStartupMember>,
    pub native_fxdb_archive: Option<(EngineStreaming, MountedArchive)>,
    pub composition: S,
}

pub struct MountedStartupMember {
    pub stream: usize,
    pub device: usize,
    pub handle: usize,
    pub expected_path: String,
    pub opened_path: String,
    pub logical_len: usize,
}

pub static MOUNTED_EFFECT_READ: AtomicBool = AtomicBool::new(false);

pub const STARTUP_ARCHIVE_BYTES: u64 = 0x1900_0000;
