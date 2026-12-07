//! Detached C28 record ingress. Does not publish a guest root or bank word.
//! Read the handoff before adding this module to a runtime build.

use std::sync::{LazyLock, Arc, atomic::Ordering};

use crate::{startup_output::startup_row180_tailB as selectors, startup_row180_tail_a};

const PE_SHIFT: usize = 0x10000;
fn row_return() -> usize {
    sv_core::sym!("Row180C28recRowReturn")
}
fn stock_returns() -> [&'static [usize]; 2] {
    static DIRECT: LazyLock<[usize; 2]> = LazyLock::new(|| [sv_core::sym!("Row180C28recStockInnerReturn0350814D"), row_return()]);
    static NESTED: LazyLock<[usize; 3]> = LazyLock::new(|| [sv_core::sym!("Row180C28recStockNestedReturn03828772"), sv_core::sym!("Row180C28recStockNestedReturn03509C34"), row_return()]);
    [&*DIRECT, &*NESTED]
}
pub(crate) const STRIDE: usize = 80;
const MAX_RECORDS: u32 = 257; // 064DA0E8..064DA11A clears 257 entries.
const FALLBACK_COUNT: u32 = 256;

/// The stock key and an exact copy of the inline array at [producer RBP-5080h].
/// This is NOT a published root. Use only after owner/descriptor validation at
/// the future cut. The first caller runs before either Tail A or Tail B.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct KeyedInput {
    pub key: u64,
    pub count: u32,
    pub bytes: Box<[u8]>,
}

/// Each return is a PE RVA, innermost first, starting at 064D9FF0's frame.
/// `listed_count` is the input dword at +4, before adding the inline last row.
/// The caller must pass the checked stack slice, not the original 112-byte
/// source entries. Only the original converter determines the row bytes.
pub(crate) fn capture_keyed_input(
    returns: &[usize],
    key: u64,
    listed_count: u32,
    bytes: &[u8],
) -> Option<KeyedInput> {
    if !stock_returns().iter().any(|chain| {
        returns.len() == chain.len()
            && returns
                .iter()
                .zip(*chain)
                .all(|(&rva, &va)| rva == va + PE_SHIFT)
    }) {
        return None;
    }
    let count = listed_count.checked_add(1)?;
    if count > MAX_RECORDS || bytes.len() != count as usize * STRIDE {
        return None;
    }
    Some(KeyedInput {
        key,
        count,
        bytes: bytes.into(),
    })
}

/// No allocation or guest handle fabrication. The GPU submit owner must keep
/// this Arc until GPU last use; retirement of Tail A's map is not that receipt.
pub(crate) fn fallback_lease(image: usize) -> Option<Arc<startup_row180_tail_a::BillboardSeed>> {
    let lease = startup_row180_tail_a::acquire(image)?;
    let binding = lease.binding();
    (binding.buffer != ash::vk::Buffer::null()
        && binding.offset == 0
        && binding.range == u64::from(FALLBACK_COUNT) * STRIDE as u64)
        .then_some(lease)
}

/// Tail B publishes guest ordinal bytes, not the `+0x10` hash-remap lane
/// written by 061AD28B. Read the actual publication, preserving `FF` as absent.
///
/// # Safety
/// `image` must be the current title PE base on a synchronized consumer path,
/// after Tail B declaration and before any selector writes/teardown. Tail B's
/// process-wide flag cannot qualify an arbitrary mapped image or a generation.
pub(crate) unsafe fn published_selector(image: *const u8, hash: u32) -> Option<u8> {
    if image.is_null()
        || selectors::skylinevice_row180_tailb_native.load(Ordering::Acquire) & 1 == 0
    {
        return None;
    }
    selector_by_hash(hash, |cell| unsafe { image.add(PE_SHIFT + cell).read() })
}

fn selector_by_hash(hash: u32, read: impl FnOnce(usize) -> u8) -> Option<u8> {
    let &(_, cell) = selectors::SELECTORS
        .iter()
        .find(|&&(candidate, _)| candidate == hash)?;
    let ordinal = read(cell);
    (ordinal != u8::MAX).then_some(ordinal)
}

/// Byte offset of word +0x0C in the two-bank CPU output. This deliberately
/// does not produce the packed guest address or write to the title array.
pub(crate) fn record_word_offset(bank: u32, slot: i16) -> Option<usize> {
    let slot = usize::try_from(slot).ok()?;
    (bank < 2 && slot < 1024).then(|| bank as usize * 0x5000 + slot * 0x14 + 0x0c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingress_requires_exact_ancestry_and_copies_terminal_row() {
        let mut bytes = [0x12u8; 160];
        bytes[80..].fill(0x9a);
        for chain in stock_returns() {
            let chain: Vec<_> = chain.iter().map(|va| va + PE_SHIFT).collect();
            let input = capture_keyed_input(&chain, 0x0123_4567_7654_3210, 1, &bytes).unwrap();
            assert_eq!(input.count, 2);
            assert_eq!(input.key, 0x0123_4567_7654_3210);
            assert_eq!(&*input.bytes, bytes);
            assert!(capture_keyed_input(&chain, 0, 0, &bytes).is_none());
            assert!(capture_keyed_input(&chain, 0, 1, &bytes[..159]).is_none());
            assert!(capture_keyed_input(&chain, 0, 257, &[0; 258 * STRIDE]).is_none());
            assert!(capture_keyed_input(&chain, 0, u32::MAX, &[]).is_none());
            assert!(capture_keyed_input(&chain, 0, 256, &[0; 257 * STRIDE]).is_some());
            assert!(capture_keyed_input(&chain[..1], 0, 1, &bytes).is_none());
        }
        assert!(capture_keyed_input(stock_returns()[0], 0, 1, &bytes).is_none());
    }

    #[test]
    fn output_is_a_rotating_bank_not_a_stack_or_selector_slot() {
        assert_eq!(record_word_offset(0, 0), Some(0x0c));
        assert_eq!(record_word_offset(0, 1023), Some(0x4ff8));
        assert_eq!(record_word_offset(1, 0), Some(0x500c));
        assert_eq!(record_word_offset(1, 1023), Some(0x9ff8));
        assert_eq!(record_word_offset(2, 0), None);
        assert_eq!(record_word_offset(0, -1), None);
        assert_eq!(record_word_offset(0, 1024), None);
    }

    #[test]
    fn selector_hash_uses_tail_b_cells_and_preserves_missing() {
        assert_eq!(
            selector_by_hash(0x6ac7_10c2, |cell| {
                assert_eq!(cell, sv_core::sym!("Row180TailBSelectorAf48"));
                41
            }),
            Some(41)
        );
        assert_eq!(selector_by_hash(0x6ac7_10c2, |_| 255), None);
        assert_eq!(selector_by_hash(0, |_| panic!("unknown cell read")), None);
        assert!(fallback_lease(0).is_none());
    }
}
