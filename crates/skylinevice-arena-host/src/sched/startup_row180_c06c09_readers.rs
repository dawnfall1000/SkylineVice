//! C06-C09 open readers: static dispositions for the bind-slot setter `0092E0D0` callers and the
//! T# index pack at `02557FE4` (ELF VAs; PE RVA = VA + 0x10000).
//!
//! Result of the ELF analysis (`test_ps5_row180_c06c09_readers.py` re-derives it):
//!
//! * `0092E0D0(ctx, idx, new)` releases and replaces `ctx[idx*8 + 0xE780]`, **not** the view slot
//!   `ctx[0x40 + idx*8]` the callers fill. The `0xE780` array holds command-ring data blocks
//!   written by `00090C10` (or its inlined copies): the old value is divided by the legacy storage
//!   stride and decremented in the 0x50-byte block registry. All 257 calls in the seven named
//!   functions pass `RDX = 0` (release) except `036BAC7B`, which passes the `00090C10` result.
//!   A view record or a native token is never stored there, so the release cannot fault on one and
//!   needs **no** hook; hooking an entry with 400+ inlined siblings would only add cost.
//! * `02557FE4` reads `[[cell]+28h]+18h` of cell `0B3F0508`, which `062FED21`/`062FED3A` fill with a
//!   dictionary texture or `RetailDefaultBlackOpaque2dSlot`. A null cell is skipped by the engine's
//!   own `test rax,rax` at `02557FDB`. For a native texfamily backing the inline view's `+18h` is a
//!   native token: the arithmetic `(token - heap) >> 5` produces a meaningless dword that only
//!   reaches the constant block store at `02558601` (`[rax+rcx+7ECh]`), never a CPU dereference.
//!   The native pass must bind by cell identity (`texfamily::resolve_*`), not by this index.
//!
//! Consequently the 20 sites of `startup_row180_c06c09` whose only open readers are these eight
//! functions are admissible; the hook for the owner is [`admits_strict`].
use crate::startup_row180_c06c09::{Site, Verdict, site};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cleared {
    pub function: u32,
    pub why: &'static str,
}

const SETTER: &str =
    "calls 0092E0D0 with RDX=0 (or a 00090C10 block); the E780 array never holds a view/token";
pub(crate) static CLEARED: std::sync::LazyLock<Vec<Cleared>> = std::sync::LazyLock::new(|| vec![
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite02557720") as u32),
        why: "02557FE4: guarded null cell, token arithmetic only reaches a constant-block store",
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite0369E590") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("RtTraceRecorderWindowsSite7") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite063051F0") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite06308CA0") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite06319F50") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite0631A4D0") as u32),
        why: SETTER,
    },
    Cleared {
        function: (sv_core::sym!("Row180C06c09ReadersSite0631E720") as u32),
        why: SETTER,
    },
]);

pub(crate) fn is_cleared(function: u32) -> bool {
    CLEARED.iter().any(|c| c.function == function)
}

/// Open readers of a site that remain after the cleared set is removed.
pub(crate) fn residual_open(s: &Site) -> Vec<u32> {
    s.open.iter().copied().filter(|f| !is_cleared(*f)).collect()
}

/// Strict admission with the cleared readers: `Admit` sites plus `Readers` sites whose open readers
/// are all cleared. Keyed and format sites stay stock (texfamily replays them whatever is admitted).
/// Unknown return words are admitted exactly as `startup_row180_c06c09::admits` does.
pub(crate) fn admits_strict(ret: u32) -> bool {
    match site(ret) {
        None => true,
        Some(s) => match s.verdict {
            Verdict::Admit => true,
            Verdict::Readers => residual_open(s).is_empty(),
            Verdict::Keyed | Verdict::Format => false,
        },
    }
}

/// The stock T# index arithmetic at `02557FEC..02557FF3` (documented; used by the fixture).
pub(crate) fn stock_index_word(descriptor_word: u64, heap_base: u64) -> u32 {
    (descriptor_word.wrapping_sub(heap_base) >> 5) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_row180_c06c09::SITES;

    #[test]
    fn strict_policy_counts() {
        let admit = SITES.iter().filter(|s| s.verdict == Verdict::Admit).count();
        let cleared = SITES
            .iter()
            .filter(|s| s.verdict == Verdict::Readers && residual_open(s).is_empty())
            .count();
        let strict = SITES.iter().filter(|s| admits_strict(s.ret)).count();
        assert_eq!((admit, cleared, strict), (5, 20, 25));
        // Residual readers are exactly the unreviewed ones.
        let mut left: Vec<u32> = SITES
            .iter()
            .filter(|s| s.verdict == Verdict::Readers)
            .flat_map(residual_open)
            .collect();
        left.sort_unstable();
        left.dedup();
        assert_eq!(
            left,
            [
                (sv_core::sym!("Row180C06c09ReadersSite00207390") as u32),
                (sv_core::sym!("Row180C06c09ReadersSite0021F2D0") as u32),
                (sv_core::sym!("Row180C06c09ReadersSite01648150") as u32),
                (sv_core::sym!("Row180C06c09ReadersSite062C93B0") as u32),
                (sv_core::sym!("Row180C06c09ReadersSite062CA910") as u32),
                (sv_core::sym!("Row180C06c09ReadersSite062FDBB0") as u32),
                (sv_core::sym!("RtTraceRecorderWindowsSite4") as u32),
                (sv_core::sym!("RtTraceRecorderWindowsSite8") as u32),
                (sv_core::sym!("RtTraceRecorderWindowsSite5") as u32)
            ]
        );
        assert!(
            admits_strict(0x1234_5678),
            "unknown callers keep the existing arm's behaviour"
        );
    }

    #[test]
    fn cleared_functions_are_real_open_readers() {
        for c in CLEARED.iter() {
            assert!(
                SITES.iter().any(|s| s.open.contains(&c.function)),
                "{:#010x} is not an open reader of any site",
                c.function
            );
        }
    }

    #[test]
    fn token_arithmetic_never_faults() {
        let heap = 0x0000_0001_2345_0000u64;
        for token in [0u64, 0x10, 0x7FF6_0000_1000, u64::MAX, heap - 1, heap] {
            let _ = stock_index_word(token, heap);
        }
        assert_eq!(stock_index_word(heap + 32 * 7, heap), 7);
    }
}
