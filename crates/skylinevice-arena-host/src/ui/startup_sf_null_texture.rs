//! r124 / r295: the texture inputs of a Scaleform draw on the null-context route.
//!
//! With `[HAL+9BA0] == 0` the live-context capture (`capture_selection`) records
//! nothing and stock's publication of the sampled plane into the legacy context
//! slot table (`01A22D20` block B) is skipped by the r122 guard. The same engine
//! inputs are recorded where stock produces them, at the primitive itself:
//!
//! * op 15, the entry of `BindRetailScaleformTexturePlanes 01A22D20` (RDI =
//!   wrapper, ESI = first slot), for **every** caller: the fill bind `01A204F2`,
//!   the secondary bind `01A21919`, the fill object's vslot 3 (`01A217AD` ->
//!   `BindRetailScaleformTextureFill 01A1F850` -> `01A1F8F3` / `01A1F99A`) and the
//!   other direct callers. Recorded: the plane count byte `[wrapper+0x45]` and the
//!   authored slot words `u16 [wrapper+0x98+2*(first+p)]` for `first + p <= 3`
//!   (the caller stores the word just before the call; `01A22FCD` zeroes the qword
//!   before returning, so they are read at entry). No caller is identified.
//! * guard B / C of `01A22D20` (null legacy context, `skylinevice_sf_texture_plane`):
//!   R12 = the plane's sampled view record stock would publish into
//!   `[ctx+0x40+slot*8]`, whichever way stock found it: a static plane
//!   (`[[entry]+0x28]`, `01A22E17`) or a dynamic one, the first nonzero result of
//!   the manager's providers (`01A22F5C..01A22FC8`, e.g. `0523EB20` for the scene
//!   depth), which stock never stores back in the wrapper. RBX = slot word, R14 =
//!   plane index; C reports a cleared slot (no record: every provider returned 0).
//!
//! A bind is closed by the next bind (stock runs them one after the other; a
//! nested bind from a provider is paired by its own wrapper). The draw (op 5 of
//! `attach_ps5_sf_hal_draw`) takes every bind recorded on its thread since the
//! previous submit and pairs them with the pass's table-B slots by the slot word
//! the title authored (`word >> 2 == slot`). Like the console slot table, a later
//! bind of the same slot replaces an earlier one. Binds no slot of the draw names
//! (other callers, e.g. the `08Dxxxxx` typed surfaces) are dropped there, logged
//! once.
//!
//! The draw-uniform sampler is not a bind input: every bind route stores its
//! derived sampler dword into `[HAL+9B50]` (`01A20549`, `01A2194D`, and `01A1F928` /
//! `01A1F9CF` through `[rdx+8908]`, rdx = HAL+1248), so the draw reads that word.

use std::{cell::RefCell, collections::HashMap};

use anyhow::{Context, Result, bail, ensure};

use crate::startup_reader_draws::{SlotKey, Table};

/// Plane words the stock loop can read (`first + p <= 3`, `01A22E22`).
const WORDS: usize = 4;
/// Binds kept on one thread between two submits (oldest dropped first).
const MAX_BINDS: usize = 64;
/// `[HAL+9B50]`: the draw-uniform sampler dword the last bind stored.
pub(crate) const HAL_SAMPLER_WORD: usize = 0x9B50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NullBind {
    pub wrapper: usize,
    pub first: u32,
    pub planes: u8,
    /// Slot word of plane p (0 when `first + p > 3`).
    pub words: [u16; WORDS],
    /// Guard B: (plane index, sampled view record, slot word).
    pub published: Vec<(u32, usize, u16)>,
    /// Guard C: (plane index, slot word) cleared (no record).
    pub cleared: Vec<(u32, u16)>,
    /// A named refusal detected while recording (kept for the draw).
    pub fault: Option<String>,
}

/// The binds recorded on this thread since the previous submit, in stock order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NullDraw {
    pub binds: Vec<NullBind>,
    /// Oldest binds dropped because no submit consumed them (`MAX_BINDS`).
    pub dropped: usize,
    /// Plane reports whose wrapper has no recorded bind.
    pub orphans: Vec<String>,
}

thread_local! {
    static PENDING: RefCell<NullDraw> = RefCell::new(NullDraw::default());
}

/// Guest reads (tests use a map).
pub(crate) trait Mem {
    fn u16(&self, at: usize) -> u16;
    fn u8(&self, at: usize) -> u8;
}

pub(crate) struct Raw;
impl Mem for Raw {
    fn u16(&self, at: usize) -> u16 {
        // SAFETY: addresses from the live synchronous 01A22D20 call.
        unsafe { (at as *const u16).read_unaligned() }
    }
    fn u8(&self, at: usize) -> u8 {
        unsafe { (at as *const u8).read() }
    }
}

/// Op 15 at the entry of 01A22D20: the wrapper's planes and authored words.
pub(crate) fn begin(mem: &impl Mem, wrapper: usize, first: u32) -> NullBind {
    let mut bind = NullBind { wrapper, first, ..Default::default() };
    if wrapper == 0 {
        bind.fault = Some("01A22D20 entered with a null texture wrapper".into());
        return bind;
    }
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
    pub(crate) fn plane(&mut self, kind: u32, record: usize, word: u16, index: u32) {
        if self.fault.is_some() {
            return;
        }
        let expected = self.words.get(index as usize).copied();
        if expected != Some(word) {
            self.fault = Some(format!(
                "01A22D20 plane {index} word {word:#x} does not pair with the entry words {:#x?} of wrapper {:#x}",
                self.words, self.wrapper
            ));
            return;
        }
        match kind {
            1 => self.published.push((index, record, word)),
            2 => self.cleared.push((index, word)),
            _ => self.fault = Some(format!("unknown 01A22D20 plane event {kind}")),
        }
    }

    fn describe(&self) -> String {
        format!("wrapper {:#x} first {} planes {} words {:#x?}", self.wrapper, self.first, self.planes, self.words)
    }

    /// What stock left for plane `p`: Some(record), Some(0) cleared, None unreported.
    fn outcome(&self, p: u32) -> Option<usize> {
        self.published
            .iter()
            .rev()
            .find(|(i, ..)| *i == p)
            .map(|(_, r, _)| *r)
            .or_else(|| self.cleared.iter().any(|(i, _)| *i == p).then_some(0))
    }
}

impl NullDraw {
    /// Op 15: one more bind in stock order.
    pub(crate) fn push(&mut self, bind: NullBind) {
        if self.binds.len() >= MAX_BINDS {
            self.binds.remove(0);
            self.dropped += 1;
        }
        self.binds.push(bind);
    }

    /// Guard B/C: the latest bind of `wrapper` takes the event.
    pub(crate) fn plane(&mut self, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
        match self.binds.iter_mut().rev().find(|b| b.wrapper == wrapper) {
            Some(bind) => bind.plane(kind, record, word, index),
            None => self.orphans.push(format!("plane {index} of wrapper {wrapper:#x} word {word:#x} record {record:#x}")),
        }
    }

    /// One plane per table-B slot of the pass, paired by the authored slot word
    /// (`word >> 2 == slot`); the last bind of a slot wins, as in the console
    /// slot table. Result in stock bind order.
    pub(crate) fn select(&self, slots: &[SlotKey]) -> Result<Selection> {
        let b: Vec<SlotKey> = slots.iter().filter(|k| k.table == Table::B).copied().collect();
        // slot -> (bind, plane, word)
        let mut latest: HashMap<u16, (usize, u32, u16)> = HashMap::new();
        for (i, bind) in self.binds.iter().enumerate() {
            for (p, &word) in bind.words.iter().enumerate().take(usize::from(bind.planes).min(WORDS)) {
                if word != 0 {
                    latest.insert(word >> 2, (i, p as u32, word));
                }
            }
        }
        let summary = || self.binds.iter().map(NullBind::describe).collect::<Vec<_>>();
        let mut planes = Vec::new();
        for key in &b {
            let &(i, p, word) = latest.get(&key.slot).with_context(|| {
                format!("Scaleform pass slot {key:?} is named by no recorded 01A22D20 bind (binds {:x?})", summary())
            })?;
            let bind = &self.binds[i];
            if let Some(fault) = &bind.fault {
                bail!("Scaleform null-context texture bind refused: {fault} ({})", bind.describe());
            }
            let record = bind.outcome(p).with_context(|| {
                format!("Scaleform plane {p} (word {word:#x}, slot {key:?}) has no 01A22D20 guard B/C report ({})", bind.describe())
            })?;
            let plane = if record == 0 { Plane::Cleared } else { Plane::Record(record) };
            planes.push(Selected { bind: i, plane_index: p, key: *key, word, plane });
        }
        planes.sort_by_key(|s| (s.bind, s.plane_index));
        let unpaired = self
            .binds
            .iter()
            .enumerate()
            .filter(|(i, _)| !planes.iter().any(|s| s.bind == *i))
            .map(|(_, bind)| bind.describe())
            .collect();
        Ok(Selection { planes, unpaired })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Plane {
    /// The sampled view record stock resolved (static or provider plane).
    Record(usize),
    /// Stock resolved no record and cleared the slot (guard C).
    Cleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selected {
    pub bind: usize,
    pub plane_index: u32,
    pub key: SlotKey,
    pub word: u16,
    pub plane: Plane,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub planes: Vec<Selected>,
    /// Binds none of the pass's slots names (dropped, logged once).
    pub unpaired: Vec<String>,
}

/// Op 15 tap: record one bind on this thread.
pub(crate) fn tap_entry(mem: &impl Mem, wrapper: usize, first: u32) {
    let bind = begin(mem, wrapper, first);
    PENDING.with_borrow_mut(|pending| pending.push(bind));
}

/// Guard B/C event; recorded on this thread's binds.
pub(crate) fn plane_event(kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
    PENDING.with_borrow_mut(|pending| pending.plane(kind, wrapper, record, word, index));
}

/// The submit: every bind recorded on this thread since the previous submit, consumed.
pub(crate) fn take() -> NullDraw {
    PENDING.with_borrow_mut(std::mem::take)
}

/// A live-context submit: binds it published into the console context are not ours.
pub(crate) fn discard() {
    let draw = take();
    log_dropped("live-context submit", &draw, draw.binds.iter().map(NullBind::describe));
}

/// Log once what a submit drops unconsumed (binds of other callers, overflow, orphans).
pub(crate) fn log_dropped(at: &str, draw: &NullDraw, unpaired: impl Iterator<Item = String>) {
    for bind in unpaired {
        sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 bind dropped unconsumed", hash(&bind), || {
            format!("SkylineVice sf texture bind dropped at the {at}: {bind}; continues")
        });
    }
    if draw.dropped != 0 {
        sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 bind window overflow", 0, || {
            format!("SkylineVice sf texture binds: {} oldest dropped before the {at} (window {MAX_BINDS}); continues", draw.dropped)
        });
    }
    for orphan in &draw.orphans {
        sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 plane report without its bind", hash(orphan), || {
            format!("SkylineVice sf texture {orphan} reported without a recorded bind (dropped at the {at}); continues")
        });
    }
}

/// Log keys by the wrapper's described words, not its address (bounded).
fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let words = text.split("words").nth(1).unwrap_or(text);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    words.hash(&mut h);
    h.finish()
}

/// The native inputs of one sampled table-B slot of a null-context draw.
pub(crate) struct NullTextureArm {
    pub key: SlotKey,
    pub wrapper: usize,
    pub record: usize,
    pub word: u16,
    pub binding: crate::startup_reader_chokes::NativeBinding,
    pub lease: crate::startup_reader_chokes::Lease,
}

/// The draw-uniform sampler of a textured null-context draw.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UniformSampler {
    pub manager: usize,
    pub selector: u8,
    pub id: u32,
    pub spec: crate::startup_state_registry::SamplerSpec,
}

/// The sampler-bank selector holding `id` (`[manager+1E8+4*s]`, six entries).
pub(crate) fn selector_of(bank: [u32; 6], id: u32) -> Option<u8> {
    bank.iter().position(|&v| v == id).map(|s| s as u8)
}

/// Resolve the paired planes of this draw to their native sampled images (same
/// identity checks as the live route's `textured`) and the draw-uniform sampler
/// stock left in `[HAL+9B50]`.
///
/// # Safety
/// `hal` and the recorded addresses are live title objects of the current draw.
pub(crate) unsafe fn arm(image: usize, hal: usize, draw: &NullDraw, slots: &[SlotKey]) -> Result<(Vec<NullTextureArm>, std::result::Result<UniformSampler, String>)> {
    use super::{plane_owner_of_record, rd, resolve_plane_native, sampler_manager};
    let selection = draw.select(slots)?;
    log_dropped("null-context submit", draw, selection.unpaired.iter().cloned());
    let mut arms = Vec::new();
    let mut manager = None;
    for s in &selection.planes {
        let bind = &draw.binds[s.bind];
        let at = format!("wrapper {:#x} plane {} word {:#x} slot {:?}", bind.wrapper, s.plane_index, s.word, s.key);
        let record = match s.plane {
            Plane::Record(record) => record,
            Plane::Cleared => {
                // Stock cleared the slot (every provider returned 0): bind nothing.
                sv_core::startup_guard_log::observe_once("Scaleform plane without a record", u64::from(s.word), || {
                    format!("SkylineVice sf texture: 01A22D20 resolved no record for {at} (slot cleared, nothing bound); continues")
                });
                continue;
            }
        };
        unsafe {
            let published = plane_owner_of_record(image, record).with_context(|| {
                let backing_field: usize = rd(record + 8);
                let dump = super::keyed_plane::backing_dump(backing_field);
                format!("{} ({at})", super::keyed_plane::unknown_owner_message(record, backing_field, &dump))
            })?;
            let (_, lease, binding) = resolve_plane_native(image, published).with_context(|| at.clone())?;
            let m = sampler_manager(image, hal, bind.wrapper).with_context(|| at.clone())?;
            ensure!(manager.is_none_or(|x| x == m), "Scaleform binds of one draw name two sampler banks ({at})");
            manager = Some(m);
            arms.push(NullTextureArm { key: s.key, wrapper: bind.wrapper, record, word: s.word, binding, lease });
        }
    }
    let manager = manager.context("Scaleform textured draw resolved no sampled plane")?;
    // r302: the draw-uniform sampler is only needed by plans that index the global sampler
    // bank; a sampler-less (texel fetch) plan must not be refused by this lookup, so its
    // failure is carried and surfaced by `native_draw` for sampler plans only.
    let sampler = unsafe { uniform_sampler_of(hal, manager) }.map_err(|e| format!("{e:#}"));
    Ok((arms, sampler))
}

unsafe fn uniform_sampler_of(hal: usize, manager: usize) -> Result<UniformSampler> {
    use super::{rd, sampler_spec};
    unsafe {
        let id = rd::<u32>(hal + HAL_SAMPLER_WORD);
        ensure!(
            id < crate::startup_state_registry::SAMPLER_SLOTS,
            "Scaleform draw-uniform sampler id {id} at [HAL+9B50] is outside the bank"
        );
        let bank: [u32; 6] = std::array::from_fn(|s| rd::<u32>(manager + 0x1E8 + 4 * s));
        let selector = selector_of(bank, id)
            .with_context(|| format!("Scaleform sampler id {id} at [HAL+9B50] is not in manager {manager:#x} bank {bank:?}"))?;
        let (_, spec) = sampler_spec(u16::from(selector));
        Ok(UniformSampler { manager, selector, id, spec })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Map(HashMap<usize, u8>);
    impl Map {
        fn put(&mut self, at: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.0.insert(at + i, *b);
            }
        }
        fn wrapper(&mut self, wrapper: usize, planes: u8, words: &[(usize, u16)]) {
            self.put(wrapper + 0x45, &[planes]);
            for &(i, w) in words {
                self.put(wrapper + 0x98 + 2 * i, &w.to_le_bytes());
            }
        }
    }
    impl Mem for Map {
        fn u16(&self, at: usize) -> u16 {
            u16::from_le_bytes(std::array::from_fn(|i| *self.0.get(&(at + i)).unwrap_or(&0)))
        }
        fn u8(&self, at: usize) -> u8 {
            *self.0.get(&at).unwrap_or(&0)
        }
    }

    const FILL_WRAPPER: usize = 0x11_15b8_0f20;
    const SECONDARY: usize = 0x11_15b7_ed10;
    const DEPTH_WRAPPER: usize = 0x11_15b9_1000;
    const TYPED: usize = 0x11_15ba_2000;
    const RECORD: usize = 0x10_2351_5460;
    const SEC_RECORD: usize = 0x10_2351_7000;
    // r290/r291a: the scene depth sampled record a provider (0523EB20) returns.
    const DEPTH_RECORD: usize = 0x10_055d_8860;

    fn b(slot: u16, dword: u16) -> SlotKey {
        SlotKey { stage: 1, table: Table::B, slot, dword }
    }
    fn f(slot: u16, dword: u16) -> SlotKey {
        SlotKey { stage: 1, table: Table::F, slot, dword }
    }
    fn word(slot: u16) -> u16 {
        (slot << 2) | 1
    }

    enum Ev {
        /// 01A22D20 entry: wrapper, first slot.
        Bind(usize, u32),
        /// Guard B (record != 0) or C (record == 0): wrapper, record, word, plane index.
        Plane(usize, usize, u16, u32),
    }

    fn run(m: &Map, events: &[Ev]) -> NullDraw {
        let mut draw = NullDraw::default();
        for e in events {
            match *e {
                Ev::Bind(w, first) => draw.push(begin(m, w, first)),
                Ev::Plane(w, r, word, i) => draw.plane(if r == 0 { 2 } else { 1 }, w, r, word, i),
            }
        }
        draw
    }

    fn records(sel: &Selection) -> Vec<(SlotKey, Plane)> {
        sel.planes.iter().map(|s| (s.key, s.plane)).collect()
    }

    #[test]
    fn two_wrappers_pair_by_slot_word_in_bind_order() {
        // r249 technique 6: slots B 318 dword 2 / B 319 dword 6; the fill names 319, the secondary 318.
        let mut m = Map::default();
        m.wrapper(FILL_WRAPPER, 1, &[(0, word(319))]);
        m.wrapper(SECONDARY, 1, &[(1, word(318))]);
        let draw = run(&m, &[
            Ev::Bind(FILL_WRAPPER, 0),
            Ev::Plane(FILL_WRAPPER, RECORD, word(319), 0),
            Ev::Bind(SECONDARY, 1),
            Ev::Plane(SECONDARY, SEC_RECORD, word(318), 0),
        ]);
        let sel = draw.select(&[b(318, 2), b(319, 6), f(25, 0)]).unwrap();
        assert_eq!(records(&sel), vec![(b(319, 6), Plane::Record(RECORD)), (b(318, 2), Plane::Record(SEC_RECORD))]);
        assert_eq!(sel.planes.iter().map(|s| s.bind).collect::<Vec<_>>(), vec![0, 1]);
        assert!(sel.unpaired.is_empty());
        // a one-slot pass takes its slot and leaves the other bind unpaired
        let sel = draw.select(&[b(319, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(319, 6), Plane::Record(RECORD))]);
        assert_eq!(sel.unpaired.len(), 1);
    }

    #[test]
    fn three_wrappers_last_bind_of_a_slot_wins() {
        // A typed-surface caller binds slot 342 first; the fill route then binds 342 and 343
        // through two wrappers (01A1F8F3 / 01A1F99A). The later bind of 342 replaces the first.
        let mut m = Map::default();
        m.wrapper(TYPED, 1, &[(0, word(342))]);
        m.wrapper(FILL_WRAPPER, 1, &[(2, word(342))]);
        m.wrapper(DEPTH_WRAPPER, 1, &[(3, word(343))]);
        let draw = run(&m, &[
            Ev::Bind(TYPED, 0),
            Ev::Plane(TYPED, 0x10_0000_1000, word(342), 0),
            Ev::Bind(FILL_WRAPPER, 2),
            Ev::Plane(FILL_WRAPPER, RECORD, word(342), 0),
            Ev::Bind(DEPTH_WRAPPER, 3),
            Ev::Plane(DEPTH_WRAPPER, DEPTH_RECORD, word(343), 0),
        ]);
        let sel = draw.select(&[b(342, 2), b(343, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(342, 2), Plane::Record(RECORD)), (b(343, 6), Plane::Record(DEPTH_RECORD))]);
        assert_eq!(sel.planes.iter().map(|s| s.bind).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(sel.unpaired.len(), 1, "{:?}", sel.unpaired);
    }

    #[test]
    fn dynamic_plane_takes_the_provider_record_or_binds_nothing() {
        // The depth-based draw (r291a): pass slots B 342 dword 2 / B 343 dword 6. The second
        // wrapper's plane has no static backing; guard B reports the provider's record (R12).
        let mut m = Map::default();
        m.wrapper(FILL_WRAPPER, 1, &[(0, word(342))]);
        m.wrapper(DEPTH_WRAPPER, 1, &[(1, word(343))]);
        let events = |depth: usize| vec![
            Ev::Bind(FILL_WRAPPER, 0),
            Ev::Plane(FILL_WRAPPER, RECORD, word(342), 0),
            Ev::Bind(DEPTH_WRAPPER, 1),
            Ev::Plane(DEPTH_WRAPPER, depth, word(343), 0),
        ];
        let sel = run(&m, &events(DEPTH_RECORD)).select(&[b(342, 2), b(343, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(342, 2), Plane::Record(RECORD)), (b(343, 6), Plane::Record(DEPTH_RECORD))]);
        // every provider returned 0: guard C cleared the slot, nothing is bound for it
        let sel = run(&m, &events(0)).select(&[b(342, 2), b(343, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(342, 2), Plane::Record(RECORD)), (b(343, 6), Plane::Cleared)]);
    }

    #[test]
    fn wrapper_with_no_matching_slot_is_unpaired_and_a_missing_slot_is_named() {
        let mut m = Map::default();
        m.wrapper(FILL_WRAPPER, 1, &[(0, word(319))]);
        m.wrapper(TYPED, 1, &[(0, word(12))]);
        let draw = run(&m, &[
            Ev::Bind(TYPED, 0),
            Ev::Plane(TYPED, 0x10_0000_1000, word(12), 0),
            Ev::Bind(FILL_WRAPPER, 0),
            Ev::Plane(FILL_WRAPPER, RECORD, word(319), 0),
        ]);
        let sel = draw.select(&[b(319, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(319, 6), Plane::Record(RECORD))]);
        assert_eq!(sel.unpaired, vec![draw.binds[0].describe()]);
        // r291a: a slot no bind names is a named refusal
        let e = format!("{:#}", draw.select(&[b(342, 2), b(343, 6)]).unwrap_err());
        assert!(e.contains("named by no recorded 01A22D20 bind"), "{e}");
        // a pass without table-B slots takes nothing
        assert!(draw.select(&[f(3, 0)]).unwrap().planes.is_empty());
    }

    #[test]
    fn plane_reports_pair_by_wrapper_and_entry_word() {
        let mut m = Map::default();
        m.wrapper(FILL_WRAPPER, 1, &[(0, word(319))]);
        m.wrapper(SECONDARY, 1, &[(1, word(318))]);
        // nested: a provider of the fill bind binds the secondary before the fill's report
        let draw = run(&m, &[
            Ev::Bind(FILL_WRAPPER, 0),
            Ev::Bind(SECONDARY, 1),
            Ev::Plane(SECONDARY, SEC_RECORD, word(318), 0),
            Ev::Plane(FILL_WRAPPER, RECORD, word(319), 0),
        ]);
        let sel = draw.select(&[b(318, 2), b(319, 6)]).unwrap();
        assert_eq!(records(&sel), vec![(b(319, 6), Plane::Record(RECORD)), (b(318, 2), Plane::Record(SEC_RECORD))]);
        // a report whose word is not the entry word faults that bind, named at the draw
        let draw = run(&m, &[Ev::Bind(FILL_WRAPPER, 0), Ev::Plane(FILL_WRAPPER, RECORD, word(5), 0)]);
        let e = format!("{:#}", draw.select(&[b(319, 6)]).unwrap_err());
        assert!(e.contains("does not pair"), "{e}");
        // a bind without any report (live legacy context) is named, not guessed
        let draw = run(&m, &[Ev::Bind(FILL_WRAPPER, 0)]);
        let e = format!("{:#}", draw.select(&[b(319, 6)]).unwrap_err());
        assert!(e.contains("no 01A22D20 guard B/C report"), "{e}");
        // a report for an unrecorded wrapper is kept as an orphan
        let draw = run(&m, &[Ev::Plane(SECONDARY, SEC_RECORD, word(318), 0)]);
        assert_eq!(draw.orphans.len(), 1);
    }

    #[test]
    fn entry_reads_words_from_the_first_slot_and_the_window_is_bounded() {
        let mut m = Map::default();
        // first slot 2: plane 0 is word 2, plane 1 word 3, plane 2 is past the four words
        m.wrapper(FILL_WRAPPER, 3, &[(2, word(40)), (3, word(41))]);
        let bind = begin(&m, FILL_WRAPPER, 2);
        assert_eq!((bind.planes, bind.words), (3, [word(40), word(41), 0, 0]));
        assert!(begin(&m, 0, 0).fault.is_some());
        let mut draw = NullDraw::default();
        for _ in 0..MAX_BINDS + 3 {
            draw.push(begin(&m, FILL_WRAPPER, 2));
        }
        assert_eq!((draw.binds.len(), draw.dropped), (MAX_BINDS, 3));
    }

    #[test]
    fn uniform_sampler_selector_comes_from_the_bank() {
        assert_eq!(selector_of([7, 8, 9, 10, 11, 12], 10), Some(3));
        assert_eq!(selector_of([7, 8, 9, 10, 11, 12], 13), None);
    }
}
