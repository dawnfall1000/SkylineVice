//! Ordered queue observation for 00513576 -> 00511EA0 -> 005126D0 (ELF VAs).
//!
//! r320 (refusal audit G1, R63-R67): the stock CPU iterator, slot retirement,
//! pool cleanup and every draw of the EndDisplay flush run stock. The flush's
//! `005128DD -> 01A1FFA0` call is no longer routed: each nonempty draw enters
//! `01A1FFA0` and its native cuts (bind primitive `01A22D20` op 15, submit op 5
//! at `01A21269`, guards B/C), as the `00513490` viewport flush does. The ring
//! shape (cursor order, pending count), the queued objects' prepare/draw
//! methods, `[HAL+FD0]` and the batch watermark are described once here; none
//! of them refuses (AGENTS.md "Let the game's code run": these are CPU paths).

use super::{PE, read};

static SKIP_PREPARE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("ReturnRetailOrderedUiRingSentinelMethod") + PE
    });
static ORDINARY_PREPARE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfEndFlushOrdinaryPrepare") + PE);
static ORDINARY_DRAW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfEndFlushOrdinaryDraw") + PE);

fn observe(what: &'static str, key: u64, text: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(what, key, || format!("{}; stock continues", text()));
}

fn distance(first: u32, last: u32, capacity: u32) -> u32 {
    if first <= last {
        last - first
    } else {
        capacity - first + last
    }
}

/// Describe the end flush interval ring+14 .. ring+10 of `hal` before the
/// stock `00511EA0` runs it. Pointers come from the synchronous stock HAL and
/// ring; null storage stops the description, never the title.
pub(super) unsafe fn observe_end_flush(image: usize, hal: usize) {
    let ring: usize = unsafe { read(hal + 0xff0) };
    if ring == 0 {
        observe("Scaleform end flush without an ordered ring", hal as u64, || {
            format!("HAL {hal:#x} +FF0 is null at the end flush")
        });
        return;
    }
    // r125: the cache-unlock callbacks (005129DD/00512ACF) are stock CPU code.
    let locked = unsafe { read::<u32>(hal + 0xfe8) };
    if locked != 0 {
        observe("Scaleform end flush cache unlock mask", u64::from(locked), || {
            format!("HAL {hal:#x} +FE8 = {locked:#x} at the end flush; the stock unlock runs")
        });
    }
    let prepared: u32 = unsafe { read(hal + 0x1010) };
    let write: u32 = unsafe { read(ring + 0x10) };
    let draw: u32 = unsafe { read(ring + 0x14) };
    if prepared == write && draw == write {
        return; // empty interval, including unallocated backing
    }
    let capacity: u32 = unsafe { read(ring) };
    let slots: usize = unsafe { read(ring + 8) };
    if slots == 0 || draw >= capacity || prepared >= capacity || write >= capacity {
        observe("Scaleform end flush ring cursors", ring as u64, || {
            format!("ring {ring:#x}: slots {slots:#x}, capacity {capacity}, draw {draw}, prepared {prepared}, write {write}")
        });
        return; // the slots below cannot be addressed; stock still runs
    }
    let pending = distance(draw, write, capacity);
    let ready = distance(draw, prepared, capacity);
    if ready > pending {
        observe("Scaleform end flush prepare cursor beyond write", ring as u64, || {
            format!("ring {ring:#x}: ready {ready} > pending {pending}")
        });
    }
    observe("Scaleform end flush pending count", u64::from(pending), || {
        format!("ring {ring:#x}: {pending} pending, {ready} prepared (capacity {capacity})")
    });
    let object = |cursor: u32| -> Option<(usize, usize)> {
        let object: usize = unsafe { read(slots + cursor as usize * 16) };
        if object < 0x10 {
            return None;
        }
        let vt: usize = unsafe { read(object) };
        (vt != 0).then_some((object, vt))
    };
    let at = |first: u32, rank: u32| ((u64::from(first) + u64::from(rank)) % u64::from(capacity)) as u32;
    // 0051271F reads HAL+1008 for the prepare interval, 00512827 HAL+FF0.
    if ready < pending {
        let prep_ring: usize = unsafe { read(hal + 0x1008) };
        if prep_ring != ring {
            observe("Scaleform end flush prepare storage", prep_ring as u64, || {
                format!("HAL {hal:#x}: prepare ring +1008 {prep_ring:#x}, draw ring +FF0 {ring:#x}")
            });
        }
        for i in 0..pending - ready {
            let cursor = at(prepared, i);
            let Some((_, vt)) = object(cursor) else { continue };
            let prepare: usize = unsafe { read(vt + 0x10) };
            if prepare != image + *SKIP_PREPARE && prepare != image + *ORDINARY_PREPARE {
                let method = prepare.wrapping_sub(image + PE);
                observe("Scaleform end flush prepare method", method as u64, || {
                    format!("ring {ring:#x} index {cursor}: prepare {method:#010x} (005153A0 retry path)")
                });
            }
        }
    }
    for i in 0..pending {
        let cursor = at(draw, i);
        let Some((object, vt)) = object(cursor) else {
            observe("Scaleform end flush empty slot", u64::from(cursor), || {
                format!("ring {ring:#x} index {cursor} has no object")
            });
            continue;
        };
        let method: usize = unsafe { read(vt + 0x18) };
        if method != image + *ORDINARY_DRAW {
            let m = method.wrapping_sub(image + PE);
            observe("Scaleform end flush draw method", m as u64, || {
                format!("ring {ring:#x} index {cursor}: draw {m:#010x} (00512878/0051292A/005129B4)")
            });
        }
        if unsafe { read::<u32>(object + 0x40) } < unsafe { read::<u32>(object + 0x30) } {
            observe("Scaleform end flush watermark repair", object as u64, || {
                format!("ring {ring:#x} index {cursor}: object {object:#x} takes 00512A1C")
            });
        }
    }
    let draw_hal: usize = unsafe { read(hal + 0xfd0) };
    if draw_hal != hal {
        observe("Scaleform end flush draw HAL", draw_hal as u64, || {
            format!("HAL {hal:#x}: +FD0 = {draw_hal:#x}")
        });
    }
}
