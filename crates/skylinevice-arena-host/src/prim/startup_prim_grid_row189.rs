//! Row 189 mode-2 grid inputs at the existing `025D5B20` backing cut.
//! Keep the stock setup, prior root release, raw-view creation and publications.
use super::{PrerenderShape, title_word};
use crate::startup_title_memory::read_title_memory;
use anyhow::Result;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Seed {
    Null,
    FullCopy,
}

// Separate from the row-189 03C589F0 owner. The 025D6CE0 edge is a tail
// jump (0299F25D), so [caller RBP+8] in that helper is 03C67648.
pub(super) fn shape(ret: u32, outer: Option<u32>) -> Option<(PrerenderShape, Seed)> {
    use Seed::{FullCopy, Null};
    let (count, stride, flags, tag, seed) = match ret {
        0x0386_B845 if outer == Some(0x03C6_760E) => (Some(0x200), 12, 0x88, 0x2d, Null),
        0x0386_BB61 if outer == Some(0x03C6_7643) => (None, 4, 0x88, 0x2d, Null),
        // 0411EDE0 has just these two direct callers, both in row 189.
        0x0411_EE39 if matches!(outer, Some(0x0299_EFDC | 0x03C5_A230)) => {
            (None, 8, 0x88, 0x2d, Null)
        }
        0x0411_EEC4 if matches!(outer, Some(0x0299_EFDC | 0x03C5_A230)) => {
            (Some(8), 4, 0x90, 0x27, FullCopy)
        }
        0x0411_EF8A if matches!(outer, Some(0x0299_EFDC | 0x03C5_A230)) => {
            (None, 4, 0x88, 0x27, FullCopy)
        }
        0x025D_2609 if outer == Some(0x0299_EFE4) => (None, 32, 0x88, 0x2d, FullCopy),
        0x025D_6DB3 if outer == Some(0x03C6_7648) => (None, 32, 0x88, 0x2d, FullCopy),
        0x025D_6E61 if outer == Some(0x03C6_7648) => (None, 200, 0x88, 0x2d, FullCopy),
        0x025D_6FD1 if outer == Some(0x03C6_7648) => (None, 4, 0x88, 0x2d, FullCopy),
        0x025D_7163 if outer == Some(0x03C6_7648) => (None, 4, 0x90, 0x27, FullCopy),
        0x025D_720B if outer == Some(0x03C6_7648) => (Some(8), 4, 0x90, 0x27, FullCopy),
        0x025D_725F if outer == Some(0x03C6_7648) => (Some(0x80), 36, 0x88, 0x2d, Null),
        0x025D_73DE if outer == Some(0x03C6_7648) => (Some(0x280), 4, 0x90, 0x27, FullCopy),
        0x025D_742F if outer == Some(0x03C6_7648) => (Some(0xc01), 64, 0x88, 0x2d, Null),
        0x03C6_7769 | 0x03C6_77C5 => (Some(16), 4, 0x90, 0x27, Null),
        // 03C5EEFA -> 03C5E570 -> 03C55780: named scene grids.
        0x03C5_5AFE => (None, 68, 0x88, 0x2d, Null),
        0x03C5_5C0C | 0x03C5_5CE9 | 0x03C5_5DBC => (None, 4, 0x88, 0x2a, Null),
        0x03C5_5C7F => (Some(33), 4, 0x88, 0x2a, Null),
        0x03C5_5D52 | 0x03C5_5E25 | 0x03C5_6087 | 0x03C5_6153 => (Some(1), 4, 0x88, 0x2a, Null),
        0x03C5_5E8E | 0x03C5_5EF7 => (Some(8), 4, 0x90, 0x2a, Null),
        0x03C5_5F5C => (Some(4), 4, 0x90, 0x2a, Null),
        0x03C5_5FBB => (Some(5), 4, 0x90, 0x27, Null),
        0x03C5_601E => (Some(0x20000), 16, 0x88, 2, Null),
        0x03C5_60F0 => (Some(0x20000), 4, 0x88, 0x2a, Null),
        // 03C5EF01, 03C5EF5E and 03C5EF7A continuations.
        0x0394_CC22 => (Some(0x300), 16, 0x88, 0x2d, Null),
        0x03C5_BDBB | 0x03C5_BE16 => (Some(16), 4, 0x90, 0x27, Null),
        0x0386_DF51 => (None, 4, 0x88, 0x2d, Null),
        0x03F7_AA5E => (Some(0x17000), 4, 0x80, 0x2d, Null),
        0x03F7_AAAA => (Some(0x25000), 4, 0x80, 0x2d, Null),
        0x03F7_AAF6 => (Some(0x4000), 4, 0x88, 0x2d, Null),
        0x03C5_A43D => (None, 4, 0x90, 0x27, FullCopy),
        // r62-s8c0: the eleven direct 025D58D0 calls of the volume bank 064149E0 (stage 03C589F0),
        // release 06420840; exact null source (any other source replays stock).
        0x0641_5828 => (Some(1), 8, 0x88, 0x0a, Null),
        0x0641_6511 | 0x0641_6581 => (Some(0x140), 8, 0x88, 0x0a, Null),
        0x0641_7053 => (Some(0x10), 4, 0x90, 0x27, Null),
        0x0641_7fa0 | 0x0641_8006 => (Some(0x100), 4, 0x90, 0x27, Null),
        0x0641_70ce | 0x0641_80bb | 0x0641_811d | 0x0641_8182 | 0x0641_81d9 => (None, 4, 0x88, 0x2a, Null),
        // r62-s5ba: 03C5BAD6 / 03C5BC5C -> 063D7D60 -> 063D7DFD 063D78B0 -> 063D7937: voxel grid
        // `15*W*H*D x 4`, flags 0x108 (stored 0x188, embedded aux), tag 2D, null source, MODE 1
        // (see `mode`). Single caller chain, so no outer word.
        ret if ret == sv_core::sym!("MenuWitnessR63VoxelGridReturn") as u32 => (None, 4, 0x188, 0x2d, Null),
        // ---- w2-15 (wave-2 package 15; evidence target/wk-r62-w2-15/handoff.md) ----
        // 02522950 deferred-lighting warmup (root 180, caller 02529434): two 0x180 x 16 roots, null
        // source, kind 1, mode 0, tag 2D, prior = old B5E8ED0/B5E8ED8. Reached only when the 02522979
        // window owner (startup_deferred_lighting_buffers) replays stock (no mounted declarations, or
        // a stock-occupied bank); the raw aliases 025229E1/02522A39 then resolve by root identity.
        0x0252_29AF | 0x0252_2A15 => (Some(0x180), 16, 0x88, 0x2d, Null),
        // ---- end w2-15 ----
        _ => return None,
    };
    Some((
        PrerenderShape {
            count,
            stride,
            flags,
            tag,
        },
        seed,
    ))
}

/// Stock kind-word mode bits `(mode << 3) & 0x18` (`025D5A43`) of a row-189 post-shell root. Mode 1
/// only changes the console allocation rounding (025D5B37..025D5B49); every other row is mode 0.
pub(super) const MODE_BITS: u16 = 0x18;
pub(super) fn mode(ret: u32) -> u16 {
    if ret == sv_core::sym!("MenuWitnessR63VoxelGridReturn") as u32 { 1 } else { 0 } // r62-s5ba voxel grid
}

pub(super) fn uses_outer(ret: u32) -> bool {
    matches!(
        ret,
        0x0386_B845
            | 0x0386_BB61
            | 0x0411_EE39
            | 0x0411_EEC4
            | 0x0411_EF8A
            | 0x025D_2609
            | 0x025D_6DB3
            | 0x025D_6E61
            | 0x025D_6FD1
            | 0x025D_7163
            | 0x025D_720B
            | 0x025D_725F
            | 0x025D_73DE
            | 0x025D_742F
    )
}

// Stock 025D5A67/70 separates null and copied sources from borrowed sources.
// A copied source is {data, bytes, 0}, and stock memcpy happens before RAX
// publication. Copy the real initializer; do not zero over nonzero seeds.
pub(super) fn seed_pointer(policy: Seed, source: usize, bytes: u64) -> Result<Option<usize>> {
    if policy == Seed::Null {
        return Ok((source == 0).then_some(0));
    }
    if source == 0 {
        return Ok(None);
    }
    let mut desc = [0; 24];
    read_title_memory(source as *const u8, &mut desc)?;
    let ptr = usize::from_le_bytes(desc[..8].try_into()?);
    let len = u64::from_le_bytes(desc[8..16].try_into()?);
    let borrowed = u64::from_le_bytes(desc[16..].try_into()?);
    Ok((ptr != 0 && len == bytes && borrowed == 0).then_some(ptr))
}

/// # Safety
/// `host` is a fresh writable mapping of at least `bytes` bytes.
pub(super) unsafe fn copy_seed(host: usize, seed: usize, bytes: u64) -> Result<()> {
    if seed != 0 {
        debug_assert!(bytes <= super::MAX_BYTES);
        // SAFETY: fresh unpublished coherent mapping of `bytes`; only the
        // current producer can touch it until the stock constructor returns.
        let destination =
            unsafe { std::slice::from_raw_parts_mut(host as *mut u8, bytes as usize) };
        read_title_memory(seed as *const u8, destination)?;
    }
    Ok(())
}

// Called only for an exact inner return in `uses_outer`. All such callers
// establish RBP; 025D6CE0 tail-entry still establishes its own frame pointer.
pub(super) fn outer_pc(frame: usize) -> Result<usize> {
    title_word(title_word(frame)? + 8)
}
