//! Native compute-item API (t_c2645562): the entry cuts of scheduled compute items build their
//! item here instead of in the renderer context, which is null in world
//! (`docs/design/renderer-context.md`). Stock items (`02499A20` hair key-bank mips, `082043C0`
//! VFX triangle clip, `08542770` / `085425C0` decal readers) and the CN-C scalar writers
//! (`001537B0`, `00855100`) store into `ctx+0x10`, `ctx+0x12198`, the slot tables and
//! `ctx+0x1E6A8` and then call `RecordScheduledItemComputeDispatch 00920B80`; with no context
//! none of that can run, so their cuts call this API and the generic owner
//! (`startup_compute_items`) records the native dispatch from the lane's record.
//!
//! # State
//!
//! * the record (`sv_frame::renderer_context::ComputeItemRecord`, Rust TLS of the calling lane):
//!   selected stage and technique cell, 16 compute user dwords, owned constant payloads;
//! * the lane's S3 `BindTables` compute domain (`sv_prim::bind_tables::context` registry, key
//!   [`tables_key`] = `ContextKey::native(compute_item_key())`): slot binds and the pending CPU
//!   constants (`Bound::PendingCpu` over the record's owned copies).
//!
//! Both are consumed by [`dispatch`] (the dispatch takes the item, records it, then clears the
//! domain) and cleared at native frame rollover (title frame epoch
//! `OutputAdvancePresentedFrameImageOperand5`, the same one the target-state lane uses). Nothing
//! is ever written into title memory.
//!
//! # API (all on the calling thread's lane; `image` = mapped title image)
//!
//! | call | stock counterpart |
//! |------|-------------------|
//! | [`set_stage`]`(image, effect, technique, pass)` | inlined select: `ctx+0x12198 = cell`, `ctx+0x10 = stage` |
//! | [`bind`]`(image, class, id, record)` | slot-table binds (`00929C60` record form, C0/C12/C3) |
//! | [`bind_inline`]`(image, id, ptr, bytes, stride, fmt)` | `00933580` / `00936560` CPU arrays |
//! | [`set_user_dwords`]`(image, offset, &[u32])` | CN-C `001537B0` / `00855100` into `ctx+0x1E6A8` |
//! | [`publish_constants`]`(image, id, bytes)` | CN-A `00090520` (empty = the unpublish arm) |
//! | [`dispatch`]`(image, [gx, gy, gz])` | `00920B80(ctx, gx, gy, gz)` |
//!
//! `00090520` reached with a null context publishes through [`publish_constants`] as well
//! (`startup_transient_constants`), and `00920B80` reached with a null context dispatches the
//! record (`startup_compute_items::dispatch`).

// The entry-cut callers of the API land with t_d4ff687f / t_108104b4.
#![allow(dead_code)]

use anyhow::{Context, Result, ensure};
use sv_frame::renderer_context::{self as lane, ComputeItemRecord, ItemStage, TakenItem};
use sv_prim::bind_tables::entries::{InlineOutcome, bind_inline_cpu};
use sv_prim::bind_tables::{self, BindTables, Bound, ContextKey, Route, SlotClass};

/// Effect object arrays of the inlined technique select (`08542770`: `v8[396..398]`).
const EFFECT_STAGES: usize = 0xC60;
const EFFECT_TECHNIQUES: usize = 0xC68;
const EFFECT_CELLS: usize = 0xC70;
const CELL_BYTES: usize = 24;
const CELL_STAGE_INDEX: usize = 5;

/// Key of this lane's compute-item bind tables.
pub(crate) fn tables_key() -> Result<ContextKey> {
    ContextKey::native(lane::compute_item_key()).context("compute-item lane key")
}

/// Title frame epoch (`FrameCommands::begin`, `native_renderer_targets::with_state`).
pub(crate) fn frame_epoch(image: usize) -> Result<u32> {
    ensure!(image != 0, "compute item without the title image");
    Ok(unsafe {
        ((image + 0x10000 + sv_core::sym!("OutputAdvancePresentedFrameImageOperand5")) as *const u32).read_unaligned()
    })
}

/// Run `work` on the lane's record and bind tables at `epoch` (rollover first).
fn with_item_at<T>(epoch: u32, work: impl FnOnce(&mut ComputeItemRecord, &mut BindTables) -> Result<T>) -> Result<T> {
    let key = tables_key()?;
    lane::with_compute_item(|rec| {
        if rec.roll(epoch) {
            bind_tables::context::retire(key);
        }
        bind_tables::context::with_tables(key, true, |tables| work(rec, tables))
    })
}

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// The stock inlined technique select over the effect object (CPU object, stock layout).
///
/// # Safety
/// `effect` is a live engine effect object with its technique arrays published.
unsafe fn select(effect: usize, technique: u32, pass: u32) -> Result<ItemStage> {
    ensure!(effect != 0, "compute item without an effect object");
    let techniques = unsafe { rd::<usize>(effect + EFFECT_TECHNIQUES) };
    let cells = unsafe { rd::<usize>(effect + EFFECT_CELLS) };
    let stages = unsafe { rd::<usize>(effect + EFFECT_STAGES) };
    ensure!(
        techniques != 0 && cells != 0 && stages != 0,
        "effect {effect:#x}: technique arrays not published (+C60 {stages:#x}, +C68 {techniques:#x}, +C70 {cells:#x})"
    );
    let word = unsafe { rd::<u32>(techniques + 4 * technique as usize) };
    let index = pass.wrapping_add((word >> 15) & 0x1FF) as usize;
    let cell = cells + CELL_BYTES * index;
    let stage = unsafe { rd::<usize>(stages + 8 * usize::from(rd::<u8>(cell + CELL_STAGE_INDEX))) };
    Ok(ItemStage { effect, technique, pass, cell, stage })
}

/// Select the item's program (`ctx+0x12198` / `ctx+0x10` of the stock select).
///
/// # Safety
/// As [`select`].
pub(crate) unsafe fn set_stage(image: usize, effect: usize, technique: u32, pass: u32) -> Result<ItemStage> {
    let selected = unsafe { select(effect, technique, pass)? };
    set_stage_at(frame_epoch(image)?, selected)?;
    Ok(selected)
}

pub(crate) fn set_stage_at(epoch: u32, selected: ItemStage) -> Result<()> {
    with_item_at(epoch, |rec, _| {
        rec.set_stage(selected);
        Ok(())
    })
}

/// Bind an engine view record (identity; resolved natively at dispatch) to semantic `id` of
/// `class`. `record == 0` clears the slot. Returns whether the slot changed.
pub(crate) fn bind(image: usize, class: SlotClass, id: u16, record: usize) -> Result<bool> {
    bind_at(frame_epoch(image)?, class, id, record)
}

pub(crate) fn bind_at(epoch: u32, class: SlotClass, id: u16, record: usize) -> Result<bool> {
    with_item_at(epoch, |_, tables| tables.bind(Route::ComputeOnly, class, id, Bound::record(record)))
}

/// CPU array bind (`00933580(ctx, id, ptr, bytes, stride)`, `00936560` with `fmt`); the bytes are
/// snapshotted at dispatch.
pub(crate) fn bind_inline(image: usize, id: u16, ptr: usize, bytes: u32, stride: u32, fmt: u8) -> Result<InlineOutcome> {
    let epoch = frame_epoch(image)?;
    with_item_at(epoch, |_, tables| bind_inline_cpu(tables, Route::ComputeOnly, id, ptr, bytes, stride, fmt))
}

/// 085425C0 class-3 bind of the item's embedded CPU constants cell: the slot reads `bytes` at
/// `ptr` when the dispatch resolves it (the engine may refill it until then), pending length =
/// `bytes`. Compute domain only.
pub(crate) fn bind_cpu_constants(image: usize, id: u16, ptr: usize, bytes: usize) -> Result<()> {
    ensure!(bytes != 0 && bytes <= lane::ITEM_MAX_CONSTANT_BYTES, "constants cell of {bytes} bytes");
    let epoch = frame_epoch(image)?;
    with_item_at(epoch, |_, tables| {
        for domain in tables.domains_mut(Route::ComputeOnly)? {
            domain.bind_pending_cpu(SlotClass::C3, id, ptr, bytes as u16)?;
        }
        Ok(())
    })
}

/// CN-C scalar args into the compute user dwords.
pub(crate) fn set_user_dwords(image: usize, offset: usize, values: &[u32]) -> Result<()> {
    set_user_dwords_at(frame_epoch(image)?, offset, values)
}

pub(crate) fn set_user_dwords_at(epoch: u32, offset: usize, values: &[u32]) -> Result<()> {
    with_item_at(epoch, |rec, _| rec.set_user_dwords(offset, values))
}

/// CN-A: copy `payload` for class-3 semantic `id` into the record and publish it as the slot's
/// pending CPU constants in the compute domain. An empty payload is the unpublish arm.
pub(crate) fn publish_constants(image: usize, id: u16, payload: &[u8]) -> Result<()> {
    publish_constants_at(frame_epoch(image)?, id, payload)
}

pub(crate) fn publish_constants_at(epoch: u32, id: u16, payload: &[u8]) -> Result<()> {
    let slot = usize::from(id >> 2);
    ensure!(slot < SlotClass::C3.slots(), "constant semantic id {id:#x} is outside the class-3 table");
    with_item_at(epoch, |rec, tables| {
        if payload.is_empty() {
            rec.unpublish_constant(id);
            tables.bind_null(Route::ComputeOnly, SlotClass::C3, id)?;
            return Ok(());
        }
        let (ptr, len) = rec.publish_constant(id, payload)?;
        for domain in tables.domains_mut(Route::ComputeOnly)? {
            domain.bind_pending_cpu(SlotClass::C3, id, ptr, len)?;
        }
        Ok(())
    })
}

/// Dispatch the lane's item: the generic owner records it natively (`NATIVE` = recorded, no work
/// or skipped with a log-once line).
pub(crate) fn dispatch(image: usize, groups: [u32; 3]) -> Result<u32> {
    unsafe { crate::startup_compute_items::dispatch(image, 0, groups) }
}

/// Take the item at `epoch`, run `serve` on it and the lane's bind tables, then clear the domain.
/// The taken constants outlive `serve` (the domain holds their addresses until then).
pub(crate) fn consume_at<T>(epoch: u32, serve: impl FnOnce(&TakenItem, ContextKey) -> T) -> Result<T> {
    let key = tables_key()?;
    let item = lane::with_compute_item(|rec| {
        if rec.roll(epoch) {
            bind_tables::context::retire(key);
        }
        rec.take()
    });
    let out = serve(&item, key);
    bind_tables::context::retire(key);
    drop(item);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_prim::startup_reader_draws::{SlotKey, Table};

    fn entry(key: ContextKey, slot: SlotKey) -> Option<bind_tables::SlotEntry> {
        bind_tables::context::with_existing(key, |t| t.domain(true).and_then(|d| d.entry(slot))).flatten()
    }

    #[test]
    fn select_follows_the_stock_technique_cell() {
        // effect +C60 stages, +C68 technique words, +C70 cells (24 B, stage index at +5).
        let stages = [0usize, 0x1111, 0x2222];
        let techniques = [0u32, 3 << 15];
        let mut cells = vec![0u8; 24 * 8];
        cells[24 * 5 + 5] = 2; // pass 2 + base 3 = cell 5 -> stage index 2
        let mut effect = vec![0u8; 0xC78];
        effect[0xC60..0xC68].copy_from_slice(&(stages.as_ptr() as usize).to_ne_bytes());
        effect[0xC68..0xC70].copy_from_slice(&(techniques.as_ptr() as usize).to_ne_bytes());
        effect[0xC70..0xC78].copy_from_slice(&(cells.as_ptr() as usize).to_ne_bytes());
        let at = effect.as_ptr() as usize;
        let selected = unsafe { select(at, 1, 2) }.unwrap();
        assert_eq!(selected.cell, cells.as_ptr() as usize + 24 * 5);
        assert_eq!(selected.stage, 0x2222);
        assert!(unsafe { select(0, 0, 0) }.is_err());
    }

    #[test]
    fn constants_publish_into_the_compute_domain_and_dispatch_consumes() {
        std::thread::spawn(|| {
            let key = tables_key().unwrap();
            let id: u16 = (7 << 2) | 1;
            publish_constants_at(3, id, &[9u8; 20]).unwrap();
            bind_at(3, SlotClass::C0, 4 << 2, 0x5000).unwrap();
            set_user_dwords_at(3, 0, &[11, 12]).unwrap();
            let f = SlotKey { stage: 0, table: Table::F, slot: 7, dword: 0 };
            let e = entry(key, f).expect("published");
            let (ptr, len, published) = lane::with_compute_item(|rec| rec.constant(id)).unwrap();
            assert_eq!((e.bound.word(), usize::from(e.pending), len, published), (ptr, 32, 32, 20));
            let a = SlotKey { stage: 0, table: Table::A, slot: 4, dword: 0 };
            assert_eq!(entry(key, a).map(|e| e.bound.word()), Some(0x5000));
            // Graphics domain untouched.
            let gfx = bind_tables::context::with_existing(key, |t| t.gfx.entry(f).map(|e| e.bound.word())).flatten();
            assert_eq!(gfx, Some(0));
            let seen = consume_at(3, |item, k| {
                assert_eq!(k, key);
                // During the dispatch the domain still points at the live copy.
                let e = entry(k, f).unwrap();
                let bytes = unsafe { std::slice::from_raw_parts(e.bound.word() as *const u8, 32) };
                (item.user_dword(1), bytes[..20].iter().all(|&b| b == 9) && bytes[20..].iter().all(|&b| b == 0))
            })
            .unwrap();
            assert_eq!(seen, (Some(12), true));
            assert!(bind_tables::context::with_existing(key, |_| ()).is_none(), "domain consumed");
            assert!(lane::with_compute_item(|rec| rec.is_empty()));
            // Unpublish arm.
            publish_constants_at(3, id, &[1; 16]).unwrap();
            publish_constants_at(3, id, &[]).unwrap();
            assert_eq!(entry(key, f).map(|e| (e.bound.word(), e.pending)), Some((0, 0)));
            assert!(publish_constants_at(3, (SlotClass::C3.slots() as u16) << 2, &[1]).is_err());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn rollover_clears_record_and_binds() {
        std::thread::spawn(|| {
            let key = tables_key().unwrap();
            set_stage_at(1, ItemStage { effect: 1, technique: 0, pass: 0, cell: 2, stage: 3 }).unwrap();
            bind_at(1, SlotClass::C12, 2 << 2, 0x6000).unwrap();
            set_user_dwords_at(2, 0, &[1]).unwrap();
            assert_eq!(lane::with_compute_item(|rec| (rec.stage(), rec.epoch())), (None, Some(2)));
            let c = SlotKey { stage: 0, table: Table::C, slot: 2, dword: 0 };
            assert_eq!(entry(key, c).map(|e| e.bound.word()), Some(0));
            // A stale item is dropped by the dispatch's rollover too.
            let stage = consume_at(3, |item, _| item.stage).unwrap();
            assert_eq!(stage, None);
        })
        .join()
        .unwrap();
    }
}
