//! Ordered queue admission for 00513576 -> 00511EA0 -> 005126D0 (ELF VAs).
//! Keep the stock CPU iterator, slot retirement, and pool cleanup. Only the
//! exact 005128DD draw leaf is inspected; nonempty material work is stopped
//! rather than entered with either of the HAL's legacy contexts missing.

use super::{
    Context, PARENT_RETURN_RVA, PE, Result, Stage, bail, check_hal, effect_bridge_result, ensure,
    ordered_ui_target, read, with_scope,
};

static END_FLUSH_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("UiContextBuildViewportDrawFrontierSite126") + PE
    });
static END_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextEndJoinAnchor17") + PE);
static SKIP_PREPARE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("ReturnRetailOrderedUiRingSentinelMethod") + PE
    });
static ORDINARY_PREPARE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfEndFlushOrdinaryPrepare") + PE);
static ORDINARY_DRAW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfEndFlushOrdinaryDraw") + PE);

/// Checked, rank-ordered interval from ring+14 to ring+10 (exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EndFlush {
    ring: usize,
    slots: usize,
    capacity: u32,
    draw: u32,
    write: u32,
}

fn distance(first: u32, last: u32, capacity: u32) -> u32 {
    if first <= last {
        last - first
    } else {
        capacity - first + last
    }
}

impl EndFlush {
    /// Check queue shape before stock can call a prepare, alternate dispatch,
    /// or watermark walk. Pointers come from the synchronous stock HAL and
    /// ring; this is not a reader for arbitrary guest addresses.
    pub(super) unsafe fn inspect(image: usize, hal: usize) -> Result<Self> {
        let ring: usize = unsafe { read(hal + 0xff0) };
        ensure!(ring != 0, "missing ordered ring for the end flush");
        // r125: the cache-unlock callbacks (005129DD/00512ACF) are stock CPU
        // code (r101 diagnosis); a set +FE8 mask is described, not refused.
        let locked = unsafe { read::<u32>(hal + 0xfe8) };
        if locked != 0 {
            sv_core::startup_guard_log::observe_once("Scaleform end flush cache unlock mask", u64::from(locked), || {
                format!("HAL {hal:#x} +FE8 = {locked:#x} at the end flush; the stock unlock runs")
            });
        }
        let prepared: u32 = unsafe { read(hal + 0x1010) };
        let write: u32 = unsafe { read(ring + 0x10) };
        let draw: u32 = unsafe { read(ring + 0x14) };
        let mut flush = Self {
            ring,
            slots: 0,
            capacity: 0,
            draw,
            write,
        };
        if prepared == write && draw == write {
            return Ok(flush); // retain R59's empty case, including unallocated backing
        }
        flush.capacity = unsafe { read(ring) };
        flush.slots = unsafe { read(ring + 8) };
        ensure!(
            flush.slots != 0
                && draw < flush.capacity
                && prepared < flush.capacity
                && write < flush.capacity,
            "invalid end flush ring storage/cursors"
        );
        let pending = distance(draw, write, flush.capacity);
        let ready = distance(draw, prepared, flush.capacity);
        ensure!(
            ready <= pending && pending <= 4096,
            "unordered or oversized end flush interval"
        );

        // 0051271F reads HAL+1008, whereas 00512827 reads HAL+FF0. Only
        // allow a pending prepare interval when both descriptors agree on
        // storage/capacity and all its prepare methods take 0051274E.
        if ready < pending {
            let prep_ring: usize = unsafe { read(hal + 0x1008) };
            ensure!(
                prep_ring != 0
                    && unsafe { read::<u32>(prep_ring) } == flush.capacity
                    && unsafe { read::<usize>(prep_ring + 8) } == flush.slots,
                "end flush prepare storage differs from draw storage (0051271F)"
            );
            // 005153B8 clears the result; 005153C2 checks [(HAL+FD0)+2C]
            // before any publication. A nonzero value returns zero directly,
            // so 005127AC skips both the retry and its drain helper.
            let prepare_disabled = unsafe { read::<u32>(hal + 0xffc) } != 0;
            for i in 0..pending - ready {
                let cursor = flush.at(prepared, i);
                let (_, vt) = unsafe { flush.object(cursor)? };
                let prepare: usize = unsafe { read(vt + 0x10) };
                ensure!(
                    prepare == image + *SKIP_PREPARE
                        || (prepare_disabled && prepare == image + *ORDINARY_PREPARE),
                    "end flush index {cursor}: prepare method {prepare:#x} requires 005153A0/retry or 005129D6"
                );
            }
        }
        let suppressed = unsafe { read::<u32>(hal + 0x1000) } != 0;
        for i in 0..pending {
            let cursor = flush.at(draw, i);
            let (object, vt) = unsafe { flush.object(cursor)? };
            let method: usize = unsafe { read(vt + 0x18) };
            ensure!(
                method == image + *ORDINARY_DRAW,
                "end flush index {cursor}: alternate draw method {method:#x} (00512878/0051292A/005129B4)"
            );
            if !suppressed {
                ensure!(
                    unsafe { read::<usize>(hal + 0xfd0) } == hal,
                    "end flush ordinary draw uses another HAL"
                );
                ensure!(
                    flush.slot(cursor)? == unsafe { read::<usize>(hal + 0x1018) }
                        || unsafe { read::<usize>(object + 0x10) } != 0,
                    "end flush index {cursor}: no end sentinel owner (005129BB)"
                );
                ensure!(
                    unsafe { read::<u32>(object + 0x40) } >= unsafe { read::<u32>(object + 0x30) },
                    "end flush index {cursor}: requires batch watermark repair (00512A1C)"
                );
            }
        }
        Ok(flush)
    }

    fn at(self, first: u32, rank: u32) -> u32 {
        ((u64::from(first) + u64::from(rank)) % u64::from(self.capacity)) as u32
    }

    fn slot(self, cursor: u32) -> Result<usize> {
        ensure!(
            cursor < self.capacity,
            "end flush cursor outside admitted ring"
        );
        self.slots
            .checked_add(cursor as usize * 16)
            .context("end flush slot overflow")
    }

    unsafe fn object(self, cursor: u32) -> Result<(usize, usize)> {
        let object: usize = unsafe { read(self.slot(cursor)?) };
        ensure!(object >= 0x10, "missing end flush object at index {cursor}");
        let vt: usize = unsafe { read(object) };
        ensure!(vt != 0, "missing end flush vtable at index {cursor}");
        Ok((object, vt))
    }
}

/// # Safety
/// Only the exact `005128DD` end-flush arm calls this synchronously. `args`
/// is the thunk's original GPR spill, not a synthetic draw request.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_sf_end_draw(
    image: usize,
    flush_rbp: usize,
    hal: usize,
    slot: usize,
    args: *const usize,
) -> u32 {
    effect_bridge_result("ordered Scaleform end draw (005128DD)", || {
        let end: usize = unsafe { read(flush_rbp) };
        ensure!(end != 0 && unsafe { read::<usize>(flush_rbp + 8) } == image + *END_FLUSH_RETURN,
            "foreign flush caller");
        let parent: usize = unsafe { read(end) };
        ensure!(parent != 0 && unsafe { read::<usize>(end + 8) } == image + *END_RETURN
            && unsafe { read::<usize>(parent + 8) } == image + *PARENT_RETURN_RVA,
            "foreign end or ordered parent");
        let target = ordered_ui_target(image, parent)?;
        let flags = unsafe { check_hal(image, hal)? };
        let flush = with_scope(image, parent, target, |r| {
            let receipt = (*r).context("end draw without a native child receipt")?;
            ensure!(receipt.target == target && receipt.hal == hal && flags & 6 == 6,
                "end draw changed target, HAL or begin flags");
            let Stage::Ending(flush) = receipt.stage else { bail!("end draw outside the admitted flush") };
            Ok(flush)
        })?;
        let cursor: u32 = unsafe { read(flush.ring + 0x14) };
        ensure!(cursor < flush.capacity
            && distance(flush.draw, cursor, flush.capacity) < distance(flush.draw, flush.write, flush.capacity)
            && slot == flush.slot(cursor)?
            && unsafe { read::<usize>(hal + 0xff0) } == flush.ring
            && unsafe { read::<u32>(flush.ring) } == flush.capacity
            && unsafe { read::<usize>(flush.ring + 8) } == flush.slots
            && unsafe { read::<u32>(hal + 0x1010) } == flush.write
            && unsafe { read::<u32>(flush.ring + 0x10) } == flush.write,
            "end draw is not the current stock ring entry");
        // _SAVE indices 4..7 are the original RDI, RSI, RDX, RCX.
        let [receiver, primitive, first, last] = unsafe { args.add(4).cast::<[usize; 4]>().read_unaligned() };
        let (object, vt) = unsafe { flush.object(cursor)? };
        ensure!(receiver == hal && primitive != 0 && primitive.checked_add(0x10) == Some(object)
            && unsafe { read::<usize>(vt + 0x18) } == image + *ORDINARY_DRAW
            && unsafe { read::<usize>(hal + 0x10d8) } == slot,
            "end draw receiver, adjusted primitive or slot changed");
        let cached: usize = unsafe { read(hal + 0x10e0) };
        if slot == unsafe { read::<usize>(hal + 0x1018) } {
            // In the scoped arm +10E0 has already been overwritten with the
            // end. It does NOT prove the first: use the original live RDX.
            ensure!(last == cached && last == unsafe { read::<usize>(hal + 0x1070) },
                "end draw scoped limit changed");
        } else {
            let link: usize = unsafe { read(primitive + 0x20) };
            ensure!(link != 0 && first == cached && last == unsafe { read::<usize>(link + 8) },
                "end draw ordinary range changed");
        }
        let count = unsafe { read::<u32>(primitive + 0x40) };
        if flags & 8 == 0 || count == 0 {
            return Ok(1); // exact 01A21480 stock cookie/return
        }
        ensure!(first != 0, "end draw has a null first batch (01A222F9)");
        if first == last || (unsafe { read::<usize>(first + 8) } == last
            && unsafe { read::<usize>(first + 0x20) } == 0) {
            ensure!(unsafe { read::<i32>(hal + 0x9e48) } > 1 || unsafe { read::<usize>(hal + 0x9e30) } == 0,
                "no-work end draw has a pending cache-tail object (01A2144A)");
            return Ok(1);
        }
        bail!("end draw index {cursor}, slot {slot:#x}, primitive {primitive:#x}, batches [{first:#x}, {last:#x}): missing null-context selected material/affine/mesh handoff to the native recorder; keep 01A1FFA0 guarded")
    })
    .unwrap_or(2)
}
