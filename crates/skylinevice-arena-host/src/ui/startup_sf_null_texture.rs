//! r124 / r295 / r321: the texture inputs of a Scaleform draw on the null-context route.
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
//!   authored slot words `u16 [wrapper+0x98+2*(first+p)]` for `first + p <= 3`.
//!   Since r321 this bind window only drives logging.
//! * guard B / C of `01A22D20` (null legacy context, `skylinevice_sf_texture_plane`):
//!   R12 = the plane's sampled view record stock would publish into
//!   `[ctx+0x40+slot*8]`, whichever way stock found it: a static plane
//!   (`[[entry]+0x28]`, `01A22E17`) or a dynamic one, the first nonzero result of
//!   the manager's providers (`01A22F5C..01A22FC8`, e.g. `0523EB20` for the scene
//!   depth). RBX = slot word, R14 = plane index; C reports a cleared slot.
//!
//! r321 (G2): stock's context slot `ctx+0x40+8*(word>>2)` is per thread (the
//! context is `fs:[0]-0x28`) and persists across draws until a later bind stores
//! another record into it (01A22D20.c:331-335) or clears it (:346-350); a word of 0
//! touches nothing (:329, :344). [`SlotTable`] mirrors that table per thread from
//! every guard B / C report and is never discarded at a submit. A draw resolves
//! each table-B slot of its pass from it: a published record goes to its native
//! owner (generation-checked at use; a retired owner stays a named refusal), a
//! slot stock cleared and a slot never published both bind the shared zero image
//! (stock reads a null T#, i.e. zeros) and are logged once.
//!
//! The draw-uniform user words are not a bind input: every bind route stores its
//! bank sampler id into `[HAL+9B50+4*i]` and the count into `[HAL+9B60]`
//! (`01A20549`, `01A2194D`, `08CF5660`), and the draw copies them to the pass value
//! base (01A1FFA0.c:1562-1637). Plans that index the sampler bank resolve the bank
//! of `[[HAL+2560]+9E80]` ([`SamplerBank`]); no other plan touches it (G4).

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, bail, ensure};
use ash::vk;

use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
use crate::startup_reader_draws::{SlotKey, Table};
use sv_prim::bind_tables::{Domain, entries::bind_ui_plane};

/// Plane words the stock loop can read (`first + p <= 3`, `01A22E22`).
const WORDS: usize = 4;
/// Binds kept on one thread between two submits (oldest dropped first; logging only).
const MAX_BINDS: usize = 64;
/// `[HAL+9B50]`: the first user word the binds store (a bank sampler id).
pub(crate) const HAL_SAMPLER_WORD: usize = 0x9B50;
/// `[HAL+9B60]`: how many words from `[HAL+9B50]` the draw publishes.
pub(crate) const HAL_WORD_COUNT: usize = 0x9B60;
/// The 16-dword user-data mirror bounds what a draw can publish.
const MAX_USER_WORDS: u32 = 16;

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
    /// A recording inconsistency (logged once at the next submit).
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
    /// r321: this thread's mirror of the console slot table `ctx+0x40+8*slot`.
    static SLOTS: RefCell<SlotTable<Option<super::SampledPlane>>> = RefCell::new(SlotTable::default());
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

    fn names_any(&self, slots: &[u16]) -> bool {
        self.words.iter().take(usize::from(self.planes).min(WORDS)).any(|&w| w != 0 && slots.contains(&(w >> 2)))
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

    /// Guard B/C: the latest bind of `wrapper` takes the event (logging window).
    pub(crate) fn plane(&mut self, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
        match self.binds.iter_mut().rev().find(|b| b.wrapper == wrapper) {
            Some(bind) => bind.plane(kind, record, word, index),
            None => self.orphans.push(format!("plane {index} of wrapper {wrapper:#x} word {word:#x} record {record:#x}")),
        }
    }

    /// Binds of the window no table-B slot of the pass names (logged once).
    pub(crate) fn unpaired(&self, slots: &[SlotKey]) -> Vec<String> {
        let b: Vec<u16> = slots.iter().filter(|k| k.table == Table::B).map(|k| k.slot).collect();
        self.binds.iter().filter(|bind| !bind.names_any(&b)).map(NullBind::describe).collect()
    }
}

// ------------------------------------------------------------------ G2: persistent slot table

/// What stock left in `ctx+0x40+8*slot` after the last 01A22D20 that touched it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SlotEntry<O> {
    /// Guard B: the record stock stored, with the native owner resolved at the store.
    Published { record: usize, wrapper: usize, word: u16, plane: u32, owner: O },
    /// Guard C: stock zeroed the slot (every provider returned 0).
    Cleared { wrapper: usize, word: u16, plane: u32 },
}

/// Per-thread mirror of the console slot table (`slot = word >> 2`).
///
/// S3 BN-D: the ordered-UI context's native bind domain. `domain` is its class-0 table (record
/// identity per slot, dirty bits, the F1 change filter) as the native readers see it
/// (`bind_tables::Domain::entry` / `snapshot`); `slots` keeps the per-slot report payload the
/// Scaleform draw joins (wrapper, word, plane, resolved owner) and the cleared/never-published
/// distinction the zero-image log names. Both are written by every report, never at a submit.
pub(crate) struct SlotTable<O> {
    slots: HashMap<u16, SlotEntry<O>>,
    domain: Box<Domain>,
}

impl<O> Default for SlotTable<O> {
    fn default() -> Self {
        Self { slots: HashMap::new(), domain: Box::new(Domain::new()) }
    }
}

impl<O> std::fmt::Debug for SlotTable<O>
where
    O: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlotTable").field("slots", &self.slots).field("dirty", &self.domain.dirty).finish()
    }
}

/// Why a table-B slot of a draw binds the shared zero image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZeroSlot {
    /// Stock cleared the slot (guard C); the T# it leaves is null.
    Cleared { wrapper: usize, word: u16 },
    /// No 01A22D20 on this thread has published the slot yet.
    NeverPublished,
}

/// The table's answer for one table-B slot of a draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Resolved<O> {
    Bound { key: SlotKey, record: usize, wrapper: usize, word: u16, plane: u32, owner: O },
    Zero { key: SlotKey, why: ZeroSlot },
}

impl<O: Clone> SlotTable<O> {
    /// Guard B (`kind` 1) / C (`kind` 2): the store (01A22D20.c:331-335) or clear
    /// (:346-350) of `ctx+0x40+8*(word>>2)`; last report wins. Word 0 touches no
    /// slot (:329 / :344). `owner` runs only for a store. Returns whether a slot changed.
    pub(crate) fn report(&mut self, kind: u32, wrapper: usize, record: usize, word: u16, plane: u32, owner: impl FnOnce() -> O) -> bool {
        if word == 0 {
            return false;
        }
        let entry = match kind {
            1 if record != 0 => SlotEntry::Published { record, wrapper, word, plane, owner: owner() },
            1 | 2 => SlotEntry::Cleared { wrapper, word, plane },
            _ => return false,
        };
        let bound = match entry {
            SlotEntry::Published { record, .. } => record,
            SlotEntry::Cleared { .. } => 0,
        };
        // The UI domain's class-0 slot (graphics only, F1 change filter). A word past the native
        // table keeps the payload only (logged once; stock would have written a neighbouring table).
        if let Err(error) = bind_ui_plane(&mut self.domain, word, bound, None) {
            sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 slot outside the native table", u64::from(word), || {
                format!("SkylineVice sf texture: word {word:#x}: {error:#}; the slot payload is kept, the native UI domain is not updated; continues")
            });
        }
        self.slots.insert(word >> 2, entry);
        true
    }

    /// The ordered-UI context's native bind domain (class-0 = this table).
    #[allow(dead_code)] // read by the native UI draw once S5's dispatcher owns it
    pub(crate) fn domain(&self) -> &Domain {
        &self.domain
    }

    #[cfg(test)]
    pub(crate) fn get(&self, slot: u16) -> Option<&SlotEntry<O>> {
        self.slots.get(&slot)
    }

    /// Every table-B slot of the pass, in pass order, from the persistent table.
    pub(crate) fn resolve(&self, slots: &[SlotKey]) -> Vec<Resolved<O>> {
        slots
            .iter()
            .filter(|k| k.table == Table::B)
            .map(|&key| match self.slots.get(&key.slot) {
                Some(SlotEntry::Published { record, wrapper, word, plane, owner }) => Resolved::Bound {
                    key,
                    record: *record,
                    wrapper: *wrapper,
                    word: *word,
                    plane: *plane,
                    owner: owner.clone(),
                },
                Some(SlotEntry::Cleared { wrapper, word, .. }) => Resolved::Zero { key, why: ZeroSlot::Cleared { wrapper: *wrapper, word: *word } },
                None => Resolved::Zero { key, why: ZeroSlot::NeverPublished },
            })
            .collect()
    }
}

/// Op 15 tap: record one bind on this thread.
pub(crate) fn tap_entry(mem: &impl Mem, wrapper: usize, first: u32) {
    let bind = begin(mem, wrapper, first);
    PENDING.with_borrow_mut(|pending| pending.push(bind));
}

/// Guard B/C event: the logging window and this thread's slot table.
///
/// # Safety
/// `record` is the live sampled view record of the synchronous 01A22D20 call.
pub(crate) unsafe fn plane_event(image: usize, kind: u32, wrapper: usize, record: usize, word: u16, index: u32) {
    PENDING.with_borrow_mut(|pending| pending.plane(kind, wrapper, record, word, index));
    if !matches!(kind, 1 | 2) {
        sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 unknown plane event", u64::from(kind), || {
            format!("SkylineVice sf texture: plane event {kind} (wrapper {wrapper:#x} word {word:#x}) leaves the slot table unchanged; continues")
        });
        return;
    }
    // The owner is resolved outside the table borrow (it reads registries).
    let owner = if kind == 1 && record != 0 && word != 0 { unsafe { super::plane_owner_of_record(image, record) } } else { None };
    SLOTS.with_borrow_mut(|table| table.report(kind, wrapper, record, word, index, || owner));
}

/// The submit: every bind recorded on this thread since the previous submit, consumed.
/// The persistent slot table is not touched.
pub(crate) fn take() -> NullDraw {
    PENDING.with_borrow_mut(std::mem::take)
}

/// A live-context submit: binds it published into the console context are not ours.
pub(crate) fn discard() {
    let draw = take();
    log_dropped("live-context submit", &draw, draw.binds.iter().map(NullBind::describe));
}

/// Log once what a submit drops unconsumed (binds of other callers, overflow, orphans, faults).
pub(crate) fn log_dropped(at: &str, draw: &NullDraw, unpaired: impl Iterator<Item = String>) {
    for bind in unpaired {
        sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 bind dropped unconsumed", hash(&bind), || {
            format!("SkylineVice sf texture bind not named by the pass at the {at}: {bind}; its slots stay in the thread's slot table; continues")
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
    for bind in &draw.binds {
        if let Some(fault) = &bind.fault {
            sv_core::startup_guard_log::observe_once("Scaleform 01A22D20 bind window fault", hash(fault), || {
                format!("SkylineVice sf texture bind window: {fault} ({}); the slot table follows the reported word; continues", bind.describe())
            });
        }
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
    pub binding: NativeBinding,
    pub lease: Lease,
}

/// The table-B slots of one draw: native planes and slots that bind the zero image.
pub(crate) struct Arms {
    pub arms: Vec<NullTextureArm>,
    pub zero: Vec<(SlotKey, ZeroSlot)>,
}

/// Log key and text of a slot bound to the zero image (observe_once dedupes by key).
pub(crate) fn zero_log(key: SlotKey, technique: &str, why: ZeroSlot) -> (u64, String) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (key.slot, key.dword, technique, matches!(why, ZeroSlot::NeverPublished)).hash(&mut h);
    let text = match why {
        ZeroSlot::Cleared { wrapper, word } => format!(
            "SkylineVice sf texture: slot {key:?} of {technique} was cleared by stock 01A22D20 (wrapper {wrapper:#x} word {word:#x}, no record); binds the shared zero image (stock reads a null T#); continues"
        ),
        ZeroSlot::NeverPublished => format!(
            "SkylineVice sf texture: slot {key:?} of {technique} was never published on this thread; binds the shared zero image (stock reads a null T#); continues"
        ),
    };
    (h.finish(), text)
}

/// Split the table's answer into native arms (through `native`) and zero slots.
/// A bound record whose owner cannot be served (retired, unknown) is `native`'s
/// named refusal: binding a dead image would be wrong.
pub(crate) fn arms_from<O>(
    resolved: Vec<Resolved<O>>,
    technique: &str,
    mut native: impl FnMut(&O, usize, &str) -> Result<(Lease, NativeBinding)>,
    mut log: impl FnMut(u64, String),
) -> Result<Arms> {
    let mut out = Arms { arms: vec![], zero: vec![] };
    for r in resolved {
        match r {
            Resolved::Bound { key, record, wrapper, word, plane, owner } => {
                let at = format!("wrapper {wrapper:#x} plane {plane} word {word:#x} slot {key:?}");
                let (lease, binding) = native(&owner, record, &at).with_context(|| at.clone())?;
                out.arms.push(NullTextureArm { key, wrapper, record, word, binding, lease });
            }
            Resolved::Zero { key, why } => {
                let (k, text) = zero_log(key, technique, why);
                log(k, text);
                out.zero.push((key, why));
            }
        }
    }
    Ok(out)
}

/// Resolve the table-B slots of this draw from the thread's slot table.
///
/// # Safety
/// The recorded records are title objects of the current thread's binds.
pub(crate) unsafe fn arm(image: usize, draw: &NullDraw, slots: &[SlotKey], technique: &str) -> Result<Arms> {
    use super::{plane_owner_of_record, rd, resolve_plane_native};
    log_dropped("null-context submit", draw, draw.unpaired(slots).into_iter());
    let resolved = SLOTS.with_borrow(|table| table.resolve(slots));
    arms_from(
        resolved,
        technique,
        |owner, record, at| unsafe {
            // Resolved at the store; a record stock stored before its native owner
            // existed is resolved now.
            let published = match owner {
                Some(published) => *published,
                None => plane_owner_of_record(image, record).with_context(|| {
                    let backing_field: usize = rd(record + 8);
                    let dump = super::keyed_plane::backing_dump(backing_field);
                    format!("{} ({at})", super::keyed_plane::unknown_owner_message(record, backing_field, &dump))
                })?,
            };
            // Generation-checked: a retired owner is a named refusal.
            let (_, lease, binding) = resolve_plane_native(image, published)?;
            Ok((lease, binding))
        },
        |key, text| sv_core::startup_guard_log::observe_once("Scaleform pass slot bound to the zero image", key, || text),
    )
}

// ------------------------------------------------------------------ G3/G4: user words and the sampler bank

/// The words stock copies into the pass's user dwords: `[HAL+9B60]` words from `[HAL+9B50]`.
///
/// # Safety
/// `hal` is the live HAL of the current draw.
pub(crate) unsafe fn hal_user_words(hal: usize) -> Vec<u32> {
    unsafe {
        let count = (hal as *const u8).add(HAL_WORD_COUNT).cast::<u32>().read_unaligned();
        if count > MAX_USER_WORDS {
            sv_core::startup_guard_log::observe_once("Scaleform HAL user word count", u64::from(count), || {
                format!("SkylineVice sf-hal: [HAL+9B60] = {count} exceeds the {MAX_USER_WORDS}-dword user mirror; the first {MAX_USER_WORDS} are published; continues")
            });
        }
        (0..count.min(MAX_USER_WORDS) as usize)
            .map(|i| (hal as *const u8).add(HAL_SAMPLER_WORD + 4 * i).cast::<u32>().read_unaligned())
            .collect()
    }
}

/// The six-entry sampler bank (`[manager+1E8+4*s]`) the HAL words index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SamplerBank {
    pub manager: usize,
    pub ids: [u32; 6],
}

impl SamplerBank {
    /// Selector and registry spec of bank sampler `id`, if the bank holds it.
    pub(crate) fn spec_of(&self, id: u32) -> Option<(u8, crate::startup_state_registry::SamplerSpec)> {
        if id >= crate::startup_state_registry::SAMPLER_SLOTS {
            return None;
        }
        let selector = selector_of(self.ids, id)?;
        Some((selector, super::sampler_spec(u16::from(selector)).1))
    }
}

/// The bank of the HAL renderer's manager (G4: only for plans that index the bank).
///
/// # Safety
/// `hal` is the live HAL of the current draw.
pub(crate) unsafe fn hal_sampler_bank(image: usize, hal: usize) -> Result<SamplerBank> {
    unsafe {
        let manager = super::hal_sampler_manager(image, hal)?;
        let ids: [u32; 6] = std::array::from_fn(|s| super::rd::<u32>(manager + 0x1E8 + 4 * s));
        Ok(SamplerBank { manager, ids })
    }
}

/// The sampler-bank selector holding `id` (`[manager+1E8+4*s]`, six entries).
pub(crate) fn selector_of(bank: [u32; 6], id: u32) -> Option<u8> {
    bank.iter().position(|&v| v == id).map(|s| s as u8)
}

// ------------------------------------------------------------------ the shared zero image

/// Native image key: (dimension, arrayed, component type) of the reflected sampled image.
type ZeroKey = (u8, bool, u8);
static ZERO_IMAGES: Mutex<Option<HashMap<ZeroKey, Arc<crate::startup_default_textures::DefaultTexture>>>> = Mutex::new(None);
pub(crate) const ZERO_IMAGE_OWNER: &str = "sf.zero_image";

/// Shape and format of the 1x1 zero image a reflected sampled image accepts:
/// the view type must match the OpTypeImage dimension/arrayed-ness and the format's
/// numeric type its sampled type (VUID-vkCmdDrawIndexed-viewType-07752, -format-07753);
/// the descriptor itself must be valid because the shader accesses it (-None-08114).
pub(crate) fn zero_shape(kind: &sv_shader::DescKind) -> Result<(ZeroKey, crate::startup_default_textures::SampledDefaultTextureShape, vk::Format, u32)> {
    use crate::startup_default_textures::SampledDefaultTextureShape as S;
    use sv_shader::{Comp, DescKind, ImageDim};
    let DescKind::SampledImage { dim, arrayed, ms, comp } = kind else {
        bail!("Scaleform zero slot reflected as {kind:?}, not a sampled image");
    };
    ensure!(!ms, "Scaleform zero slot is a multisampled image (no shared zero image is served)");
    let (shape, d) = match (dim, arrayed) {
        (ImageDim::D1, false) => (S::D1, 0),
        (ImageDim::D2, false) => (S::D2, 1),
        (ImageDim::D2, true) => (S::D2Array(1), 1),
        (ImageDim::D3, false) => (S::D3, 2),
        (ImageDim::Cube, false) => (S::Cube, 3),
        (ImageDim::Cube, true) => (S::CubeArray(1), 3),
        (dim, arrayed) => bail!("Scaleform zero slot {dim:?} arrayed {arrayed} has no shared zero image shape"),
    };
    let (format, c) = match comp {
        Comp::Float => (vk::Format::R8G8B8A8_UNORM, 0),
        Comp::Uint => (vk::Format::R8G8B8A8_UINT, 1),
        Comp::Sint => bail!("Scaleform zero slot samples a signed-integer image (no shared zero image format)"),
    };
    let layers = match shape {
        S::Cube | S::CubeArray(_) => 6,
        _ => 1,
    };
    Ok(((d, *arrayed, c), shape, format, layers))
}

/// The shared 1x1 zero image for a reflected sampled image, created once per shape
/// (zero texels, uploaded and fence-completed in SHADER_READ_ONLY_OPTIMAL) and
/// adopted into the image-layout tracker of `image` at every use.
pub(crate) fn zero_binding(image: usize, kind: &sv_shader::DescKind) -> Result<NativeBinding> {
    use crate::startup_default_textures::SampledDefaultTextureInput;
    let (key, shape, format, layers) = zero_shape(kind)?;
    let texture = {
        let mut images = ZERO_IMAGES.lock().map_err(|_| anyhow::anyhow!("Scaleform zero image lock poisoned"))?;
        let images = images.get_or_insert_with(HashMap::new);
        match images.get(&key) {
            Some(t) => t.clone(),
            None => {
                let pixels = vec![0u8; 4 * layers as usize];
                let mut done = crate::renderer_resources::upload_startup_default_texture(SampledDefaultTextureInput {
                    format,
                    extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
                    shape,
                    pixels: &pixels,
                })
                .context("upload the Scaleform zero image")?
                .wait()?;
                let t = Arc::new(done.pop().context("missing uploaded Scaleform zero image")?);
                images.insert(key, t.clone());
                t
            }
        }
    };
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: layers,
    };
    // The upload's last barrier left SHADER_READ_ONLY_OPTIMAL and its fence completed.
    // AG2: that upload executed on its own; an abort of the open frame recording keeps it.
    crate::startup_reader_chokes::outside_recording_journal(|| crate::startup_reader_chokes::adopt_layout(
        image,
        texture.image(),
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
        vk::AccessFlags2::SHADER_SAMPLED_READ,
    ))?;
    Ok(NativeBinding::Image {
        owner: ZERO_IMAGE_OWNER, dimensions: (range.level_count, range.layer_count),
        role: ImageRole::Sampled,
        image: texture.image(),
        view: texture.sampled_view(),
        format,
        extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        range,
        clear: None,
        lease: texture as Lease,
    })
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

    /// Owner stand-in: the record's generation at the store.
    type Owner = (usize, u32);

    /// A guard report with owner generation `generation`.
    fn report(t: &mut SlotTable<Owner>, wrapper: usize, record: usize, slot: u16, generation: u32) -> bool {
        t.report(if record == 0 { 2 } else { 1 }, wrapper, record, word(slot), 0, || (record, generation))
    }

    fn bound(r: &Resolved<Owner>) -> Option<usize> {
        match r {
            Resolved::Bound { record, .. } => Some(*record),
            Resolved::Zero { .. } => None,
        }
    }

    /// A fake native owner: live generations per record.
    fn native(live: &HashMap<usize, u32>) -> impl FnMut(&Owner, usize, &str) -> Result<(Lease, NativeBinding)> + '_ {
        move |&(record, generation), _, at| {
            ensure!(live.get(&record) == Some(&generation), "Scaleform backing generation is no longer live ({at})");
            let lease: Lease = Arc::new(());
            Ok((lease.clone(), NativeBinding::Image {
                owner: "test", role: ImageRole::Sampled, image: vk::Image::null(), view: vk::ImageView::null(), dimensions: (1, 1),
                format: vk::Format::R8G8B8A8_UNORM, extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
                usage: vk::ImageUsageFlags::SAMPLED,
                range: vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 },
                clear: None, lease,
            }))
        }
    }

    #[test]
    fn slot_persists_across_two_submits() {
        // The depth-based pass (B 342 dword 2 / B 343 dword 6): the scene depth slot is bound once.
        let mut t = SlotTable::<Owner>::default();
        assert!(report(&mut t, FILL_WRAPPER, RECORD, 342, 1));
        assert!(report(&mut t, DEPTH_WRAPPER, DEPTH_RECORD, 343, 1));
        let first = t.resolve(&[b(342, 2), b(343, 6), f(25, 0)]);
        assert_eq!(first.iter().map(bound).collect::<Vec<_>>(), vec![Some(RECORD), Some(DEPTH_RECORD)]);
        // The submit takes the bind window; the table is untouched by it.
        let mut window = NullDraw::default();
        window.push(NullBind { wrapper: FILL_WRAPPER, ..Default::default() });
        PENDING.with_borrow_mut(|p| *p = window);
        let _ = take();
        // Second draw: only the fill slot is rebound; 343 still holds the depth record.
        assert!(report(&mut t, FILL_WRAPPER, RECORD, 342, 1));
        let second = t.resolve(&[b(342, 2), b(343, 6)]);
        assert_eq!(second, first);
    }

    #[test]
    fn a_later_bind_overwrites_the_slot() {
        // A typed-surface caller binds 342 first; the fill later stores another record (last wins).
        let mut t = SlotTable::<Owner>::default();
        report(&mut t, TYPED, 0x10_0000_1000, 342, 1);
        report(&mut t, FILL_WRAPPER, RECORD, 342, 1);
        assert_eq!(t.resolve(&[b(342, 2)]).iter().map(bound).collect::<Vec<_>>(), vec![Some(RECORD)]);
        match t.get(342) {
            Some(SlotEntry::Published { wrapper, .. }) => assert_eq!(*wrapper, FILL_WRAPPER),
            other => panic!("{other:?}"),
        }
        // A word of 0 touches no slot (01A22D20.c:329 / :344).
        assert!(!t.report(1, SECONDARY, SEC_RECORD, 0, 0, || (SEC_RECORD, 1)));
        assert_eq!(t.resolve(&[b(342, 2)]).iter().map(bound).collect::<Vec<_>>(), vec![Some(RECORD)]);
    }

    #[test]
    fn a_stock_clear_binds_the_zero_image() {
        let mut t = SlotTable::<Owner>::default();
        report(&mut t, FILL_WRAPPER, RECORD, 342, 1);
        report(&mut t, DEPTH_WRAPPER, DEPTH_RECORD, 343, 1);
        // Every provider returned 0: guard C clears 343 (the earlier record is gone, as in stock).
        report(&mut t, DEPTH_WRAPPER, 0, 343, 0);
        let live = HashMap::from([(RECORD, 1), (DEPTH_RECORD, 1)]);
        let mut logs = vec![];
        let arms = arms_from(t.resolve(&[b(342, 2), b(343, 6)]), "depth_based technique 6.0", native(&live), |k, s| logs.push((k, s))).unwrap();
        assert_eq!(arms.arms.iter().map(|a| (a.key, a.record)).collect::<Vec<_>>(), vec![(b(342, 2), RECORD)]);
        assert_eq!(arms.zero, vec![(b(343, 6), ZeroSlot::Cleared { wrapper: DEPTH_WRAPPER, word: word(343) })]);
        assert_eq!(logs.len(), 1);
        assert!(logs[0].1.contains("cleared by stock 01A22D20") && logs[0].1.contains("zero image"), "{}", logs[0].1);
        // Every B slot cleared: still a draw (no refusal), all zero.
        report(&mut t, FILL_WRAPPER, 0, 342, 0);
        let arms = arms_from(t.resolve(&[b(342, 2), b(343, 6)]), "t", native(&live), |_, _| {}).unwrap();
        assert!(arms.arms.is_empty() && arms.zero.len() == 2);
    }

    #[test]
    fn a_never_published_slot_binds_the_zero_image_and_logs_once() {
        let t = SlotTable::<Owner>::default();
        let live = HashMap::new();
        let mut logs = vec![];
        for _ in 0..2 {
            let arms = arms_from(t.resolve(&[b(318, 2)]), "base technique 6.0", native(&live), |k, s| logs.push((k, s))).unwrap();
            assert_eq!(arms.zero, vec![(b(318, 2), ZeroSlot::NeverPublished)]);
        }
        // One key per (slot, technique): observe_once logs it once.
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].0, logs[1].0);
        assert!(logs[0].1.contains("never published") && logs[0].1.contains("base technique 6.0"), "{}", logs[0].1);
        let (other, _) = zero_log(b(319, 6), "base technique 6.0", ZeroSlot::NeverPublished);
        assert_ne!(other, logs[0].0);
    }

    #[test]
    fn an_owner_retired_between_bind_and_draw_stays_a_named_refusal() {
        let mut t = SlotTable::<Owner>::default();
        report(&mut t, FILL_WRAPPER, RECORD, 319, 7);
        // The native owner of RECORD was retired and its generation moved on.
        let live = HashMap::from([(RECORD, 8)]);
        let e = arms_from(t.resolve(&[b(319, 6)]), "t", native(&live), |_, _| {}).err().expect("a retired owner must refuse");
        let e = format!("{e:#}");
        assert!(e.contains("no longer live") && e.contains("slot"), "{e}");
    }

    /// S3 §7 group 10 (sf_journal): the reports drive the UI domain's class-0 table: last wins,
    /// a clear dirties only a bound slot, a repeated identical report is filtered.
    #[test]
    fn reports_drive_the_ui_domain_class_zero_table() {
        use sv_prim::bind_tables::{Bound, SlotClass};
        let mut t = SlotTable::<Owner>::default();
        report(&mut t, TYPED, 0x10_0000_1000, 342, 1);
        report(&mut t, FILL_WRAPPER, RECORD, 342, 1);
        assert!(matches!(t.domain().get(SlotClass::C0, 342), Some(Bound::Record(r)) if r.get() == RECORD));
        // word(slot) = slot << 2 | 1: lane 1 -> dirty bit 1 << 1.
        assert_eq!(t.domain().dirty, 0b10);
        let mut d = std::mem::take(&mut t);
        d.domain.take_dirty();
        report(&mut d, FILL_WRAPPER, RECORD, 342, 1);
        assert_eq!(d.domain().dirty, 0, "same record: the change filter keeps the slot clean");
        report(&mut d, DEPTH_WRAPPER, 0, 343, 0);
        assert_eq!(d.domain().dirty, 0, "clearing a never-bound slot is not a change");
        report(&mut d, FILL_WRAPPER, 0, 342, 0);
        assert!(d.domain().get(SlotClass::C0, 342).is_some_and(Bound::is_null));
        assert_eq!(d.domain().dirty, 0b10);
    }

    #[test]
    fn the_bind_window_only_logs() {
        let mut m = Map::default();
        m.wrapper(FILL_WRAPPER, 1, &[(0, word(319))]);
        m.wrapper(TYPED, 1, &[(0, word(12))]);
        let mut draw = NullDraw::default();
        draw.push(begin(&m, TYPED, 0));
        draw.plane(1, TYPED, 0x10_0000_1000, word(12), 0);
        draw.push(begin(&m, FILL_WRAPPER, 0));
        draw.plane(1, FILL_WRAPPER, RECORD, word(319), 0);
        assert_eq!(draw.unpaired(&[b(319, 6)]), vec![draw.binds[0].describe()]);
        // a report whose word is not the entry word faults the window entry only
        draw.push(begin(&m, FILL_WRAPPER, 0));
        draw.plane(1, FILL_WRAPPER, RECORD, word(5), 0);
        assert!(draw.binds[2].fault.as_deref().is_some_and(|f| f.contains("does not pair")));
        // a report for an unrecorded wrapper is kept as an orphan
        draw.plane(1, SECONDARY, SEC_RECORD, word(318), 0);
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
    fn bank_specs_come_from_the_bank() {
        assert_eq!(selector_of([7, 8, 9, 10, 11, 12], 10), Some(3));
        assert_eq!(selector_of([7, 8, 9, 10, 11, 12], 13), None);
        let bank = SamplerBank { manager: 1, ids: [7, 8, 9, 10, 11, 12] };
        assert_eq!(bank.spec_of(10).map(|(s, _)| s), Some(3));
        assert!(bank.spec_of(13).is_none());
        assert!(bank.spec_of(crate::startup_state_registry::SAMPLER_SLOTS).is_none());
    }

    #[test]
    fn zero_image_shape_follows_the_reflected_image() {
        use sv_shader::{Comp, DescKind, ImageDim};
        let img = |dim, arrayed, ms, comp| DescKind::SampledImage { dim, arrayed, ms, comp };
        let (_, _, format, layers) = zero_shape(&img(ImageDim::D2, false, false, Comp::Float)).unwrap();
        assert_eq!((format, layers), (vk::Format::R8G8B8A8_UNORM, 1));
        let (_, _, format, layers) = zero_shape(&img(ImageDim::Cube, false, false, Comp::Uint)).unwrap();
        assert_eq!((format, layers), (vk::Format::R8G8B8A8_UINT, 6));
        assert!(zero_shape(&img(ImageDim::D2, false, true, Comp::Float)).is_err());
        assert!(zero_shape(&img(ImageDim::D2, false, false, Comp::Sint)).is_err());
        assert!(zero_shape(&DescKind::StorageBuffer).is_err());
    }
}
