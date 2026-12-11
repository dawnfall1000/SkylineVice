//! Native compute-item record (t_c2645562): what a scheduled compute item carried in the removed
//! renderer context (`[fs:0]-0x28`, null in world) before `RecordScheduledItemComputeDispatch`
//! `00920B80`, kept per native renderer lane (Rust TLS of the calling thread). No title memory is
//! read or written here.
//!
//! | stock context field                 | record field                           |
//! |-------------------------------------|----------------------------------------|
//! | `ctx+0x10` compute stage object     | [`ItemStage::stage`]                   |
//! | `ctx+0x12198` technique cell        | [`ItemStage::cell`]                    |
//! | `ctx+0x1E6A8` compute user mirror   | user dwords (16, [`ITEM_USER_DWORDS`]) |
//! | `ctx+0x5540`/`+0x73C0` CN-A records | pending constants (owned copies)       |
//!
//! Slot binds live in the lane's S3 `BindTables` compute domain, keyed by
//! [`compute_item_key`] (the owner in the arena host holds both; this crate cannot name
//! `sv_prim` types). The record is consumed by the dispatch ([`ComputeItemRecord::take`]) and
//! cleared at native frame rollover ([`ComputeItemRecord::roll`], the title frame epoch the
//! target-state lane uses).

use anyhow::{Result, ensure};
use std::cell::RefCell;

/// Compute user-data dwords of a scheduled item (the stock compute mirror `ctx+0x1E6A8`).
pub const ITEM_USER_DWORDS: usize = 16;
/// Largest padded constant payload (the pending-length cell is a u16 in 16-byte units).
pub const ITEM_MAX_CONSTANT_BYTES: usize = 0xFFF0;
/// Namespace bit of compute-item bind-table keys: below the title tag (bit 63), apart from the
/// job contexts' plain native ids.
pub const COMPUTE_ITEM_KEY_TAG: u64 = 1 << 62;

/// The program an item selected: the stock inlined technique select
/// (`08542770`: `cell = effect[+C70] + 24*(pass + ((effect[+C68][technique] >> 15) & 0x1FF))`,
/// `stage = effect[+C60][cell[5]]`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemStage {
    pub effect: usize,
    pub technique: u32,
    pub pass: u32,
    pub cell: usize,
    pub stage: usize,
}

/// One published constant payload: owned, zero-padded to 16 bytes.
#[derive(Debug)]
pub struct PendingConstant {
    pub id: u16,
    pub bytes: Box<[u8]>,
    /// Bytes the caller published.
    pub len: usize,
}

/// What a dispatch consumed.
#[derive(Debug, Default)]
pub struct TakenItem {
    pub stage: Option<ItemStage>,
    user: [u32; ITEM_USER_DWORDS],
    user_valid: u16,
    /// Kept alive until the dispatch uploaded them (the bind tables hold their addresses).
    pub constants: Vec<PendingConstant>,
}

impl TakenItem {
    /// A user dword the item set; `None` = never written (the reader refuses).
    pub fn user_dword(&self, dword: usize) -> Option<u32> {
        (dword < ITEM_USER_DWORDS && self.user_valid & (1 << dword) != 0).then(|| self.user[dword])
    }
}

#[derive(Debug, Default)]
pub struct ComputeItemRecord {
    epoch: Option<u32>,
    item: TakenItem,
}

impl ComputeItemRecord {
    /// Native frame rollover: a new title frame epoch clears the record. Returns whether it
    /// changed (the owner then clears the lane's compute bind domain too).
    pub fn roll(&mut self, epoch: u32) -> bool {
        if self.epoch == Some(epoch) {
            return false;
        }
        self.item = TakenItem::default();
        self.epoch = Some(epoch);
        true
    }

    pub fn epoch(&self) -> Option<u32> {
        self.epoch
    }

    pub fn set_stage(&mut self, stage: ItemStage) {
        self.item.stage = Some(stage);
    }

    pub fn stage(&self) -> Option<ItemStage> {
        self.item.stage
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
            self.item.user[offset + k] = *value;
            self.item.user_valid |= 1 << (offset + k);
        }
        Ok(())
    }

    pub fn user_dword(&self, dword: usize) -> Option<u32> {
        self.item.user_dword(dword)
    }

    /// Owned copy of a constant payload for semantic `id`, replacing an earlier one of the same
    /// id. Returns the copy's address and padded length; the address stays valid until the id is
    /// republished, the record is taken (then until the [`TakenItem`] drops) or rolled.
    pub fn publish_constant(&mut self, id: u16, payload: &[u8]) -> Result<(usize, u16)> {
        ensure!(!payload.is_empty(), "empty constant payload");
        let padded = payload.len().div_ceil(16) * 16;
        ensure!(padded <= ITEM_MAX_CONSTANT_BYTES, "constant payload of {} bytes exceeds {ITEM_MAX_CONSTANT_BYTES:#x}", payload.len());
        let mut bytes = vec![0u8; padded].into_boxed_slice();
        bytes[..payload.len()].copy_from_slice(payload);
        let ptr = bytes.as_ptr() as usize;
        let constant = PendingConstant { id, bytes, len: payload.len() };
        match self.item.constants.iter_mut().find(|c| c.id == id) {
            Some(old) => *old = constant,
            None => self.item.constants.push(constant),
        }
        Ok((ptr, padded as u16))
    }

    /// Stock unpublish arm (`bytes == 0`): the id no longer has a payload.
    pub fn unpublish_constant(&mut self, id: u16) -> bool {
        let before = self.item.constants.len();
        self.item.constants.retain(|c| c.id != id);
        before != self.item.constants.len()
    }

    /// Current copy of `id`: (address, padded length, published length).
    pub fn constant(&self, id: u16) -> Option<(usize, usize, usize)> {
        self.item
            .constants
            .iter()
            .find(|c| c.id == id)
            .map(|c| (c.bytes.as_ptr() as usize, c.bytes.len(), c.len))
    }

    pub fn is_empty(&self) -> bool {
        self.item.stage.is_none() && self.item.user_valid == 0 && self.item.constants.is_empty()
    }

    /// The dispatch consumes the item (the epoch stays).
    pub fn take(&mut self) -> TakenItem {
        std::mem::take(&mut self.item)
    }
}

thread_local! {
    static ITEM: RefCell<ComputeItemRecord> = RefCell::new(ComputeItemRecord::default());
}

/// The calling lane's compute-item record. `work` must not re-enter.
pub fn with_compute_item<T>(work: impl FnOnce(&mut ComputeItemRecord) -> T) -> T {
    ITEM.with_borrow_mut(work)
}

/// Raw bind-table key of this lane's compute item: [`COMPUTE_ITEM_KEY_TAG`] | (native thread
/// id + 1). Nonzero, never title-tagged.
pub fn compute_item_key() -> u64 {
    COMPUTE_ITEM_KEY_TAG | (u64::from(super::thread_context_id()) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(at: usize) -> ItemStage {
        ItemStage { effect: 0x1000, technique: 2, pass: 1, cell: 0x2000, stage: at }
    }

    #[test]
    fn record_lifecycle_take_and_roll() {
        let mut rec = ComputeItemRecord::default();
        assert!(rec.roll(7), "first epoch");
        assert!(!rec.roll(7));
        rec.set_stage(stage(0x30));
        rec.set_user_dwords(2, &[5, 6]).unwrap();
        let (ptr, len) = rec.publish_constant(0x14, &[1, 2, 3]).unwrap();
        assert_eq!(len, 16);
        assert_eq!(rec.constant(0x14), Some((ptr, 16, 3)));
        let taken = rec.take();
        assert!(rec.is_empty(), "dispatch consumes the record");
        assert_eq!(rec.epoch(), Some(7));
        assert_eq!(taken.stage, Some(stage(0x30)));
        assert_eq!((taken.user_dword(2), taken.user_dword(3), taken.user_dword(0)), (Some(5), Some(6), None));
        let kept = &taken.constants[0];
        assert_eq!((kept.bytes.as_ptr() as usize, &kept.bytes[..4]), (ptr, &[1u8, 2, 3, 0][..]));
        // Rollover clears an unconsumed item.
        rec.set_stage(stage(0x40));
        assert!(rec.roll(8));
        assert!(rec.is_empty());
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
    fn lanes_are_isolated_and_keys_tagged() {
        with_compute_item(|rec| rec.set_stage(stage(0x50)));
        let other = std::thread::spawn(|| (with_compute_item(|rec| rec.stage()), compute_item_key())).join().unwrap();
        assert_eq!(other.0, None);
        let mine = compute_item_key();
        assert_ne!(mine, other.1);
        assert!(mine & COMPUTE_ITEM_KEY_TAG != 0 && mine & (1 << 63) == 0);
        with_compute_item(|rec| assert_eq!(rec.take().stage, Some(stage(0x50))));
    }
}
