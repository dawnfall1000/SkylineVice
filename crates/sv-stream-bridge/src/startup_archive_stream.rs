//! Startup archive composition slot shared by the FXDB capture/decode bridges
//! and arena publication.
//!
//! r152: the title's AppApr bank, its lanes, the startup slab and every
//! archive read run stock on the base. This slot holds only native results
//! (the decoded effect catalogs and the renderer objects built from them),
//! keyed by the startup worker that produced them.

use std::sync::Mutex;

// The arena supplies its publication sidecar through the same mutex so that
// catalog publication and FIFO updates remain atomic.
pub type ArchiveSlot<S> = Mutex<Option<ArchiveStream<S>>>;

pub struct ArchiveStream<S> {
    /// The startup worker that captured the init FXDB stream.
    pub worker: std::thread::ThreadId,
    pub mounted: Option<MountedStartupMember>,
    pub composition: S,
}

impl<S: Default> ArchiveStream<S> {
    /// An empty slot owned by the calling (startup worker) thread.
    pub fn for_current_worker() -> Self {
        Self {
            worker: std::thread::current().id(),
            mounted: None,
            composition: S::default(),
        }
    }
}

/// The stock FXDB stream captured between its size query and its read.
pub struct MountedStartupMember {
    pub stream: usize,
    pub device: usize,
    pub handle: usize,
    pub expected_path: String,
    pub opened_path: String,
    pub logical_len: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_slot_belongs_to_its_worker_and_holds_no_stream() {
        let slot: ArchiveSlot<Vec<u8>> = Mutex::new(None);
        let mut owner = slot.lock().unwrap();
        let archive = owner.get_or_insert_with(ArchiveStream::for_current_worker);
        assert_eq!(archive.worker, std::thread::current().id());
        assert!(archive.mounted.is_none() && archive.composition.is_empty());
    }
}
