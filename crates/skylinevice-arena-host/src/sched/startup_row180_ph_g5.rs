//! Row 180 post-hair group G5: native owners for the late buffer/view banks
//! and scaled targets that follow the hair tails (ledger items C15, C20, C22,
//! C24, C25, C27; target/row180-post-hair-frontier.md).
//!
//! | item | producer cuts (ELF) | enclosing return word |
//! |---|---|---|
//! | C15 | 0637ECE3/ED1A/ED51 roots, ED85/EDA4/EDC3 raw views, EE24/EE43 structured views | 064D740F |
//! | C20 | 025D3426/3458/3483 triple roots (025D3360), 0386A676/0386AC3D keyed targets | 02523D6F; 0386ABEA; 02523CE6 |
//! | C22 | 014CCE3B 6000x48 structured root | 064D7FCB |
//! | C24 | 06480424..06480656 six D16 targets, 025D3426/3458/3483 triple roots | 064D829E; 064806E6 |
//! | r46-m1 | 025D3426/3458/3483 water readback triple (025D35E0), native records | 025D3676 |
//! | C25 | 064D864B/8683/86B7 roots, 86F0/8718 aliases, 876A/87A3 loop roots, 880E seeded root | 064E8D2D |
//! | C27 | 025D4533/45AE/467B/46FD roots, 4565/45D9/4604/46B4/472C/4751 views | 066FF1D6 |
//!
//! Every cut is the engine operation, not the console constructor: the SysV
//! export receives the saved register frame of the detoured `call`, the
//! original frame pointer, `rbx` (shell owner) and `r13` (loop index), and
//! admits the call only when the enclosing return word, every register, every
//! stack argument and the cold guest cell match the pinned recipe. Anything
//! else replays stock with its original return word; a recognised caller with a
//! changed recipe takes a focused UD2. Admitted resources live in a native
//! registry keyed by (image, owner, ELF cell, index); the guest cells are left
//! null. Native allocation failure stores the same null the failed stock factory
//! returns and registers nothing, so the original null-root diagnostics run.
//!
//! Representation (Vulkan 1.3 spec chapters cited per type below): buffers are
//! leased slices of renderer-owned slabs; raw and structured full-range views are storage
//! buffer ranges `(buffer, slice_base, count*stride)`, not texel views, because the
//! element counts exceed the guaranteed `maxTexelBufferElements` (limits.md)
//! and `{0, UINT_MAX, 0}` is the full-range recipe (descriptorsets.md,
//! VUID-VkDescriptorBufferInfo-range-00341/00342 and
//! VUID-VkWriteDescriptorSet-descriptorType-00333). Seeded roots use
//! host-visible coherent memory and are written once before publication
//! (memory.md, host access and coherency). Targets are 2D optimal-tiling
//! images checked with `vkGetPhysicalDeviceImageFormatProperties`
//! (resources.md, formats.md); D16 is a depth/sampled target.
//!
//! Observed vs static: nothing here has been observed in a boot. Every
//! admission recipe below is static (retail ELF disassembly). First consumers
//! of the owned cells are guarded by the installer (status export) and trap
//! until lowered; the shell-embedded `025D3360` roots have no static cell, so
//! their readers cannot be enumerated and are listed as residual.

use crate::sched::renderer_banks::with_startup_g5_slices;
#[cfg(test)]
use crate::startup_row180_g5_slices::Limits;
use crate::startup_row180_g5_slices::{BufferSlice, Class, SlicePool};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x10000;
/// Replay the stock call (original return word and stack arguments).
pub const STOCK: u32 = 0;
/// Native owner admitted; the stock store publishes null.
pub const NATIVE: u32 = 1;
/// Recognised caller, changed recipe or mixed ownership: focused UD2.
pub const REFUSE: u32 = 2;
/// Native allocation failed before any publication; stock stores null.
pub const FAILED: u32 = 3;
/// Native engine root record published in the saved RAX (frame + 0x40); the
/// thunk restores the frame and resumes after the call with that RAX.
pub const RECORD: u32 = 4;

// Saved-register frame written by attach_ps5_txd_views._SAVE: the address in
// [spill+0x200] points at the pushed R11; the original RSP is +0xD0.
const F_R9: usize = 2;
const F_R8: usize = 3;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;
const F_RAX: usize = 8;
/// Original RSP is the frame address + 0xD0 (not a stored value).
const F_SP_BYTES: u64 = 0xd0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Count {
    Fixed(u32),
    /// `mult * dword[cell]`, with the cell an ELF address of a title config dword.
    GuestTimes(u32, u32),
    /// Any non-zero count derived from title configuration.
    Positive,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seed {
    /// RCX must be null.
    None,
    /// RCX is `{payload, size, backing=0}`; size must equal `exact`.
    Exact(u32),
    /// RCX is null or an inline-copy descriptor no larger than the buffer.
    Optional,
}

#[derive(Clone, Copy, Debug)]
struct RootShape {
    count: Count,
    stride: u32,
    kind: u32,
    opts: u32,
    r9: u32,
    stack0: u64,
    stack1: u64,
    seed: Seed,
    /// Triple only: publish a native engine root record (shared grid-root
    /// owner, `startup_prim_grid_roots::publish_g5_record`) as the constructor's
    /// RAX instead of a null root, so the stock `025D3360` continuation keeps
    /// the root and builds its raw views through the raw-view owner.
    record: bool,
}

#[derive(Clone, Copy, Debug)]
enum Extent {
    Fixed(u16, u16),
    Dynamic,
}

#[derive(Clone, Copy, Debug)]
struct ImageShape {
    key: u32,
    usage: u64,
    desc_tail: [u8; 10],
    extent: Extent,
    /// First clear dword must equal this (depth 1.0f) or be zero (color).
    clear0: u32,
}

#[derive(Clone, Copy, Debug)]
enum Role {
    Root(RootShape),
    /// Array element root; cell is the array-base cell, index is R13.
    Loop(RootShape),
    /// Shell-embedded triple root of 025D3360: owner is RBX, cell is the slot.
    Triple(RootShape),
    View {
        root: u32,
        structured: bool,
    },
    Image(ImageShape),
    /// 01BCBCD0 record-derived 128 x 1 texture seeded from a CPU stack buffer.
    Texture,
}

#[derive(Clone, Copy, Debug)]
struct Row {
    va: u32,
    ret: u32,
    cell: u32,
    role: Role,
}

const fn shape(
    count: Count,
    stride: u32,
    kind: u32,
    opts: u32,
    tag: (u64, u64),
    seed: Seed,
) -> RootShape {
    RootShape {
        count,
        stride,
        kind,
        opts,
        r9: 0,
        stack0: tag.0,
        stack1: tag.1,
        seed,
        record: false,
    }
}

/// Resolved ELF VA of a retail 1.0 title symbol, narrowed to the `u32` coordinates of the cut tables.
macro_rules! elf32 {
    ($name:literal) => {
        sv_core::sym!($name) as u32
    };
}

/// Enclosing return word of a cut, resolved from the title symbols on first use.
#[derive(Clone, Copy)]
struct Ret(fn() -> u32);

impl Ret {
    const fn new(resolve: fn() -> u32) -> Self {
        Self(resolve)
    }

    fn get(self) -> u32 {
        (self.0)()
    }
}

impl From<Ret> for u32 {
    fn from(ret: Ret) -> u32 {
        ret.get()
    }
}

macro_rules! ret_word {
    ($name:literal) => {
        Ret::new(|| elf32!($name))
    };
}

const C15: Ret = ret_word!("Row180PhG5C15ReturnWord");
const C22: Ret = ret_word!("Row180P4CensusAnchorsSite13");
const C25: Ret = ret_word!("Row180PhG1AncestrySite93");
const C27: Ret = ret_word!("Row180PhG5C27ReturnWord");
const C20_TRIPLE: Ret = ret_word!("Row180PhG5C20TripleReturnWord");
const C24_TRIPLE: Ret = ret_word!("Row180PhG5C24TripleReturnWord");
/// C08 builder `063263F0`: `call 025D3360` at 063294F8, enclosing return word 063294FD.
const C08_TRIPLE: Ret = ret_word!("Row180PhG5C08TripleReturnWord");
/// C16 cascade-lighting owner builder `02996430` (`ConfigureRetailCascadeLightingFromSettings`
/// helper): `call 025D3360` at 02996A72, enclosing return word 02996A77. r17 survey 1 stop.
const C16_TRIPLE: Ret = ret_word!("Row180PhG5C16TripleReturnWord");
/// GPU-written readback ring bank `03A6DAF0` (three 24-byte entries at `0C099E60`, count `0C099EA8`, lock
/// `0C099E40`), reached from the row 180 mode-two producer `066FEEB0` (`066FEEF3`). Each entry's shell is built
/// by `03A6DB80`: `call 025D3360` at 03A6DBD4, enclosing return word 03A6DBD9. r26-witness stop: the stock
/// roots hit the `014CA270` aux-view pool pop (INT41 `014CA5DB`, via `025D5AF2`) and the raw view at
/// `025D3512` the `0135E150` pool pop (INT41 `0135E49C`).
const READBACK_TRIPLE: Ret = ret_word!("Row180PhG5ReadbackTripleReturnWord");
/// r46-m1: water readback triple. `06154860` (water subtree init, `06156169`) calls `025D35E0`, which zeroes a
/// 0x78-byte shell at `[owner+220740h]` and calls `025D3360(shell, 0, 0x100, 4, 2, &desc; 2, 0x2d, 0, 0)` at
/// 025D3671, enclosing return word 025D3676. `desc` (`rbp-48h`, 025D3603..3623) is `{owner+220340h, 0x400,
/// backing 0}`, so each inner root is `025D58D0(0x100, 4, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)` seeded
/// with the same 0x400 CPU bytes. r45-witness stop: the stock roots hit the `014CA270` aux-view pool pop (INT41
/// `014CA5DB` via `025D5AF2`, three times). Consumers read only the record fields the native record keeps:
/// `02846300` (via `0133CA50` ring rotation over the shell's own `+40h..+54h` words) copies `count*stride` bytes
/// from the current root's `+18h` CPU pointer into `owner+220340h` and binds `[shell+58h+8*slot]` raw views
/// (built by 025D3512/3538/355E through `0135DB40`, the raw-view owner); teardown `06156C3D -> 053B9DD0`.
const WATER_READBACK_TRIPLE: Ret = ret_word!("Row180PhG5WaterReadbackTripleReturnWord");
/// Row 189 WindNew (`032A3F10`) grid triple: `call 025D3360` at 032A4AFD, enclosing return word 032A4B02
/// (r61wind first unskipped stop: INT41 `014CA5DB` via `025D5AF2` <- `025D342B` <- `032A4B02`). The shell is
/// the object stored at `[root+130h]` (032A4A23). Call shape `025D3360(shell, 1, n, 4, 2, &desc; 2, 0x27, 0, 0)`
/// where `n` is the rounded half-grid product (032A4A33..47) and `desc` (`rbp-60h`, 032A4AE2..AEF) is
/// `{zeroed span [root+240h], n*4, backing 0}` (allocation 032A4A92, memset 032A4AB9). A zero `n` skips the
/// allocation (032A4A81) and passes a null payload, which [`Seed::Optional`] treats as stock's skipped copy.
const WIND_TRIPLE: Ret = ret_word!("Row180PhG5WindTripleReturnWord");
// ---- r62-s8c0: row-189 stage 03C589F0 (mode-2 call 03C5E8C0) typed triples ----
/// Stage `03C589F0` (`InitializeParticleAmbientAndVolumeResourcesByMode`, mode 2) first triple: zeroed 0x78-byte
/// shell from `0006B700` stored at `[0BE44D20]` (03C58D54), `call 025D3360` at 03C58D7F, enclosing return word
/// 03C58D84. Call shape `025D3360(shell, 2, 4, 0x10, 2, &desc; 2, 0x2d, 0, 0)` with `desc` = `rbx+58h`
/// `{rbx+20E0h 64-byte stack block, 0x40, backing 0}` (zeroed, then 4 x 1.0f at +0x20; 03C58CE5..03C58D28).
const S8C0_PARAM_TRIPLE: Ret = ret_word!("WitnessR25WitnessGenG179");
/// Stage `03C589F0` second triple: shell at `[0BE44D28]` (03C58DDA), `call 025D3360` at 03C58E0B, enclosing
/// return word 03C58E10. Call shape `025D3360(shell, 2, 0x400, 8, 2, &desc; 2, 0x2d, 0, 0)` with `desc` = `rbx+30h`
/// `{r14 stack span, 0x2000, backing 0}` zero-filled by `memset` at 03C58D92 (descriptor stores 03C58D9C..03C58DB1).
const S8C0_LIST_TRIPLE: Ret = ret_word!("WitnessR25WitnessGenG180");
// ---- end r62-s8c0 constants ----
// ---- r66-triple: remaining uncovered callers of the triple primitive 025D3360 (enclosing return words) ----
// Full caller census (22 call xrefs, IDA private copy): target/wk-r66-triple/handoff.md. Every row below is a
// static recipe from the retail ELF; all publish native engine records (stock shells, stock raw views).
/// r65 stop. Row 189 named scene grids `03C55780` (`CreateRow189NamedSceneGridBuffers`, via 03C5EEFA -> 03C5E570):
/// zeroed 0x78-byte shell stored at `[0D42B058]` (03C55B7F), `call 025D3360` at 03C55BAF. Call shape
/// `025D3360(shell, 2, 1, 0x10, 2, &desc; 2, 0x2d, 0, 0)` (r10=2, r12=0x2D, r13=0); `desc` = `rbx+18h`
/// `{rbx (16 zero bytes, 03C55B5B), 0x10, backing 0}` (03C55B4A..03C55B5F).
const NAMED_GRID_TRIPLE: Ret = ret_word!("Row180PhG5NamedGridTripleReturnWord");
/// `025D30D0` (`BuildRetailPairedTypedBufferTripleOwners`, callers 025D2F80 tail, 037471DD, 05251CE5, 08CA3BF0 tail)
/// first triple: shell `[rbx+818h]` (025D3207), `call 025D3360` at 025D3232 with
/// `(shell, 2, 1, 0x10, 2, &{rbx+870h zeroed, 0x10, 0}; 2, 0x2d, 0, 0)` (025D31A1..025D31C5).
const PAIRED_TRIPLE_A: Ret = ret_word!("Row180PhG5PairedTripleAReturnWord");
/// `025D30D0` second triple: shell `[rbx+820h]` (025D3294), `call 025D3360` at 025D32C2 with
/// `(shell, 2, 1, 0x10, 1, &{rbp-E0h zeroed, 0x10, 0}; 2, 0x2d, 2, 0x80)`: inner roots are kind 1, alt tag 2,
/// options `0x80 | 0x88 = 0x88`.
const PAIRED_TRIPLE_B: Ret = ret_word!("Row180PhG5PairedTripleBReturnWord");
/// `03113D70` (`InitDeferredLightingEffect`, caller 03115858): shell `[0CC56918]` (03113FA6), `call 025D3360` at
/// 03113FC5 with `(shell, 0, 1, 4, 2, null; 2, 0xff, 0x29, rbx=0)`. Unseeded 1 x 4 ring, tag FF/29 like C16.
const DEFERRED_LIGHTING_TRIPLE: Ret = ret_word!("Row180PhG5DeferredLightingTripleReturnWord");
/// `0394C8C0` (`InitVfxLightningStrikeEffect`, caller 03C5F1AE `InitLightningByMode`) first triple: shell at
/// `0D0C96E8` (0394CCB5), `call 025D3360` at 0394CCDF with `(shell, 2, 3, 0x10, 2, &{stack 0x30 bytes, 0x30, 0};
/// 2, 0x2d, 0, 0)` (r13=2, r15=0x2D, r12=0; seed = broadcast constant 0394CC58..0394CC86).
const LIGHTNING_PARAM_TRIPLE: Ret = ret_word!("Row180PhG5LightningParamTripleReturnWord");
/// `0394C8C0` second triple: shell at `0D0C96F0` (0394CD45), `call 025D3360` at 0394CD6F with
/// `(shell, 2, 3, 8, 2, &{stack 0x18 bytes, 0x18, 0}; 2, 0x2d, 0, 0)` (seed 0394CCED..0394CD21).
const LIGHTNING_POINT_TRIPLE: Ret = ret_word!("Row180PhG5LightningPointTripleReturnWord");
/// `03C59DE0` (`InitVfxTriangleClipEffect`, caller 03C5EF7A): 0xE8-byte object (shell at +0) published at
/// `[0D173B70]`, `call 025D3360` at 03C5A569 with `(obj, 1, n=[obj+84h], 4, 2, &{alloc n*4, n*4, 0};
/// 3, 0x27, 0, 0x100)`: inner roots are mode 3, options `0x100 | 0x88 = 0x188`; `n` is the configured
/// dword `0D173BA4` (03C5A505), the seed a fresh `RetailTlsAllocatorAllocate(4n)` span (03C5A515).
const TRIANGLE_CLIP_TRIPLE: Ret = ret_word!("Row180PhG5TriangleClipTripleReturnWord");
// ---- end r66-triple constants ----
const C24_TARGETS: Ret = ret_word!("Row180PhG5C24TargetsReturnWord");
const C20_WRAPPER: Ret = ret_word!("Row180PhG5C20WrapperReturnWord");
const C20_DIRECT: Ret = ret_word!("Row180PhG5C20DirectReturnWord");
const C29_FIRST: Ret = ret_word!("Row180PhG5C29FirstReturnWord");
const C29_SECOND: Ret = ret_word!("Row180PhG5C29SecondReturnWord");

const C15_FIRST: RootShape = shape(Count::Fixed(0x10), 4, 1, 0x90, (0xff, 0x2a), Seed::None);
const C15_STREAM: RootShape = shape(Count::Fixed(0x1000), 4, 1, 0x88, (0xff, 0x2a), Seed::None);
const C25_TAG: (u64, u64) = (0x2d, 0);
const C27_UNSEEDED: RootShape = shape(Count::Fixed(0x4_0000), 4, 1, 0x88, (0xff, 0x2a), Seed::None);
const C27_SEEDED: RootShape = shape(Count::Fixed(1), 4, 1, 0x88, (0xff, 0x2a), Seed::Exact(4));
const C20_ROOT: RootShape = RootShape {
    r9: 2,
    ..shape(
        Count::Fixed(0x1000),
        1,
        2,
        0x88,
        (0xff, 0x3e),
        Seed::Exact(0x1000),
    )
};
/// C08 per-frame dynamic triple (`0B3F4630` shell): 0x2000 x 8-byte typed roots seeded with the
/// builder's zero-filled 0x10000-byte span (`memset` at 0632942D, descriptor `{r14, 0x10000}` at
/// 06329432/06329439); call shape `esi 2, edx 0x2000, ecx 8, r8d 2, r9 &desc, stack 2/0x2d/0/0`.
const C08_ROOT: RootShape = RootShape {
    r9: 2,
    ..shape(Count::Fixed(0x2000), 8, 2, 0x88, (0x2d, 0), Seed::Exact(0x1_0000))
};
/// C16 scalar ring (`02996430`, shell at owner+0xB0, owner cell `0BE846A8`): three 1 x 4-byte typed
/// roots seeded with the stack float `1.0f` (`{&1.0f, 4, backing 0}` at `rbp-0x58`), call shape
/// `esi 2, edx 1, ecx 4, r8d 2, r9 &desc, stack 2/0xff/0x29/0` (inner roots see
/// `r8d 0x88, r9d 2, stack 0xff/0x29/prior 0`).
const C16_ROOT: RootShape = RootShape {
    r9: 2,
    ..shape(Count::Fixed(1), 4, 2, 0x88, (0xff, 0x29), Seed::Exact(4))
};
/// Readback ring roots (`03A6DB80`): `025D3360(shell, 1, 0x2004, 4, 2, null; 2, 0x2d, 0, 0)` -> inner
/// `025D58D0(0x2004, 4, kind 2, null, 0x88, mode 2; 0x2d, 0, prior 0)` (shell zeroed by `03A6DB80`). Consumers
/// (frame job `0134EF90` at 0134FC0E..0134FD43 binds `[shell+58h+8*slot]` as a write access; CPU readers
/// `0625AE79`, `061E7A64`; teardown `064DC3E6 -> 053B9DD0`) read the record fields the native record keeps
/// (count, stride, flags word, `+18h` CPU pointer, id 0 at `+12h`), never the embedded auxiliary view.
const READBACK_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(0x2004), 4, 2, 0x88, (0x2d, 0), Seed::None)
};
/// Water readback roots (`025D35E0`, see [`WATER_READBACK_TRIPLE`]): 0x100 x 4 typed, seeded with exactly the
/// 0x400-byte span the stock factory copies (`backing 0`), native engine records like [`READBACK_ROOT`].
const WATER_READBACK_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(0x100), 4, 2, 0x88, (0x2d, 0), Seed::Exact(0x400))
};
const C24_ROOT: RootShape = RootShape {
    r9: 2,
    ..shape(Count::Positive, 4, 2, 0x88, (0x2d, 0), Seed::None)
};
/// WindNew triple roots ([`WIND_TRIPLE`]): `n` x 4-byte typed roots seeded from the zeroed `n*4` span, published as
/// native engine records like [`WATER_READBACK_ROOT`] so the stock continuation keeps its roots and raw views.
const WIND_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Positive, 4, 2, 0x88, (0x27, 0), Seed::Optional)
};
// ---- r62-s8c0 shapes: native engine records (pooled HostRecord slices), stock raw views ----
/// [`S8C0_PARAM_TRIPLE`] roots: inner `025D58D0(4, 0x10, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)`, each seeded
/// with the same 0x40 bytes. Consumers: frame function `03256CB0` (0325B030/B184/B312/B40A) and `06428460`
/// (064293F5) read the shell; teardown `06420840` (06421D59..06421D8A).
const S8C0_PARAM_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(4), 0x10, 2, 0x88, (0x2d, 0), Seed::Exact(0x40))
};
/// [`S8C0_LIST_TRIPLE`] roots: inner `025D58D0(0x400, 8, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)`, each seeded
/// with the 0x2000 zero bytes. Consumers: `03256CB0` (0325B0D9/B280/B38B/B899/B8A7) and `06428460` (0642942F);
/// teardown `06420840` (06421D95..06421DB6).
const S8C0_LIST_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(0x400), 8, 2, 0x88, (0x2d, 0), Seed::Exact(0x2000))
};
// ---- end r62-s8c0 shapes ----
// ---- r66-triple shapes: native engine records (pooled HostRecord slices), stock raw views ----
/// [`NAMED_GRID_TRIPLE`], [`PAIRED_TRIPLE_A`]: inner `025D58D0(1, 0x10, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)`,
/// each seeded with the 16 zero bytes.
const SEEDED_16_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(1), 0x10, 2, 0x88, (0x2d, 0), Seed::Exact(0x10))
};
/// [`PAIRED_TRIPLE_B`]: inner `025D58D0(1, 0x10, kind 1, &desc, 0x88, mode 2; 0x2d, 2, prior 0)`.
const PAIRED_B_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(1), 0x10, 1, 0x88, (0x2d, 2), Seed::Exact(0x10))
};
/// [`DEFERRED_LIGHTING_TRIPLE`]: inner `025D58D0(1, 4, kind 2, null, 0x88, mode 2; 0xff, 0x29, prior 0)`.
const DEFERRED_LIGHTING_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(1), 4, 2, 0x88, (0xff, 0x29), Seed::None)
};
/// [`LIGHTNING_PARAM_TRIPLE`]: inner `025D58D0(3, 0x10, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)`.
const LIGHTNING_PARAM_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(3), 0x10, 2, 0x88, (0x2d, 0), Seed::Exact(0x30))
};
/// [`LIGHTNING_POINT_TRIPLE`]: inner `025D58D0(3, 8, kind 2, &desc, 0x88, mode 2; 0x2d, 0, prior 0)`.
const LIGHTNING_POINT_ROOT: RootShape = RootShape {
    r9: 2,
    record: true,
    ..shape(Count::Fixed(3), 8, 2, 0x88, (0x2d, 0), Seed::Exact(0x18))
};
/// [`TRIANGLE_CLIP_TRIPLE`]: inner `025D58D0(n, 4, kind 2, &desc, 0x188, mode 3; 0x27, 0, prior 0)`; the seed span is
/// exactly `n*4` (copied as stock does) or null when the TLS allocation failed (stock skips the copy).
const TRIANGLE_CLIP_ROOT: RootShape = RootShape {
    r9: 3,
    record: true,
    ..shape(Count::Positive, 4, 2, 0x188, (0x27, 0), Seed::Optional)
};
// ---- end r66-triple shapes ----
const D16: [u8; 10] = [1, 0, 1, 0x37, 0xff, 0, 1, 1, 0, 0];

fn target(cell_va: u32, va: u32) -> Row {
    Row {
        va,
        ret: C24_TARGETS.get(),
        cell: cell_va,
        role: Role::Image(ImageShape {
            key: 0,
            usage: 0x48,
            desc_tail: D16,
            extent: Extent::Dynamic,
            clear0: 0x3f80_0000,
        }),
    }
}

const fn view(va: u32, ret: u32, cell: u32, root: u32, structured: bool) -> Row {
    Row {
        va,
        ret,
        cell,
        role: Role::View { root, structured },
    }
}

const fn root(va: u32, ret: u32, cell: u32, s: RootShape) -> Row {
    Row {
        va,
        ret,
        cell,
        role: Role::Root(s),
    }
}

const fn triple(va: u32, ret: u32, slot: u32, s: RootShape) -> Row {
    Row {
        va,
        ret,
        cell: slot,
        role: Role::Triple(s),
    }
}

static ROWS: std::sync::LazyLock<Vec<Row>> = std::sync::LazyLock::new(|| vec![
    // C15: 0637DDB0 buffer subfamily. All three roots store over themselves
    // (prior root = own cell) with stack (0xff, 0x2a); views use the
    // {0, UINT_MAX, 0} recipe at rbp-0xc0 with RDX = 0.
    root(elf32!("Row180PhG5CutsAnchor23"), C15.get(), elf32!("Row180PhG5ReadsGlobal158"), C15_FIRST),
    root(elf32!("Row180PhG5CutsAnchor24"), C15.get(), elf32!("Row180PhG5TeardownGlobal300"), C15_STREAM),
    root(elf32!("Row180PhG5CutsAnchor25"), C15.get(), elf32!("Row180PhG5TeardownGlobal302"), C15_STREAM),
    view(elf32!("Row180PhG5CutsAnchor26"), C15.get(), elf32!("Row180PhG5ReadsGlobal142"), elf32!("Row180PhG5ReadsGlobal158"), false),
    view(elf32!("Row180PhG5CutsAnchor27"), C15.get(), elf32!("Row180PhG5ReadsGlobal144"), elf32!("Row180PhG5TeardownGlobal300"), false),
    view(elf32!("Row180PhG5CutsAnchor28"), C15.get(), elf32!("Row180PhG5ReadsGlobal146"), elf32!("Row180PhG5TeardownGlobal302"), false),
    // The two secondary views reach 014CCAA0 -> 014CA270 -> 014CA2B0 ->
    // 014CA5DB (descriptor-pool capacity assertion) on the unavailable arm.
    view(elf32!("Row180PhG5CutsAnchor29"), C15.get(), elf32!("Row180PhG5ReadsGlobal148"), elf32!("Row180PhG5TeardownGlobal300"), true),
    view(elf32!("Row180PhG5CutsAnchor30"), C15.get(), elf32!("Row180PhG5ReadsGlobal150"), elf32!("Row180PhG5TeardownGlobal302"), true),
    // C22: 014CCE00, unseeded 6000 x 48 structured backing, prior literal 0.
    root(
        elf32!("Row180PhG5CutsAnchor6"),
        C22.get(),
        elf32!("Row180PhG5ReadsGlobal130"),
        shape(Count::Fixed(6000), 0x30, 1, 0x108, (0x2d, 0), Seed::None),
    ),
    // C25: inline in the row function; the second count is 3 * dword[0C62B9E0].
    root(
        elf32!("Row180PhG5CutsAnchor37"),
        C25.get(),
        elf32!("Row180PhG5ReadsGlobal120"),
        shape(Count::Fixed(0x1_ADC0), 0x64, 1, 0x188, C25_TAG, Seed::None),
    ),
    root(
        elf32!("Row180PhG5CutsAnchor38"),
        C25.get(),
        elf32!("Row180PhG5ReadsGlobal122"),
        shape(
            Count::GuestTimes(elf32!("Row180PhG5C25ConfigCountDword"), 3),
            0x4c,
            1,
            0x188,
            C25_TAG,
            Seed::None,
        ),
    ),
    root(
        elf32!("Row180PhG5CutsAnchor39"),
        C25.get(),
        elf32!("Row180PhG5ReadsGlobal124"),
        shape(Count::Fixed(0xffff), 0x40, 1, 0x108, C25_TAG, Seed::None),
    ),
    view(elf32!("Row180PhG5CutsAnchor40"), C25.get(), elf32!("Row180PhG5ReadsGlobal56"), elf32!("Row180PhG5ReadsGlobal120"), false),
    view(elf32!("Row180PhG5CutsAnchor41"), C25.get(), elf32!("Row180PhG5ReadsGlobal58"), elf32!("Row180PhG5ReadsGlobal122"), false),
    Row {
        va: elf32!("Row180PhG5CutsAnchor42"),
        ret: C25.get(),
        cell: elf32!("Row180PhG5ReadsGlobal100"),
        role: Role::Loop(shape(
            Count::Fixed(0x104),
            4,
            1,
            0x108,
            C25_TAG,
            Seed::Optional,
        )),
    },
    Row {
        va: elf32!("Row180PhG5CutsAnchor43"),
        ret: C25.get(),
        cell: elf32!("Row180PhG5ReadsGlobal104"),
        role: Role::Loop(shape(
            Count::Fixed(0x100),
            0x10,
            1,
            0x108,
            C25_TAG,
            Seed::Optional,
        )),
    },
    root(
        elf32!("Row180PhG5CutsAnchor44"),
        C25.get(),
        elf32!("Row180PhG5ReadsGlobal108"),
        shape(Count::Fixed(1), 0x44, 1, 0x108, C25_TAG, Seed::Exact(0x44)),
    ),
    // C27: 025D4490 child; two seeded 4-byte roots, two 0x40000 x 4 roots.
    root(elf32!("Row180PhG5CutsAnchor10"), C27.get(), elf32!("Row180PhG5TeardownGlobal272"), C27_SEEDED),
    view(elf32!("Row180PhG5CutsAnchor11"), C27.get(), elf32!("Row180PhG5TeardownGlobal270"), elf32!("Row180PhG5TeardownGlobal272"), false),
    root(elf32!("Row180PhG5CutsAnchor12"), C27.get(), elf32!("Row180PhG5TeardownGlobal274"), C27_UNSEEDED),
    view(elf32!("Row180PhG5CutsAnchor13"), C27.get(), elf32!("Row180PhG5TeardownGlobal268"), elf32!("Row180PhG5TeardownGlobal274"), true),
    view(elf32!("Row180PhG5CutsAnchor14"), C27.get(), elf32!("Row180PhG5TeardownGlobal266"), elf32!("Row180PhG5TeardownGlobal274"), false),
    root(elf32!("Row180PhG5CutsAnchor15"), C27.get(), elf32!("Row180PhG5TeardownGlobal282"), C27_SEEDED),
    view(elf32!("Row180PhG5CutsAnchor16"), C27.get(), elf32!("Row180PhG5TeardownGlobal280"), elf32!("Row180PhG5TeardownGlobal282"), false),
    root(elf32!("Row180PhG5CutsAnchor17"), C27.get(), elf32!("Row180PhG5TeardownGlobal284"), C27_UNSEEDED),
    view(elf32!("Row180PhG5CutsAnchor18"), C27.get(), elf32!("Row180PhG5TeardownGlobal278"), elf32!("Row180PhG5TeardownGlobal284"), true),
    view(elf32!("Row180PhG5CutsAnchor19"), C27.get(), elf32!("Row180PhG5TeardownGlobal276"), elf32!("Row180PhG5TeardownGlobal284"), false),
    // C20/C24: the three roots of 025D3360 (shell at RBX, slots 0..2). The
    // views at 025D3512/3538/355E sit behind `test rdi, rdi` on the shell
    // root, so with null roots they are skipped; the native triple owns the
    // full-range views implicitly.
    triple(elf32!("Row189ResourcesRoot"), C20_TRIPLE.get(), 0, C20_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), C20_TRIPLE.get(), 1, C20_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), C20_TRIPLE.get(), 2, C20_ROOT),
    triple(elf32!("Row189ResourcesRoot"), C24_TRIPLE.get(), 0, C24_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), C24_TRIPLE.get(), 1, C24_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), C24_TRIPLE.get(), 2, C24_ROOT),
    triple(elf32!("Row189ResourcesRoot"), C16_TRIPLE.get(), 0, C16_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), C16_TRIPLE.get(), 1, C16_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), C16_TRIPLE.get(), 2, C16_ROOT),
    triple(elf32!("Row189ResourcesRoot"), C08_TRIPLE.get(), 0, C08_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), C08_TRIPLE.get(), 1, C08_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), C08_TRIPLE.get(), 2, C08_ROOT),
    // Readback ring shells (03A6DB80, three per bank): native records, stock views (raw-view owner).
    triple(elf32!("Row189ResourcesRoot"), READBACK_TRIPLE.get(), 0, READBACK_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), READBACK_TRIPLE.get(), 1, READBACK_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), READBACK_TRIPLE.get(), 2, READBACK_ROOT),
    // r46-m1: water readback ring (025D35E0 under 06154860): native records, stock views (raw-view owner).
    triple(elf32!("Row189ResourcesRoot"), WATER_READBACK_TRIPLE.get(), 0, WATER_READBACK_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), WATER_READBACK_TRIPLE.get(), 1, WATER_READBACK_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), WATER_READBACK_TRIPLE.get(), 2, WATER_READBACK_ROOT),
    // r61: row 189 WindNew grid triple (025D3360 under 032A3F10): native records, stock views (raw-view owner).
    triple(elf32!("Row189ResourcesRoot"), WIND_TRIPLE.get(), 0, WIND_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), WIND_TRIPLE.get(), 1, WIND_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), WIND_TRIPLE.get(), 2, WIND_ROOT),
    // ---- r62-s8c0 block (6 rows): row-189 stage 03C589F0 triples (025D3360 at 03C58D7F / 03C58E0B):
    // native records, stock views (raw-view owner). Separate from the 03C66630 (8DC) block.
    triple(elf32!("Row189ResourcesRoot"), S8C0_PARAM_TRIPLE.get(), 0, S8C0_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), S8C0_PARAM_TRIPLE.get(), 1, S8C0_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), S8C0_PARAM_TRIPLE.get(), 2, S8C0_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot"), S8C0_LIST_TRIPLE.get(), 0, S8C0_LIST_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), S8C0_LIST_TRIPLE.get(), 1, S8C0_LIST_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), S8C0_LIST_TRIPLE.get(), 2, S8C0_LIST_ROOT),
    // ---- end r62-s8c0 block ----
    // ---- r66-triple block (21 rows): every remaining reachable uncovered 025D3360 caller:
    // native records, stock views (raw-view owner).
    triple(elf32!("Row189ResourcesRoot"), NAMED_GRID_TRIPLE.get(), 0, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), NAMED_GRID_TRIPLE.get(), 1, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), NAMED_GRID_TRIPLE.get(), 2, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot"), PAIRED_TRIPLE_A.get(), 0, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), PAIRED_TRIPLE_A.get(), 1, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), PAIRED_TRIPLE_A.get(), 2, SEEDED_16_ROOT),
    triple(elf32!("Row189ResourcesRoot"), PAIRED_TRIPLE_B.get(), 0, PAIRED_B_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), PAIRED_TRIPLE_B.get(), 1, PAIRED_B_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), PAIRED_TRIPLE_B.get(), 2, PAIRED_B_ROOT),
    triple(elf32!("Row189ResourcesRoot"), DEFERRED_LIGHTING_TRIPLE.get(), 0, DEFERRED_LIGHTING_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), DEFERRED_LIGHTING_TRIPLE.get(), 1, DEFERRED_LIGHTING_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), DEFERRED_LIGHTING_TRIPLE.get(), 2, DEFERRED_LIGHTING_ROOT),
    triple(elf32!("Row189ResourcesRoot"), LIGHTNING_PARAM_TRIPLE.get(), 0, LIGHTNING_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), LIGHTNING_PARAM_TRIPLE.get(), 1, LIGHTNING_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), LIGHTNING_PARAM_TRIPLE.get(), 2, LIGHTNING_PARAM_ROOT),
    triple(elf32!("Row189ResourcesRoot"), LIGHTNING_POINT_TRIPLE.get(), 0, LIGHTNING_POINT_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), LIGHTNING_POINT_TRIPLE.get(), 1, LIGHTNING_POINT_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), LIGHTNING_POINT_TRIPLE.get(), 2, LIGHTNING_POINT_ROOT),
    triple(elf32!("Row189ResourcesRoot"), TRIANGLE_CLIP_TRIPLE.get(), 0, TRIANGLE_CLIP_ROOT),
    triple(elf32!("Row189ResourcesRoot2"), TRIANGLE_CLIP_TRIPLE.get(), 1, TRIANGLE_CLIP_ROOT),
    triple(elf32!("Row189ResourcesRoot3"), TRIANGLE_CLIP_TRIPLE.get(), 2, TRIANGLE_CLIP_ROOT),
    // ---- end r66-triple block ----
    // C24: six D16 targets, slots 0BF03050..0BF03078.
    target(elf32!("Row180PhG5ReadsGlobal220"), elf32!("Row180PhG5CutsAnchor31")),
    target(elf32!("Row180PhG5ReadsGlobal222"), elf32!("Row180PhG5CutsAnchor32")),
    target(elf32!("Row180PhG5ReadsGlobal224"), elf32!("Row180PhG5CutsAnchor33")),
    target(elf32!("Row180PhG5ReadsGlobal226"), elf32!("Row180PhG5CutsAnchor34")),
    target(elf32!("Row180PhG5ReadsGlobal228"), elf32!("Row180PhG5CutsAnchor35")),
    target(elf32!("Row180PhG5ReadsGlobal230"), elf32!("Row180PhG5CutsAnchor36")),
    // C29: 04091160 builds one 128 x 1 default texture per record (format by
    // record type), seeded with 0x1000/0x400/0x100 bytes of CPU data. The
    // result is stored by 04090E10 into 0CC65B20 / 0CC65B30.
    Row {
        va: elf32!("Row180PhG5CutsAnchor22"),
        ret: C29_FIRST.get(),
        cell: elf32!("Row180PhG5ReadsGlobal248"),
        role: Role::Texture,
    },
    Row {
        va: elf32!("Row180PhG5CutsAnchor22"),
        ret: C29_SECOND.get(),
        cell: elf32!("Row180PhG5TeardownGlobal324"),
        role: Role::Texture,
    },
    // C20: 0386AB80's two keyed 64x64 targets (D16 via the 0386A650 wrapper
    // and R32_SFLOAT directly). The key 0x880038 selects the stock transient
    // pool; native targets are independent images (inference).
    Row {
        va: elf32!("CallKeyedTextureFromDepthWrapper"),
        ret: C20_WRAPPER.get(),
        cell: elf32!("Row180PhG5ReadsGlobal140"),
        role: Role::Image(ImageShape {
            key: 0x88_0038,
            usage: 0x48,
            desc_tail: [1, 0, 1, 0x37, 0xff, 0, 1, 1, 0, 2],
            extent: Extent::Fixed(0x40, 0x40),
            clear0: 0x3f80_0000,
        }),
    },
    Row {
        va: elf32!("Row180PhG5CutsAnchor21"),
        ret: C20_DIRECT.get(),
        cell: elf32!("Row180PhG5ReadsGlobal134"),
        role: Role::Image(ImageShape {
            key: 0x88_0038,
            usage: 0x28,
            desc_tail: [1, 0, 1, 0x29, 0xff, 0, 1, 0, 0, 0],
            extent: Extent::Fixed(0x40, 0x40),
            clear0: 0,
        }),
    },
]);

/// ELF call sites cut by this owner (tests compare against the installer).
pub fn cut_sites() -> Vec<u32> {
    let mut sites: Vec<u32> = ROWS.iter().map(|row| row.va).collect();
    sites.sort_unstable();
    sites.dedup();
    sites
}

// ---------------------------------------------------------------------------
// Guest access
// ---------------------------------------------------------------------------

trait Guest {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;

    fn u64_at(&self, address: usize) -> Result<u64> {
        let mut bytes = [0; 8];
        self.read(address, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn u32_at(&self, address: usize) -> Result<u32> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn cell(&self, image: usize, elf: u32) -> Result<u64> {
        self.u64_at(image + ELF_TO_PE + elf as usize)
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

struct Process;

#[cfg(windows)]
impl Guest for Process {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        let mut read = 0;
        // ReadProcessMemory checks readability; `out` is writable for its length.
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const u8,
                out.as_mut_ptr(),
                out.len(),
                &mut read,
            )
        };
        ensure!(
            ok != 0 && read == out.len(),
            "unreadable G5 title span at {address:#x}"
        );
        Ok(())
    }
}

#[cfg(not(windows))]
impl Guest for Process {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        // Non-Windows hosts have no retail image; refuse rather than deref.
        bail!(
            "G5 guest read unsupported off Windows: {address:#x}+{}",
            out.len()
        )
    }
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

/// Backing store of one root. `buffer` is `None` only in device-less tests.
pub(crate) struct Backing {
    buffer: Option<BufferSlice>,
    count: u32,
    stride: u32,
    range: vk::DeviceSize,
    seeded: bool,
}

impl Backing {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.binding().buffer
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.count, self.stride)
    }

    /// Full `{0, UINT_MAX, 0}` view as a storage-buffer range.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        self.buffer.as_ref().map_or_else(
            || vk::DescriptorBufferInfo::default().range(self.range),
            BufferSlice::binding,
        )
    }

    pub(crate) fn seeded(&self) -> bool {
        self.seeded
    }

    /// Host address of the coherent mapping (0 for device-local or fixture buffers).
    pub(crate) fn host_ptr(&self) -> usize {
        self.buffer.as_ref().map_or(0, BufferSlice::host_ptr)
    }
}

#[derive(Clone, Copy, Debug)]
struct ImageSpec {
    width: u32,
    height: u32,
    format: u8,
    usage: u64,
    clear0: u32,
    /// Sampled-only texture (C29) instead of a render/storage target.
    sampled: bool,
}

/// One native target. Destroyed view-first on drop; frame leases keep the Arc
/// through GPU use once a consumer is lowered.
pub(crate) struct NativeImage {
    /// CPU bytes of the stock seed that a lowered consumer must upload
    /// (`vkCmdCopyBufferToImage`) before first sampling; `None` for targets.
    pending_upload: Option<Vec<u8>>,
    device: Option<Device>,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    spec: ImageSpec,
}

impl NativeImage {
    pub(crate) fn view(&self) -> vk::ImageView {
        self.view
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.image
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        vk::Extent2D {
            width: self.spec.width,
            height: self.spec.height,
        }
    }

    pub(crate) fn format(&self) -> u8 {
        self.spec.format
    }

    pub(crate) fn clear_first_dword(&self) -> u32 {
        self.spec.clear0
    }

    pub(crate) fn pending_upload(&self) -> Option<&[u8]> {
        self.pending_upload.as_deref()
    }
}

impl Drop for NativeImage {
    fn drop(&mut self) {
        if let Some(device) = &self.device {
            // SAFETY: handles were created on this device; a lowered consumer
            // holds an Arc through GPU completion.
            unsafe {
                device.destroy_image_view(self.view, None);
                device.destroy_image(self.image, None);
                device.free_memory(self.memory, None);
            }
        }
    }
}

enum Res {
    Buffer(Arc<Backing>),
    View {
        backing: Arc<Backing>,
        structured: bool,
    },
    Image(Arc<NativeImage>),
}

enum Entry {
    Live(Res),
    /// Retired: stays native for the status guard until recreated or cleared.
    Tombstone,
    /// C08 constructor wrote stock null; its publication must cancel the triple.
    C08Failed,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Handle {
    image: usize,
    owner: usize,
    cell: u32,
    index: u32,
}

#[derive(Default)]
pub(crate) struct Bank {
    map: BTreeMap<Handle, Entry>,
    /// View handle -> root handle, so a root recreation drops its views.
    parents: BTreeMap<Handle, Handle>,
    #[cfg(test)]
    slices: SlicePool,
}

impl Bank {
    fn cell_range(image: usize, cell: u32) -> std::ops::RangeInclusive<Handle> {
        Handle {
            image,
            owner: 0,
            cell,
            index: 0,
        }..=Handle {
            image,
            owner: 0,
            cell,
            index: u32::MAX,
        }
    }

    fn owns_cell(&self, image: usize, cell: u32) -> bool {
        self.map
            .range(Self::cell_range(image, cell))
            .next()
            .is_some()
    }

    fn retire_cell(&mut self, image: usize, cell: u32) -> bool {
        let handles: Vec<Handle> = self
            .map
            .range(Self::cell_range(image, cell))
            .map(|(h, _)| *h)
            .collect();
        for handle in &handles {
            self.map.insert(*handle, Entry::Tombstone);
        }
        !handles.is_empty()
    }

    fn remove_shell_slots(&mut self, image: usize, shell: usize) -> bool {
        let mut failed = false;
        for cell in 0..3 {
            let old = self.map.remove(&Handle { image, owner: shell, cell, index: 0 });
            failed |= matches!(old, Some(Entry::C08Failed));
        }
        failed
    }

    fn drop_views_of(&mut self, root: Handle) {
        let views: Vec<Handle> = self
            .parents
            .iter()
            .filter(|(_, r)| **r == root)
            .map(|(v, _)| *v)
            .collect();
        for view in views {
            self.parents.remove(&view);
            self.map.remove(&view);
        }
    }

    fn insert_root(&mut self, handle: Handle, resource: Res) {
        self.drop_views_of(handle);
        self.map.insert(handle, Entry::Live(resource));
    }

    fn buffer_of(&self, handle: Handle) -> Option<Arc<Backing>> {
        match self.map.get(&handle) {
            Some(Entry::Live(Res::Buffer(backing))) => Some(backing.clone()),
            _ => None,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.parents.clear();
        self.map.clear();
        #[cfg(test)]
        self.slices.retire();
    }
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

/// Device idle and frame/borrowed aliases retired. No Vulkan-backed publication
/// survives into the next renderer generation.
pub(crate) fn retire_device() {
    let mut guard = BANK.lock().unwrap_or_else(|e| e.into_inner());
    drop(guard.take());
}

fn with_bank<T>(work: impl FnOnce(&mut Bank) -> Result<T>) -> Result<T> {
    let mut guard = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("G5 bank lock poisoned"))?;
    work(guard.get_or_insert_with(Bank::default))
}

/// Lease lookups for future lowered consumers; never return guest objects.
#[allow(dead_code)]
pub(crate) fn acquire_buffer(image: usize, cell: u32, index: u32) -> Result<Option<Arc<Backing>>> {
    with_bank(|bank| {
        let h = Handle {
            image,
            owner: 0,
            cell,
            index,
        };
        Ok(match bank.map.get(&h) {
            Some(Entry::Live(Res::Buffer(b))) | Some(Entry::Live(Res::View { backing: b, .. })) => {
                Some(b.clone())
            }
            _ => None,
        })
    })
}

#[allow(dead_code)]
pub(crate) fn acquire_image(image: usize, cell: u32) -> Result<Option<Arc<NativeImage>>> {
    with_bank(|bank| {
        Ok(
            match bank.map.get(&Handle {
                image,
                owner: 0,
                cell,
                index: 0,
            }) {
                Some(Entry::Live(Res::Image(i))) => Some(i.clone()),
                _ => None,
            },
        )
    })
}

/// Native slot `slot` (0..=2) of the shell-embedded `025D3360` triple owned by `shell`, for the C08
/// native ring service (`startup_row180_c08_triple`). `None` for stock, tombstoned or failed roots.
#[allow(dead_code)]
pub(crate) fn acquire_triple_slot(
    image: usize,
    shell: usize,
    slot: u32,
) -> Result<Option<crate::startup_row180_c08_triple::TripleSlot>> {
    with_bank(|bank| {
        let h = Handle {
            image,
            owner: shell,
            cell: slot,
            index: 0,
        };
        Ok(match bank.map.get(&h) {
            Some(Entry::Live(Res::Buffer(b))) if b.host_ptr() != 0 && b.seeded => {
                Some(crate::startup_row180_c08_triple::TripleSlot {
                    buffer: b.buffer(),
                    base: b.binding().offset,
                    host: b.host_ptr(),
                    size: b.range,
                    count: b.count,
                    stride: b.stride,
                    lease: b.clone(),
                })
            }
            _ => None,
        })
    })
}

// ---------------------------------------------------------------------------
// Allocation (device) abstraction
// ---------------------------------------------------------------------------

/// C08 has read the pending slots. Transfer ownership to its local/borrowed
/// records; on failure there is no publication and those local leases drop.
pub(crate) fn finish_c08_slots(image: usize, shell: usize) -> Result<bool> {
    with_bank(|bank| Ok(bank.remove_shell_slots(image, shell)))
}

trait Alloc {
    fn buffer(&mut self, bank: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>>;
    fn image(&mut self, spec: ImageSpec, upload: Option<&[u8]>) -> Result<Arc<NativeImage>>;
}


/// Engine format byte -> (Vulkan format, aspect, depth).
fn format_of(byte: u8) -> Result<(vk::Format, vk::ImageAspectFlags, bool)> {
    Ok(match byte {
        0x37 => (vk::Format::D16_UNORM, vk::ImageAspectFlags::DEPTH, true),
        0x29 => (vk::Format::R32_SFLOAT, vk::ImageAspectFlags::COLOR, false),
        // Verified against startup_txd_view's base-table rows (0x0a/0x22/0x36).
        0x0a => (
            vk::Format::R16G16B16A16_SFLOAT,
            vk::ImageAspectFlags::COLOR,
            false,
        ),
        0x22 => (
            vk::Format::R16G16_SFLOAT,
            vk::ImageAspectFlags::COLOR,
            false,
        ),
        0x36 => (vk::Format::R16_SFLOAT, vk::ImageAspectFlags::COLOR, false),
        other => bail!("G5 image format {other:#x} has no verified Vulkan mapping"),
    })
}

fn image_usage(depth: bool, sampled: bool, title_usage: u64) -> vk::ImageUsageFlags {
    if sampled {
        vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST
    } else if depth {
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED
    } else if title_usage & 0x80 != 0 {
        vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE
    } else {
        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED
    }
}

struct DeviceAlloc<'a> {
    instance: &'a Instance,
    physical: vk::PhysicalDevice,
    device: &'a Device,
}

impl DeviceAlloc<'_> {
    fn buffer(&self, pool: &mut SlicePool, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        let range = u64::from(count) * u64::from(stride);
        let class = if seed.is_some() { Class::HostStorage } else { Class::DeviceStorage };
        let buffer = pool.allocate(self.instance, self.physical, self.device, class, range, seed.unwrap_or_default())?;
        Ok(Arc::new(Backing {
            buffer: Some(buffer),
            count,
            stride,
            range,
            seeded: seed.is_some(),
        }))
    }

    fn image(&self, spec: ImageSpec, upload: Option<&[u8]>) -> Result<Arc<NativeImage>> {
        let (format, aspect, depth) = format_of(spec.format)?;
        let usage = image_usage(depth, spec.sampled, spec.usage);
        let device = self.device;
        // SAFETY: instance/physical/device belong to the live renderer pool.
        unsafe {
            let _supported = self
                .instance
                .get_physical_device_image_format_properties(
                    self.physical,
                    format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    usage,
                    vk::ImageCreateFlags::empty(),
                )
                .context("G5 target format/usage unsupported")?;
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D {
                    width: spec.width,
                    height: spec.height,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .initial_layout(vk::ImageLayout::UNDEFINED);
            let image = device
                .create_image(&info, None)
                .context("create G5 target")?;
            let requirements = device.get_image_memory_requirements(image);
            let properties = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let index = properties
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .find(|(i, ty)| {
                    requirements.memory_type_bits & (1 << i) != 0
                        && ty
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .map(|(i, _)| i as u32);
            let Some(index) = index else {
                device.destroy_image(image, None);
                bail!("no device-local memory type for G5 target");
            };
            let memory = match device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            ) {
                Ok(memory) => memory,
                Err(error) => {
                    device.destroy_image(image, None);
                    return Err(error).context("allocate G5 target memory");
                }
            };
            if let Err(error) = device.bind_image_memory(image, memory, 0) {
                device.free_memory(memory, None);
                device.destroy_image(image, None);
                return Err(error).context("bind G5 target memory");
            }
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(aspect)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            );
            let view = match view {
                Ok(view) => view,
                Err(error) => {
                    device.free_memory(memory, None);
                    device.destroy_image(image, None);
                    return Err(error).context("create G5 target view");
                }
            };
            Ok(Arc::new(NativeImage {
                pending_upload: upload.map(<[u8]>::to_vec),
                device: Some(device.clone()),
                image,
                memory,
                view,
                spec,
            }))
        }
    }
}

// ---------------------------------------------------------------------------
// Admission
// ---------------------------------------------------------------------------

struct RendererAlloc<'a> {
    device: DeviceAlloc<'a>,
    slices: &'a mut SlicePool,
}

impl Alloc for RendererAlloc<'_> {
    fn buffer(&mut self, _: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        self.device.buffer(self.slices, count, stride, seed)
    }
    fn image(&mut self, spec: ImageSpec, upload: Option<&[u8]>) -> Result<Arc<NativeImage>> {
        self.device.image(spec, upload)
    }
}

#[cfg(test)]
impl Alloc for DeviceAlloc<'_> {
    fn buffer(&mut self, bank: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
        DeviceAlloc::buffer(self, &mut bank.slices, count, stride, seed)
    }
    fn image(&mut self, spec: ImageSpec, upload: Option<&[u8]>) -> Result<Arc<NativeImage>> {
        DeviceAlloc::image(self, spec, upload)
    }
}

struct Regs {
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
    r8: u64,
    r9: u64,
    sp: u64,
    rbp: u64,
    rbx: u64,
    r13: u64,
}

/// A recognised cut whose recipe diverges is an error (UD2); an unrecognised
/// caller is STOCK.
fn decide<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    va: u32,
    regs: &Regs,
) -> Result<u32> {
    ensure!(image != 0, "missing title image for G5");
    let ret_word = guest
        .u64_at(regs.rbp as usize + 8)
        .context("read enclosing return word")?;
    let Some(ret) = (ret_word as usize).checked_sub(image + ELF_TO_PE) else {
        return Ok(STOCK);
    };
    let Some(row) = ROWS
        .iter()
        .find(|row| row.va == va && row.ret as usize == ret)
    else {
        return Ok(STOCK);
    };
    ensure!(ROWS.iter().any(|r| r.va == va), "unknown G5 cut {va:#010x}");
    match row.role {
        Role::Root(shape) | Role::Loop(shape) | Role::Triple(shape) => {
            decide_root(bank, guest, alloc, image, row, shape, regs)
        }
        Role::View { root, structured } => {
            decide_view(bank, guest, alloc, image, row, root, structured, regs)
        }
        Role::Image(shape) => decide_image(bank, guest, alloc, image, row, shape, regs),
        Role::Texture => decide_texture(bank, guest, alloc, image, row, regs),
    }
}

fn stack<G: Guest>(guest: &G, regs: &Regs, slot: usize) -> Result<u64> {
    guest.u64_at(regs.sp as usize + slot * 8)
}

fn require(condition: bool, what: &str, va: u32) -> Result<()> {
    ensure!(condition, "G5 cut {va:#010x}: {what}");
    Ok(())
}

fn decide_root<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    row: &Row,
    shape: RootShape,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let (owner, cell, index) = match row.role {
        Role::Root(_) => (0usize, row.cell, 0u32),
        Role::Loop(_) => (
            0,
            row.cell,
            u32::try_from(regs.r13).context("G5 loop index")?,
        ),
        Role::Triple(_) => (regs.rbx as usize, row.cell, 0),
        _ => unreachable!(),
    };
    require(
        owner != 0 || !matches!(row.role, Role::Triple(_)),
        "missing shell owner",
        va,
    )?;
    let handle = Handle {
        image,
        owner,
        cell,
        index,
    };

    // Cold guest storage. A non-null guest root means stock owns this slot.
    let slot_value = match row.role {
        Role::Root(_) => guest.cell(image, cell)?,
        Role::Loop(_) => {
            let array = guest.cell(image, cell)?;
            require(array != 0, "loop array not allocated", va)?;
            guest.u64_at(array as usize + 8 * index as usize)?
        }
        Role::Triple(_) => guest.u64_at(owner + 8 * cell as usize)?,
        _ => unreachable!(),
    };
    let existing = bank.map.contains_key(&handle);
    if slot_value != 0 {
        require(!existing, "mixed native and stock ownership", va)?;
        return Ok(STOCK);
    }

    let count = match shape.count {
        Count::Fixed(n) => n,
        Count::GuestTimes(config, mult) => {
            let n = guest.u32_at(image + ELF_TO_PE + config as usize)?;
            mult.checked_mul(n)
                .context("G5 configured count overflow")?
        }
        Count::Positive => regs.rdi as u32,
    };
    // Recipe: every register and stack word of the stock call.
    require(regs.rdi as u32 == count, "count", va)?;
    require(regs.rsi as u32 == shape.stride, "stride", va)?;
    require(regs.rdx as u32 == shape.kind, "kind", va)?;
    require(regs.r8 as u32 == shape.opts, "options", va)?;
    require(regs.r9 as u32 == shape.r9, "r9", va)?;
    require(stack(guest, regs, 0)? == shape.stack0, "stack tag", va)?;
    require(
        stack(guest, regs, 1)? == shape.stack1,
        "stack secondary",
        va,
    )?;
    require(stack(guest, regs, 2)? == 0, "prior root", va)?;
    if count == 0 {
        // The stock factory rejects zero-sized buffers without touching the
        // descriptor pools; keep that failure path.
        return Ok(STOCK);
    }
    let total = u64::from(count) * u64::from(shape.stride);
    let seed = read_seed(guest, regs.rcx, shape.seed, total, va)?;
    if shape.record {
        // The shared grid-root owner publishes after the bank and device locks are released
        // (`skylinevice_row180_ph_g5_cut`); the slot never enters this bank.
        require(
            matches!(row.role, Role::Triple(_)) && !existing,
            "record publication outside a fresh triple slot",
            va,
        )?;
        return Ok(RECORD);
    }
    if existing {
        eprintln!("SkylineVice row 180 G5 recreate {va:#010x} cell {cell:#010x}");
    }
    match alloc.buffer(bank, count, shape.stride, seed.as_deref()) {
        Ok(backing) => {
            bank.insert_root(handle, Res::Buffer(backing));
            if !matches!(row.role, Role::Loop(_)) || index == 0 ||
                (index.is_power_of_two() && crate::startup_witness_trace::enabled()) {
                eprintln!(
                    "SkylineVice row 180 G5 root {va:#010x} cell {cell:#010x} index {index} bytes {total:#x} tid={:x}",
                    crate::startup_witness_trace::tid()
                );
            }
            Ok(NATIVE)
        }
        Err(error) => {
            bank.drop_views_of(handle);
            bank.map.remove(&handle);
            if row.ret == C08_TRIPLE.get() {
                bank.map.insert(handle, Entry::C08Failed);
            }
            eprintln!("SkylineVice row 180 G5 root {va:#010x} native allocation failed: {error:#}");
            Ok(FAILED)
        }
    }
}

fn read_seed<G: Guest>(
    guest: &G,
    rcx: u64,
    seed: Seed,
    total: u64,
    va: u32,
) -> Result<Option<Vec<u8>>> {
    match seed {
        Seed::None => {
            require(rcx == 0, "unexpected seed descriptor", va)?;
            Ok(None)
        }
        Seed::Exact(_) | Seed::Optional => {
            if rcx == 0 {
                require(
                    matches!(seed, Seed::Optional),
                    "missing seed descriptor",
                    va,
                )?;
                return Ok(None);
            }
            let payload = guest.u64_at(rcx as usize)?;
            let size = guest.u64_at(rcx as usize + 8)?;
            let backing = guest.u64_at(rcx as usize + 0x10)?;
            // A non-null backing makes the stock factory borrow title memory.
            require(backing == 0, "seed descriptor borrows title memory", va)?;
            if let Seed::Exact(expected) = seed {
                require(size == u64::from(expected) && payload != 0, "seed size", va)?;
            }
            if payload == 0 || size == 0 {
                // Stock skips the copy and leaves the storage untouched.
                return Ok(None);
            }
            require(size <= total, "seed larger than buffer", va)?;
            let mut bytes = vec![0; size as usize];
            guest.read(payload as usize, &mut bytes)?;
            Ok(Some(bytes))
        }
    }
}

fn decide_view<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    _alloc: &mut A,
    image: usize,
    row: &Row,
    root_cell: u32,
    structured: bool,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let root = Handle {
        image,
        owner: 0,
        cell: root_cell,
        index: 0,
    };
    let view = Handle {
        image,
        owner: 0,
        cell: row.cell,
        index: 0,
    };
    if !bank.map.contains_key(&root) {
        // Stock root: the stock view path follows with its non-null root.
        return Ok(STOCK);
    }
    let Some(backing) = bank.buffer_of(root) else {
        // Tombstoned or failed root: the stock null-root diagnostic is the
        // original continuation, never a fabricated view.
        require(
            guest.cell(image, row.cell)? == 0,
            "view cell not null over retired root",
            va,
        )?;
        return Ok(STOCK);
    };
    require(
        regs.rdi == 0 && guest.cell(image, root_cell)? == 0,
        "root cell not null",
        va,
    )?;
    require(regs.rdx == 0, "prior alias", va)?;
    require(guest.cell(image, row.cell)? == 0, "view cell not cold", va)?;
    let mut recipe = [0u8; 12];
    guest.read(regs.rsi as usize, &mut recipe)?;
    require(
        recipe == [0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0],
        "view recipe is not the full-range {0, UINT_MAX, 0}",
        va,
    )?;
    bank.map.insert(
        view,
        Entry::Live(Res::View {
            backing,
            structured,
        }),
    );
    bank.parents.insert(view, root);
    eprintln!(
        "SkylineVice row 180 G5 view {va:#010x} cell {:#010x} structured {structured}",
        row.cell
    );
    Ok(NATIVE)
}

fn decide_image<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    row: &Row,
    shape: ImageShape,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let handle = Handle {
        image,
        owner: 0,
        cell: row.cell,
        index: 0,
    };
    let existing = bank.map.contains_key(&handle);
    if guest.cell(image, row.cell)? != 0 {
        require(!existing, "mixed native and stock ownership", va)?;
        return Ok(STOCK);
    }
    require(regs.rdi as u32 == shape.key, "target key", va)?;
    require(regs.rsi == 0, "prior target", va)?;
    require(
        regs.r8 as u32 == 1 && regs.r9 as u32 == 0,
        "target flags",
        va,
    )?;
    require(stack(guest, regs, 0)? == shape.usage, "target usage", va)?;
    require(
        stack(guest, regs, 1)? == 0 && stack(guest, regs, 2)? == 0,
        "target stack tail",
        va,
    )?;
    require(
        regs.rdx != 0 && regs.rcx != 0,
        "missing target descriptors",
        va,
    )?;
    let mut desc = [0u8; 14];
    guest.read(regs.rdx as usize, &mut desc)?;
    let mut clear = [0u8; 16];
    guest.read(regs.rcx as usize, &mut clear)?;
    require(desc[4..] == shape.desc_tail, "target descriptor recipe", va)?;
    let width = u32::from(u16::from_le_bytes([desc[0], desc[1]]));
    let height = u32::from(u16::from_le_bytes([desc[2], desc[3]]));
    require(width != 0 && height != 0, "empty target", va)?;
    if let Extent::Fixed(w, h) = shape.extent {
        require(
            width == u32::from(w) && height == u32::from(h),
            "target extent",
            va,
        )?;
    }
    require(
        u32::from_le_bytes(clear[0..4].try_into().unwrap()) == shape.clear0
            && u32::from_le_bytes(clear[4..8].try_into().unwrap()) == 0,
        "target clear recipe",
        va,
    )?;
    let spec = ImageSpec {
        width,
        height,
        format: desc[7],
        usage: shape.usage,
        clear0: shape.clear0,
        sampled: false,
    };
    match alloc.image(spec, None) {
        Ok(target) => {
            bank.map.insert(handle, Entry::Live(Res::Image(target)));
            eprintln!(
                "SkylineVice row 180 G5 target {va:#010x} cell {:#010x} {width}x{height} fmt {:#x}",
                row.cell, desc[7]
            );
            Ok(NATIVE)
        }
        Err(error) => {
            bank.map.remove(&handle);
            eprintln!(
                "SkylineVice row 180 G5 target {va:#010x} native allocation failed: {error:#}"
            );
            Ok(FAILED)
        }
    }
}

/// 01BCBCD0 at 0409126F: `edi = 0, rsi = descriptor, edx = 0, rcx = inline
/// source {payload, size, 0}, r8d = 8, r9d = 0`, stack (clear pointer, 0). The
/// seed is the stack buffer filled by 064D9EB0 from the record, so the bytes are
/// read, not assumed zero. Footprint is 128 x 1; the stock source is 4x/2x/1x
/// larger than that footprint (inference: only the first level is sampled), so
/// only the first `128 * texel` bytes are kept.
fn decide_texture<G: Guest, A: Alloc>(
    bank: &mut Bank,
    guest: &G,
    alloc: &mut A,
    image: usize,
    row: &Row,
    regs: &Regs,
) -> Result<u32> {
    let va = row.va;
    let handle = Handle {
        image,
        owner: 0,
        cell: row.cell,
        index: 0,
    };
    let existing = bank.map.contains_key(&handle);
    if guest.cell(image, row.cell)? != 0 {
        require(!existing, "mixed native and stock ownership", va)?;
        return Ok(STOCK);
    }
    require(
        regs.rdi as u32 == 0 && regs.rdx as u32 == 0,
        "texture key/prior",
        va,
    )?;
    require(
        regs.r8 as u32 == 8 && regs.r9 as u32 == 0,
        "texture flags",
        va,
    )?;
    require(
        regs.rsi != 0 && regs.rcx != 0,
        "missing texture descriptors",
        va,
    )?;
    require(stack(guest, regs, 1)? == 0, "texture stack tail", va)?;
    let mut clear = [0u8; 16];
    guest.read(stack(guest, regs, 0)? as usize, &mut clear)?;
    require(clear == [0; 16], "texture clear recipe", va)?;
    let mut desc = [0u8; 14];
    guest.read(regs.rsi as usize, &mut desc)?;
    require(
        desc[0..4] == [0x80, 0, 1, 0]
            && desc[4..7] == [1, 0, 0]
            && desc[8..] == [0xff, 0, 1, 0, 0, 0],
        "texture descriptor recipe",
        va,
    )?;
    let format = desc[7];
    let (texel, source) = match format {
        0x0a => (8usize, 0x1000u64),
        0x22 => (4, 0x400),
        0x36 => (2, 0x100),
        _ => bail!("G5 cut {va:#010x}: unsupported record texture format {format:#x}"),
    };
    let payload = guest.u64_at(regs.rcx as usize)?;
    let size = guest.u64_at(regs.rcx as usize + 8)?;
    let backing = guest.u64_at(regs.rcx as usize + 0x10)?;
    require(
        payload != 0 && size == source && backing == 0,
        "texture seed descriptor",
        va,
    )?;
    let mut bytes = vec![0u8; 128 * texel];
    guest.read(payload as usize, &mut bytes)?;
    let spec = ImageSpec {
        width: 128,
        height: 1,
        format,
        usage: 8,
        clear0: 0,
        sampled: true,
    };
    match alloc.image(spec, Some(&bytes)) {
        Ok(texture) => {
            bank.map.insert(handle, Entry::Live(Res::Image(texture)));
            eprintln!(
                "SkylineVice row 180 G5 record texture {va:#010x} cell {:#010x} fmt {format:#x}",
                row.cell
            );
            Ok(NATIVE)
        }
        Err(error) => {
            bank.map.remove(&handle);
            eprintln!(
                "SkylineVice row 180 G5 record texture {va:#010x} native allocation failed: {error:#}"
            );
            Ok(FAILED)
        }
    }
}

fn tri_state(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice row 180 G5 {op}: {error:#}");
            REFUSE
        }
    }
}

// ---------------------------------------------------------------------------
// Exports
// ---------------------------------------------------------------------------

/// One producer cut. Returns STOCK (replay the stock call), NATIVE or FAILED
/// (resume after the call with RAX = 0), RECORD (resume with the native engine
/// root record this export wrote to the saved RAX at frame + 0x40) or REFUSE (UD2).
///
/// # Safety
/// `frame` is the saved-register frame of the detoured call (R11 at [0], R9 at
/// +0x10, R8 +0x18, RDI +0x20, RSI +0x28, RDX +0x30, RCX +0x38, original RSP
/// +0xD0). `rbp`, `rbx` and `r13` are the live values at the call. `image` is
/// the retail PE base. Calls are serialized by the title producers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_cut(
    image: usize,
    site: u32,
    frame: *const u64,
    rbp: usize,
    rbx: usize,
    r13: usize,
) -> u32 {
    tri_state(&format!("cut {site:#010x}"), || {
        ensure!(!frame.is_null(), "null G5 frame");
        // SAFETY: the shim passes its own saved-register frame (0xD8+ bytes).
        let f = |i: usize| unsafe { *frame.add(i) };
        let regs = Regs {
            rdi: f(F_RDI),
            rsi: f(F_RSI),
            rdx: f(F_RDX),
            rcx: f(F_RCX),
            r8: f(F_R8),
            r9: f(F_R9),
            sp: 0,
            rbp: rbp as u64,
            rbx: rbx as u64,
            r13: r13 as u64,
        };
        // The original RSP is the frame address + 0xD0, not a stored value.
        let regs = Regs {
            sp: frame as u64 + F_SP_BYTES,
            ..regs
        };
        let decided = match with_startup_g5_slices(|instance, physical, device, slices| {
            let mut alloc = RendererAlloc { device: DeviceAlloc { instance, physical, device }, slices };
            with_bank(|bank| decide(bank, &Process, &mut alloc, image, site, &regs))
        })? {
            Some(result) => result,
            // Still distinguish invalid recipes, stock callers and native null.
            None => with_bank(|bank| decide(bank, &Process, &mut NoDevice, image, site, &regs))?,
        };
        if decided != RECORD {
            return Ok(decided);
        }
        // Bank and renderer-pool locks are released here: the shared owner takes the pool, calls the
        // engine allocator and takes its own registry lock.
        let inputs = record_inputs(&Process, &regs)?;
        // SAFETY: live PE base; no lock of this module is held.
        // A missing renderer device or a registry failure takes the same null-root path as a failed
        // native allocation: nothing is published, the stock views are skipped (`test rdi, rdi`).
        match unsafe { crate::startup_prim_grid_roots::publish_g5_record(image, &inputs) }
            .unwrap_or_else(|error| {
                eprintln!("SkylineVice row 180 G5 record {site:#010x}: {error:#}");
                None
            }) {
            Some(record) => {
                // SAFETY: frame + 0x40 is the saved RAX the thunk restores (`_SAVE` layout).
                unsafe { frame.add(F_RAX).cast_mut().write(record as u64) };
                eprintln!(
                    "SkylineVice row 180 G5 record {site:#010x} shell {rbx:#x} root {record:#x} bytes {:#x}",
                    u64::from(inputs.count) * u64::from(inputs.stride)
                );
                Ok(RECORD)
            }
            None => {
                eprintln!("SkylineVice row 180 G5 record {site:#010x}: native root unavailable, null root");
                Ok(FAILED)
            }
        }
    })
}

/// Constructor inputs of an admitted record cut, read from the saved registers and the stack
/// arguments of the detoured `call 025D58D0` (`[sp]` tag, `[sp+8]` alt tag, `[sp+10h]` prior).
fn record_inputs<G: Guest>(guest: &G, regs: &Regs) -> Result<crate::startup_prim_grid_roots::Inputs> {
    Ok(crate::startup_prim_grid_roots::Inputs {
        count: regs.rdi as u32,
        stride: regs.rsi as u32,
        kind: regs.rdx as u32,
        source: regs.rcx as usize,
        flags: regs.r8 as u32,
        mode: regs.r9 as u32,
        tag: stack(guest, regs, 0)? as u8,
        alt_tag: stack(guest, regs, 1)? as u8,
        prior: stack(guest, regs, 2)? as usize,
    })
}

struct NoDevice;

impl Alloc for NoDevice {
    fn buffer(&mut self, _: &mut Bank, _: u32, _: u32, _: Option<&[u8]>) -> Result<Arc<Backing>> {
        bail!("no renderer device")
    }

    fn image(&mut self, _: ImageSpec, _: Option<&[u8]>) -> Result<Arc<NativeImage>> {
        bail!("no renderer device")
    }
}

/// Retire every native resource published into guest cell `cell` (all array
/// indices for loop cells), at the stock teardown load of that cell. The load
/// is replayed afterwards and reads the null the guest always held.
///
/// # Safety
/// Pass the live PE base; serialized against the producers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_retire(image: usize, cell: u32) -> u32 {
    tri_state("retire", || {
        ensure!(image != 0, "missing title image");
        with_bank(|bank| {
            Ok(if bank.retire_cell(image, cell) {
                NATIVE
            } else {
                STOCK
            })
        })
    })
}

/// ELF 053B9DD0, the stock triple destructor. Remove the withheld, shell-keyed
/// slots only; the original destructor still tears down its views and records.
/// # Safety
/// The hook passes the live module base and the stock destructor's shell value.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_retire_shell(image: usize, shell: usize) {
    if image == 0 || shell == 0 {
        return;
    }
    {
        let mut guard = BANK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(bank) = guard.as_mut() {
            bank.remove_shell_slots(image, shell);
        }
    }
    // The water readback ring is such a shell (`025D35E0`, `[owner+220740h]`): its CS 1409
    // receipts end with it (leaf lock of their own, taken after BANK is released).
    crate::startup_ctx_interface::water_readback::retire_ring(image, shell);
}

/// Ownership guard for direct stock readers of a withheld cell. Pending,
/// published and retired cells are all native so unported readers trap.
///
/// # Safety
/// Pass the live PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_status(image: usize, cell: u32) -> u32 {
    tri_state("status", || {
        ensure!(image != 0, "missing title image");
        with_bank(|bank| {
            Ok(if bank.owns_cell(image, cell) {
                NATIVE
            } else {
                STOCK
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    mod slice_regressions {
        use super::*;
        include!("startup_row180_g5_regressions.rs");
    }

    const IMAGE: usize = 0x4000_0000;
    const SP: u64 = 0x1000_0000;
    const RBP: u64 = 0x2000_0000;
    const DESC: u64 = 0x3000_0000;

    #[derive(Default)]
    struct Fake {
        mem: BTreeMap<usize, u8>,
    }

    impl Fake {
        fn put(&mut self, address: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(address + i, *b);
            }
        }

        fn put64(&mut self, address: usize, value: u64) {
            self.put(address, &value.to_le_bytes());
        }

        fn elf(&mut self, cell: u32, value: u64) {
            self.put64(IMAGE + ELF_TO_PE + cell as usize, value);
        }
    }

    impl Guest for Fake {
        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for (i, slot) in out.iter_mut().enumerate() {
                *slot = *self
                    .mem
                    .get(&(address + i))
                    .context("unmapped fake guest byte")?;
            }
            Ok(())
        }
    }

    struct Counting {
        buffers: Vec<(u32, u32, Option<Vec<u8>>)>,
        images: Vec<ImageSpec>,
        fail: bool,
    }

    impl Alloc for Counting {
        fn buffer(&mut self, _: &mut Bank, count: u32, stride: u32, seed: Option<&[u8]>) -> Result<Arc<Backing>> {
            ensure!(!self.fail, "injected allocation failure");
            self.buffers.push((count, stride, seed.map(<[u8]>::to_vec)));
            Ok(Arc::new(Backing {
                buffer: None,
                count,
                stride,
                range: u64::from(count) * u64::from(stride),
                seeded: seed.is_some(),
            }))
        }

        fn image(&mut self, spec: ImageSpec, upload: Option<&[u8]>) -> Result<Arc<NativeImage>> {
            ensure!(!self.fail, "injected allocation failure");
            self.images.push(spec);
            Ok(Arc::new(NativeImage {
                pending_upload: upload.map(<[u8]>::to_vec),
                device: None,
                image: vk::Image::null(),
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                spec,
            }))
        }
    }

    fn counting() -> Counting {
        Counting {
            buffers: vec![],
            images: vec![],
            fail: false,
        }
    }

    /// Build the registers and guest memory of the stock call for a row.
    fn setup(row: &Row, count: u32) -> (Fake, Regs) {
        let mut g = Fake::default();
        g.put64(
            RBP as usize + 8,
            (IMAGE + ELF_TO_PE) as u64 + u64::from(row.ret),
        );
        let mut regs = Regs {
            rdi: 0,
            rsi: 0,
            rdx: 0,
            rcx: 0,
            r8: 0,
            r9: 0,
            sp: SP,
            rbp: RBP,
            rbx: 0x5000_0000,
            r13: 3,
        };
        g.put64(SP as usize + 16, 0);
        match row.role {
            Role::Root(s) | Role::Loop(s) | Role::Triple(s) => {
                regs.rdi = u64::from(count);
                regs.rsi = u64::from(s.stride);
                regs.rdx = u64::from(s.kind);
                regs.r8 = u64::from(s.opts);
                regs.r9 = u64::from(s.r9);
                g.put64(SP as usize, s.stack0);
                g.put64(SP as usize + 8, s.stack1);
                match row.role {
                    Role::Root(_) => g.elf(row.cell, 0),
                    Role::Loop(_) => {
                        g.elf(row.cell, 0x6000_0000);
                        g.put64(0x6000_0000 + 8 * 3, 0);
                    }
                    _ => g.put64(0x5000_0000 + 8 * row.cell as usize, 0),
                }
                match s.seed {
                    Seed::None | Seed::Optional => {}
                    Seed::Exact(size) => {
                        regs.rcx = DESC;
                        g.put64(DESC as usize, DESC + 0x100);
                        g.put64(DESC as usize + 8, u64::from(size));
                        g.put64(DESC as usize + 0x10, 0);
                        g.put(DESC as usize + 0x100, &vec![0xAB; size as usize]);
                    }
                }
            }
            Role::View { root, .. } => {
                regs.rsi = DESC;
                g.put(
                    DESC as usize,
                    &[0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0],
                );
                g.elf(row.cell, 0);
                g.elf(root, 0);
            }
            Role::Texture => {
                // Formats cycle with the cell: 0x0a/0x1000 first, 0x22/0x400 second.
                let (fmt, size) = if row.cell == elf32!("Row180PhG5ReadsGlobal248") {
                    (0x0a, 0x1000u64)
                } else {
                    (0x22, 0x400)
                };
                regs.r8 = 8;
                regs.rsi = DESC + 0x200;
                regs.rcx = DESC + 0x300;
                g.put64(SP as usize, DESC + 0x400);
                g.put64(SP as usize + 8, 0);
                g.put(DESC as usize + 0x400, &[0u8; 16]);
                g.put(
                    DESC as usize + 0x200,
                    &[0x80, 0, 1, 0, 1, 0, 0, fmt, 0xff, 0, 1, 0, 0, 0],
                );
                g.put64(DESC as usize + 0x300, DESC + 0x1000);
                g.put64(DESC as usize + 0x308, size);
                g.put64(DESC as usize + 0x310, 0);
                let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
                g.put(DESC as usize + 0x1000, &data);
                g.elf(row.cell, 0);
            }
            Role::Image(s) => {
                regs.rdi = u64::from(s.key);
                regs.r8 = 1;
                g.put64(SP as usize, s.usage);
                g.put64(SP as usize + 8, 0);
                regs.rdx = DESC;
                regs.rcx = DESC + 0x40;
                let (w, h) = match s.extent {
                    Extent::Fixed(w, h) => (w, h),
                    Extent::Dynamic => (640, 360),
                };
                let mut desc = Vec::new();
                desc.extend_from_slice(&w.to_le_bytes());
                desc.extend_from_slice(&h.to_le_bytes());
                desc.extend_from_slice(&s.desc_tail);
                g.put(DESC as usize, &desc);
                let mut clear = [0u8; 16];
                clear[0..4].copy_from_slice(&s.clear0.to_le_bytes());
                g.put(DESC as usize + 0x40, &clear);
                g.elf(row.cell, 0);
            }
        }
        (g, regs)
    }

    fn row(va: u32, ret: impl Into<u32>) -> Row {
        let ret = ret.into();
        *ROWS
            .iter()
            .find(|r| r.va == va && r.ret == ret)
            .expect("row")
    }

    // Synthetic Vulkan dispatch: count real DeviceAlloc backing calls without
    // loading Vulkan, substituting only the driver, not the allocator.
    mod counting_vk {
        use super::*;
        use ash::vk::Handle as _;
        use std::{cell::RefCell, ffi::c_void};

        #[derive(Default)]
        struct Driver {
            next: u64,
            allocations: usize,
            buffers: BTreeMap<u64, u64>,
            memories: BTreeMap<u64, Vec<u8>>,
        }

        thread_local! {
            static DRIVER: RefCell<Driver> = RefCell::new(Driver::default());
        }

        unsafe extern "system" fn properties(
            _: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceProperties,
        ) {
            let mut props = vk::PhysicalDeviceProperties {
                api_version: vk::API_VERSION_1_1,
                ..Default::default()
            };
            props.limits.max_storage_buffer_range = 1 << 27;
            props.limits.min_storage_buffer_offset_alignment = 256;
            props.limits.non_coherent_atom_size = 64;
            unsafe { out.write(props) };
        }

        unsafe extern "system" fn properties2(
            physical: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceProperties2<'_>,
        ) {
            unsafe {
                properties(physical, &mut (*out).properties);
                let mut next = (*out).p_next.cast::<vk::BaseOutStructure<'_>>();
                while !next.is_null() {
                    if (*next).s_type == vk::StructureType::PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES {
                        (*next.cast::<vk::PhysicalDeviceMaintenance3Properties<'_>>())
                            .max_memory_allocation_size = 1 << 30;
                    }
                    next = (*next).p_next;
                }
            }
        }

        unsafe extern "system" fn memory_properties(
            _: vk::PhysicalDevice,
            out: *mut vk::PhysicalDeviceMemoryProperties,
        ) {
            let mut props = vk::PhysicalDeviceMemoryProperties {
                memory_type_count: 1,
                memory_heap_count: 1,
                ..Default::default()
            };
            props.memory_types[0].property_flags = vk::MemoryPropertyFlags::HOST_VISIBLE
                | vk::MemoryPropertyFlags::HOST_COHERENT
                | vk::MemoryPropertyFlags::DEVICE_LOCAL;
            props.memory_heaps[0].size = 1 << 30;
            unsafe { out.write(props) };
        }

        unsafe extern "system" fn create_buffer(
            _: vk::Device,
            info: *const vk::BufferCreateInfo<'_>,
            _: *const vk::AllocationCallbacks<'_>,
            out: *mut vk::Buffer,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                d.next += 1;
                let id = d.next;
                d.buffers.insert(id, unsafe { (*info).size });
                unsafe { out.write(vk::Buffer::from_raw(id)) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn requirements(
            _: vk::Device,
            buffer: vk::Buffer,
            out: *mut vk::MemoryRequirements,
        ) {
            let size = DRIVER.with_borrow(|d| d.buffers[&buffer.as_raw()]);
            unsafe {
                out.write(vk::MemoryRequirements {
                    size: size.next_multiple_of(256),
                    alignment: 256,
                    memory_type_bits: 1,
                });
            }
        }

        unsafe extern "system" fn requirements2(
            device: vk::Device,
            info: *const vk::BufferMemoryRequirementsInfo2<'_>,
            out: *mut vk::MemoryRequirements2<'_>,
        ) {
            // Chained dedicated requirements are false, their initial values.
            unsafe { requirements(device, (*info).buffer, &mut (*out).memory_requirements) };
        }

        unsafe extern "system" fn allocate_memory(
            _: vk::Device,
            info: *const vk::MemoryAllocateInfo<'_>,
            _: *const vk::AllocationCallbacks<'_>,
            out: *mut vk::DeviceMemory,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                d.next += 1;
                d.allocations += 1;
                let id = d.next;
                d.memories.insert(id, vec![0; unsafe { (*info).allocation_size } as usize]);
                unsafe { out.write(vk::DeviceMemory::from_raw(id)) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn bind(
            _: vk::Device,
            _: vk::Buffer,
            _: vk::DeviceMemory,
            _: vk::DeviceSize,
        ) -> vk::Result {
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn map(
            _: vk::Device,
            memory: vk::DeviceMemory,
            offset: vk::DeviceSize,
            _: vk::DeviceSize,
            _: vk::MemoryMapFlags,
            out: *mut *mut c_void,
        ) -> vk::Result {
            DRIVER.with_borrow_mut(|d| {
                let bytes = d.memories.get_mut(&memory.as_raw()).unwrap();
                unsafe { out.write(bytes.as_mut_ptr().add(offset as usize).cast()) };
            });
            vk::Result::SUCCESS
        }

        unsafe extern "system" fn unmap(_: vk::Device, _: vk::DeviceMemory) {}

        unsafe extern "system" fn free(
            _: vk::Device,
            memory: vk::DeviceMemory,
            _: *const vk::AllocationCallbacks<'_>,
        ) {
            DRIVER.with_borrow_mut(|d| d.memories.remove(&memory.as_raw()));
        }

        unsafe extern "system" fn destroy(
            _: vk::Device,
            buffer: vk::Buffer,
            _: *const vk::AllocationCallbacks<'_>,
        ) {
            DRIVER.with_borrow_mut(|d| d.buffers.remove(&buffer.as_raw()));
        }

        #[test]
        fn g5_loop_roots_share_backing_not_ranges() {
            DRIVER.with_borrow_mut(|d| *d = Driver::default());
            let instance = unsafe {
                Instance::load_with(
                    |name| match name.to_bytes() {
                        b"vkGetPhysicalDeviceProperties" => properties as *const c_void,
                        b"vkGetPhysicalDeviceProperties2" => properties2 as *const c_void,
                        b"vkGetPhysicalDeviceMemoryProperties" => memory_properties as *const c_void,
                        _ => std::ptr::null(),
                    },
                    vk::Instance::from_raw(1),
                )
            };
            let device = unsafe {
                Device::load_with(
                    |name| match name.to_bytes() {
                        b"vkCreateBuffer" => create_buffer as *const c_void,
                        b"vkGetBufferMemoryRequirements" => requirements as *const c_void,
                        b"vkGetBufferMemoryRequirements2" => requirements2 as *const c_void,
                        b"vkAllocateMemory" => allocate_memory as *const c_void,
                        b"vkBindBufferMemory" => bind as *const c_void,
                        b"vkMapMemory" => map as *const c_void,
                        b"vkUnmapMemory" => unmap as *const c_void,
                        b"vkFreeMemory" => free as *const c_void,
                        b"vkDestroyBuffer" => destroy as *const c_void,
                        _ => std::ptr::null(),
                    },
                    vk::Device::from_raw(1),
                )
            };
            let mut bank = Bank::default();
            let mut alloc = DeviceAlloc {
                instance: &instance,
                physical: vk::PhysicalDevice::from_raw(1),
                device: &device,
            };
            let mut live = Vec::new();
            for index in 0..32_u32 {
                for (site, count, size, seed_len) in [
                    (elf32!("Row180PhG5CutsAnchor42"), 0x104, 0x410, 0x404),
                    (elf32!("Row180PhG5CutsAnchor43"), 0x100, 0x1000, 0x1000),
                ] {
                    let row = row(site, C25.get());
                    let (mut guest, mut regs) = setup(&row, count);
                    regs.r13 = u64::from(index);
                    guest.put64(0x6000_0000 + 8 * index as usize, 0);
                    regs.rcx = DESC;
                    let marker = index as u8 + 1;
                    guest.put64(DESC as usize, DESC + 0x100);
                    guest.put64(DESC as usize + 8, seed_len as u64);
                    guest.put64(DESC as usize + 0x10, 0);
                    guest.put(DESC as usize + 0x100, &vec![marker; seed_len]);
                    assert_eq!(decide(&mut bank, &guest, &mut alloc, IMAGE, site, &regs).unwrap(), NATIVE);
                    let root = bank.buffer_of(super::Handle {
                        image: IMAGE,
                        owner: 0,
                        cell: row.cell,
                        index,
                    }).unwrap();
                    live.push((root, size, seed_len, marker));
                }
            }
            let allocations = DRIVER.with_borrow(|d| d.allocations);
            assert!(allocations <= 2, "64 live roots used {allocations} backing allocations; expected at most two slabs");
            let mut by_buffer = BTreeMap::<u64, Vec<(u64, u64)>>::new();
            for (root, size, seed_len, marker) in live {
                let binding = root.binding();
                assert_eq!(binding.range, size);
                assert_eq!(binding.offset % 256, 0);
                assert_ne!(root.host_ptr(), 0);
                let bytes = unsafe { std::slice::from_raw_parts(root.host_ptr() as *const u8, seed_len) };
                assert!(bytes.iter().all(|&b| b == marker), "a later reservation overwrote a live seed");
                by_buffer.entry(binding.buffer.as_raw()).or_default()
                    .push((binding.offset, binding.offset + binding.range));
            }
            assert!(by_buffer.len() <= 2);
            for spans in by_buffer.values_mut() {
                spans.sort_unstable();
                assert!(spans.windows(2).all(|pair| pair[0].1 <= pair[1].0));
            }
        }
    }

    #[test]
    fn table_is_unique_and_views_have_roots() {
        let mut seen = std::collections::BTreeSet::new();
        for r in ROWS.iter() {
            assert!(
                seen.insert((r.va, r.ret)),
                "duplicate {:#x}/{:#x}",
                r.va,
                r.ret
            );
            if let Role::View { root, .. } = r.role {
                assert!(
                    ROWS.iter().any(|p| matches!(p.role, Role::Root(_))
                        && p.cell == root
                        && p.ret == r.ret),
                    "view {:#x} has no root",
                    r.va
                );
            }
        }
        // 52 + the three r46-m1 water readback triple rows (parent 025D3676)
        // + the three r61 WindNew triple rows (parent 032A4B02)
        // + r62-s8c0: six stage-03C589F0 triple rows (parents 03C58D84 / 03C58E10)
        // + r66-triple: 21 triple rows (seven parents, see the r66-triple block).
        assert_eq!(ROWS.len(), 58 + 6 + 21);
        // 39 distinct cut addresses: the three triple sites repeat per caller and
        // the two C29 rows share 0409126F.
        assert_eq!(cut_sites().len(), 39);
    }

    #[test]
    fn every_root_view_and_image_row_admits_and_a_changed_recipe_refuses() {
        for r in ROWS.iter() {
            let count = match r.role {
                Role::Root(RootShape {
                    count: Count::Fixed(n),
                    ..
                })
                | Role::Loop(RootShape {
                    count: Count::Fixed(n),
                    ..
                })
                | Role::Triple(RootShape {
                    count: Count::Fixed(n),
                    ..
                }) => n,
                Role::Root(RootShape {
                    count: Count::GuestTimes(..),
                    ..
                }) => 12,
                _ => 7,
            };
            let mut bank = Bank::default();
            let mut alloc = counting();
            // Views need their root first.
            if let Role::View { root, .. } = r.role {
                let parent = ROWS
                    .iter()
                    .find(|p| matches!(p.role, Role::Root(_)) && p.cell == root && p.ret == r.ret)
                    .unwrap();
                let (mut pg, pregs) = setup(
                    parent,
                    match parent.role {
                        Role::Root(RootShape {
                            count: Count::Fixed(n),
                            ..
                        }) => n,
                        _ => 12,
                    },
                );
                pg.elf(elf32!("Row180PhG5C25ConfigCountDword"), 4);
                assert_eq!(
                    decide(&mut bank, &pg, &mut alloc, IMAGE, parent.va, &pregs).unwrap(),
                    NATIVE
                );
            }
            let (mut g, regs) = setup(r, count);
            g.elf(elf32!("Row180PhG5C25ConfigCountDword"), 4);
            let record = matches!(r.role, Role::Triple(RootShape { record: true, .. }));
            assert_eq!(
                decide(&mut bank, &g, &mut alloc, IMAGE, r.va, &regs).unwrap(),
                if record { RECORD } else { NATIVE },
                "{:#x}",
                r.va
            );
            // Wrong enclosing return word: stock.
            g.put64(RBP as usize + 8, 0xdead_beef);
            assert_eq!(
                decide(
                    &mut Bank::default(),
                    &g,
                    &mut counting(),
                    IMAGE,
                    r.va,
                    &regs
                )
                .unwrap(),
                STOCK
            );
        }
    }

    #[test]
    fn root_recipe_mismatches_refuse() {
        let r = row(elf32!("Row180PhG5CutsAnchor23"), C15.get());
        let mut mutate: Vec<Box<dyn Fn(&mut Fake, &mut Regs)>> = vec![
            Box::new(|_, regs| regs.rdi = 0x11),
            Box::new(|_, regs| regs.rsi = 8),
            Box::new(|_, regs| regs.rdx = 2),
            Box::new(|_, regs| regs.r8 = 0x88),
            Box::new(|_, regs| regs.r9 = 1),
            Box::new(|_, regs| regs.rcx = 0x1234),
            Box::new(|g, _| g.put64(SP as usize, 0x27)),
            Box::new(|g, _| g.put64(SP as usize + 8, 0)),
            Box::new(|g, _| g.put64(SP as usize + 16, 0xdead)),
        ];
        for (i, m) in mutate.drain(..).enumerate() {
            let (mut g, mut regs) = setup(&r, 0x10);
            m(&mut g, &mut regs);
            let mut bank = Bank::default();
            assert!(
                decide(&mut bank, &g, &mut counting(), IMAGE, r.va, &regs).is_err(),
                "mutation {i}"
            );
            assert!(bank.is_empty(), "mutation {i} must not register anything");
        }
    }

    #[test]
    fn occupied_cell_is_stock_failure_is_null_and_zero_count_is_stock() {
        let r = row(elf32!("Row180PhG5CutsAnchor6"), C22.get());
        let (mut g, regs) = setup(&r, 6000);
        let mut bank = Bank::default();
        g.elf(r.cell, 0x1234_5678);
        assert_eq!(
            decide(&mut bank, &g, &mut counting(), IMAGE, r.va, &regs).unwrap(),
            STOCK
        );
        g.elf(r.cell, 0);
        let mut failing = counting();
        failing.fail = true;
        assert_eq!(
            decide(&mut bank, &g, &mut failing, IMAGE, r.va, &regs).unwrap(),
            FAILED
        );
        assert!(bank.is_empty());
        // Config-derived zero count (C25 second root) keeps the stock rejection.
        let r2 = row(elf32!("Row180PhG5CutsAnchor38"), C25.get());
        let (mut g2, mut regs2) = setup(&r2, 0);
        g2.elf(elf32!("Row180PhG5C25ConfigCountDword"), 0);
        regs2.rdi = 0;
        assert_eq!(
            decide(&mut bank, &g2, &mut counting(), IMAGE, r2.va, &regs2).unwrap(),
            STOCK
        );
        assert!(bank.is_empty());
    }

    #[test]
    fn views_need_a_native_root_a_null_root_cell_and_the_full_range_recipe() {
        let root = row(elf32!("Row180PhG5CutsAnchor24"), C15.get());
        let v = row(elf32!("Row180PhG5CutsAnchor29"), C15.get());
        let mut bank = Bank::default();
        let (gv, regs_v) = setup(&v, 0);
        // No native root: stock continues (stock root, or the null-root diagnostic).
        assert_eq!(
            decide(&mut bank, &gv, &mut counting(), IMAGE, v.va, &regs_v).unwrap(),
            STOCK
        );
        let (gr, regs_r) = setup(&root, 0x1000);
        assert_eq!(
            decide(&mut bank, &gr, &mut counting(), IMAGE, root.va, &regs_r).unwrap(),
            NATIVE
        );
        assert_eq!(
            decide(&mut bank, &gv, &mut counting(), IMAGE, v.va, &regs_v).unwrap(),
            NATIVE
        );
        assert!(bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal148")) && bank.owns_cell(IMAGE, elf32!("Row180PhG5TeardownGlobal300")));
        // Partial recipes refuse.
        let (mut gp, regs_p) = setup(&row(elf32!("Row180PhG5CutsAnchor27"), C15.get()), 0);
        gp.put(DESC as usize + 8, &[1, 0, 0, 0]);
        assert!(decide(&mut bank, &gp, &mut counting(), IMAGE, elf32!("Row180PhG5CutsAnchor27"), &regs_p).is_err());
        // Root recreation drops its views.
        assert_eq!(
            decide(&mut bank, &gr, &mut counting(), IMAGE, root.va, &regs_r).unwrap(),
            NATIVE
        );
        assert!(!bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal148")));
    }

    #[test]
    fn seeds_are_copied_borrowed_memory_refuses_and_loops_key_by_index() {
        let r = row(elf32!("Row180PhG5CutsAnchor44"), C25.get());
        let (mut g, regs) = setup(&r, 1);
        let mut alloc = counting();
        let mut bank = Bank::default();
        assert_eq!(
            decide(&mut bank, &g, &mut alloc, IMAGE, r.va, &regs).unwrap(),
            NATIVE
        );
        assert_eq!(alloc.buffers[0].2.as_ref().unwrap(), &vec![0xAB; 0x44]);
        g.put64(DESC as usize + 0x10, 0x9999);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                r.va,
                &regs
            )
            .is_err()
        );
        // Loop element roots: distinct indices coexist and retire together.
        let l = row(elf32!("Row180PhG5CutsAnchor42"), C25.get());
        let (mut gl, mut regs_l) = setup(&l, 0x104);
        let mut bank = Bank::default();
        for idx in [3u64, 4] {
            regs_l.r13 = idx;
            gl.put64(0x6000_0000 + 8 * idx as usize, 0);
            assert_eq!(
                decide(&mut bank, &gl, &mut counting(), IMAGE, l.va, &regs_l).unwrap(),
                NATIVE
            );
        }
        assert_eq!(bank.map.len(), 2);
        assert!(bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")));
        assert!(bank.retire_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")));
        assert!(
            bank.owns_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal100")),
            "tombstones keep readers trapped"
        );
        assert!(!bank.retire_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal104")));
    }

    #[test]
    fn triples_key_by_shell_and_slot_and_follow_the_caller_recipe() {
        let t = row(elf32!("Row189ResourcesRoot"), C24_TRIPLE.get());
        let (g, regs) = setup(&t, 4096);
        let mut bank = Bank::default();
        assert_eq!(
            decide(&mut bank, &g, &mut counting(), IMAGE, t.va, &regs).unwrap(),
            NATIVE
        );
        let other = Regs {
            rbx: 0x5100_0000,
            ..regs
        };
        let mut g2 = setup(&t, 4096).0;
        g2.put64(0x5100_0000, 0);
        assert_eq!(
            decide(&mut bank, &g2, &mut counting(), IMAGE, t.va, &other).unwrap(),
            NATIVE
        );
        assert_eq!(bank.map.len(), 2);
        // Triples publish no ELF cell, so there is nothing for readers to test.
        assert!(!bank.owns_cell(IMAGE, 0));
        // The C20 recipe is rejected under the C24 return word and vice versa.
        let c20 = row(elf32!("Row189ResourcesRoot"), C20_TRIPLE.get());
        let (mut g3, regs3) = setup(&c20, 0x1000);
        g3.put64(
            RBP as usize + 8,
            (IMAGE + ELF_TO_PE) as u64 + u64::from(C24_TRIPLE.get()),
        );
        assert!(
            decide(
                &mut Bank::default(),
                &g3,
                &mut counting(),
                IMAGE,
                c20.va,
                &regs3
            )
            .is_err()
        );
    }

    /// r26-witness stop (INT41 014CA5DB x3 via 025D5AF2, INT41 0135E49C via 025D3517): the readback ring
    /// shells of `03A6DB80` (return word 03A6DBD9) take native engine records, not null roots. The bank
    /// keeps nothing; the constructor inputs handed to the shared grid-root owner are the stock ones.
    #[test]
    fn readback_ring_triples_publish_records_through_the_grid_root_owner() {
        for (slot, va) in [elf32!("Row189ResourcesRoot"), elf32!("Row189ResourcesRoot2"), elf32!("Row189ResourcesRoot3")].into_iter().enumerate() {
            let r = row(va, READBACK_TRIPLE.get());
            assert_eq!(r.cell as usize, slot);
            let (g, regs) = setup(&r, 0x2004);
            let mut bank = Bank::default();
            assert_eq!(
                decide(&mut bank, &g, &mut counting(), IMAGE, va, &regs).unwrap(),
                RECORD
            );
            assert!(bank.map.is_empty());
            let inputs = record_inputs(&g, &regs).unwrap();
            assert_eq!(
                (inputs.count, inputs.stride, inputs.kind, inputs.source, inputs.flags, inputs.mode),
                (0x2004, 4, 2, 0, 0x88, 2)
            );
            assert_eq!((inputs.tag, inputs.alt_tag, inputs.prior), (0x2d, 0, 0));
            assert_eq!(inputs.record_bytes(), 0x60);
            assert_eq!(inputs.bytes(), Some(0x8010));
            // A root the stock already holds stays stock; a changed recipe refuses.
            let (mut held, regs2) = setup(&r, 0x2004);
            held.put64(0x5000_0000 + 8 * slot, 0x7777_0000);
            assert_eq!(
                decide(&mut Bank::default(), &held, &mut counting(), IMAGE, va, &regs2).unwrap(),
                STOCK
            );
            let (g3, mut bad) = setup(&r, 0x2004);
            bad.rsi = 8;
            assert!(decide(&mut Bank::default(), &g3, &mut counting(), IMAGE, va, &bad).is_err());
        }
    }

    /// r45-witness stop (INT41 014CA5DB x3 via 025D5AF2, frames 025D3676): the water readback triple of
    /// `025D35E0` takes native seeded engine records through the shared grid-root owner.
    #[test]
    fn water_readback_triples_publish_seeded_records() {
        for (slot, va) in [elf32!("Row189ResourcesRoot"), elf32!("Row189ResourcesRoot2"), elf32!("Row189ResourcesRoot3")].into_iter().enumerate() {
            let r = row(va, WATER_READBACK_TRIPLE.get());
            assert_eq!(r.cell as usize, slot);
            let (g, regs) = setup(&r, 0x100);
            let mut bank = Bank::default();
            assert_eq!(
                decide(&mut bank, &g, &mut counting(), IMAGE, va, &regs).unwrap(),
                RECORD
            );
            assert!(bank.map.is_empty());
            let inputs = record_inputs(&g, &regs).unwrap();
            assert_eq!(
                (inputs.count, inputs.stride, inputs.kind, inputs.source, inputs.flags, inputs.mode),
                (0x100, 4, 2, DESC as usize, 0x88, 2)
            );
            assert_eq!((inputs.tag, inputs.alt_tag, inputs.prior), (0x2d, 0, 0));
            assert_eq!(inputs.bytes(), Some(0x400));
            // A changed seed size is a recognised caller with a changed recipe.
            let (mut g2, regs2) = setup(&r, 0x100);
            g2.put64(DESC as usize + 8, 0x200);
            assert!(decide(&mut Bank::default(), &g2, &mut counting(), IMAGE, va, &regs2).is_err());
        }
    }

    /// r17 survey 1 stop: the C16 cascade-lighting scalar ring (`02996A72 -> 025D3360`, return word
    /// 02996A77) is the fourth admitted caller of the shared triple primitive. Admitted by recipe,
    /// refused on a changed recipe (focused UD2 upstream), stock for any other return word.
    #[test]
    fn c16_cascade_scalar_triple_is_admitted_by_its_own_return_word() {
        let mut bank = Bank::default();
        for (slot, va) in [elf32!("Row189ResourcesRoot"), elf32!("Row189ResourcesRoot2"), elf32!("Row189ResourcesRoot3")].into_iter().enumerate() {
            let r = row(va, C16_TRIPLE.get());
            assert!(matches!(r.role, Role::Triple(s) if s.count == Count::Fixed(1) && s.stride == 4));
            assert_eq!(r.cell as usize, slot);
            let (g, regs) = setup(&r, 1);
            assert_eq!(
                decide(&mut bank, &g, &mut counting(), IMAGE, va, &regs).unwrap(),
                NATIVE
            );
            // Changed count, stride or seed size: recognised caller with a changed recipe.
            let (g2, mut bad) = setup(&r, 1);
            bad.rdi = 2;
            assert!(decide(&mut Bank::default(), &g2, &mut counting(), IMAGE, va, &bad).is_err());
            let (mut g3, regs3) = setup(&r, 1);
            g3.put64(DESC as usize + 8, 8);
            assert!(decide(&mut Bank::default(), &g3, &mut counting(), IMAGE, va, &regs3).is_err());
            // Another enclosing return word is not this caller: stock replay.
            let (mut g4, regs4) = setup(&r, 1);
            g4.put64(RBP as usize + 8, (IMAGE + ELF_TO_PE) as u64 + u64::from(C16_TRIPLE.get()) + 1);
            assert_eq!(
                decide(&mut Bank::default(), &g4, &mut counting(), IMAGE, va, &regs4).unwrap(),
                STOCK
            );
        }
        assert_eq!(bank.map.len(), 3);
        // A non-null guest root means stock owns the slot.
        let r = row(elf32!("Row189ResourcesRoot"), C16_TRIPLE.get());
        let (mut g, regs) = setup(&r, 1);
        g.put64(0x5000_0000, 0x7000_0000);
        assert_eq!(
            decide(&mut Bank::default(), &g, &mut counting(), IMAGE, r.va, &regs).unwrap(),
            STOCK
        );
    }

    /// r66-triple: the r65 stop (`03C55BAF -> 025D3360`, return word 03C55BB4, INT41 014CA5DB via 025D5AF2 <-
    /// 025D342B) and the six other uncovered triple callers publish native records with their own recipe;
    /// a changed recipe is refused and any other enclosing return word replays stock.
    #[test]
    fn r66_remaining_triple_callers_publish_records_by_return_word() {
        let parents = [
            (NAMED_GRID_TRIPLE.get(), 1u32, 0x10u32, 2u32, 0x88u32, 2u32, (0x2d, 0), Some(0x10u64)),
            (PAIRED_TRIPLE_A.get(), 1, 0x10, 2, 0x88, 2, (0x2d, 0), Some(0x10)),
            (PAIRED_TRIPLE_B.get(), 1, 0x10, 1, 0x88, 2, (0x2d, 2), Some(0x10)),
            (DEFERRED_LIGHTING_TRIPLE.get(), 1, 4, 2, 0x88, 2, (0xff, 0x29), None),
            (LIGHTNING_PARAM_TRIPLE.get(), 3, 0x10, 2, 0x88, 2, (0x2d, 0), Some(0x30)),
            (LIGHTNING_POINT_TRIPLE.get(), 3, 8, 2, 0x88, 2, (0x2d, 0), Some(0x18)),
            (TRIANGLE_CLIP_TRIPLE.get(), 0x7d0, 4, 2, 0x188, 3, (0x27, 0), None),
        ];
        for (ret, count, stride, kind, opts, mode, tag, seed) in parents {
            for (slot, va) in [elf32!("Row189ResourcesRoot"), elf32!("Row189ResourcesRoot2"), elf32!("Row189ResourcesRoot3")]
                .into_iter()
                .enumerate()
            {
                let r = row(va, ret);
                assert_eq!(r.cell as usize, slot);
                let (g, regs) = setup(&r, count);
                let mut bank = Bank::default();
                assert_eq!(
                    decide(&mut bank, &g, &mut counting(), IMAGE, va, &regs).unwrap(),
                    RECORD,
                    "{ret:#x} slot {slot}"
                );
                assert!(bank.map.is_empty());
                let inputs = record_inputs(&g, &regs).unwrap();
                assert_eq!(
                    (inputs.count, inputs.stride, inputs.kind, inputs.flags, inputs.mode),
                    (count, stride, kind, opts, mode)
                );
                assert_eq!((u64::from(inputs.tag), u64::from(inputs.alt_tag)), tag);
                assert_eq!(inputs.source != 0, seed.is_some());
                // Changed count (fixed rows) or stride: recognised caller, changed recipe.
                let (g2, mut bad) = setup(&r, count);
                bad.rsi = u64::from(stride) + 4;
                assert!(decide(&mut Bank::default(), &g2, &mut counting(), IMAGE, va, &bad).is_err());
                if let Some(size) = seed {
                    let (mut g3, regs3) = setup(&r, count);
                    g3.put64(DESC as usize + 8, size + 8);
                    assert!(
                        decide(&mut Bank::default(), &g3, &mut counting(), IMAGE, va, &regs3)
                            .is_err()
                    );
                }
                // Another enclosing return word is not this caller: stock replay.
                let (mut g4, regs4) = setup(&r, count);
                g4.put64(RBP as usize + 8, (IMAGE + ELF_TO_PE) as u64 + u64::from(ret) + 1);
                assert_eq!(
                    decide(&mut Bank::default(), &g4, &mut counting(), IMAGE, va, &regs4).unwrap(),
                    STOCK
                );
                // A live stock root in the slot keeps stock ownership.
                let (mut g5, regs5) = setup(&r, count);
                g5.put64(0x5000_0000 + 8 * slot, 0x7000_0000);
                assert_eq!(
                    decide(&mut Bank::default(), &g5, &mut counting(), IMAGE, va, &regs5).unwrap(),
                    STOCK
                );
            }
        }
    }

    #[test]
    fn targets_check_descriptor_clear_extent_and_unknown_formats() {
        let t = row(elf32!("Row180PhG5CutsAnchor31"), C24_TARGETS.get());
        let (mut g, regs) = setup(&t, 0);
        let mut alloc = counting();
        let mut bank = Bank::default();
        assert_eq!(
            decide(&mut bank, &g, &mut alloc, IMAGE, t.va, &regs).unwrap(),
            NATIVE
        );
        assert_eq!(
            (
                alloc.images[0].width,
                alloc.images[0].height,
                alloc.images[0].format
            ),
            (640, 360, 0x37)
        );
        // Changed clear value, descriptor byte or unmapped format refuse.
        g.put(DESC as usize + 0x40, &[0, 0, 0, 0]);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                t.va,
                &regs
            )
            .is_err()
        );
        let w = row(elf32!("CallKeyedTextureFromDepthWrapper"), C20_WRAPPER.get());
        let (mut gw, regs_w) = setup(&w, 0);
        gw.put(DESC as usize + 4 + 5, &[0x99]);
        assert!(
            decide(
                &mut Bank::default(),
                &gw,
                &mut counting(),
                IMAGE,
                w.va,
                &regs_w
            )
            .is_err()
        );
        assert!(format_of(0x37).is_ok() && format_of(0x29).is_ok() && format_of(0x1a).is_err());
        let d = row(elf32!("Row180PhG5CutsAnchor21"), C20_DIRECT.get());
        let (gd, regs_d) = setup(&d, 0);
        assert_eq!(
            decide(
                &mut Bank::default(),
                &gd,
                &mut counting(),
                IMAGE,
                d.va,
                &regs_d
            )
            .unwrap(),
            NATIVE
        );
    }

    #[test]
    fn record_textures_copy_their_cpu_seed_and_refuse_changed_recipes() {
        let first = row(elf32!("Row180PhG5CutsAnchor22"), C29_FIRST.get());
        let second = row(elf32!("Row180PhG5CutsAnchor22"), C29_SECOND.get());
        let mut bank = Bank::default();
        let mut alloc = counting();
        for r in [first, second] {
            let (g, regs) = setup(&r, 0);
            assert_eq!(
                decide(&mut bank, &g, &mut alloc, IMAGE, r.va, &regs).unwrap(),
                NATIVE
            );
        }
        assert_eq!(alloc.images.len(), 2);
        assert_eq!(
            (alloc.images[0].format, alloc.images[1].format),
            (0x0a, 0x22)
        );
        assert!(
            alloc
                .images
                .iter()
                .all(|s| (s.width, s.height, s.sampled) == (128, 1, true))
        );
        let a = acquire_image_in(&bank, elf32!("Row180PhG5ReadsGlobal248")).unwrap();
        let b = acquire_image_in(&bank, elf32!("Row180PhG5TeardownGlobal324")).unwrap();
        assert_eq!(a.pending_upload().unwrap().len(), 128 * 8);
        assert_eq!(b.pending_upload().unwrap().len(), 128 * 4);
        assert_eq!(a.pending_upload().unwrap()[..4], [0, 1, 2, 3]);
        // Changed descriptor, source size, backing or clear refuse; null stays stock.
        let (mut g, regs) = setup(&first, 0);
        g.put(DESC as usize + 0x200 + 7, &[0x1c]);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                first.va,
                &regs
            )
            .is_err()
        );
        let (mut g, regs) = setup(&first, 0);
        g.put64(DESC as usize + 0x308, 0x2000);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                first.va,
                &regs
            )
            .is_err()
        );
        let (mut g, regs) = setup(&first, 0);
        g.put64(DESC as usize + 0x310, 0x1234);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                first.va,
                &regs
            )
            .is_err()
        );
        let (mut g, regs) = setup(&first, 0);
        g.put(DESC as usize + 0x400, &[1]);
        assert!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                first.va,
                &regs
            )
            .is_err()
        );
        let (mut g, regs) = setup(&first, 0);
        g.elf(first.cell, 0x1111);
        assert_eq!(
            decide(
                &mut Bank::default(),
                &g,
                &mut counting(),
                IMAGE,
                first.va,
                &regs
            )
            .unwrap(),
            STOCK
        );
        assert!(format_of(0x0a).is_ok() && format_of(0x22).is_ok() && format_of(0x36).is_ok());
    }

    #[test]
    fn extern_status_and_retire_follow_the_registry() {
        // Separate synthetic image id: the shared static is only touched here.
        let image = 0x7000_0000usize;
        unsafe {
            assert_eq!(skylinevice_row180_ph_g5_status(image, elf32!("Row180PhG5ReadsGlobal130")), STOCK);
            assert_eq!(skylinevice_row180_ph_g5_retire(image, elf32!("Row180PhG5ReadsGlobal130")), STOCK);
            assert_eq!(skylinevice_row180_ph_g5_status(0, 1), REFUSE);
        }
        with_bank(|bank| {
            bank.map.insert(
                Handle {
                    image,
                    owner: 0,
                    cell: elf32!("Row180PhG5ReadsGlobal130"),
                    index: 0,
                },
                Entry::Live(Res::Buffer(Arc::new(Backing {
                    buffer: None,
                    count: 1,
                    stride: 1,
                    range: 1,
                    seeded: false,
                }))),
            );
            Ok(())
        })
        .unwrap();
        unsafe {
            assert_eq!(skylinevice_row180_ph_g5_status(image, elf32!("Row180PhG5ReadsGlobal130")), NATIVE);
            assert_eq!(skylinevice_row180_ph_g5_retire(image, elf32!("Row180PhG5ReadsGlobal130")), NATIVE);
            assert_eq!(skylinevice_row180_ph_g5_status(image, elf32!("Row180PhG5ReadsGlobal130")), NATIVE);
        }
        with_bank(|bank| {
            bank.clear();
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn limits_follow_the_vulkan_buffer_range_rules() {
        let minimum = Limits {
            max_storage_buffer_range: 1 << 27,
            max_memory_allocation_size: 1 << 30,
            max_buffer_size: Some(1 << 30),
            storage_alignment: 256,
            texel_alignment: 256,
        };
        // Largest G5 buffer: C25 first root 0x1ADC0 * 0x64.
        assert!(minimum.check(0x1_ADC0 * 0x64).is_ok());
        assert!(minimum.check(0x4_0000 * 4).is_ok());
        assert!(minimum.check(0).is_err());
        assert!(minimum.check((1 << 27) + 1).is_err());
    }

    /// C08 `063294F8` dynamic triple (0x2000 x 8 roots, 0x10000-byte zero seed) through the
    /// production allocator: three native roots keyed by (shell, slot); another return word, a
    /// changed count and a changed seed size are refused or replay stock.
    #[test]
    #[ignore = "needs a Vulkan device"]
    fn vulkan_c08_triple() {
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)
                .unwrap();
            let physical = instance.enumerate_physical_devices().unwrap()[0];
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let priority = [1.0];
            let queue = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priority)];
            let device = instance
                .create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queue), None)
                .unwrap();
            let mut alloc = DeviceAlloc { instance: &instance, physical, device: &device };
            let mut bank = Bank::default();
            for va in [elf32!("Row189ResourcesRoot"), elf32!("Row189ResourcesRoot2"), elf32!("Row189ResourcesRoot3")] {
                let r = row(va, C08_TRIPLE.get());
                let (g, regs) = setup(&r, 0x2000);
                assert_eq!(decide(&mut bank, &g, &mut alloc, IMAGE, va, &regs).unwrap(), NATIVE);
            }
            assert_eq!(bank.map.len(), 3);
            // The C08 native ring service leases the slots through the global bank: persistent
            // coherent mappings, logical lengths, distinct windows of a shared buffer.
            let shell = 0x5000_0000usize;
            with_bank(|global| {
                std::mem::swap(global, &mut bank);
                Ok(())
            })
            .unwrap();
            let mut seen = Vec::new();
            for slot in 0..3u32 {
                let s = acquire_triple_slot(IMAGE, shell, slot).unwrap().expect("native triple slot");
                assert!(s.host != 0 && s.size == 0x1_0000 && (s.count, s.stride) == (0x2000, 8));
                // the test guest's seed payload (0xAB) is visible through the persistent mapping
                let bytes = unsafe { std::slice::from_raw_parts(s.host as *const u8, 0x1_0000) };
                assert!(bytes.iter().all(|b| *b == 0xAB));
                seen.push((s.buffer, s.base));
            }
            seen.dedup();
            assert_eq!(seen.len(), 3);
            assert!(seen.iter().all(|&(buffer, _)| buffer == seen[0].0));
            assert!(acquire_triple_slot(IMAGE, shell, 3).unwrap().is_none());
            assert!(acquire_triple_slot(IMAGE, shell + 8, 0).unwrap().is_none());
            assert!(acquire_triple_slot(IMAGE + 1, shell, 0).unwrap().is_none());
            with_bank(|global| {
                std::mem::swap(global, &mut bank);
                Ok(())
            })
            .unwrap();
            // Another enclosing return word is not this caller: stock replay.
            let r = row(elf32!("Row189ResourcesRoot"), C08_TRIPLE.get());
            let (mut g, regs) = setup(&r, 0x2000);
            g.put64(RBP as usize + 8, (IMAGE + ELF_TO_PE) as u64 + u64::from(C08_TRIPLE.get()) + 1);
            assert_eq!(decide(&mut Bank::default(), &g, &mut alloc, IMAGE, r.va, &regs).unwrap(), STOCK);
            // Changed count and changed seed size are refused (focused UD2 upstream).
            let (g, mut regs) = setup(&r, 0x2001);
            regs.rdi = 0x2001;
            assert!(decide(&mut Bank::default(), &g, &mut alloc, IMAGE, r.va, &regs).is_err());
            let (mut g, regs) = setup(&r, 0x2000);
            g.put64(DESC as usize + 8, 0x1_0001);
            assert!(decide(&mut Bank::default(), &g, &mut alloc, IMAGE, r.va, &regs).is_err());
            drop(bank);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
    }

    /// Real device: root, seeded root, full-range binding, D16 and R32F
    /// targets through the production allocator and admission code.
    #[test]
    #[ignore = "needs a Vulkan device"]
    fn vulkan_banks_and_targets() {
        unsafe {
            let entry = ash::Entry::load().unwrap();
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap();
            let physical = instance.enumerate_physical_devices().unwrap()[0];
            let name = instance
                .get_physical_device_properties(physical)
                .device_name_as_c_str()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            eprintln!("G5 Vulkan device: {name}");
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let priority = [1.0];
            let queue = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priority)];
            let device = instance
                .create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queue),
                    None,
                )
                .unwrap();
            eprintln!("{:?}", Limits::query(&instance, physical));
            let mut alloc = DeviceAlloc {
                instance: &instance,
                physical,
                device: &device,
            };
            let mut bank = Bank::default();
            // C25's largest root, a seeded C25 final root, a C27 view pair.
            for (va, ret, count) in [
                (elf32!("Row180PhG5CutsAnchor37"), C25.get(), 0x1_ADC0u32),
                (elf32!("Row180PhG5CutsAnchor44"), C25.get(), 1),
                (elf32!("Row180PhG5CutsAnchor12"), C27.get(), 0x4_0000),
            ] {
                let r = row(va, ret);
                let (g, regs) = setup(&r, count);
                assert_eq!(
                    decide(&mut bank, &g, &mut alloc, IMAGE, va, &regs).unwrap(),
                    NATIVE
                );
            }
            for va in [elf32!("Row180PhG5CutsAnchor13"), elf32!("Row180PhG5CutsAnchor14")] {
                let r = row(va, C27.get());
                let (g, regs) = setup(&r, 0);
                assert_eq!(
                    decide(&mut bank, &g, &mut alloc, IMAGE, va, &regs).unwrap(),
                    NATIVE
                );
            }
            let big = bank
                .buffer_of(Handle {
                    image: IMAGE,
                    owner: 0,
                    cell: elf32!("Row180PhG5ReadsGlobal120"),
                    index: 0,
                })
                .unwrap();
            assert_eq!(big.binding().range, 0x1_ADC0 * 0x64);
            assert_ne!(big.buffer(), vk::Buffer::null());
            let seeded = bank
                .buffer_of(Handle {
                    image: IMAGE,
                    owner: 0,
                    cell: elf32!("Row180PhG5ReadsGlobal108"),
                    index: 0,
                })
                .unwrap();
            assert!(seeded.seeded() && seeded.binding().range == 0x44);
            // Targets.
            for (va, ret) in [
                (elf32!("Row180PhG5CutsAnchor31"), C24_TARGETS.get()),
                (elf32!("CallKeyedTextureFromDepthWrapper"), C20_WRAPPER.get()),
                (elf32!("Row180PhG5CutsAnchor21"), C20_DIRECT.get()),
            ] {
                let r = row(va, ret);
                let (g, regs) = setup(&r, 0);
                assert_eq!(
                    decide(&mut bank, &g, &mut alloc, IMAGE, va, &regs).unwrap(),
                    NATIVE
                );
            }
            let c29 = row(elf32!("Row180PhG5CutsAnchor22"), C29_FIRST.get());
            let (g, regs) = setup(&c29, 0);
            assert_eq!(
                decide(&mut bank, &g, &mut alloc, IMAGE, c29.va, &regs).unwrap(),
                NATIVE
            );
            let lut = acquire_image_in(&bank, elf32!("Row180PhG5ReadsGlobal248")).unwrap();
            assert_eq!(
                (lut.extent().width, lut.extent().height, lut.format()),
                (128, 1, 0x0a)
            );
            assert_ne!(lut.view(), vk::ImageView::null());
            assert_eq!(lut.pending_upload().unwrap().len(), 1024);
            let d16 = acquire_image_in(&bank, elf32!("Row180PhG5ReadsGlobal220")).unwrap();
            assert_eq!(
                (d16.extent().width, d16.extent().height, d16.format()),
                (640, 360, 0x37)
            );
            assert_ne!(d16.view(), vk::ImageView::null());
            let f32t = acquire_image_in(&bank, elf32!("Row180PhG5ReadsGlobal134")).unwrap();
            assert_eq!(f32t.extent().width, 64);
            // Teardown: views and roots retire; a held lease survives.
            let held = acquire_image_in(&bank, elf32!("Row180PhG5ReadsGlobal220")).unwrap();
            for cell in [
                elf32!("Row180PhG5ReadsGlobal120"),
                elf32!("Row180PhG5ReadsGlobal108"),
                elf32!("Row180PhG5TeardownGlobal274"),
                elf32!("Row180PhG5TeardownGlobal268"),
                elf32!("Row180PhG5TeardownGlobal266"),
                elf32!("Row180PhG5ReadsGlobal220"),
            ] {
                assert!(bank.retire_cell(IMAGE, cell));
            }
            assert!(bank.retire_cell(IMAGE, elf32!("Row180PhG5ReadsGlobal248")));
            assert_ne!(held.view(), vk::ImageView::null());
            drop(held);
            drop(d16);
            drop(f32t);
            drop(lut);
            drop(big);
            drop(seeded);
            bank.clear();
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
    }

    fn acquire_image_in(bank: &Bank, cell: u32) -> Option<Arc<NativeImage>> {
        match bank.map.get(&Handle {
            image: IMAGE,
            owner: 0,
            cell,
            index: 0,
        }) {
            Some(Entry::Live(Res::Image(i))) => Some(i.clone()),
            _ => None,
        }
    }
}
