//! Native owner of `BindRenderConfigurationToContext` (ELF `0197A7F0`), the
//! shared choke where an interned render configuration becomes the renderer
//! context's current pass state. ELF VAs; PE RVA = VA + `0x10000`. Static
//! evidence only (Capstone disassembly of the retail ELF, see
//! `target/handoff-r25-c2.md`); no title edge of the native arm is observed yet.
//!
//! # Stock contract (SysV: `rdi` +C68 technique words, `rsi` +C70 pass rows,
//! `rdx` ctx, `rcx` configuration record, `r8b` selector, `r9d` variation)
//!
//! | ELF | Effect |
//! |---|---|
//! | `0197A7F6..803` | `ctx+121E0` = record (skip when unchanged) |
//! | `0197A80A`, `0197AB2B` | record == `ctx+12250` -> `dword ctx+123B1 &= F37F46FF` |
//! | `0197A834` | otherwise `ctx+123B0 \|= 0x8_0000_0000` |
//! | `0197A83B..` | pair = `[record+8]` (the key's `+C78` entry); when it differs from `ctx+121D8` the per-stage dirty mask is derived from `[pair+30+8s]`/`[pair+50+s]` (old null -> `0x70_0001_F0FF`) and `ctx+121D8` = pair |
//! | `0197A84F`, `0197AA9D`, `0197AB5C` | primitive byte `[record+1E]` -> `ctx+1222D`, dirty `0x40000` set unless equal to `ctx+1229D` |
//! | `0197A871..88B` | `ctx+125D8` = `rows + 24 * (bextr(words[sel], 15, 9) + variation)` |
//! | `0197AAE5..B20` | row `+0A` bit 3: stencil reference `row[9]` -> `ctx+12218` (dirty `0x2000000` unless equal to `ctx+12288`), previous value -> `ctx+125E8` |
//!
//! The only console half is the pair walk at `0197A8AD..9C3` / `0197A8E7..A7C`:
//! it dereferences the linked AGC pair's stage objects. Native records
//! (`startup_row180_intern_alt`, `startup_row180_passtables`) carry a native
//! pass identity in key `+0` (`PassHandle` / `PassReadiness`), which has no such
//! objects. Every other write is engine CPU state and is reproduced here exactly.
//!
//! # Native arm
//!
//! Taken when the record is a native configuration, or when `ctx+121D8`
//! already holds a native pass (a stock record replacing it would walk the
//! native identity). The stage comparison is replaced by identity: two native
//! passes with the same stage combination are "same"; any other change marks
//! all four stage groups dirty (`0x1F0FF`, a superset of what stock could set,
//! so the next stock flush re-emits at least what it would have). Old pass
//! null keeps the stock `0x70_0001_F0FF`. `ctx+121D8` then holds the native
//! pass identity, exactly what `011DE090` publishes for the same pass, so the
//! reader-draw owner locates it through `+C78` like every other native bind.
//!
//! Status protocol: 0 stock (replay the prologue), 1 native (the thunk returns
//! to the caller; the stock function returns nothing), 2 focused stop.
#![allow(dead_code)]

use crate::startup_output::startup_row180_intern_alt as intern_alt;
use crate::startup_output::startup_row180_passtables as passtables;
use anyhow::{Result, ensure};

pub(crate) const STOCK: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;

pub(crate) const SITE: u32 = 0x0197_A7F0;

const CTX_PASS: usize = 0x121D8;
const CTX_RECORD: usize = 0x121E0;
const CTX_STENCIL: usize = 0x12218;
const CTX_PRIMITIVE: usize = 0x1222D;
const CTX_CLEARED_RECORD: usize = 0x12250;
const CTX_STENCIL_DEFAULT: usize = 0x12288;
const CTX_PRIMITIVE_DEFAULT: usize = 0x1229D;
const CTX_DIRTY: usize = 0x123B0;
const CTX_ROW: usize = 0x125D8;
const CTX_STENCIL_SAVED: usize = 0x125E8;

const RECORD_PAIR: usize = 0x08;
const RECORD_PRIMITIVE: usize = 0x1E;
const ROW_BYTES: usize = 24;
const ROW_STENCIL: usize = 9;
const ROW_FLAGS: usize = 0x0A;

const DIRTY_RECORD: u64 = 0x8_0000_0000;
const DIRTY_NO_PREVIOUS: u64 = 0x70_0001_F0FF;
const DIRTY_STAGE: [u64; 4] = [0x1011, 0x2022, 0x4044, 0x8088];
const DIRTY_PAIR: u64 = 0x10000;
const DIRTY_PRIMITIVE: u64 = 0x40000;
const DIRTY_STENCIL: u64 = 0x200_0000;
const CLEARED_MASK: u32 = 0xF37F_46FF;

// The saved-register block of the `_SAVE` thunk prologue (`[rsp+0x200]`).
const SPILL_R9: usize = 0x10;
const SPILL_R8: usize = 0x18;
const SPILL_RDI: usize = 0x20;
const SPILL_RSI: usize = 0x28;
const SPILL_RDX: usize = 0x30;
const SPILL_RCX: usize = 0x38;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn wr<T: Copy>(p: usize, v: T) {
    unsafe { (p as *mut T).write_unaligned(v) }
}

/// Native configuration record of either native interner.
pub(crate) fn is_native_record(image: usize, record: usize) -> bool {
    record != 0
        && (intern_alt::configuration_inputs(image, record).is_some()
            || passtables::owned_configuration_inputs(image, record).is_some())
}

/// Native pass identity (key `+0` of a native record, or what `011DE090` reads
/// from a native `+C78`). `Some(0)` = native but without a comparable stage
/// combination (never equal to anything).
pub(crate) fn native_pass_key(image: usize, pass: usize) -> Option<u64> {
    if pass == 0 {
        return None;
    }
    intern_alt::native_pass_key(image, pass).or_else(|| passtables::native_pass_key(image, pass))
}

/// Shared probe for the state-flush gate (`startup_state_flush`): whether the
/// pass at `ctx+121D8` is a native identity the stock bind builder must not walk.
pub(crate) fn pass_is_native(image: usize, pass: usize) -> bool {
    native_pass_key(image, pass).is_some()
}

/// Inputs of one bind, as the stock prologue receives them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BindArgs {
    pub words: usize,
    pub rows: usize,
    pub ctx: usize,
    pub record: usize,
    pub selector: u8,
    pub variation: u32,
}

impl BindArgs {
    unsafe fn from_spill(spill: usize) -> Self {
        unsafe {
            Self {
                words: rd(spill + SPILL_RDI),
                rows: rd(spill + SPILL_RSI),
                ctx: rd(spill + SPILL_RDX),
                record: rd(spill + SPILL_RCX),
                selector: rd::<u64>(spill + SPILL_R8) as u8,
                variation: rd::<u64>(spill + SPILL_R9) as u32,
            }
        }
    }
}

/// Stock stage-group comparison (`0197A8AD..9CA`) for two stock pairs.
unsafe fn stock_pair_delta(old: usize, new: usize) -> u64 {
    let mut dirty = 0;
    for (stage, bit) in DIRTY_STAGE.into_iter().enumerate() {
        let a: usize = unsafe { rd(old + 0x30 + 8 * stage) };
        let b: usize = unsafe { rd(new + 0x30 + 8 * stage) };
        let same = a != 0
            && b != 0
            && unsafe { rd::<u64>(a) == rd::<u64>(b) }
            && unsafe { rd::<u8>(new + 0x50 + stage) == rd::<u8>(old + 0x50 + stage) };
        if !same {
            dirty |= bit;
        }
    }
    dirty | DIRTY_PAIR
}

/// Dirty mask for replacing `old` by `new` at `ctx+121D8` (old != new).
fn pair_delta(image: usize, old: usize, new: usize, stock: &dyn Fn(usize, usize) -> u64) -> u64 {
    if old == 0 {
        return DIRTY_NO_PREVIOUS;
    }
    match (native_pass_key(image, old), native_pass_key(image, new)) {
        (None, None) => stock(old, new),
        (Some(a), Some(b)) if a != 0 && a == b => DIRTY_PAIR,
        _ => DIRTY_STAGE.iter().fold(DIRTY_PAIR, |m, b| m | b),
    }
}

/// The whole stock bind on a context whose pass state involves a native
/// identity. `stock` derives the stage delta of two stock pairs.
pub(crate) unsafe fn bind_native(
    image: usize,
    a: BindArgs,
    stock: &dyn Fn(usize, usize) -> u64,
) -> Result<()> {
    let ctx = a.ctx;
    let record = a.record;
    ensure!(ctx != 0 && record != 0, "null context or configuration record");
    ensure!(a.words != 0 && a.rows != 0, "configuration bind without technique words/pass rows");
    unsafe {
        let dirty = |or: u64| wr(ctx + CTX_DIRTY, rd::<u64>(ctx + CTX_DIRTY) | or);
        if record != rd::<usize>(ctx + CTX_RECORD) {
            wr(ctx + CTX_RECORD, record);
            if record == rd::<usize>(ctx + CTX_CLEARED_RECORD) {
                let at = ctx + CTX_DIRTY + 1;
                wr(at, rd::<u32>(at) & CLEARED_MASK);
            } else {
                dirty(DIRTY_RECORD);
            }
        }
        let pair: usize = rd(record + RECORD_PAIR);
        let old: usize = rd(ctx + CTX_PASS);
        if old != pair {
            let delta = pair_delta(image, old, pair, stock);
            wr(ctx + CTX_PASS, pair);
            dirty(delta);
        }
        let primitive: u8 = rd(record + RECORD_PRIMITIVE);
        if primitive != rd::<u8>(ctx + CTX_PRIMITIVE) {
            wr(ctx + CTX_PRIMITIVE, primitive);
            let mask = rd::<u64>(ctx + CTX_DIRTY);
            wr(
                ctx + CTX_DIRTY,
                if primitive == rd::<u8>(ctx + CTX_PRIMITIVE_DEFAULT) {
                    mask & !DIRTY_PRIMITIVE
                } else {
                    mask | DIRTY_PRIMITIVE
                },
            );
        }
        let word: u32 = rd(a.words + 4 * usize::from(a.selector));
        let index = ((word >> 15) & 0x1FF).wrapping_add(a.variation) as usize;
        let row = a.rows + ROW_BYTES * index;
        wr(ctx + CTX_ROW, row);
        if rd::<u8>(row + ROW_FLAGS) & 8 != 0 {
            let stencil = u32::from(rd::<u8>(row + ROW_STENCIL));
            let previous: u32 = rd(ctx + CTX_STENCIL);
            if previous != stencil {
                wr(ctx + CTX_STENCIL, stencil);
                let differs = u64::from(rd::<u32>(ctx + CTX_STENCIL_DEFAULT) != stencil);
                wr(ctx + CTX_DIRTY, (rd::<u64>(ctx + CTX_DIRTY) & !DIRTY_STENCIL) | (differs << 25));
            }
            wr(ctx + CTX_STENCIL_SAVED, previous);
        }
    }
    Ok(())
}

/// Classify and, for a native record or a native current pass, bind natively.
pub(crate) unsafe fn bind_entry(image: usize, a: BindArgs) -> Result<u32> {
    if a.ctx == 0 || a.record == 0 {
        return Ok(STOCK); // stock faults on null exactly as before
    }
    let native_record = is_native_record(image, a.record);
    let current = unsafe { rd::<usize>(a.ctx + CTX_PASS) };
    if !native_record && !pass_is_native(image, current) {
        return Ok(STOCK);
    }
    crate::startup_state_flush::register_native_pass_probe(pass_is_native);
    unsafe { bind_native(image, a, &|old, new| stock_pair_delta(old, new))? };
    Ok(NATIVE)
}

/// Thunk ABI at `0197A7F0`: `(image, spill)`; `spill` is the `_SAVE` block.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_config_bind(image: usize, spill: usize) -> u32 {
    let run = std::panic::AssertUnwindSafe(|| -> Result<u32> {
        ensure!(spill != 0, "missing saved-register block");
        let args = unsafe { BindArgs::from_spill(spill) };
        unsafe { bind_entry(image, args) }
    });
    match std::panic::catch_unwind(run) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice render-configuration bind 0197A7F0 stop: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice render-configuration bind 0197A7F0 panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTX_LEN: usize = 0x12600;

    fn ctx() -> Vec<u8> {
        vec![0u8; CTX_LEN]
    }
    fn put<T: Copy>(buf: &mut [u8], at: usize, v: T) {
        unsafe { wr(buf.as_mut_ptr().addr() + at, v) }
    }
    fn get<T: Copy>(buf: &[u8], at: usize) -> T {
        unsafe { rd(buf.as_ptr().addr() + at) }
    }

    /// Stock-shaped record: `+8` pair, `+1E` primitive.
    fn record(pair: usize, primitive: u8) -> Box<[u8; 0x30]> {
        let mut r = Box::new([0u8; 0x30]);
        r[8..16].copy_from_slice(&pair.to_le_bytes());
        r[0x1E] = primitive;
        r
    }

    fn args(c: &mut [u8], words: &[u32], rows: &[u8], record: &[u8; 0x30], sel: u8, var: u32) -> BindArgs {
        BindArgs {
            words: words.as_ptr().addr(),
            rows: rows.as_ptr().addr(),
            ctx: c.as_mut_ptr().addr(),
            record: record.as_ptr().addr(),
            selector: sel,
            variation: var,
        }
    }

    #[test]
    fn writes_match_the_stock_bind_for_a_first_bind() {
        let mut c = ctx();
        put(&mut c, CTX_DIRTY, 0u64);
        put(&mut c, CTX_PRIMITIVE_DEFAULT, 0x13u8);
        let words = [(1u32 << 15) | (3 << 24), (5u32 << 15) | (4 << 24)];
        let mut rows = vec![0u8; 24 * 12];
        rows[24 * 7 + ROW_FLAGS] = 8;
        rows[24 * 7 + ROW_STENCIL] = 0x42;
        let r = record(0x7777_0000, 0x11);
        let a = args(&mut c, &words, &rows, &r, 1, 2);
        // No previous pass: stock 0x700001F0FF; record change 0x800000000;
        // primitive 0x11 != default 0x13 -> 0x40000; stencil 0x42 != default 0 -> 0x2000000.
        unsafe { bind_native(0, a, &|_, _| panic!("no stock pair walk")) }.unwrap();
        assert_eq!(get::<usize>(&c, CTX_RECORD), r.as_ptr().addr());
        assert_eq!(get::<usize>(&c, CTX_PASS), 0x7777_0000);
        assert_eq!(get::<u8>(&c, CTX_PRIMITIVE), 0x11);
        assert_eq!(get::<usize>(&c, CTX_ROW), rows.as_ptr().addr() + 24 * 7);
        assert_eq!(get::<u32>(&c, CTX_STENCIL), 0x42);
        assert_eq!(get::<u32>(&c, CTX_STENCIL_SAVED), 0);
        assert_eq!(
            get::<u64>(&c, CTX_DIRTY),
            DIRTY_NO_PREVIOUS | DIRTY_RECORD | DIRTY_PRIMITIVE | DIRTY_STENCIL
        );
    }

    #[test]
    fn rebinding_the_same_record_and_pass_only_reselects_the_row() {
        let mut c = ctx();
        let words = [0u32];
        let rows = vec![0u8; 24 * 4];
        let r = record(0x1234, 0x05);
        put(&mut c, CTX_RECORD, r.as_ptr().addr());
        put(&mut c, CTX_PASS, 0x1234usize);
        put(&mut c, CTX_PRIMITIVE, 0x05u8);
        let a = args(&mut c, &words, &rows, &r, 0, 3);
        unsafe { bind_native(0, a, &|_, _| panic!("same pass")) }.unwrap();
        assert_eq!(get::<u64>(&c, CTX_DIRTY), 0);
        assert_eq!(get::<usize>(&c, CTX_ROW), rows.as_ptr().addr() + 24 * 3);
    }

    #[test]
    fn cleared_record_masks_instead_of_marking_and_stock_pairs_use_the_stock_walk() {
        let mut c = ctx();
        let words = [0u32];
        let rows = vec![0u8; 24];
        let r = record(0x2000, 0);
        put(&mut c, CTX_CLEARED_RECORD, r.as_ptr().addr());
        put(&mut c, CTX_DIRTY, u64::MAX);
        put(&mut c, CTX_PASS, 0x1000usize);
        let a = args(&mut c, &words, &rows, &r, 0, 0);
        let mut seen = Vec::new();
        let walk = |o: usize, n: usize| {
            assert_eq!((o, n), (0x1000, 0x2000));
            0x2022 | DIRTY_PAIR
        };
        unsafe { bind_native(0, a, &walk) }.unwrap();
        seen.push(get::<u64>(&c, CTX_DIRTY));
        let cleared = (u64::MAX & !((!u64::from(CLEARED_MASK) & 0xFFFF_FFFF) << 8)) | 0x2022 | DIRTY_PAIR;
        assert_eq!(seen[0], cleared);
        assert_eq!(get::<usize>(&c, CTX_PASS), 0x2000);
    }

    #[test]
    fn stencil_equal_to_default_clears_the_bit_and_saves_the_previous_value() {
        let mut c = ctx();
        let words = [0u32];
        let mut rows = vec![0u8; 24];
        rows[ROW_FLAGS] = 8;
        rows[ROW_STENCIL] = 7;
        let r = record(0x1234, 0);
        put(&mut c, CTX_RECORD, r.as_ptr().addr());
        put(&mut c, CTX_PASS, 0x1234usize);
        put(&mut c, CTX_STENCIL, 3u32);
        put(&mut c, CTX_STENCIL_DEFAULT, 7u32);
        put(&mut c, CTX_DIRTY, DIRTY_STENCIL);
        let a = args(&mut c, &words, &rows, &r, 0, 0);
        unsafe { bind_native(0, a, &|_, _| unreachable!()) }.unwrap();
        assert_eq!(get::<u32>(&c, CTX_STENCIL), 7);
        assert_eq!(get::<u32>(&c, CTX_STENCIL_SAVED), 3);
        assert_eq!(get::<u64>(&c, CTX_DIRTY), 0);
    }

    #[test]
    fn unowned_records_and_passes_replay_stock() {
        let mut c = ctx();
        let words = [0u32];
        let rows = vec![0u8; 24];
        let r = record(0x5555, 0);
        put(&mut c, CTX_PASS, 0x6666usize);
        let a = args(&mut c, &words, &rows, &r, 0, 0);
        assert_eq!(unsafe { bind_entry(0x4000_0000, a) }.unwrap(), STOCK);
        assert_eq!(get::<usize>(&c, CTX_PASS), 0x6666, "stock replay leaves the context untouched");
        let mut z = a;
        z.record = 0;
        assert_eq!(unsafe { bind_entry(0x4000_0000, z) }.unwrap(), STOCK);
    }

    #[test]
    fn delta_policy() {
        // Unknown identities are stock pairs: stock walk; old null: stock constant.
        assert_eq!(pair_delta(1, 0, 0x10, &|_, _| unreachable!()), DIRTY_NO_PREVIOUS);
        assert_eq!(pair_delta(1, 0x20, 0x10, &|_, _| 0x1011 | DIRTY_PAIR), 0x1011 | DIRTY_PAIR);
    }
}
