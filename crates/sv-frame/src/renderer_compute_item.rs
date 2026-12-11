//! Native compute-item record (t_c2645562, t_44dcb2dd): what a scheduled compute item carried in
//! the removed renderer context (`[fs:0]-0x28`, null in world) before
//! `RecordScheduledItemComputeDispatch 00920B80`. No title memory is read or written here.
//!
//! | stock context field                 | record field                                    |
//! |-------------------------------------|-------------------------------------------------|
//! | `ctx+0x10` compute stage object     | [`SelectedProgram`] (typed: readiness + stage)  |
//! | `ctx+0x12198` technique cell        | [`SelectedProgram::pass`]                       |
//! | `ctx+0x1E6A8` compute user mirror   | user dwords (16, [`ITEM_USER_DWORDS`])          |
//! | `ctx+0x5540`/`+0x73C0` CN-A records | pending constants (owned copies)                |
//!
//! # Lifetime (review batch 1, High 1 / High 4)
//!
//! Each record belongs to one owner generation of the native recording scope
//! ([`crate::recording_scope`]): the outermost scope of the job, stock-replayed job or bracketed
//! producer region that runs the item sequence. Like the stock context, everything in it is
//! **sticky** across dispatches of that owner: the selected program, the user dwords and the
//! published constants persist after a dispatch (stock `00920B80` reads them, it does not clear
//! them). A dispatch takes an owned [`DispatchItem`] snapshot; the per-dispatch data (groups,
//! descriptor writes, push values) lives only in that dispatch. The record is reset when the owner
//! scope closes ([`close_compute_item`], run by the scope's close path), never lazily on a later
//! epoch. A transaction ([`ComputeItemRecord::checkpoint`] / [`ComputeItemRecord::restore`])
//! rolls back a skipped entry's mutations.
//!
//! Slot binds live in the owner's S3 `BindTables` compute domain, keyed by
//! [`compute_item_key`]`(owner_generation)` (the owner in the arena host holds both; this crate
//! cannot name `sv_prim` types).

use anyhow::{Result, ensure};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use crate::FrameGeneration;
use sv_effects::startup_effect_readiness::{EffectReadiness, StageId};

/// Compute user-data dwords of a scheduled item (the stock compute mirror `ctx+0x1E6A8`).
pub const ITEM_USER_DWORDS: usize = 16;
/// Largest padded constant payload (the pending-length cell is a u16 in 16-byte units).
pub const ITEM_MAX_CONSTANT_BYTES: usize = 0xFFF0;
/// Namespace bit of compute-item bind-table keys: below the title tag (bit 63), apart from the
/// job contexts' plain native ids.
pub const COMPUTE_ITEM_KEY_TAG: u64 = 1 << 62;

/// Where a selection came from (logs only; never dereferenced).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgramSource {
    /// Owned effect object the title passed (`item+40`, `g_VfxTriangleClipEffect`, `[0BF04ED8]`).
    pub effect: usize,
    /// Technique ordinal (stock `+C68` index / the `0299CE70` selector byte).
    pub technique: usize,
    /// Pass index inside the technique (stock `pass`, `u8(item+0x173)` or 2).
    pub variation: usize,
}

/// The typed program an item selected: a compute stage of a retained effect readiness.
#[derive(Clone)]
pub struct SelectedProgram {
    pub name: &'static str,
    pub ready: Arc<EffectReadiness>,
    pub stage: StageId,
    /// Effect pass ordinal (`technique.passes.start + variation`, the stock cell index).
    pub pass: usize,
    pub source: ProgramSource,
}

impl std::fmt::Debug for SelectedProgram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} pass {} CS {} (effect {:#x} technique {} variation {})",
            self.name, self.pass, self.stage.ordinal, self.source.effect, self.source.technique, self.source.variation
        )
    }
}

impl PartialEq for SelectedProgram {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && Arc::ptr_eq(&self.ready, &other.ready) && self.stage == other.stage && self.pass == other.pass
    }
}

// The CN-C scalar base of a selected program (stock `[stage+0xF6]`) is the *linked* value base
// the stock linker `0851FA08` lays out after the descriptor-table and inline-pointer dwords. It is
// answered by the arena's native linker (`startup_native_pass_slots::compute_scalar_window`),
// never by the lowered program's reflected hardware-register span (t_9035cb1c, finding 1).

/// One published constant payload: owned, zero-padded to 16 bytes.
#[derive(Debug)]
pub struct PendingConstant {
    pub id: u16,
    pub bytes: Box<[u8]>,
    /// Bytes the caller published.
    pub len: usize,
}

/// The sticky item state of one owner generation.
#[derive(Clone, Default)]
pub struct ItemState {
    selected: Option<SelectedProgram>,
    user: [u32; ITEM_USER_DWORDS],
    user_valid: u16,
    /// Shared with dispatch snapshots and checkpoints; the bind tables hold their addresses.
    constants: Vec<Arc<PendingConstant>>,
    /// The recording that was active at the first mutation of the logical item sequence
    /// (t_9035cb1c, finding 2). `Some(None)` = mutated with no active native recording.
    frame: Option<Option<FrameGeneration>>,
    /// Class-0 buffer payloads (CN-G `00090C10` for a compute consumer), same ownership.
    buffers: Vec<Arc<PendingConstant>>,
}

/// What one dispatch consumes: an owned snapshot of the sticky state (the record keeps it).
#[derive(Clone, Default)]
pub struct DispatchItem {
    pub selected: Option<SelectedProgram>,
    user: [u32; ITEM_USER_DWORDS],
    user_valid: u16,
    /// Kept alive while the dispatch resolves the slots that point at them.
    pub constants: Vec<Arc<PendingConstant>>,
    /// Class-0 buffer payloads the dispatch's slots point at.
    pub buffers: Vec<Arc<PendingConstant>>,
}

impl DispatchItem {
    /// A user dword the item set; `None` = never written (the reader refuses).
    pub fn user_dword(&self, dword: usize) -> Option<u32> {
        (dword < ITEM_USER_DWORDS && self.user_valid & (1 << dword) != 0).then(|| self.user[dword])
    }
}

/// Checkpoint of the record for a transactional entry.
#[derive(Clone)]
pub struct ItemCheckpoint {
    state: ItemState,
}

/// The item state of one owner generation.
#[derive(Default)]
pub struct ComputeItemRecord {
    state: ItemState,
}

impl ComputeItemRecord {
    pub fn checkpoint(&self) -> ItemCheckpoint {
        ItemCheckpoint { state: self.state.clone() }
    }

    pub fn restore(&mut self, checkpoint: ItemCheckpoint) {
        self.state = checkpoint.state;
    }

    pub fn select(&mut self, program: SelectedProgram) {
        self.state.selected = Some(program);
    }

    /// A stock rebind to a null (or non-native) stage: the item has no program until the next
    /// select, so a later dispatch refuses by name instead of reusing the previous one.
    pub fn deselect(&mut self) {
        self.state.selected = None;
    }

    pub fn selected(&self) -> Option<&SelectedProgram> {
        self.state.selected.as_ref()
    }

    /// CN-C scalar args into the compute user dwords (`001537B0(ctx, values, count, base)`).
    pub fn set_user_dwords(&mut self, offset: usize, values: &[u32]) -> Result<()> {
        let end = offset.checked_add(values.len());
        ensure!(
            end.is_some_and(|end| end <= ITEM_USER_DWORDS),
            "compute item user dwords {offset}+{} exceed the {ITEM_USER_DWORDS}-dword compute range",
            values.len()
        );
        for (k, value) in values.iter().enumerate() {
            self.state.user[offset + k] = *value;
            self.state.user_valid |= 1 << (offset + k);
        }
        Ok(())
    }

    pub fn user_dword(&self, dword: usize) -> Option<u32> {
        (dword < ITEM_USER_DWORDS && self.state.user_valid & (1 << dword) != 0).then(|| self.state.user[dword])
    }

    /// Owned copy of a constant payload for semantic `id`, replacing an earlier one of the same
    /// id. Returns the copy's address and padded length; the address stays valid while the
    /// record, a checkpoint or a dispatch snapshot holds the copy.
    pub fn publish_constant(&mut self, id: u16, payload: &[u8]) -> Result<(usize, u16)> {
        ensure!(!payload.is_empty(), "empty constant payload");
        let padded = payload.len().div_ceil(16) * 16;
        ensure!(padded <= ITEM_MAX_CONSTANT_BYTES, "constant payload of {} bytes exceeds {ITEM_MAX_CONSTANT_BYTES:#x}", payload.len());
        let mut bytes = vec![0u8; padded].into_boxed_slice();
        bytes[..payload.len()].copy_from_slice(payload);
        let ptr = bytes.as_ptr() as usize;
        let constant = Arc::new(PendingConstant { id, bytes, len: payload.len() });
        match self.state.constants.iter_mut().find(|c| c.id == id) {
            Some(old) => *old = constant,
            None => self.state.constants.push(constant),
        }
        Ok((ptr, padded as u16))
    }

    /// Owned copy of a class-0 buffer payload for semantic `id` (CN-G `00090C10` routed to a
    /// compute consumer), replacing an earlier one of the same id; a dispatch snapshot that holds
    /// the earlier copy keeps it alive. Returns the copy's address (not padded: the view's byte
    /// count is the caller's).
    pub fn publish_buffer(&mut self, id: u16, payload: &[u8]) -> Result<usize> {
        ensure!(!payload.is_empty(), "empty buffer payload");
        ensure!(payload.len() <= u32::MAX as usize, "buffer payload of {} bytes exceeds 4 GiB", payload.len());
        let bytes: Box<[u8]> = payload.into();
        let ptr = bytes.as_ptr() as usize;
        let buffer = Arc::new(PendingConstant { id, bytes, len: payload.len() });
        match self.state.buffers.iter_mut().find(|c| c.id == id) {
            Some(old) => *old = buffer,
            None => self.state.buffers.push(buffer),
        }
        Ok(ptr)
    }

    /// `00090C10` with `bytes == 0`: the class-0 id no longer has a payload.
    pub fn unpublish_buffer(&mut self, id: u16) -> bool {
        let before = self.state.buffers.len();
        self.state.buffers.retain(|c| c.id != id);
        before != self.state.buffers.len()
    }

    /// Current class-0 buffer copy of `id`: (address, length).
    pub fn buffer(&self, id: u16) -> Option<(usize, usize)> {
        self.state.buffers.iter().find(|c| c.id == id).map(|c| (c.bytes.as_ptr() as usize, c.len))
    }

    /// Stock unpublish arm (`bytes == 0`): the id no longer has a payload.
    pub fn unpublish_constant(&mut self, id: u16) -> bool {
        let before = self.state.constants.len();
        self.state.constants.retain(|c| c.id != id);
        before != self.state.constants.len()
    }

    /// Current copy of `id`: (address, padded length, published length).
    pub fn constant(&self, id: u16) -> Option<(usize, usize, usize)> {
        self.state.constants.iter().find(|c| c.id == id).map(|c| (c.bytes.as_ptr() as usize, c.bytes.len(), c.len))
    }

    pub fn is_empty(&self) -> bool {
        self.state.selected.is_none() && self.state.user_valid == 0 && self.state.constants.is_empty() && self.state.buffers.is_empty()
    }

    /// Key the logical item sequence to the recording active at its first mutation
    /// (publication, bind, select, scalar write). Later mutations keep the first key.
    pub fn note_mutation(&mut self, active: Option<FrameGeneration>) {
        self.state.frame.get_or_insert(active);
    }

    /// The recording of the first mutation: `None` = not mutated since the last reset;
    /// `Some(None)` = mutated with no active native recording.
    pub fn frame(&self) -> Option<Option<FrameGeneration>> {
        self.state.frame
    }

    /// Drop the whole uncommitted state (selection, user dwords, constant copies, frame key).
    /// Dispatch snapshots already taken keep their own copies.
    pub fn clear(&mut self) {
        self.state = ItemState::default();
    }

    /// Owned snapshot for one dispatch; the sticky state stays.
    pub fn snapshot(&self) -> DispatchItem {
        DispatchItem {
            selected: self.state.selected.clone(),
            user: self.state.user,
            user_valid: self.state.user_valid,
            constants: self.state.constants.clone(),
            buffers: self.state.buffers.clone(),
        }
    }
}

thread_local! {
    /// Records of the live owner generations of this thread (nested owner scopes keep separate
    /// items).
    static ITEMS: RefCell<HashMap<u64, ComputeItemRecord>> = RefCell::new(HashMap::new());
}

/// The compute-item record of `owner_generation` on the calling thread (created empty on first
/// use). `work` must not re-enter.
pub fn with_compute_item<T>(owner_generation: u64, work: impl FnOnce(&mut ComputeItemRecord) -> T) -> T {
    ITEMS.with_borrow_mut(|items| work(items.entry(owner_generation).or_default()))
}

/// Whether `owner_generation` has a record on this thread.
pub fn has_compute_item(owner_generation: u64) -> bool {
    ITEMS.with_borrow(|items| items.contains_key(&owner_generation))
}

/// Close path of an owner scope (`recording_scope`): drop the record of `owner_generation`.
/// Never re-enters a borrowed record (a close inside `with_compute_item` is a bug; it is reported
/// and the record is dropped by a later close of the same owner).
pub fn close_compute_item(owner_generation: u64) -> bool {
    ITEMS.with(|cell| match cell.try_borrow_mut() {
        Ok(mut items) => items.remove(&owner_generation).is_some(),
        Err(_) => {
            eprintln!("SkylineVice compute item: owner {owner_generation} closed while its record is borrowed");
            false
        }
    })
}

/// Raw bind-table key of the item state of `owner_generation`: [`COMPUTE_ITEM_KEY_TAG`] | the
/// generation (62 bits). Nonzero, never title-tagged, unique per owner scope.
pub fn compute_item_key(owner_generation: u64) -> u64 {
    COMPUTE_ITEM_KEY_TAG | (owner_generation & (COMPUTE_ITEM_KEY_TAG - 1)).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_sticky_across_snapshots_and_closes_with_its_owner() {
        std::thread::spawn(|| {
            let ptr = with_compute_item(7, |rec| {
                rec.set_user_dwords(2, &[5, 6]).unwrap();
                let (ptr, len) = rec.publish_constant(0x14, &[1, 2, 3]).unwrap();
                assert_eq!(len, 16);
                ptr
            });
            let first = with_compute_item(7, |rec| rec.snapshot());
            let second = with_compute_item(7, |rec| rec.snapshot());
            assert_eq!((first.user_dword(2), second.user_dword(3), first.user_dword(0)), (Some(5), Some(6), None));
            assert_eq!(second.constants[0].bytes.as_ptr() as usize, ptr, "the dispatch does not consume the record");
            assert!(with_compute_item(8, |rec| rec.is_empty()), "another owner has its own record");
            assert!(close_compute_item(8));
            assert!(close_compute_item(7));
            assert!(!has_compute_item(7) && !close_compute_item(7));
            // The snapshot keeps its copy alive after the close.
            assert_eq!(&first.constants[0].bytes[..4], &[1u8, 2, 3, 0][..]);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn frame_key_is_set_at_the_first_mutation_and_cleared_with_the_state() {
        let a = FrameGeneration::synthetic(1, 10);
        let b = FrameGeneration::synthetic(1, 11);
        let mut rec = ComputeItemRecord::default();
        assert_eq!(rec.frame(), None);
        let saved = rec.checkpoint();
        rec.note_mutation(Some(a));
        rec.publish_constant(4, &[1; 16]).unwrap();
        rec.note_mutation(Some(b));
        assert_eq!(rec.frame(), Some(Some(a)), "first mutation keeps its recording");
        rec.restore(saved);
        assert_eq!(rec.frame(), None, "a rolled-back entry leaves no key");
        rec.note_mutation(Some(b));
        rec.publish_constant(4, &[1; 16]).unwrap();
        rec.clear();
        assert!(rec.is_empty() && rec.frame().is_none());
    }

    #[test]
    fn checkpoints_roll_back() {
        let mut rec = ComputeItemRecord::default();
        rec.set_user_dwords(0, &[9]).unwrap();
        let saved = rec.checkpoint();
        rec.set_user_dwords(1, &[3]).unwrap();
        rec.publish_constant(4, &[1; 20]).unwrap();
        rec.restore(saved);
        assert_eq!((rec.user_dword(0), rec.user_dword(1), rec.constant(4)), (Some(9), None, None));
    }

    #[test]
    fn constants_replace_by_id_and_unpublish() {
        let mut rec = ComputeItemRecord::default();
        rec.publish_constant(4, &[1; 20]).unwrap();
        let (ptr, len) = rec.publish_constant(4, &[2; 40]).unwrap();
        assert_eq!(len, 48);
        assert_eq!(rec.constant(4).map(|c| c.0), Some(ptr));
        assert!(rec.unpublish_constant(4));
        assert!(!rec.unpublish_constant(4));
        assert!(rec.publish_constant(8, &[]).is_err());
        assert!(rec.publish_constant(8, &vec![0; ITEM_MAX_CONSTANT_BYTES + 1]).is_err());
    }

    #[test]
    fn user_dwords_bounded_by_compute_range() {
        let mut rec = ComputeItemRecord::default();
        assert!(rec.set_user_dwords(15, &[1]).is_ok());
        assert!(rec.set_user_dwords(15, &[1, 2]).is_err());
        assert!(rec.set_user_dwords(usize::MAX, &[1]).is_err());
    }

    #[test]
    fn keys_are_tagged_per_owner() {
        let a = compute_item_key(3);
        assert_ne!(a, compute_item_key(4));
        assert!(a & COMPUTE_ITEM_KEY_TAG != 0 && a & (1 << 63) == 0);
        assert_ne!(compute_item_key(0), COMPUTE_ITEM_KEY_TAG, "never the bare tag");
    }

    #[test]
    fn owner_scope_close_drops_the_record() {
        use crate::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, current_native_recording, with_native_recording};
        std::thread::spawn(|| {
            let request =
                ScopeRequest { image: 1, frame: None, domain: Domain::Compute, bind_owner: BindOwner::ActiveFrame, producer: Producer::Region(1) };
            let owner = with_native_recording(request, || {
                let owner = current_native_recording().unwrap().owner_generation;
                with_compute_item(owner, |rec| rec.set_user_dwords(0, &[1]).unwrap());
                owner
            });
            assert!(!has_compute_item(owner));
        })
        .join()
        .unwrap();
    }
}
