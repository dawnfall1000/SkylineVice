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
//! * op 9 (`01A204F7`, the completed bind): closes the fill bind.
//!
//! r249: the HAL's secondary texture, the second `01A22D20` call of `01A1FFA0`:
//!
//! * op 13 (`01A21919`, block `01A21896..01A21961`): RDI = wrapper
//!   `[HAL+9B98]` (the block is skipped when it is null, `01A218A1`), RSI = first
//!   slot `movsx [[[HAL+2570]+10]+0E6]` (bounds-checked at `01A218C4`), slot word
//!   stored at `01A2190C`; sampler control u16 `[[[frame-0x128]+0x18]+0x18]`.
//! * op 14 (`01A2191E`, the completed secondary bind).
//!
//! Order inside one batch of `01A1FFA0` (ELF): the per-batch flags R13D are
//! reloaded from `[HAL+214]` at `01A2008F`; for technique R15D == 6 with
//! `[fill+0x38]` bit 0 (`01A202EE..01A202F8`) and `(R13D & 0x93) | R11D == 0`
//! (`01A2186A..01A2187E`) bit 8 is set; the material call (`01A2043B`) and the
//! fill bind (`01A204F2`, only when `[fill+0x20] != 0`, `01A2047B`) run first; the
//! secondary bind runs later from `01A20C99 bt r13d,8 -> 01A21896` and returns to
//! `01A20CA4`, before the constants (op 0 `01A20D6F`) and the submit (op 5). Both
//! binds store the derived sampler dword into the same `[HAL+9B50]`
//! (`01A20549` / `01A2194D`, count 2 at `[HAL+9B60]`): the secondary's overwrites
//! the fill's, so the draw-uniform sampler index the PS receives is the last
//! bind's. The record of one batch is the fill bind, optionally followed by the
//! secondary bind; op 5 consumes it.
//!
//! Pairing: plane events go to the open (begun, not completed) bind and must
//! carry its wrapper and the begin-time word of that plane. The draw (op 5)
//! takes the record of its own 01A1FFA0 frame and HAL.

use std::cell::RefCell;

use anyhow::{Context, Result, bail, ensure};

use crate::startup_reader_draws::{SlotKey, Table};

/// Plane words the stock loop can read (`first + p <= 3`, `01A22E22`).
const WORDS: usize = 4;
/// `[HAL+9B98]`: the HAL's secondary texture wrapper (`01A21896`).
pub(crate) const HAL_SECONDARY: usize = 0x9B98;

/// Which `01A22D20` call of `01A1FFA0` opened a bind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Site {
    /// `01A204F2` (op 4 / op 9): the fill's texture.
    #[default]
    Fill,
    /// `01A21919` (op 13 / op 14): the HAL's `[HAL+9B98]` texture.
    Secondary,
}

impl Site {
    fn ops(self) -> &'static str {
        match self {
            Site::Fill => "op 4 at 01A204F2",
            Site::Secondary => "op 13 at 01A21919",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NullBind {
    pub site: Site,
    pub hal: usize,
    pub frame: usize,
    pub wrapper: usize,
    pub first: u32,
    pub planes: u8,
    /// Slot word of plane p (0 when `first + p > 3`).
    pub words: [u16; WORDS],
    /// Where the engine holds this bind's wrapper (`fill+0x20` / `HAL+9B98`).
    pub owner_at: usize,
    /// Where the engine holds this bind's sampler control u16.
    pub control_at: usize,
    pub control: u16,
    /// Guard B: (plane index, sampled view record, slot word).
    pub published: Vec<(u32, usize, u16)>,
    /// Guard C: (plane index, slot word) cleared (null plane).
    pub cleared: Vec<(u32, u16)>,
    pub completed: bool,
    /// A named refusal detected while recording (kept for the draw).
    pub fault: Option<String>,
}

/// The texture binds of one batch: the fill bind, optionally followed by the
/// secondary bind (ELF order, see the module doc).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NullDraw {
    pub hal: usize,
    pub frame: usize,
    pub binds: Vec<NullBind>,
    pub fault: Option<String>,
}

thread_local! {
    static PENDING: RefCell<Option<NullDraw>> = const { RefCell::new(None) };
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

fn read_words(mem: &impl Mem, bind: &mut NullBind) {
    bind.planes = mem.u8(bind.wrapper + 0x45);
    for p in 0..usize::from(bind.planes).min(WORDS) {
        let slot = bind.first as usize + p;
        if slot < WORDS {
            bind.words[p] = mem.u16(bind.wrapper + 0x98 + 2 * slot);
        }
    }
}

/// Op 4 at entry: start a fill bind for the null-context HAL of `frame`.
pub(crate) fn begin(mem: &impl Mem, hal: usize, frame: usize, wrapper: usize, first: u32) -> NullBind {
    let fill = mem.u64(frame - 0xF8);
    let mut bind = NullBind { site: Site::Fill, hal, frame, wrapper, first, ..Default::default() };
    if wrapper == 0 || fill == 0 || mem.u64(fill + 0x20) != wrapper {
        bind.fault = Some(format!("texture wrapper {wrapper:#x} is not the fill's (fill {fill:#x})"));
        return bind;
    }
    bind.owner_at = fill + 0x20;
    bind.control_at = fill + 0x18;
    bind.control = mem.u16(bind.control_at);
    read_words(mem, &mut bind);
    bind
}

/// Op 13 at entry (`01A21919`): start the secondary bind of `[HAL+9B98]`.
/// Sampler control: `R15W = word [[[frame-0x128]+0x18]+0x18]` (`01A218D2..01A218F0`).
pub(crate) fn begin_secondary(mem: &impl Mem, hal: usize, frame: usize, wrapper: usize, first: u32) -> NullBind {
    let mut bind = NullBind { site: Site::Secondary, hal, frame, wrapper, first, ..Default::default() };
    let owner = mem.u64(hal + HAL_SECONDARY);
    if wrapper == 0 || owner != wrapper {
        bind.fault = Some(format!("secondary texture wrapper {wrapper:#x} is not [HAL+9B98] ({owner:#x})"));
        return bind;
    }
    let material = mem.u64(frame - 0x128);
    let record = if material == 0 { 0 } else { mem.u64(material + 0x18) };
    if record == 0 {
        bind.fault = Some(format!("secondary bind without its sampler-control record ([frame-0x128] {material:#x})"));
        return bind;
    }
    bind.owner_at = hal + HAL_SECONDARY;
    bind.control_at = record + 0x18;
    bind.control = mem.u16(bind.control_at);
    read_words(mem, &mut bind);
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
                "01A22D20 plane {index} (wrapper {wrapper:#x}, word {word:#x}) does not pair with the {} bind \
                 (wrapper {:#x}, words {:#x?}, completed {})",
                self.site.ops(),
                self.wrapper,
                self.words,
                self.completed
            ));
            return;
        }
        match kind {
            1 => self.published.push((index, record, word)),
            2 => self.cleared.push((index, word)),
            _ => self.fault = Some(format!("unknown 01A22D20 plane event {kind}")),
        }
    }

    /// Op 9 / op 14: the bind of `wrapper` completed.
    pub(crate) fn complete(&mut self, wrapper: usize) {
        if self.fault.is_none() && wrapper != self.wrapper {
            self.fault = Some(format!("completed bind of {wrapper:#x} is not the recorded {:#x}", self.wrapper));
        }
        self.completed = true;
    }

    fn describe(&self) -> String {
        format!(
            "{} wrapper {:#x} first {} planes {} words {:#x?} control {:#x}",
            self.site.ops(),
            self.wrapper,
            self.first,
            self.planes,
            self.words,
            self.control
        )
    }

    /// This bind's single published plane: (record, word).
    fn plane_of(&self) -> Result<(usize, u16)> {
        let at = || self.describe();
        if let Some(fault) = &self.fault {
            bail!("Scaleform null-context texture bind refused: {fault} ({})", at());
        }
        ensure!(self.completed, "Scaleform null-context texture bind did not complete ({})", at());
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
        Ok((*record, word))
    }

    /// The single published plane for the pass's one table-B slot: (key, record, word).
    pub(crate) fn select(&self, slots: &[SlotKey]) -> Result<(SlotKey, usize, u16)> {
        let (record, word) = self.plane_of()?;
        let b: Vec<SlotKey> = slots.iter().filter(|k| k.table == Table::B).copied().collect();
        let [key] = b.as_slice() else {
            bail!("Scaleform pass table-B slots {b:?} for word {word:#x}: exactly one expected ({})", self.describe());
        };
        slot_of(word, key, record, &self.describe())?;
        Ok((*key, record, word))
    }
}

/// The slot word names the table-B slot `word >> 2` (the mapping of the single path).
fn slot_of(word: u16, key: &SlotKey, record: usize, at: &str) -> Result<()> {
    ensure!(
        key.slot == word >> 2,
        "Scaleform slot mismatch: word {word:#x} names slot {:#x}, the pass samples {key:?} (record {record:#x}) ({at})",
        word >> 2
    );
    Ok(())
}

impl NullDraw {
    fn of(bind: NullBind) -> Self {
        Self { hal: bind.hal, frame: bind.frame, binds: vec![bind], fault: None }
    }

    fn open(&mut self) -> Option<&mut NullBind> {
        self.binds.last_mut().filter(|b| !b.completed)
    }

    /// Guard B/C: the open bind takes the event; its wrapper must match.
    pub(crate) fn plane(&mut self, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
        if self.fault.is_some() {
            return;
        }
        match self.open() {
            Some(bind) => bind.plane(kind, wrapper, record, word, index),
            None => {
                self.fault = Some(format!(
                    "01A22D20 plane {index} (wrapper {wrapper:#x}, word {word:#x}) outside an open bind (binds {:?})",
                    self.binds.iter().map(|b| (b.site, b.wrapper)).collect::<Vec<_>>()
                ))
            }
        }
    }

    /// Op 13: the secondary bind follows the completed fill bind of this batch.
    pub(crate) fn secondary(&mut self, bind: NullBind) {
        let order_ok = matches!(self.binds.as_slice(), [fill] if fill.site == Site::Fill && fill.completed);
        if self.fault.is_none() && !order_ok {
            self.fault = Some(format!(
                "secondary bind at 01A21919 (wrapper {:#x}) does not follow one completed fill bind (binds {:?})",
                bind.wrapper,
                self.binds.iter().map(|b| (b.site, b.wrapper, b.completed)).collect::<Vec<_>>()
            ));
        }
        self.binds.push(bind);
    }

    /// Op 9 (`Site::Fill`) / op 14 (`Site::Secondary`).
    pub(crate) fn complete(&mut self, site: Site, wrapper: usize) {
        match self.binds.last_mut().filter(|b| b.site == site && !b.completed) {
            Some(bind) => bind.complete(wrapper),
            None if self.fault.is_none() => {
                self.fault = Some(format!("{site:?} bind of {wrapper:#x} completed without being open"));
            }
            None => {}
        }
    }

    /// One (bind index, table-B key, record, word) per table-B slot of the pass.
    pub(crate) fn select(&self, slots: &[SlotKey]) -> Result<Vec<(usize, SlotKey, usize, u16)>> {
        let sites: Vec<_> = self.binds.iter().map(|b| (b.site, b.wrapper)).collect();
        if let Some(fault) = &self.fault {
            bail!("Scaleform null-context texture bind refused: {fault}");
        }
        let b: Vec<SlotKey> = slots.iter().filter(|k| k.table == Table::B).copied().collect();
        match (b.len(), self.binds.as_slice()) {
            (_, []) => bail!("Scaleform pass table-B slots {b:?} without a recorded texture bind"),
            (1, [fill]) if fill.site == Site::Fill => {
                let (key, record, word) = fill.select(slots)?;
                Ok(vec![(0, key, record, word)])
            }
            (1, _) => bail!("Scaleform pass samples one table-B slot {b:?} but the batch recorded binds {sites:x?}"),
            (2, [fill, second]) if fill.site == Site::Fill && second.site == Site::Secondary => {
                let mut out = Vec::new();
                for (i, bind) in [fill, second].into_iter().enumerate() {
                    let (record, word) = bind.plane_of()?;
                    let key = b.iter().find(|k| k.slot == word >> 2).with_context(|| {
                        format!("Scaleform slot mismatch: word {word:#x} names slot {:#x}, the pass samples {b:?} ({})", word >> 2, bind.describe())
                    })?;
                    out.push((i, *key, record, word));
                }
                ensure!(out[0].1 != out[1].1, "Scaleform fill and secondary binds both name {:?} ({sites:x?})", out[0].1);
                Ok(out)
            }
            (2, _) => bail!(
                "Scaleform pass samples two table-B slots {b:?} but the batch recorded binds {sites:x?} (fill at 01A204F2 then secondary at 01A21919 expected)"
            ),
            (n, _) => bail!("Scaleform pass table-B slots {b:?}: {n} slots, one or two expected ({sites:x?})"),
        }
    }
}

/// Tap entry (ops 4, 9, 13, 14) for the null-context HAL of `frame` (`[frame-0xB0]`).
pub(crate) fn tap(mem: &impl Mem, op: u32, frame: usize, rdi: usize, rsi: u32) {
    let hal = mem.u64(frame - 0xB0);
    if hal == 0 || mem.u64(hal + 0x9BA0) != 0 {
        return;
    }
    PENDING.with_borrow_mut(|pending| apply(pending, mem, op, hal, frame, rdi, rsi));
}

/// The record transitions of `tap` (separate for tests).
pub(crate) fn apply(pending: &mut Option<NullDraw>, mem: &impl Mem, op: u32, hal: usize, frame: usize, rdi: usize, rsi: u32) {
    let ours = |d: &&mut NullDraw| d.hal == hal && d.frame == frame;
    match op {
        4 => *pending = Some(NullDraw::of(begin(mem, hal, frame, rdi, rsi))),
        9 => {
            if let Some(draw) = pending.as_mut().filter(ours) {
                let wrapper = draw.binds.last().map_or(0, |b| b.wrapper);
                draw.complete(Site::Fill, wrapper);
            }
        }
        13 => {
            let bind = begin_secondary(mem, hal, frame, rdi, rsi);
            match pending.as_mut().filter(ours) {
                Some(draw) => draw.secondary(bind),
                None => {
                    let wrapper = bind.wrapper;
                    let mut draw = NullDraw::of(bind);
                    draw.fault = Some(format!("secondary bind at 01A21919 (wrapper {wrapper:#x}) without the fill bind (op 4 at 01A204F2)"));
                    *pending = Some(draw);
                }
            }
        }
        14 => {
            if let Some(draw) = pending.as_mut().filter(ours) {
                let wrapper = draw.binds.last().map_or(0, |b| b.wrapper);
                draw.complete(Site::Secondary, wrapper);
            }
        }
        _ => {}
    }
}

/// Guard B/C event; recorded on the pending draw of this thread.
pub(crate) fn plane_event(kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
    PENDING.with_borrow_mut(|pending| record_plane(pending, kind, wrapper, record, word, index));
}

pub(crate) fn record_plane(pending: &mut Option<NullDraw>, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
    match pending.as_mut() {
        Some(draw) => draw.plane(kind, wrapper, record, word, index),
        None => {
            // A guard event with no bind: keep it for the draw's refusal.
            *pending = Some(NullDraw {
                fault: Some(format!("01A22D20 plane event for {wrapper:#x} without an op-4 bind")),
                ..Default::default()
            });
        }
    }
}

/// Op 5: the pending binds of this draw (same HAL and 01A1FFA0 frame), consumed.
pub(crate) fn take(hal: usize, frame: usize) -> Option<NullDraw> {
    PENDING.with_borrow_mut(|pending| {
        let draw = pending.take()?;
        (draw.hal == hal && draw.frame == frame).then_some(draw)
    })
}

/// The native inputs of one sampled table-B slot of a null-context draw.
pub(crate) struct NullTextureArm {
    pub site: Site,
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

/// Resolve the recorded binds of this draw to their native sampled images
/// (same identity checks as the live route's `textured`) and the authored
/// sampler of each wrapper's six-entry bank, in bind order (fill, secondary).
///
/// # Safety
/// `hal` and the recorded addresses are live title objects of the current draw.
pub(crate) unsafe fn arm(image: usize, hal: usize, draw: &NullDraw, slots: &[SlotKey]) -> Result<Vec<NullTextureArm>> {
    use super::{plane_owner, rd, resolve_plane_native, sampler_manager, sampler_spec};
    let mut arms = Vec::new();
    for (index, key, record, word) in draw.select(slots)? {
        let bind = &draw.binds[index];
        let at = format!("{:?} wrapper {:#x} record {record:#x} word {word:#x} slot {key:?} control {:#x}", bind.site, bind.wrapper, bind.control);
        unsafe {
            ensure!(
                rd::<usize>(bind.owner_at) == bind.wrapper && rd::<u16>(bind.control_at) == bind.control,
                "Scaleform texture owner {:#x} or sampler control changed before the draw ({at})",
                bind.owner_at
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
            arms.push(NullTextureArm { site: bind.site, key, wrapper: bind.wrapper, record, word, control: bind.control, manager, binding, lease, sampler_id, spec });
        }
    }
    Ok(arms)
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

    // r249: technique 6 (r242a): pass slots B 318 dword 2 / B 319 dword 6. The
    // secondary word 0x4F9 names slot 0x13E (318), the fill word 0x4FD 0x13F (319).
    const SECONDARY: usize = 0x11_15b7_ed10;
    const SEC_WORD: u16 = 0x04F9;
    const SEC_RECORD: usize = 0x10_2351_7000;
    const MATERIAL: usize = 0x10_3000_0000;
    const MAT_RECORD: usize = 0x10_3000_1000;

    fn two_world() -> Map {
        let mut m = world(1, &[WORD]);
        m.put(HAL + HAL_SECONDARY, &SECONDARY.to_le_bytes());
        m.put(FRAME - 0x128, &MATERIAL.to_le_bytes());
        m.put(MATERIAL + 0x18, &MAT_RECORD.to_le_bytes());
        m.put(MAT_RECORD + 0x18, &0x0201u16.to_le_bytes());
        m.put(SECONDARY + 0x45, &[1]);
        // first slot 1: plane 0 word at +0x98+2.
        m.put(SECONDARY + 0x98 + 2, &SEC_WORD.to_le_bytes());
        m
    }

    fn b(slot: u16, dword: u16) -> SlotKey {
        SlotKey { stage: 1, table: Table::B, slot, dword }
    }

    fn technique6() -> Vec<SlotKey> {
        let f = |slot, dword| SlotKey { stage: 1, table: Table::F, slot, dword };
        vec![b(318, 2), b(319, 6), f(25, 0), f(26, 1)]
    }

    /// Replay one batch: (op, wrapper, first) taps and (wrapper, record, word, index) plane events.
    enum Ev {
        Op(u32, usize, u32),
        Plane(usize, usize, u16, u32),
    }

    fn run(m: &Map, events: &[Ev]) -> Option<NullDraw> {
        let mut pending = None;
        for e in events {
            match *e {
                Ev::Op(op, rdi, rsi) => apply(&mut pending, m, op, HAL, FRAME, rdi, rsi),
                Ev::Plane(w, r, word, i) => record_plane(&mut pending, 1, w, r, word, i),
            }
        }
        pending
    }

    fn fill_events() -> Vec<Ev> {
        vec![Ev::Op(4, WRAPPER, 0), Ev::Plane(WRAPPER, RECORD, WORD, 0), Ev::Op(9, 0, 0)]
    }

    fn secondary_events() -> Vec<Ev> {
        vec![Ev::Op(13, SECONDARY, 1), Ev::Plane(SECONDARY, SEC_RECORD, SEC_WORD, 0), Ev::Op(14, 0, 0)]
    }

    fn refuse_draw(draw: &NullDraw, slots: &[SlotKey], needle: &str) {
        let e = format!("{:#}", draw.select(slots).unwrap_err());
        assert!(e.contains(needle), "{needle}: {e}");
    }

    #[test]
    fn fill_only_keeps_the_single_slot_path() {
        let draw = run(&two_world(), &fill_events()).unwrap();
        assert_eq!(draw.binds.len(), 1);
        assert_eq!(draw.select(&[key(0x13F)]).unwrap(), vec![(0, key(0x13F), RECORD, WORD)]);
        // a technique-6 pass with only the fill bind is a named refusal
        refuse_draw(&draw, &technique6(), "two table-B slots");
    }

    #[test]
    fn fill_then_secondary_serves_both_table_b_slots() {
        let events: Vec<Ev> = fill_events().into_iter().chain(secondary_events()).collect();
        let draw = run(&two_world(), &events).unwrap();
        let [fill, second] = draw.binds.as_slice() else { panic!("{draw:?}") };
        assert_eq!((fill.site, fill.control, fill.owner_at), (Site::Fill, 0x0103, FILL + 0x20));
        assert_eq!((second.site, second.control, second.owner_at, second.control_at), (Site::Secondary, 0x0201, HAL + HAL_SECONDARY, MAT_RECORD + 0x18));
        assert_eq!(second.words, [SEC_WORD, 0, 0, 0]);
        assert_eq!(
            draw.select(&technique6()).unwrap(),
            vec![(0, b(319, 6), RECORD, WORD), (1, b(318, 2), SEC_RECORD, SEC_WORD)]
        );
        // a one-slot pass with both binds recorded is refused
        refuse_draw(&draw, &[key(0x13F)], "one table-B slot");
        // the secondary bind not completed (no op 14)
        let events: Vec<Ev> = fill_events().into_iter().chain(secondary_events().into_iter().take(2)).collect();
        refuse_draw(&run(&two_world(), &events).unwrap(), &technique6(), "did not complete");
    }

    #[test]
    fn secondary_without_fill_is_refused() {
        let draw = run(&two_world(), &secondary_events()).unwrap();
        refuse_draw(&draw, &technique6(), "without the fill bind");
        // fill begun but not completed when the secondary begins
        let events = [Ev::Op(4, WRAPPER, 0), Ev::Plane(WRAPPER, RECORD, WORD, 0), Ev::Op(13, SECONDARY, 1)];
        refuse_draw(&run(&two_world(), &events).unwrap(), &technique6(), "does not follow one completed fill bind");
        // a secondary wrapper that is not [HAL+9B98]
        let events: Vec<Ev> = fill_events().into_iter().chain([Ev::Op(13, WRAPPER, 1), Ev::Op(14, 0, 0)]).collect();
        refuse_draw(&run(&two_world(), &events).unwrap(), &technique6(), "is not [HAL+9B98]");
    }

    #[test]
    fn plane_for_an_unknown_wrapper_is_refused() {
        // inside the fill bind
        let events = [Ev::Op(4, WRAPPER, 0), Ev::Plane(SECONDARY, SEC_RECORD, SEC_WORD, 0), Ev::Op(9, 0, 0)];
        refuse_draw(&run(&two_world(), &events).unwrap(), &[key(0x13F)], "does not pair");
        // inside the secondary bind
        let mut events: Vec<Ev> = fill_events();
        events.extend([Ev::Op(13, SECONDARY, 1), Ev::Plane(0x1234, SEC_RECORD, SEC_WORD, 0), Ev::Op(14, 0, 0)]);
        refuse_draw(&run(&two_world(), &events).unwrap(), &technique6(), "does not pair");
        // between the binds (r242a: no bind is open)
        let mut events: Vec<Ev> = fill_events();
        events.push(Ev::Plane(SECONDARY, SEC_RECORD, SEC_WORD, 0));
        refuse_draw(&run(&two_world(), &events).unwrap(), &technique6(), "outside an open bind");
        // with no bind at all
        refuse_draw(&run(&two_world(), &[Ev::Plane(SECONDARY, SEC_RECORD, SEC_WORD, 0)]).unwrap(), &technique6(), "without an op-4 bind");
    }

    #[test]
    fn two_binds_naming_the_same_slot_are_refused() {
        let mut m = two_world();
        m.put(SECONDARY + 0x98 + 2, &WORD.to_le_bytes());
        let mut events: Vec<Ev> = fill_events();
        events.extend([Ev::Op(13, SECONDARY, 1), Ev::Plane(SECONDARY, SEC_RECORD, WORD, 0), Ev::Op(14, 0, 0)]);
        refuse_draw(&run(&m, &events).unwrap(), &technique6(), "both name");
    }
}
