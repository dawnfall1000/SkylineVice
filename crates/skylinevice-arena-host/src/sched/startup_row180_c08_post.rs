//! Row-180 C08 post builder: the sampled alias of the `0x20000 x 4` structured root.
//!
//! Evidence: target/handoff-survey-stop-r10-1b.md. ELF `040152E0 -> 04015320` builds the root with
//! `014C9990(0x20000, 4, 1, 8, 0; 0xFF, 0x2A, [0B3F3DC0])` (CPU object + CPU backing, embedded flag-8
//! view bound by the prim_misc cut `014C9BB4`) and then `014CCAA0(root, {0, UINT_MAX, 0}, [0B3F3DC8])`.
//! `014CCAA0` allocates a 0x20-byte auxiliary (vtable `0A398DE0`, `+8` root, `+0x10` 0x14) and calls
//! `014CA270(aux, root, range)` at `014CCBB9` (return word `014CCBBE`): the validation plus a pop of the
//! legacy AGC descriptor pool `0E3BEC80`, which the PC runtime never initialises (INT 41 `014CA5DB`,
//! observed in r10 on row 180, tid 0x39dc).
//!
//! Where the cut is: exactly the console half of that call. The engine inputs (root object, range,
//! kind, count, stride, CPU backing) are all still present and are the same ones prim_misc already
//! consumes for the embedded view, so this module only qualifies the owner and delegates the bind to
//! `startup_prim_misc` (second alias of the same native root, `aux+0x18` stays null, retired by the
//! shared destructor cut `002F272C` before the root). `014CCAA0` has other callers (G5/typed-grid,
//! raw views); they reach their own claims before the body or carry another return word, and replay
//! the stock call here.
//!
//! Admission (all must hold, else the stock `014CA270` call is replayed with its original failure path):
//! * enclosing return word `[rbp+8]` is `040153C1` (the `014CCAA0` call of `04015320`);
//! * `[0B3F3DC0]` equals the root object (stored by `040153AB` before the call) and `[0B3F3DC8]` is null
//!   (`040152E0` destroys and clears the previous view first, and passes it as the prior alias);
//! * range is `{first 0, count 0xFFFFFFFF or the clamped 0x20000, selector 0}`;
//! * the root is the `0x20000 x 4` typed-R32_UINT object with a CPU backing, and its embedded alias
//!   `[root+0x28]` is already a native prim_misc alias (otherwise the root is a stock-owned object).
//! Status: 0 stock replay, 1 native (AL = 1 to the stock `test al, al`), 2 focused trap (native bind
//! failed after admission; prim_misc has already reported why).

use crate::startup_prim_misc::{
    STOCK, STOP, skylinevice_prim_misc_bind_view, skylinevice_prim_misc_is_native,
};

/// The universal native owner of the `014CCAA0` sampled alias (`startup_grid_sampled::bind`, registered
/// once at startup). Asked after the C08 arm below declines; `STOCK` falls through to the stock call.
/// `ret` is the caller's ELF return word, for the owner's stock-only log (never for admission).
pub(crate) type ExtraClaim =
    unsafe fn(image: usize, aux: usize, obj: usize, range: *const u32, ret: u32) -> u32;
static EXTRA_CLAIM: std::sync::OnceLock<ExtraClaim> = std::sync::OnceLock::new();

pub(crate) fn register_extra_claim(claim: ExtraClaim) {
    let _ = EXTRA_CLAIM.set(claim);
}

const PE_SHIFT: usize = 0x10000;
static ROOT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180C08PostRootCell"));
fn alias_cell() -> usize {
    sv_core::sym!("Row180C08PostAliasCell_0B3F3DC8")
}
/// Return word of the `014CCAA0` call in `04015320` (`call 014CCAA0` at `040153BC`).
fn caller_return() -> usize {
    sv_core::sym!("Row180C08PostAnchorsAnchor11")
}
const COUNT: u32 = 0x2_0000;
const STRIDE: u32 = 4;
const KIND_R32_UINT: u32 = 0x2A;

/// Why a call is not ours (diagnostic text, stock replays).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Ours,
    Foreign(&'static str),
}

/// # Safety
/// `image` is the title image, `rbp` the live `014CCAA0` frame, `obj`/`range` readable.
unsafe fn qualify(image: usize, rbp: usize, obj: usize, range: *const u32) -> Verdict {
    // SAFETY: caller contract; cells are inside the mapped image.
    unsafe {
        if ((rbp + 8) as *const usize).read() != image + PE_SHIFT + caller_return() {
            return Verdict::Foreign("return chain");
        }
        let cell = |va: usize| ((image + PE_SHIFT + va) as *const usize).read();
        if obj == 0 || cell((*ROOT_CELL)) != obj {
            return Verdict::Foreign("root cell");
        }
        if cell(alias_cell()) != 0 {
            return Verdict::Foreign("alias cell not cold");
        }
        // 014CCAA0 clamps the caller's UINT_MAX count to the buffer (`mov [rbx+4], eax`, 014CCB9E) before the call.
        if range.is_null()
            || range.addr() & 3 != 0
            || ![[0, u32::MAX, 0], [0, COUNT, 0]].contains(&[
                range.read(),
                range.add(1).read(),
                range.add(2).read(),
            ])
        {
            return Verdict::Foreign("range recipe");
        }
        let o = obj as *const u8;
        if o.add(8).cast::<u32>().read() != COUNT
            || u32::from(o.add(0xC).cast::<u16>().read() & 0xFFF) != STRIDE
            || (o.add(0x10).cast::<u32>().read() >> 7) & 0x3F != KIND_R32_UINT
            || o.add(0x18).cast::<usize>().read() == 0
        {
            return Verdict::Foreign("object shape");
        }
        let embedded = o.add(0x28).cast::<usize>().read();
        if embedded == 0
            || skylinevice_prim_misc_is_native(image as *const u8, embedded as *const u8) != 1
        {
            return Verdict::Foreign("root not native");
        }
    }
    Verdict::Ours
}

/// Cut at ELF `014CCBB9` (`call 014CA270`; RDI = aux, RSI = root object, RDX = range, RBP = frame).
///
/// # Safety
/// Stock registers at the checked cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c08_post_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
    rbp: usize,
) -> u32 {
    if image.is_null() {
        return STOP;
    }
    // Existing C08 arm first (phase 1 keeps existing arms' precedence; phase-2 debt: its admission is
    // the caller return word `040153C1`). Its root is a prim_misc root, which the universal owner
    // below would also resolve, so the arm must answer first.
    // SAFETY: caller contract.
    match unsafe { qualify(image.addr(), rbp, obj.addr(), range) } {
        // SAFETY: same registers, same cut.
        Verdict::Ours => return unsafe { skylinevice_prim_misc_bind_view(image, aux, obj, range) },
        Verdict::Foreign(why) => {
            if why != "return chain" {
                eprintln!("SkylineVice C08 post view: not the C08 arm ({why}), shared owner");
            }
        }
    }
    // r205: the shared `014CCAA0` owner (`startup_grid_sampled`) serves every caller by its arguments:
    // any root that resolves in a native root registry; other roots replay stock (logged once).
    if let Some(claim) = EXTRA_CLAIM.get() {
        // SAFETY: `rbp` is the live `014CCAA0` frame (push rbp; mov rbp, rsp), so [rbp+8] is its return.
        let ret = unsafe { ((rbp + 8) as *const usize).read() }
            .checked_sub(image.addr() + PE_SHIFT)
            .and_then(|r| u32::try_from(r).ok())
            .unwrap_or(0);
        // SAFETY: caller contract (same registers, same cut).
        return unsafe { claim(image.addr(), aux.addr(), obj.addr(), range, ret) };
    }
    STOCK
}
