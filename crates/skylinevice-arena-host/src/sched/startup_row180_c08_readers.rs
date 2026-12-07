//! Row 180 C08 builder `063263F0`, blocks after the first format-0x57 texture (ELF VAs; PE RVA = VA +
//! 0x10000). Static facts the ELF proves, re-derived by `test_ps5_row180_c08_readers.py`. Nothing here
//! is an observed boot edge.
//!
//! * **0x57 pair** (`06327FEC`, `063280C1`, views `0632805C`, `06328131`): after the r7-1a texfamily
//!   fix the root is native. Every reader of its four cells is a null-guarded pointer copy or a
//!   bookkeeping call preceded by the engine's own id guard, so none of the predicted open readers
//!   (`00921860`, `0369E590`, `06333430`) can fault on a native record ([`READERS`]).
//! * **Tail triple** (`063294F8 -> 025D3360`, shell `0B3F4630`): three typed roots `0x2000 x 8`, seeded from
//!   the builder's zeroed `0x10000`-byte span. G5 admits it with three rows (`g5-c08-triple.patch`;
//!   [`TRIPLE`] mirrors the recipe). The stock constructor then stores null roots and null raw-view
//!   slots into the shell, and two engine readers dereference them unguarded: `3256CB0`
//!   (`0325DF1F`) and `632F110` (`063324DF`). [`GUARDS`] are the owner-qualified traps.
#![allow(dead_code)]

/// Instruction-level disposition of a reader of a native texfamily record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Disposition {
    /// `[[cell+idx*8]+8]+0x28` copied into a bind slot (`ctx+0x40+i*8` or `ctx+0x39C0+i*8`); the
    /// value is a pointer, not dereferenced here.
    PointerCopy,
    /// Null test, then `RecordResourceAccessBookkeeping` behind `dec ecx; cmp cx,[0E7BBC50]; jae`
    /// (some also copy the pointer into a bind slot afterwards).
    GuardedBookkeeping,
    /// Release of the cell in `063296C0` (texfamily retire windows).
    Teardown,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reader {
    pub site: u32,
    pub function: u32,
    /// Cell base, indexed by the dword at `0B3F3E60` (frame parity 0/1).
    pub cell: u32,
    pub disposition: Disposition,
}

const fn r(site: u32, function: u32, cell: u32, disposition: Disposition) -> Reader {
    Reader {
        site,
        function,
        cell,
        disposition,
    }
}

use Disposition::{GuardedBookkeeping as G, PointerCopy as P};

/// Every direct reader of the cells `0B3F4600/4608` (roots) and `0B3F4610/4618` (views), from a
/// whole-image scan of the ELF. `063263F0` (writer) and `063296C0` (teardown) are not listed.
pub(crate) static READERS: std::sync::LazyLock<[Reader; 10]> = std::sync::LazyLock::new(|| {
    [
        r(
            sv_core::sym!("Row180C08ReadersReadersSite12") as u32,
            sv_core::sym!("Row180C08ReaderFunction") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            G,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite13") as u32,
            sv_core::sym!("Row180C08ReaderFunction2") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            G,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite14") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite7") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            G,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite15") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite7") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            G,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite16") as u32,
            sv_core::sym!("Row180C08ReaderFunction3") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            P,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite17") as u32,
            sv_core::sym!("Row180C08ReaderFunction4") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            P,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite18") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite3") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            G,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite19") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite8") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            P,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite20") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite8") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
            P,
        ),
        r(
            sv_core::sym!("Row180C08ReadersReadersSite21") as u32,
            sv_core::sym!("Row180C08ReaderFunction5") as u32,
            sv_core::sym!("Row180C08ReaderCell2") as u32,
            G,
        ),
    ]
});

/// Stock cell teardown sites in `063296C0` (retired by the texfamily windows).
pub(crate) static TEARDOWN: std::sync::LazyLock<[(u32, u32); 6]> = std::sync::LazyLock::new(|| {
    [
        (
            sv_core::sym!("Row180C08TeardownSite") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
        ),
        (
            sv_core::sym!("Row180C08TeardownSite2") as u32,
            sv_core::sym!("Row180C08ReaderCell2") as u32,
        ),
        (
            sv_core::sym!("Row180C08TeardownSite3") as u32,
            sv_core::sym!("Row180C08ReaderCell") as u32,
        ),
        (
            sv_core::sym!("Row180C08TeardownSite4") as u32,
            sv_core::sym!("Row180C08TeardownCell") as u32,
        ),
        (
            sv_core::sym!("Row180C08TeardownSite5") as u32,
            sv_core::sym!("Row180C08TeardownCell2") as u32,
        ),
        (
            sv_core::sym!("Row180C08TeardownSite6") as u32,
            sv_core::sym!("Row180C08TeardownCell") as u32,
        ),
    ]
});

/// The engine's own id guard in front of every bookkeeping call: `dec ecx` on the legacy id at
/// `backing+0x12`, `cmp cx,[0E7BBC50]`, `jae` skips. A native record has id 0.
pub(crate) fn bookkeeping_skips(id: u16, capacity: u16) -> bool {
    // `movzx ecx,word [..+12h]; dec ecx; cmp cx,[0E7BBC50]; jnb skip` (cx = low 16 bits).
    (id.wrapping_sub(1)) >= capacity
}

/// Recipe of the `025D3360` call at `063294F8` (return word `063294FD`), proved from the ELF:
/// `esi 2, edx 0x2000, ecx 8, r8d 2, r9 &{payload, 0x10000, 0}, stack 2/0x2d/0/0`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Triple {
    pub call_site: u32,
    pub return_word: u32,
    pub count: u32,
    pub stride: u32,
    pub kind: u32,
    pub opts: u32,
    pub r9: u32,
    pub stack_tag: (u64, u64),
    pub seed_size: u32,
    /// The `025D3360` inner call sites G5 cuts (`025D58D0`).
    pub cuts: [u32; 3],
}

pub(crate) static TRIPLE: std::sync::LazyLock<Triple> = std::sync::LazyLock::new(|| Triple {
    call_site: sv_core::sym!("Row180C08ReadersTripleCallAnchor22") as u32,
    return_word: sv_core::sym!("Row180C08TripleCallReturn") as u32,
    count: 0x2000,
    stride: 8,
    kind: 2,
    opts: 0x88,
    r9: 2,
    stack_tag: (0x2d, 0),
    seed_size: 0x1_0000,
    cuts: [
        sv_core::sym!("Row189ResourcesRoot") as u32,
        sv_core::sym!("Row189ResourcesRoot2") as u32,
        sv_core::sym!("Row189ResourcesRoot3") as u32,
    ],
});

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    /// Non-null: replay the original instruction.
    Replay,
    /// Null: the owner (G5 triple, or a failed stock factory) left no object here.
    Trap,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Guard {
    /// First byte of the replaced window.
    pub site: u32,
    pub function: u32,
    pub window: &'static str,
    /// Stock failure without the guard.
    pub failure: &'static str,
}

/// Owner-qualified guards on the unguarded shell dereferences.
pub(crate) static GUARDS: std::sync::LazyLock<[Guard; 2]> = std::sync::LazyLock::new(|| {
    [
        Guard {
            site: sv_core::sym!("Row180C08ReadersGuardsAnchor26") as u32,
            function: sv_core::sym!("Row180C08ReadersGuards") as u32,
            window: "498b060fb7480c",
            failure: "AV at 0325DF22: movzx ecx,[rax+0Ch] with rax = [shell+0] = 0",
        },
        Guard {
            site: sv_core::sym!("Row180C08ReadersGuardsAnchor27") as u32,
            function: sv_core::sym!("RtTraceRecorderWindowsSite3") as u32,
            window: "488b44d658488b5008",
            failure: "AV at 063324E4: mov rdx,[rax+8] with rax = [shell+rdx*8+58h] = 0",
        },
    ]
});

pub(crate) fn guard_verdict(loaded: u64) -> Verdict {
    if loaded == 0 {
        Verdict::Trap
    } else {
        Verdict::Replay
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Status {
    /// Served natively by an installed owner in the r7 PE.
    Native,
    /// Stock CPU code that runs unchanged on a native or null object.
    StockCpu,
    /// Needs the patch/guard of this work.
    ThisWork,
    /// Stock arm without a native owner; consequence stated in the ledger.
    Open,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    pub va: u32,
    pub status: Status,
}

/// Execution order inside `063263F0` after `06327FEC` (call sites; the ledger text is in
/// `target/handoff-row180-c08-readers.md`).
pub(crate) static ORDER: std::sync::LazyLock<[Block; 13]> = std::sync::LazyLock::new(|| {
    [
        Block {
            va: sv_core::sym!("Row180C06c09CallsSite50") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite2") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C06c09CallsSite51") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite4") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C06c09CallsSite52") as u32,
            status: Status::Open,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersSite06328282") as u32,
            status: Status::Open,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite6") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite7") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersSite0632839F") as u32,
            status: Status::StockCpu,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite8") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersCallsSite9") as u32,
            status: Status::Native,
        },
        Block {
            va: sv_core::sym!("Row180C08PostAnchorsAnchor12") as u32,
            status: Status::Open,
        },
        Block {
            va: sv_core::sym!("Row180C08ReadersTripleCallAnchor22") as u32,
            status: Status::ThisWork,
        },
    ]
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_records_skip_bookkeeping() {
        // id 0 (no legacy registry entry) wraps to 0xFFFF >= any capacity.
        for cap in [1u16, 100, 0x7FFF, 0xFFFE] {
            assert!(bookkeeping_skips(0, cap));
        }
        // A legacy id inside the registry is not skipped.
        assert!(!bookkeeping_skips(5, 100));
        assert!(bookkeeping_skips(101, 100));
    }

    #[test]
    fn reader_table_is_ordered_and_unique() {
        let mut sites: Vec<u32> = READERS.iter().map(|r| r.site).collect();
        let n = sites.len();
        sites.sort_unstable();
        sites.dedup();
        assert_eq!(sites.len(), n);
        assert_eq!(n, 10);
        assert!(
            READERS
                .iter()
                .all(|r| matches!(r.cell, cell if cell == sv_core::sym!("Row180C08ReaderCell") as u32 || cell == sv_core::sym!("Row180C08ReaderCell2") as u32))
        );
        let cleared: Vec<u32> = [
            sv_core::sym!("RtTraceRecorderWindowsSite7") as u32,
            sv_core::sym!("Row180C08ReaderFunction5") as u32,
            sv_core::sym!("RtTraceRecorderWindowsSite8") as u32,
        ]
        .into_iter()
        .filter(|f| READERS.iter().any(|r| r.function == *f))
        .collect();
        assert_eq!(
            cleared.len(),
            3,
            "the three predicted open readers are all table readers"
        );
    }

    #[test]
    fn triple_recipe_is_self_consistent() {
        let t = &*TRIPLE;
        assert_eq!(
            u64::from(t.count) * u64::from(t.stride),
            u64::from(t.seed_size)
        );
        assert_eq!(t.return_word, t.call_site + 5);
        assert_eq!(t.cuts.len(), 3);
    }

    #[test]
    fn guards_trap_only_on_null() {
        assert_eq!(guard_verdict(0), Verdict::Trap);
        assert_eq!(guard_verdict(0x7FF6_0000_1000), Verdict::Replay);
        assert_eq!(GUARDS.len(), 2);
        for g in GUARDS.iter() {
            assert!(g.window.len() / 2 >= 5, "a jmp rel32 must fit");
        }
    }

    #[test]
    fn order_is_ascending_and_statuses_counted() {
        assert!(ORDER.windows(2).all(|w| w[0].va < w[1].va));
        let count = |s| ORDER.iter().filter(|b| b.status == s).count();
        assert_eq!(count(Status::ThisWork), 1);
        assert_eq!(count(Status::Native), 8);
    }
}
