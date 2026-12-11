//! S1 LP: native resource lifetime by lease (spec
//! `docs/engine/native-renderer-spec/S1/spec.md` section 1), plus the S1
//! command-plumbing results the game core still observes (frame epoch) and the
//! decision for the console storage branches of the stock release functions.
//!
//! ELF VAs in comments; PE RVA = VA + 0x10000.
//!
//! Protocol (S1 1.3):
//! 1. [`LeaseRegistry::retire`] unpublishes the key synchronously at the
//!    release call (the title frees and may reuse the address immediately) and
//!    drops the registry `Arc`. A second release of an unknown key is logged
//!    once and returns.
//! 2. In-flight protection is the lease graph: recordings retain an `Arc` per
//!    lane (`CompletionLedger::retain`, keyed by the lane counter); views and
//!    aliases hold `Arc<root>`.
//! 3. The owner's `Drop` destroys the Vulkan objects. The ledger never runs it
//!    under its lock (`startup_frame_completion::with_ledger` collects expired
//!    owners and drops them after unlocking).
//!
//! The per-owner maps (texfamily, keyedtarget, typedgrid, rawview, misc,
//! grid roots) stay where they are; `sv-prim::startup_lifetime` fans one
//! retire call out to them. [`LeaseRegistry`] is the generic owner map for new
//! owners and the reference the tests pin the protocol on.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

// ----------------------------------------------------------------- registry

/// Engine object address (S1 1.2: no generation; retire is synchronous).
pub type LifetimeKey = u64;

#[derive(Debug)]
pub enum Retired<T> {
    /// The key was published; this is the registry's `Arc` (drop it outside any owner lock).
    Unpublished(Arc<T>),
    /// Not published: a release of an unknown or already released object.
    Unknown { repeated: bool },
}

impl<T> Retired<T> {
    pub fn was_published(&self) -> bool {
        matches!(self, Self::Unpublished(_))
    }
}

/// Owner map keyed by the engine object address.
pub struct LeaseRegistry<T> {
    name: &'static str,
    live: HashMap<LifetimeKey, Arc<T>>,
    /// Keys released since they were last published (double-release diagnostics only).
    released: HashSet<LifetimeKey>,
    logged: HashSet<LifetimeKey>,
}

const RELEASED_CAP: usize = 1 << 16;

impl<T> LeaseRegistry<T> {
    pub fn new(name: &'static str) -> Self {
        Self { name, live: HashMap::new(), released: HashSet::new(), logged: HashSet::new() }
    }

    /// Publish a fresh lease. A live entry at the same address is replaced and returned
    /// (the creating owner re-described the object); the caller drops it outside its lock.
    pub fn publish(&mut self, key: LifetimeKey, lease: Arc<T>) -> Option<Arc<T>> {
        self.released.remove(&key);
        self.logged.remove(&key);
        self.live.insert(key, lease)
    }

    pub fn lookup(&self, key: LifetimeKey) -> Option<Arc<T>> {
        self.live.get(&key).cloned()
    }

    pub fn contains(&self, key: LifetimeKey) -> bool {
        self.live.contains_key(&key)
    }

    pub fn len(&self) -> usize {
        self.live.len()
    }

    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    /// S1 1.3.1: unpublish now. Idempotent; a repeated release logs once per key.
    pub fn retire(&mut self, key: LifetimeKey) -> Retired<T> {
        if let Some(lease) = self.live.remove(&key) {
            if self.released.len() >= RELEASED_CAP {
                self.released.clear();
                self.logged.clear();
            }
            self.released.insert(key);
            return Retired::Unpublished(lease);
        }
        let repeated = self.released.contains(&key);
        if repeated && self.logged.insert(key) {
            let name = self.name;
            sv_core::startup_guard_log::observe_once("lease double release", key, || {
                format!("{name}: object {key:#x} released again after its lease was retired")
            });
        }
        Retired::Unknown { repeated }
    }

    /// Bulk retire (unload, `ShutdownRetailCRenderer 064DAA70`): O(1) per key, no wait.
    pub fn retire_all(&mut self) -> Vec<Arc<T>> {
        let keys: Vec<_> = self.live.keys().copied().collect();
        keys.into_iter().filter_map(|k| match self.retire(k) {
            Retired::Unpublished(lease) => Some(lease),
            Retired::Unknown { .. } => None,
        }).collect()
    }
}

/// S1 RL2: the stock `lock xadd [obj+0x46], -1` stays stock; the retire cut runs at zero.
/// Mirror for native-counted objects: returns true exactly once, when the count reaches zero.
pub fn release_reference(count: &std::sync::atomic::AtomicU16) -> bool {
    count.fetch_sub(1, Ordering::AcqRel) == 1
}

// --------------------------------------------------------------- transients

/// S1 RL5: transient physical backing requests (keyed by the engine object).
#[derive(Debug)]
pub enum TransientState<T> {
    /// Requested, not yet placed (`byte +17 == 0xFF` is the stock "unplaced" mark's opposite).
    Requested,
    /// Placed: the aliasing range is held by this lease until its last use completes.
    Placed(Arc<T>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum TransientRelease {
    /// A request that was never placed: cancelled, nothing to free.
    Cancelled,
    /// A placed transient: its aliasing range is released (once) when the returned lease drops.
    Released,
    Unknown,
}

pub struct TransientRequests<T> {
    entries: HashMap<LifetimeKey, TransientState<T>>,
}

impl<T> Default for TransientRequests<T> {
    fn default() -> Self {
        Self { entries: HashMap::new() }
    }
}

impl<T> TransientRequests<T> {
    pub fn request(&mut self, key: LifetimeKey) {
        self.entries.entry(key).or_insert(TransientState::Requested);
    }

    pub fn place(&mut self, key: LifetimeKey, lease: Arc<T>) -> Result<(), &'static str> {
        match self.entries.get_mut(&key) {
            Some(slot @ TransientState::Requested) => {
                *slot = TransientState::Placed(lease);
                Ok(())
            }
            Some(TransientState::Placed(_)) => Err("transient request already placed"),
            None => Err("transient placement without a request"),
        }
    }

    pub fn is_placed(&self, key: LifetimeKey) -> bool {
        matches!(self.entries.get(&key), Some(TransientState::Placed(_)))
    }

    /// Release by object key (`RemoveTransientPhysicalBackingRequest 03E935A0` /
    /// `03E934C0` / `WalkDeferredTransientQueue`). The placed lease is handed back so it
    /// drops outside the owner lock; the next user of the range starts `UNDEFINED`.
    pub fn release(&mut self, key: LifetimeKey) -> (TransientRelease, Option<Arc<T>>) {
        match self.entries.remove(&key) {
            Some(TransientState::Requested) => (TransientRelease::Cancelled, None),
            Some(TransientState::Placed(lease)) => (TransientRelease::Released, Some(lease)),
            None => (TransientRelease::Unknown, None),
        }
    }
}

// ---------------------------------------------------- console storage branch

/// Decision at the console storage branch of `ReleaseRetailBufferRoot 00C95770`
/// (00C957FA) and `ReleaseTextureBackingReference 00C87990` (00C87A17), reached
/// with `flags & 4` and a nonzero `+0x18` storage address (S1 1.3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleStorage {
    /// Replay the stock branch: a title-owned allocation through an existing bucket allocator.
    Stock,
    /// A native object: its storage belongs to the native owner (freed at lease drop); skip
    /// both console arms and rejoin after them.
    SkipNative,
    /// Named refusal (AGENTS rule b): stock would dereference absent console state.
    Refuse(&'static str),
}

/// Inputs read from the object and the title globals at the branch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsoleStorageInputs {
    /// `u16 [obj+0x10]`.
    pub flags: u16,
    /// `[obj+0x18]`.
    pub storage: u64,
    /// `RendererLegacyStorageBaseInput 0E3BED90`.
    pub pool_base: u64,
    /// `RendererLegacyStorageOffsetInput 0E3BEDA8` (pool length).
    pub pool_len: u64,
    /// `RenderConfigurationBucketAllocator[flags & 2 ? 0 : 1]` (0E7911B0 / 0E7911C0).
    pub allocator: u64,
    /// The object is owned by a native primitive owner.
    pub native: bool,
}

pub const REFUSE_SEGMENT_POOL: &str = "storage lies in the console command-segment pool: stock would decrement a segment \
     record and append it to its owner context's release list ([[rec+64]+0x12180]); no segment pool or renderer context exists natively";
pub const REFUSE_NULL_BUCKET_ALLOCATOR: &str =
    "RenderConfigurationBucketAllocator cell is null: stock would call free through a null allocator vtable";

pub fn console_storage_decision(i: ConsoleStorageInputs) -> ConsoleStorage {
    if i.flags & 4 == 0 || i.storage == 0 {
        return ConsoleStorage::Stock; // the branch is not taken; defensive
    }
    if i.native {
        return ConsoleStorage::SkipNative;
    }
    // Stock: `v10 - base < offset` (unsigned); base = offset = 0 never matches.
    if i.storage.wrapping_sub(i.pool_base) < i.pool_len {
        return ConsoleStorage::Refuse(REFUSE_SEGMENT_POOL);
    }
    if i.allocator == 0 {
        return ConsoleStorage::Refuse(REFUSE_NULL_BUCKET_ALLOCATOR);
    }
    ConsoleStorage::Stock
}

/// Bucket allocator cell index the stock branch selects (`flags & 2 ? 0 : 1`).
pub fn bucket_allocator_index(flags: u16) -> usize {
    if flags & 2 != 0 { 0 } else { 1 }
}

// ------------------------------------------------------------- frame epoch

/// `RendererFrameEpoch` as published by the native frame owner (S1 3.2): monotonic.
#[derive(Debug, Default)]
pub struct FrameEpoch(AtomicU64);

impl FrameEpoch {
    pub const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub fn current(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    /// Publish `epoch`; refuses a value below the published one (equal is idempotent).
    pub fn publish(&self, epoch: u64) -> Result<u64, u64> {
        let mut seen = self.0.load(Ordering::Acquire);
        loop {
            if epoch < seen {
                return Err(seen);
            }
            match self.0.compare_exchange_weak(seen, epoch, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return Ok(epoch),
                Err(now) => seen = now,
            }
        }
    }

    pub fn advance(&self) -> u64 {
        self.0.fetch_add(1, Ordering::AcqRel) + 1
    }
}

// ------------------------------------------------------- deferred destruction

/// Owners whose `Drop` must not run under a lock that `Drop` may need: collect
/// under the lock, then [`Graveyard::bury`] after unlocking.
#[derive(Default)]
pub struct Graveyard(Vec<Arc<dyn Send + Sync>>);

impl Graveyard {
    pub fn push(&mut self, owner: Arc<dyn Send + Sync>) {
        self.0.push(owner);
    }

    pub fn take(&mut self) -> Graveyard {
        Graveyard(std::mem::take(&mut self.0))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Drop every collected owner now (call with no owner lock held).
    pub fn bury(self) {
        drop(self.0);
    }
}

/// Process-wide registry with a lock, for owners that need one (tests use it as the model).
pub struct SharedRegistry<T>(Mutex<LeaseRegistry<T>>);

impl<T> SharedRegistry<T> {
    pub fn new(name: &'static str) -> Self {
        Self(Mutex::new(LeaseRegistry::new(name)))
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut LeaseRegistry<T>) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Retire under the lock, drop the registry `Arc` after unlocking.
    pub fn retire(&self, key: LifetimeKey) -> bool {
        let retired = self.with(|r| r.retire(key));
        let published = retired.was_published();
        drop(retired);
        published
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_frame_completion::tests_support::{FakeLedger, retain_on};
    use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize};

    struct Probe {
        dropped: Arc<AtomicUsize>,
        order: Option<(Arc<Mutex<Vec<&'static str>>>, &'static str)>,
    }

    impl Drop for Probe {
        fn drop(&mut self) {
            self.dropped.fetch_add(1, Ordering::SeqCst);
            if let Some((log, name)) = &self.order {
                log.lock().unwrap().push(name);
            }
        }
    }

    fn probe() -> (Arc<Probe>, Arc<AtomicUsize>) {
        let dropped = Arc::new(AtomicUsize::new(0));
        (Arc::new(Probe { dropped: dropped.clone(), order: None }), dropped)
    }

    #[test]
    fn lp1_retire_unpublishes_before_return_and_reuse_gets_new_lease() {
        let mut reg = LeaseRegistry::new("test");
        let (first, _) = probe();
        reg.publish(0x1000, first.clone());
        assert!(reg.retire(0x1000).was_published());
        assert!(reg.lookup(0x1000).is_none(), "key removed before retire returns");
        let (second, _) = probe();
        reg.publish(0x1000, second.clone());
        let found = reg.lookup(0x1000).unwrap();
        assert!(Arc::ptr_eq(&found, &second));
        assert!(!Arc::ptr_eq(&found, &first));
    }

    #[test]
    fn lp2_lease_outlives_retire_until_stamp_completes() {
        let mut ledger = FakeLedger::default();
        let mut reg = LeaseRegistry::new("test");
        let (lease, dropped) = probe();
        reg.publish(0x2000, lease.clone());
        let pending = ledger.issue_pending(0);
        retain_on(&mut ledger, pending, lease.clone());
        drop(lease);
        drop(reg.retire(0x2000));
        ledger.refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 0, "pending stamp keeps the lease");
        ledger.complete(0, pending);
        ledger.refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        // issue_empty completes immediately: retain on it drops at once.
        let (lease, dropped) = probe();
        let done = ledger.issue_empty(0);
        retain_on(&mut ledger, done, lease);
        ledger.refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn lp3_lanes_zero_and_nine_both_hold() {
        let mut ledger = FakeLedger::default();
        let (lease, dropped) = probe();
        let gfx = ledger.issue_pending(0);
        let compute = ledger.issue_pending(9);
        retain_on(&mut ledger, gfx, lease.clone());
        retain_on(&mut ledger, compute, lease.clone());
        drop(lease);
        ledger.complete(0, gfx);
        ledger.refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 0, "compute lane still holds it");
        ledger.complete(9, compute);
        ledger.refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn lp4_double_retire_does_not_panic() {
        let mut reg: LeaseRegistry<Probe> = LeaseRegistry::new("test");
        let (lease, dropped) = probe();
        reg.publish(0x3000, lease);
        assert!(reg.retire(0x3000).was_published());
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        assert!(matches!(reg.retire(0x3000), Retired::Unknown { repeated: true }));
        assert!(matches!(reg.retire(0x3000), Retired::Unknown { repeated: true }));
        assert!(matches!(reg.retire(0x4000), Retired::Unknown { repeated: false }));
        assert_eq!(reg.logged.len(), 1, "logged once");
    }

    #[test]
    fn lp5_refcount_path_retires_exactly_once() {
        let count = AtomicU16::new(2);
        let mut reg = LeaseRegistry::new("test");
        let (lease, dropped) = probe();
        reg.publish(0x5000, lease);
        let mut retires = 0;
        for _ in 0..2 {
            if release_reference(&count) {
                retires += 1;
                drop(reg.retire(0x5000));
            }
            if retires == 0 {
                assert!(reg.contains(0x5000), "2 -> 1 does not retire");
            }
        }
        assert_eq!(retires, 1);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }

    // Fields drop in declaration order. A real view destroys its VkImageView in Drop::drop, which runs
    // before its fields (the root lease) are released; `_me` first models that.
    struct View {
        _me: Probe,
        _root: Arc<Probe>,
    }

    #[test]
    fn lp6_alias_and_root_in_either_order_destroy_root_last() {
        for view_first in [true, false] {
            let log = Arc::new(Mutex::new(Vec::new()));
            let counter = Arc::new(AtomicUsize::new(0));
            let root = Arc::new(Probe { dropped: counter.clone(), order: Some((log.clone(), "root")) });
            let view = Arc::new(View { _me: Probe { dropped: counter.clone(), order: Some((log.clone(), "view")) }, _root: root.clone() });
            let mut roots = LeaseRegistry::new("roots");
            let mut views = LeaseRegistry::new("views");
            roots.publish(1, root);
            views.publish(2, view);
            if view_first {
                drop(views.retire(2));
                drop(roots.retire(1));
            } else {
                drop(roots.retire(1));
                assert!(log.lock().unwrap().is_empty(), "the view keeps the root alive");
                drop(views.retire(2));
            }
            assert_eq!(*log.lock().unwrap(), vec!["view", "root"]);
        }
    }

    static LOCK_HELD_IN_DROP: AtomicBool = AtomicBool::new(false);

    struct LedgerProbe(Arc<AtomicUsize>);
    impl Drop for LedgerProbe {
        fn drop(&mut self) {
            if !crate::startup_frame_completion::ledger_lock_free() {
                LOCK_HELD_IN_DROP.store(true, Ordering::SeqCst);
            }
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn lp8_bulk_retire_without_waits_or_ledger_lock_in_drop() {
        let _serial = crate::startup_frame_completion::tests_support::serial();
        let dropped = Arc::new(AtomicUsize::new(0));
        let mut reg = LeaseRegistry::new("bulk");
        let lane = 3;
        let stamps: Vec<u64> = (0..4).map(|_| crate::startup_frame_completion::tests_support::process_issue_pending(lane)).collect();
        for key in 0..5000u64 {
            let lease = Arc::new(LedgerProbe(dropped.clone()));
            crate::startup_frame_completion::tests_support::process_retain(stamps[(key % 4) as usize], lease.clone());
            reg.publish(0x10_0000 + key * 0x40, lease);
        }
        let started = std::time::Instant::now();
        let leases = reg.retire_all();
        assert_eq!(leases.len(), 5000);
        drop(leases);
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "bulk retire must not wait");
        assert_eq!(dropped.load(Ordering::SeqCst), 0, "recordings still hold every lease");
        for stamp in stamps {
            crate::startup_frame_completion::tests_support::process_complete(lane, stamp);
        }
        crate::startup_frame_completion::tests_support::process_refresh();
        assert_eq!(dropped.load(Ordering::SeqCst), 5000);
        assert!(!LOCK_HELD_IN_DROP.load(Ordering::SeqCst), "a lease Drop ran under the ledger lock");
    }

    #[test]
    fn lp10_transient_cancel_and_single_release() {
        let mut t = TransientRequests::default();
        t.request(1);
        assert_eq!(t.release(1).0, TransientRelease::Cancelled);
        assert_eq!(t.release(1).0, TransientRelease::Unknown);
        let (lease, dropped) = probe();
        t.request(2);
        t.place(2, lease).unwrap();
        assert!(t.place(2, probe().0).is_err());
        let (outcome, held) = t.release(2);
        assert_eq!(outcome, TransientRelease::Released);
        assert_eq!(dropped.load(Ordering::SeqCst), 0);
        drop(held);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        assert_eq!(t.release(2).0, TransientRelease::Unknown, "released once");
        assert!(t.place(3, probe().0).is_err());
    }

    #[test]
    fn lp11_console_branch_refuses_only_pool_storage() {
        let base = ConsoleStorageInputs { flags: 4, storage: 0x7_0000_1000, allocator: 0xA000, ..Default::default() };
        // Our build: pool base/offset 0 -> bucket arm with a live allocator: stock.
        assert_eq!(console_storage_decision(base), ConsoleStorage::Stock);
        // Pool-range storage: named refusal.
        let pool = ConsoleStorageInputs { pool_base: 0x7_0000_0000, pool_len: 0x10_0000, ..base };
        assert_eq!(console_storage_decision(pool), ConsoleStorage::Refuse(REFUSE_SEGMENT_POOL));
        // Just outside the pool.
        let outside = ConsoleStorageInputs { storage: 0x7_0010_0000, ..pool };
        assert_eq!(console_storage_decision(outside), ConsoleStorage::Stock);
        // Below the base wraps to a huge difference: outside.
        let below = ConsoleStorageInputs { storage: 0x6_FFFF_FFF0, ..pool };
        assert_eq!(console_storage_decision(below), ConsoleStorage::Stock);
        // Missing allocator: named refusal (not a pool refusal).
        assert_eq!(console_storage_decision(ConsoleStorageInputs { allocator: 0, ..base }), ConsoleStorage::Refuse(REFUSE_NULL_BUCKET_ALLOCATOR));
        // Native objects never run either console arm.
        assert_eq!(console_storage_decision(ConsoleStorageInputs { native: true, ..pool }), ConsoleStorage::SkipNative);
        // Branch not taken.
        assert_eq!(console_storage_decision(ConsoleStorageInputs { flags: 0, ..pool }), ConsoleStorage::Stock);
        assert_eq!(console_storage_decision(ConsoleStorageInputs { storage: 0, ..pool }), ConsoleStorage::Stock);
        assert_eq!(bucket_allocator_index(2 | 4), 0);
        assert_eq!(bucket_allocator_index(4), 1);
    }

    #[test]
    fn cp4_epoch_publication_is_monotonic() {
        let epoch = FrameEpoch::new();
        assert_eq!(epoch.publish(3), Ok(3));
        assert_eq!(epoch.publish(3), Ok(3));
        assert_eq!(epoch.publish(2), Err(3));
        assert_eq!(epoch.advance(), 4);
        assert_eq!(epoch.current(), 4);
    }

    #[test]
    fn graveyard_defers_drops() {
        let (lease, dropped) = probe();
        let mut g = Graveyard::default();
        g.push(lease);
        let taken = g.take();
        assert!(g.is_empty());
        assert_eq!(dropped.load(Ordering::SeqCst), 0);
        taken.bury();
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        let shared = SharedRegistry::new("shared");
        let (lease, dropped) = probe();
        shared.with(|r| r.publish(9, lease));
        assert!(shared.retire(9));
        assert!(!shared.retire(9));
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }
}
