//! r124: the texture inputs of a Scaleform draw on the null-context route.
//!
//! With `[HAL+9BA0] == 0` the live-context capture (`capture_selection`) records
//! nothing and stock's publication of the sampled plane into the legacy context
//! slot table (`01A22D20` block B) is skipped by the r122 guard. The same engine
//! inputs are recorded here, where stock produces them:
//!
//! * op 4 (`01A204F2`, the call of `PrepareRetailUiTextureBinding 01A22D20`,
//!   RDI = wrapper, RSI = first slot): the fill (`[frame-0xF8]`, wrapper at
//!   `+0x20`, sampler control u16 at `+0x18`), the plane count byte
//!   `[wrapper+0x45]` and the authored slot words `u16 [wrapper+0x98+2*(first+p)]`
//!   for `first + p <= 3` (`01A204E5` stores the word just before the call; stock
//!   zeroes the qword at `01A22FCD` before returning, so they are read here).
//! * guard B / C of `01A22D20` (null-context path, `skylinevice_sf_texture_plane`):
//!   the value stock would publish into `[ctx+0x40+slot*8]`: R12 = the plane's
//!   sampled view record (direct `[[rec]+0x28]` or the lazily resolved
//!   `01A22F5C..01A22FC8` result, which stock never stores back in the wrapper),
//!   RBX = slot word, R14 = plane index; C records a cleared slot.
//! * op 9 (`01A204F7`, the completed bind): closes the record.
//!
//! Pairing: the guard's (index, word) must equal the op-4 word of that plane.
//! The draw (op 5) takes the record of its own 01A1FFA0 frame and HAL.

use std::cell::RefCell;

use anyhow::{Context, Result, bail, ensure};

use crate::startup_reader_draws::{SlotKey, Table};

/// Plane words the stock loop can read (`first + p <= 3`, `01A22E22`).
const WORDS: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NullBind {
    pub hal: usize,
    pub frame: usize,
    pub wrapper: usize,
    pub first: u32,
    pub planes: u8,
    /// Slot word of plane p (0 when `first + p > 3`).
    pub words: [u16; WORDS],
    pub fill: usize,
    pub control: u16,
    /// Guard B: (plane index, sampled view record, slot word).
    pub published: Vec<(u32, usize, u16)>,
    /// Guard C: (plane index, slot word) cleared (null plane).
    pub cleared: Vec<(u32, u16)>,
    pub completed: bool,
    /// A named refusal detected while recording (kept for the draw).
    pub fault: Option<String>,
}

thread_local! {
    static PENDING: RefCell<Option<NullBind>> = const { RefCell::new(None) };
}

/// Guest reads (tests use a map).
pub(crate) trait Mem {
    fn u64(&self, at: usize) -> usize;
    fn u16(&self, at: usize) -> u16;
    fn u8(&self, at: usize) -> u8;
}

pub(crate) struct Raw;
impl Mem for Raw {
    fn u64(&self, at: usize) -> usize {
        // SAFETY: addresses from the live synchronous 01A1FFA0 frame.
        unsafe { (at as *const usize).read_unaligned() }
    }
    fn u16(&self, at: usize) -> u16 {
        unsafe { (at as *const u16).read_unaligned() }
    }
    fn u8(&self, at: usize) -> u8 {
        unsafe { (at as *const u8).read() }
    }
}

/// Op 4 at entry: start a record for the null-context HAL of `frame`.
pub(crate) fn begin(mem: &impl Mem, hal: usize, frame: usize, wrapper: usize, first: u32) -> NullBind {
    let fill = mem.u64(frame - 0xF8);
    let mut bind = NullBind { hal, frame, wrapper, first, ..Default::default() };
    if wrapper == 0 || fill == 0 || mem.u64(fill + 0x20) != wrapper {
        bind.fault = Some(format!("texture wrapper {wrapper:#x} is not the fill's (fill {fill:#x})"));
        return bind;
    }
    bind.fill = fill;
    bind.control = mem.u16(fill + 0x18);
    bind.planes = mem.u8(wrapper + 0x45);
    for p in 0..usize::from(bind.planes).min(WORDS) {
        let slot = first as usize + p;
        if slot < WORDS {
            bind.words[p] = mem.u16(wrapper + 0x98 + 2 * slot);
        }
    }
    bind
}

impl NullBind {
    /// Guard B (`kind` 1, plane record) or C (`kind` 2, cleared) of 01A22D20.
    pub(crate) fn plane(&mut self, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
        if self.fault.is_some() {
            return;
        }
        let expected = self.words.get(index as usize).copied();
        if wrapper != self.wrapper || self.completed || expected != Some(word) {
            self.fault = Some(format!(
                "01A22D20 plane {index} (wrapper {wrapper:#x}, word {word:#x}) does not pair with the op-4 bind \
                 (wrapper {:#x}, words {:#x?}, completed {})",
                self.wrapper, self.words, self.completed
            ));
            return;
        }
        match kind {
            1 => self.published.push((index, record, word)),
            2 => self.cleared.push((index, word)),
            _ => self.fault = Some(format!("unknown 01A22D20 plane event {kind}")),
        }
    }

    /// Op 9: the bind of `wrapper` completed.
    pub(crate) fn complete(&mut self, wrapper: usize) {
        if self.fault.is_none() && wrapper != self.wrapper {
            self.fault = Some(format!("completed bind of {wrapper:#x} is not the recorded {:#x}", self.wrapper));
        }
        self.completed = true;
    }

    /// The single published plane for the pass's table-B slot: (key, record, word).
    pub(crate) fn select(&self, slots: &[SlotKey]) -> Result<(SlotKey, usize, u16)> {
        let at = || format!("wrapper {:#x} first {} planes {} words {:#x?} control {:#x}", self.wrapper, self.first, self.planes, self.words, self.control);
        if let Some(fault) = &self.fault {
            bail!("Scaleform null-context texture bind refused: {fault} ({})", at());
        }
        ensure!(self.completed, "Scaleform null-context texture bind did not complete (op 9) ({})", at());
        let nonzero: Vec<u16> = self.words.iter().copied().filter(|&w| w != 0).collect();
        ensure!(
            nonzero.len() == 1,
            "Scaleform null-context texture bind has {} planes with slot words {nonzero:#x?} (single plane only; multi-plane is the video path) ({})",
            nonzero.len(),
            at()
        );
        let word = nonzero[0];
        let [(index, record, published_word)] = self.published.as_slice() else {
            bail!("Scaleform null-context texture bind published {:x?} (cleared {:x?}); one plane record expected ({})", self.published, self.cleared, at());
        };
        ensure!(*published_word == word && *record != 0, "Scaleform plane {index} record {record:#x} word {published_word:#x} ({})", at());
        let b: Vec<SlotKey> = slots.iter().filter(|k| k.table == Table::B).copied().collect();
        let [key] = b.as_slice() else {
            bail!("Scaleform pass table-B slots {b:?} for word {word:#x}: exactly one expected ({})", at());
        };
        ensure!(
            key.slot == word >> 2,
            "Scaleform slot mismatch: word {word:#x} names slot {:#x}, the pass samples {key:?} (record {record:#x}) ({})",
            word >> 2,
            at()
        );
        Ok((*key, *record, word))
    }
}

/// Tap entry (ops 4 and 9) for the null-context HAL of `frame` (`[frame-0xB0]`).
pub(crate) fn tap(mem: &impl Mem, op: u32, frame: usize, rdi: usize, rsi: u32) {
    let hal = mem.u64(frame - 0xB0);
    if hal == 0 || mem.u64(hal + 0x9BA0) != 0 {
        return;
    }
    PENDING.with_borrow_mut(|pending| match op {
        4 => *pending = Some(begin(mem, hal, frame, rdi, rsi)),
        9 => {
            if let Some(bind) = pending.as_mut().filter(|b| b.hal == hal && b.frame == frame) {
                let wrapper = bind.wrapper;
                bind.complete(wrapper);
            }
        }
        _ => {}
    });
}

/// Guard B/C event; recorded on the pending bind of this thread.
pub(crate) fn plane_event(kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
    PENDING.with_borrow_mut(|pending| match pending.as_mut() {
        Some(bind) => bind.plane(kind, wrapper, record, word, index),
        None => {
            // A guard event with no op-4 record: keep it for the draw's refusal.
            *pending = Some(NullBind {
                wrapper,
                fault: Some(format!("01A22D20 plane event for {wrapper:#x} without an op-4 bind")),
                ..Default::default()
            });
        }
    });
}

/// Op 5: the pending bind of this draw (same HAL and 01A1FFA0 frame), consumed.
pub(crate) fn take(hal: usize, frame: usize) -> Option<NullBind> {
    PENDING.with_borrow_mut(|pending| {
        let bind = pending.take()?;
        (bind.hal == hal && bind.frame == frame).then_some(bind)
    })
}

/// The native inputs of the null-context textured arm of one draw.
pub(crate) struct NullTextureArm {
    pub key: SlotKey,
    pub wrapper: usize,
    pub record: usize,
    pub word: u16,
    pub control: u16,
    pub manager: usize,
    pub binding: crate::startup_reader_chokes::NativeBinding,
    pub lease: crate::startup_reader_chokes::Lease,
    pub sampler_id: u32,
    pub spec: crate::startup_state_registry::SamplerSpec,
}

/// Resolve the recorded single-plane bind of this draw to its native sampled
/// image (same identity checks as the live route's `textured`) and the
/// authored sampler of the wrapper's six-entry bank.
///
/// # Safety
/// `hal` and the recorded addresses are live title objects of the current draw.
pub(crate) unsafe fn arm(image: usize, hal: usize, bind: &NullBind, slots: &[SlotKey]) -> Result<NullTextureArm> {
    use super::{plane_owner, rd, resolve_plane_native, sampler_manager, sampler_spec};
    let (key, record, word) = bind.select(slots)?;
    let at = format!("wrapper {:#x} record {record:#x} word {word:#x} slot {key:?} control {:#x}", bind.wrapper, bind.control);
    unsafe {
        ensure!(
            rd::<usize>(bind.fill + 0x20) == bind.wrapper && rd::<u16>(bind.fill + 0x18) == bind.control,
            "Scaleform fill {:#x} or sampler control changed before the draw ({at})",
            bind.fill
        );
        // The sampled view record references its backing at +8 (as the UI video
        // quad's 081A8A40 view does); the token at +0x18 names the native alias.
        let backing: usize = rd(record + 8);
        ensure!(backing != 0, "Scaleform plane record has no backing at +8 ({at})");
        let published = plane_owner(image, backing, record)
            .with_context(|| format!("Scaleform plane backing {backing:#x} has no native sampled owner ({at})"))?;
        let (_, lease, binding) = resolve_plane_native(image, published).with_context(|| at.clone())?;
        let manager = sampler_manager(image, hal, bind.wrapper).with_context(|| at.clone())?;
        let (selector, spec) = sampler_spec(bind.control);
        let sampler_id = rd::<u32>(manager + 0x1E8 + 4 * usize::from(selector));
        ensure!(
            sampler_id < crate::startup_state_registry::SAMPLER_SLOTS,
            "Scaleform manager {manager:#x} selector {selector} holds sampler id {sampler_id} outside the bank ({at})"
        );
        Ok(NullTextureArm { key, wrapper: bind.wrapper, record, word, control: bind.control, manager, binding, lease, sampler_id, spec })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Map(HashMap<usize, u8>);
    impl Map {
        fn put(&mut self, at: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.0.insert(at + i, *b);
            }
        }
    }
    impl Mem for Map {
        fn u64(&self, at: usize) -> usize {
            usize::from_le_bytes(std::array::from_fn(|i| *self.0.get(&(at + i)).unwrap_or(&0)))
        }
        fn u16(&self, at: usize) -> u16 {
            u16::from_le_bytes(std::array::from_fn(|i| *self.0.get(&(at + i)).unwrap_or(&0)))
        }
        fn u8(&self, at: usize) -> u8 {
            *self.0.get(&at).unwrap_or(&0)
        }
    }

    const FRAME: usize = 0x7_0000_1000;
    const HAL: usize = 0x11_15b7_3350;
    const FILL: usize = 0x10_2000_0000;
    const WRAPPER: usize = 0x11_15b8_0f20;
    const RECORD: usize = 0x10_2351_5460;
    // r123a: slot word 0x4FD -> slot 0x13F, fragment.
    const WORD: u16 = 0x04FD;

    fn world(planes: u8, words: &[u16]) -> Map {
        let mut m = Map::default();
        m.put(FRAME - 0xF8, &FILL.to_le_bytes());
        m.put(FILL + 0x20, &WRAPPER.to_le_bytes());
        m.put(FILL + 0x18, &0x0103u16.to_le_bytes());
        m.put(WRAPPER + 0x45, &[planes]);
        for (i, w) in words.iter().enumerate() {
            m.put(WRAPPER + 0x98 + 2 * i, &w.to_le_bytes());
        }
        m
    }

    fn key(slot: u16) -> SlotKey {
        SlotKey { stage: 1, table: Table::B, slot, dword: 0 }
    }

    #[test]
    fn op4_guard_op9_pair_a_direct_or_lazily_resolved_plane() {
        // The guard reports R12 whichever way stock found it (direct [[rec]+0x28]
        // or the lazy 01A22F5C resolver): the pairing is the same.
        for record in [RECORD, 0x10_2351_9990] {
            let mut bind = begin(&world(1, &[WORD]), HAL, FRAME, WRAPPER, 0);
            assert_eq!((bind.planes, bind.words, bind.control), (1, [WORD, 0, 0, 0], 0x0103));
            bind.plane(1, WRAPPER, record, WORD, 0);
            bind.complete(WRAPPER);
            let f = SlotKey { table: Table::F, ..key(3) };
            assert_eq!(bind.select(&[f, key(0x13F)]).unwrap(), (key(0x13F), record, WORD));
        }
        // first slot 2: the word of plane 0 is wrapper+0x98+4.
        let mut bind = begin(&world(1, &[0, 0, WORD]), HAL, FRAME, WRAPPER, 2);
        assert_eq!(bind.words[0], WORD);
        bind.plane(1, WRAPPER, RECORD, WORD, 0);
        bind.complete(WRAPPER);
        bind.select(&[key(0x13F)]).unwrap();
    }

    #[test]
    fn null_texture_refusals_are_named() {
        let refuse = |bind: &NullBind, slots: &[SlotKey], needle: &str| {
            let e = format!("{:#}", bind.select(slots).unwrap_err());
            assert!(e.contains(needle), "{needle}: {e}");
        };
        let done = |planes, words: &[u16], published: &[(u32, usize, u16)]| {
            let mut bind = begin(&world(planes, words), HAL, FRAME, WRAPPER, 0);
            for &(i, r, w) in published {
                bind.plane(1, WRAPPER, r, w, i);
            }
            bind.complete(WRAPPER);
            bind
        };
        // slot mismatch
        refuse(&done(1, &[WORD], &[(0, RECORD, WORD)]), &[key(0x12)], "slot mismatch");
        // two planes with slot words (video path)
        refuse(&done(2, &[WORD, 0x0501], &[(0, RECORD, WORD), (1, RECORD + 8, 0x0501)]), &[key(0x13F)], "2 planes");
        // no op 9
        let mut bind = begin(&world(1, &[WORD]), HAL, FRAME, WRAPPER, 0);
        bind.plane(1, WRAPPER, RECORD, WORD, 0);
        refuse(&bind, &[key(0x13F)], "did not complete");
        // guard word does not pair with the op-4 word
        refuse(&done(1, &[WORD], &[(0, RECORD, 0x0501)]), &[key(0x13F)], "does not pair");
        // cleared plane only (null plane)
        let mut bind = begin(&world(1, &[WORD]), HAL, FRAME, WRAPPER, 0);
        bind.plane(2, WRAPPER, 0, WORD, 0);
        bind.complete(WRAPPER);
        refuse(&bind, &[key(0x13F)], "one plane record expected");
        // foreign fill wrapper
        let mut m = world(1, &[WORD]);
        m.put(FILL + 0x20, &0x1234usize.to_le_bytes());
        let mut bind = begin(&m, HAL, FRAME, WRAPPER, 0);
        bind.complete(WRAPPER);
        refuse(&bind, &[key(0x13F)], "is not the fill's");
        // a pass with two table-B slots
        refuse(&done(1, &[WORD], &[(0, RECORD, WORD)]), &[key(0x13F), key(0x140)], "exactly one expected");
    }
}
