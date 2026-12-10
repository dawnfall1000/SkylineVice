//! Resource-access bookkeeping on the native thread render state block (design
//! `docs/design/renderer-thread-state.md`, order of work item 4).
//!
//! `RecordResourceAccessBookkeeping(ctx, a2, record, packed range, kind)` (`0023F890`) and its
//! sibling `sub_23CC20(ctx, flag)` (`0023CC20`) are the title's resource-access declarations. Stock
//! reads the command backing (`ctx+0x12130..+0x12158`), allocates tracker cells from it and writes
//! the credit word `ctx+0x12140`. None of that exists on the block; the meaning of the call is the S1
//! declaration `sv_prim::startup_resource_access::declare_engine` on the job's active recording (the
//! same service `native_mainview::services::ArenaDeclare` offers to native passes).
//!
//! | stock | native |
//! |---|---|
//! | `0023F890`: `if [ctx+0x1218C] != 1 return` | same gate (the block sets the byte to 1), then `declare_engine(lane = a2, a2, record, packed, kind)` |
//! | `0023CC20`: for the two roots `[0D6634B0]`, `[0D6634B8]` with `u16(id+18)-1 < u16[0E7BBC50]`: `ctx+0x12124 = 1`, `ApplyRendererBackingOperation(ctx, 0, root, 0xFFFFFFFFFFFF, 0x81, 0)` | `ctx+0x12124 = 1` (the only block store of stock in the engine class), then `declare_engine(0, 0, root, 0xFFFFFFFFFFFF, 0x81)` |
//!
//! `0023F890` returns void and `0023CC20` has no result either. An unknown kind (`decode_access`
//! refuses it) is logged once and ignored; no recording (no job recording open) is logged once and
//! the declaration is dropped. Both are counted.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Result;
use sv_prim::startup_resource_access::{Sink, declare_engine};

use super::title_mem::TitleMemory;
use super::transient_publish::{DECLINED, Handled, RawMemory, is_block, log_once};

/// `ctx+0x1218C`: bookkeeping enable byte (`0023F890`: `if *(a1 + 74124) != 1 return`).
const CTX_BOOKKEEPING_ENABLE: usize = 0x1218C;
/// `ctx+0x12124`: "work recorded" flag set before every declaration (engine class, `fields.tsv`).
const CTX_WORK_FLAG: usize = 0x12124;
/// `PostHazePair3Root` 0D6634B0 / 0D6634B8: the two resources `0023CC20` declares.
const CURRENT_ROOTS: u32 = 0x0D66_34B0;
/// `RendererResourceRegistryCapacity` (u16).
const REGISTRY_CAPACITY: u32 = 0x0E7B_BC50;
/// Resource id field of an engine resource record (`*(u16*)(record + 18)`).
const RECORD_ID: usize = 18;
/// `0023CC20`: whole resource, access word 129.
const WHOLE: u64 = 0xFFFF_FFFF_FFFF;
const KIND_CURRENT: u32 = 129;

static DECLARED: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);

/// Declarations made / dropped (unknown kind, no recording) since start.
pub(crate) fn counts() -> (u64, u64) {
    (DECLARED.load(Ordering::Relaxed), DROPPED.load(Ordering::Relaxed))
}

/// One S1 engine declaration (the arguments of `declare_engine`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Declaration {
    pub lane: u8,
    pub a2: u8,
    pub record: usize,
    pub packed: u64,
    pub kind: u32,
}

/// `0023F890`: the declaration the call stands for, or `None` when stock returns at its first test
/// (`[ctx+0x1218C] != 1`).
pub(crate) fn title_declaration<M: TitleMemory + ?Sized>(
    mem: &M,
    ctx: usize,
    a2: u8,
    record: usize,
    packed: u64,
    kind: u32,
) -> Result<Option<Declaration>> {
    if mem.u8_at(ctx + CTX_BOOKKEEPING_ENABLE)? != 1 {
        return Ok(None);
    }
    Ok(Some(Declaration { lane: a2, a2, record, packed, kind }))
}

/// `0023CC20`: sets the work flag for each valid root (stock store, engine class) and returns the
/// declarations of the roots when bookkeeping is enabled.
pub(crate) fn current_declarations<M: TitleMemory + ?Sized>(mem: &mut M, ctx: usize) -> Result<Vec<Declaration>> {
    let capacity = mem.u16_at(mem.global(REGISTRY_CAPACITY))?;
    let roots = mem.global(CURRENT_ROOTS);
    let mut out = Vec::new();
    for offset in [0usize, 8] {
        let record = mem.u64_at(roots + offset)? as usize;
        if record == 0 {
            continue;
        }
        let id = mem.u16_at(record + RECORD_ID)?;
        if id.wrapping_sub(1) >= capacity {
            continue;
        }
        mem.put_u8(ctx + CTX_WORK_FLAG, 1)?;
        if mem.u8_at(ctx + CTX_BOOKKEEPING_ENABLE)? == 1 {
            out.push(Declaration { lane: 0, a2: 0, record, packed: WHOLE, kind: KIND_CURRENT });
        }
    }
    Ok(out)
}

/// Hands one declaration to the job's active recording.
fn submit(image: usize, declaration: Declaration) {
    let mut run = |rec: &mut sv_prim::startup_reader_chokes::Recording<'_>| -> Result<()> {
        // SAFETY: `record` is the stock resource record the title passed to the declaring function.
        unsafe {
            declare_engine(image, Sink::Record(rec), declaration.lane, declaration.a2, declaration.record, declaration.packed, declaration.kind)
        }?;
        Ok(())
    };
    match sv_prim::startup_reader_chokes::try_with_recording(image, &mut run) {
        Ok(true) => {
            DECLARED.fetch_add(1, Ordering::Relaxed);
        }
        Ok(false) => {
            DROPPED.fetch_add(1, Ordering::Relaxed);
            log_once("resource-access-no-recording", || {
                "resource-access declaration without an open job recording: dropped and counted".into()
            });
        }
        Err(error) => {
            DROPPED.fetch_add(1, Ordering::Relaxed);
            log_once("resource-access-refused", || {
                format!(
                    "resource-access declaration of {:#x} kind {:#x} ignored: {error:#}",
                    declaration.record, declaration.kind
                )
            });
        }
    }
}

/// Entry cut of `RecordResourceAccessBookkeeping` (`0023F890`): `rdi` ctx, `sil` a2, `rdx` record,
/// `rcx` packed range, `r8d` kind, `r9` = title image (thunk). A ctx that is not a state block
/// returns `handled = 0` and the thunk replays the stock body.
///
/// # Safety
/// `record` is null or a readable stock resource record; `image` is the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_state_declare_access(
    ctx: usize,
    a2: u32,
    record: usize,
    packed: u64,
    kind: u32,
    image: usize,
) -> Handled {
    if !is_block(ctx) {
        return DECLINED;
    }
    match title_declaration(&RawMemory(image), ctx, a2 as u8, record, packed, kind) {
        Ok(Some(declaration)) => submit(image, declaration),
        Ok(None) => {}
        Err(error) => log_once("resource-access-read", || format!("resource-access gate unreadable: {error:#}")),
    }
    Handled { value: 0, handled: 1 }
}

/// Entry cut of `sub_23CC20` (`0023CC20`): `rdi` ctx, `rdx` = title image (thunk).
///
/// # Safety
/// `image` is the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_state_declare_current_access(ctx: usize, flag: u32, image: usize) -> Handled {
    let _ = flag;
    if !is_block(ctx) {
        return DECLINED;
    }
    match current_declarations(&mut RawMemory(image), ctx) {
        Ok(declarations) => declarations.into_iter().for_each(|declaration| submit(image, declaration)),
        Err(error) => log_once("resource-access-current-read", || format!("current-resource declarations unreadable: {error:#}")),
    }
    Handled { value: 0, handled: 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x2000_0000;
    const ROOT_A: usize = 0x4000_0000;
    const ROOT_B: usize = 0x4000_1000;

    fn world() -> FakeMemory {
        let mut mem = FakeMemory::default();
        mem.write(mem.global(REGISTRY_CAPACITY), &100u16.to_le_bytes()).unwrap();
        mem.put_u64(mem.global(CURRENT_ROOTS), ROOT_A as u64).unwrap();
        mem.put_u64(mem.global(CURRENT_ROOTS) + 8, ROOT_B as u64).unwrap();
        mem.write(ROOT_A + RECORD_ID, &7u16.to_le_bytes()).unwrap();
        mem.write(ROOT_B + RECORD_ID, &101u16.to_le_bytes()).unwrap();
        mem.put_u8(CTX + CTX_BOOKKEEPING_ENABLE, 1).unwrap();
        mem
    }

    #[test]
    fn title_declaration_passes_the_stock_arguments_through() {
        let mem = world();
        let d = title_declaration(&mem, CTX, 1, 0xABC0, 0x1234, 0x83).unwrap().unwrap();
        assert_eq!(d, Declaration { lane: 1, a2: 1, record: 0xABC0, packed: 0x1234, kind: 0x83 });
    }

    #[test]
    fn title_declaration_stops_where_stock_returns() {
        let mut mem = world();
        mem.put_u8(CTX + CTX_BOOKKEEPING_ENABLE, 0).unwrap();
        assert_eq!(title_declaration(&mem, CTX, 0, 0xABC0, 0, 0x83).unwrap(), None);
    }

    #[test]
    fn current_declarations_follow_the_registry_range_and_set_the_work_flag() {
        let mut mem = world();
        let out = current_declarations(&mut mem, CTX).unwrap();
        assert_eq!(out, vec![Declaration { lane: 0, a2: 0, record: ROOT_A, packed: WHOLE, kind: 129 }]);
        assert_eq!(mem.u8_at(CTX + CTX_WORK_FLAG).unwrap(), 1);
        // Id 0 and ids above the capacity are skipped without touching the flag.
        let mut mem = world();
        mem.write(ROOT_A + RECORD_ID, &0u16.to_le_bytes()).unwrap();
        mem.write(ROOT_B + RECORD_ID, &101u16.to_le_bytes()).unwrap();
        assert!(current_declarations(&mut mem, CTX).unwrap().is_empty());
        assert_eq!(mem.u8_at(CTX + CTX_WORK_FLAG).unwrap(), 0);
    }

    #[test]
    fn current_declarations_without_the_enable_byte_only_set_the_flag() {
        let mut mem = world();
        mem.put_u8(CTX + CTX_BOOKKEEPING_ENABLE, 0).unwrap();
        assert!(current_declarations(&mut mem, CTX).unwrap().is_empty());
        assert_eq!(mem.u8_at(CTX + CTX_WORK_FLAG).unwrap(), 1);
    }

    #[test]
    fn last_one_based_resource_id_is_inside_capacity() {
        let mut mem = world();
        mem.write(ROOT_A + RECORD_ID, &0u16.to_le_bytes()).unwrap();
        mem.write(ROOT_B + RECORD_ID, &100u16.to_le_bytes()).unwrap();
        assert_eq!(current_declarations(&mut mem, CTX).unwrap(),
            vec![Declaration { lane: 0, a2: 0, record: ROOT_B, packed: WHOLE, kind: KIND_CURRENT }]);
    }

    #[test]
    fn non_block_context_is_declined() {
        // SAFETY: the exports return before touching the arguments.
        unsafe {
            assert_eq!(skylinevice_render_state_declare_access(0, 0, 0, 0, 0x83, 0x1000), DECLINED);
            assert_eq!(skylinevice_render_state_declare_access(0x1234_5000, 0, 0, 0, 0x83, 0x1000), DECLINED);
            assert_eq!(skylinevice_render_state_declare_current_access(0x1234_5000, 1, 0x1000), DECLINED);
        }
    }
}
