//! Native SMH instance storage and the pool-dependent portion of empty-frame maintenance.
//! This is not a guest owner layout or a replacement for the whole maintenance callback.
//! Effect publication, registry queues, migration and all GPU consumers stay separate.

use std::sync::atomic::{AtomicU64, Ordering};

const INDEX_MASK: u64 = 0x1ffff;
const FREE_END: u32 = 0x1fffe;
const GENERATION_STEP: u64 = 0x20000;
const ALIAS_RESERVE: usize = 1000;
const ACTIVE_LIMIT: u32 = 0x2000;
const SCRATCH_STRIDE: usize = 0xb0;
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SmhPoolError {
    InvalidCapacity(i32),
    AllocationFailed,
    OwnerGenerationExhausted,
    PoolExhausted,
    AliasOutOfBounds(u32),
    AliasOccupied(u32),
    NonEmpty {
        reported_active: u32,
        live_slots: u32,
    },
}

impl std::fmt::Display for SmhPoolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::InvalidCapacity(n) => write!(f, "SMH pool capacity {n} is out of range"),
            Self::AllocationFailed => f.write_str("SMH pool backing allocation failed"),
            Self::OwnerGenerationExhausted => f.write_str("SMH owner generations exhausted"),
            Self::PoolExhausted => f.write_str("SMH instance slots exhausted"),
            Self::AliasOutOfBounds(index) => write!(f, "SMH alias {index} is out of range"),
            Self::AliasOccupied(index) => write!(f, "SMH alias {index} is already occupied"),
            Self::NonEmpty {
                reported_active,
                live_slots,
            } => write!(
                f,
                "SMH nonempty frame unsupported ({reported_active} reported active, {live_slots} live pool slots)"
            ),
        }
    }
}

impl std::error::Error for SmhPoolError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SmhInstanceHandle {
    owner: u64,
    // Keep the retail 17-bit index and generation increment, but widen the native
    // generation to avoid the guest word's wrap. This is not a guest handle ABI.
    tag: u64,
}

impl SmhInstanceHandle {
    fn index(self) -> u32 {
        (self.tag & INDEX_MASK) as u32
    }
}

struct Slot<T> {
    generation: u64,
    state: SlotState<T>,
}

enum SlotState<T> {
    Free { next: u32 },
    Live { alias: u32, value: T },
    Exhausted,
}

pub(crate) struct SmhInstancePool<T = ()> {
    owner: u64,
    slots: Vec<Slot<T>>,
    aliases: Vec<Option<SmhInstanceHandle>>,
    free_head: u32,
    live: u32,
    scratch: Vec<u8>,
}

pub(crate) struct SmhEmptyFrame<'a> {
    pub(crate) pool_capacity: u32,
    pub(crate) active_limit: u32,
    // 0E6765B4, 0E676594, 0E6765A4; then bytes 0E676729 and 0E67672B.
    pub(crate) active_counts: [u32; 3],
    pub(crate) flags: [u8; 2],
    // Overlapping 16-byte clears at 0E676600 and 0E67660C.
    pub(crate) aux: [u8; 28],
    pub(crate) scratch_used: u32,
    pub(crate) scratch_count: u32,
    pub(crate) scratch: &'a [u8],
}

impl<T> SmhInstancePool<T> {
    /// `configured` is the resolved EC72813F value from 03947560. Explicit zero
    /// still creates an owner and alias bank; it is not the uninitialized state.
    pub(crate) fn new(configured: Option<i32>) -> Result<Self, SmhPoolError> {
        let count = match configured {
            None | Some(-1) => 1,
            Some(count) if (0..=FREE_END as i32).contains(&count) => count as u32,
            Some(count) => return Err(SmhPoolError::InvalidCapacity(count)),
        };
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(count as usize)
            .map_err(|_| SmhPoolError::AllocationFailed)?;
        let alias_count = count as usize + ALIAS_RESERVE;
        let mut aliases = Vec::new();
        aliases
            .try_reserve_exact(alias_count)
            .map_err(|_| SmhPoolError::AllocationFailed)?;
        aliases.resize(alias_count, None);
        for i in 0..count {
            let next = if i + 1 == count { FREE_END } else { i + 1 };
            slots.push(Slot {
                generation: GENERATION_STEP,
                state: SlotState::Free { next },
            });
        }
        let owner = NEXT_OWNER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| SmhPoolError::OwnerGenerationExhausted)?;
        Ok(Self {
            owner,
            slots,
            aliases,
            free_head: if count == 0 { FREE_END } else { 0 },
            live: 0,
            scratch: Vec::new(),
        })
    }

    pub(crate) fn capacity(&self) -> u32 {
        self.slots.len() as u32
    }

    pub(crate) fn live_count(&self) -> u32 {
        self.live
    }

    pub(crate) fn alias_capacity(&self) -> usize {
        self.aliases.len()
    }

    pub(crate) fn alias(&self, index: u32) -> Option<SmhInstanceHandle> {
        self.aliases.get(index as usize).copied().flatten()
    }

    /// Native storage operation, not a hooked title producer or a dispatch.
    pub(crate) fn insert(
        &mut self,
        alias: u32,
        value: T,
    ) -> Result<SmhInstanceHandle, SmhPoolError> {
        let entry = self
            .aliases
            .get_mut(alias as usize)
            .ok_or(SmhPoolError::AliasOutOfBounds(alias))?;
        if entry.is_some() {
            return Err(SmhPoolError::AliasOccupied(alias));
        }
        let index = self.free_head;
        let slot = self
            .slots
            .get_mut(index as usize)
            .ok_or(SmhPoolError::PoolExhausted)?;
        let SlotState::Free { next } = slot.state else {
            unreachable!("SMH free head must reference a vacant slot");
        };
        let handle = SmhInstanceHandle {
            owner: self.owner,
            tag: slot.generation | u64::from(index),
        };
        self.free_head = next;
        slot.state = SlotState::Live { alias, value };
        *entry = Some(handle);
        self.live += 1;
        Ok(handle)
    }

    fn valid_index(&self, handle: SmhInstanceHandle) -> Option<usize> {
        if handle.owner != self.owner {
            return None;
        }
        let index = handle.index() as usize;
        let slot = self.slots.get(index)?;
        (slot.generation == (handle.tag & !INDEX_MASK)
            && matches!(slot.state, SlotState::Live { .. }))
        .then_some(index)
    }

    pub(crate) fn get(&self, handle: SmhInstanceHandle) -> Option<&T> {
        let SlotState::Live { value, .. } = &self.slots[self.valid_index(handle)?].state else {
            return None;
        };
        Some(value)
    }

    /// Unlink before freeing. Borrowed CPU users cannot overlap retirement; any
    /// future asynchronous consumer must finish before the caller retires the slot.
    pub(crate) fn retire(&mut self, handle: SmhInstanceHandle) -> Option<T> {
        let index = self.valid_index(handle)?;
        let slot = &mut self.slots[index];
        let SlotState::Live { alias, value } =
            std::mem::replace(&mut slot.state, SlotState::Exhausted)
        else {
            unreachable!("SMH handle was validated as live");
        };
        self.aliases[alias as usize] = None;
        self.live -= 1;
        if let Some(generation) = slot.generation.checked_add(GENERATION_STEP) {
            slot.generation = generation;
            slot.state = SlotState::Free {
                next: self.free_head,
            };
            self.free_head = index as u32;
        }
        Some(value)
    }

    /// CPU result of the zero-instance reset/capacity read and scratch request
    /// at 0626E69B–0626E730. ELF 09C7B784 is 0.5f: truncate min(count, 8192)/2,
    /// then reserve that many 0xB0-byte entries. This scratch must not be handed
    /// to the stock arena at 014A8520 or to an unported GPU consumer.
    /// Pass the observed count *before* stock zeroes it, and independently guard
    /// pending migration and other unported work. A zero count alone is not a
    /// whole-callback success receipt; mask publication is a separate stock edge.
    pub(crate) fn maintain_empty(
        &mut self,
        reported_active: u32,
    ) -> Result<SmhEmptyFrame<'_>, SmhPoolError> {
        let live_slots = self.live_count();
        if reported_active != 0 || live_slots != 0 {
            return Err(SmhPoolError::NonEmpty {
                reported_active,
                live_slots,
            });
        }
        let pool_capacity = self.capacity();
        let active_limit = pool_capacity.min(ACTIVE_LIMIT);
        let scratch_count = active_limit / 2;
        let bytes = scratch_count as usize * SCRATCH_STRIDE;
        if self.scratch.len() < bytes {
            let additional = bytes - self.scratch.len();
            self.scratch
                .try_reserve_exact(additional)
                .map_err(|_| SmhPoolError::AllocationFailed)?;
            self.scratch.resize(bytes, 0);
        }
        Ok(SmhEmptyFrame {
            pool_capacity,
            active_limit,
            active_counts: [0; 3],
            flags: [0; 2],
            aux: [0; 28],
            scratch_used: 0,
            scratch_count,
            scratch: &self.scratch[..bytes],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pool_is_present_but_has_no_instances_across_frames() {
        let mut pool = SmhInstancePool::<u32>::new(None).unwrap();
        assert_eq!(pool.capacity(), 1);
        assert_eq!(pool.live_count(), 0);
        assert_eq!(pool.alias_capacity(), 1001);
        assert!(pool.alias(0).is_none());
        for _ in 0..2 {
            let frame = pool.maintain_empty(0).unwrap();
            assert_eq!(frame.pool_capacity, 1);
            assert_eq!(frame.active_limit, 1);
            assert_eq!(frame.active_counts, [0; 3]);
            assert_eq!(frame.flags, [0; 2]);
            assert_eq!(frame.aux, [0; 28]);
            assert_eq!(frame.scratch_used, 0);
            assert_eq!(frame.scratch_count, 0);
            assert!(frame.scratch.is_empty());
        }
        assert_eq!(pool.insert(42, 17).unwrap().index(), 0);
    }

    #[test]
    fn config_and_scratch_derive_from_capacity_not_live_count() {
        assert_eq!(SmhInstancePool::<()>::new(Some(-1)).unwrap().capacity(), 1);
        assert!(matches!(
            SmhInstancePool::<()>::new(Some(-2)),
            Err(SmhPoolError::InvalidCapacity(-2))
        ));
        assert!(matches!(
            SmhInstancePool::<()>::new(Some(0x1ffff)),
            Err(SmhPoolError::InvalidCapacity(0x1ffff))
        ));
        for (capacity, active_limit, scratch_count) in [(0, 0, 0), (3, 3, 1), (8193, 8192, 4096)] {
            let mut pool = SmhInstancePool::<()>::new(Some(capacity)).unwrap();
            let frame = pool.maintain_empty(0).unwrap();
            assert_eq!(frame.pool_capacity, capacity as u32);
            assert_eq!(frame.active_limit, active_limit);
            assert_eq!(frame.scratch_count, scratch_count);
            assert_eq!(frame.scratch.len(), scratch_count as usize * 0xb0);
        }
    }

    #[test]
    fn slot_reuse_invalidates_old_generation_and_unlinks_alias() {
        let mut pool = SmhInstancePool::new(None).unwrap();
        let first = pool.insert(1000, "first").unwrap();
        assert_eq!(first.index(), 0);
        assert_eq!(pool.alias(1000), Some(first));
        assert_eq!(pool.get(first), Some(&"first"));
        assert_eq!(
            pool.insert(1000, "duplicate"),
            Err(SmhPoolError::AliasOccupied(1000))
        );
        assert_eq!(
            pool.insert(1001, "invalid"),
            Err(SmhPoolError::AliasOutOfBounds(1001))
        );
        assert_eq!(pool.insert(0, "full"), Err(SmhPoolError::PoolExhausted));
        assert_eq!(pool.retire(first), Some("first"));
        assert!(pool.alias(1000).is_none());
        let second = pool.insert(0, "second").unwrap();
        assert_eq!(second.index(), first.index());
        assert_eq!(second.tag, first.tag + 0x20000);
        assert_eq!(pool.retire(first), None);
        assert_eq!(pool.get(first), None);
        assert_eq!(pool.get(second), Some(&"second"));
    }

    #[test]
    fn maintenance_refuses_nonempty_input_without_retiring_anything() {
        let mut pool = SmhInstancePool::new(None).unwrap();
        assert!(matches!(
            pool.maintain_empty(1),
            Err(SmhPoolError::NonEmpty {
                reported_active: 1,
                live_slots: 0
            })
        ));
        let handle = pool.insert(5, 42).unwrap();
        assert!(matches!(
            pool.maintain_empty(0),
            Err(SmhPoolError::NonEmpty {
                reported_active: 0,
                live_slots: 1
            })
        ));
        assert_eq!(pool.get(handle), Some(&42));
        assert_eq!(pool.retire(handle), Some(42));
        assert!(pool.maintain_empty(0).is_ok());
    }

    #[test]
    fn handle_cannot_alias_a_different_pool_generation() {
        let mut pool = SmhInstancePool::new(None).unwrap();
        let stale = pool.insert(0, 12).unwrap();
        drop(pool);
        let mut rebuilt = SmhInstancePool::new(None).unwrap();
        let current = rebuilt.insert(0, 13).unwrap();
        assert_eq!(stale.tag, current.tag);
        assert_eq!(rebuilt.retire(stale), None);
        assert_eq!(rebuilt.get(current), Some(&13));
    }

    #[test]
    fn generation_overflow_does_not_reissue_a_stale_handle() {
        let mut pool = SmhInstancePool::new(None).unwrap();
        pool.slots[0].generation = u64::MAX & !INDEX_MASK;
        let last = pool.insert(0, 7).unwrap();
        assert_eq!(pool.retire(last), Some(7));
        assert_eq!(pool.alias(0), None);
        assert_eq!(pool.get(last), None);
        assert_eq!(pool.insert(0, 8), Err(SmhPoolError::PoolExhausted));
        assert!(pool.maintain_empty(0).is_ok());
    }

    #[test]
    fn dropping_the_owner_releases_live_payloads() {
        let payload = std::sync::Arc::new(1);
        let mut pool = SmhInstancePool::new(Some(2)).unwrap();
        let a = pool.insert(0, payload.clone()).unwrap();
        let b = pool.insert(1, payload.clone()).unwrap();
        assert_ne!(a.index(), b.index());
        assert_eq!(std::sync::Arc::strong_count(&payload), 3);
        drop(pool);
        assert_eq!(std::sync::Arc::strong_count(&payload), 1);
    }
}
