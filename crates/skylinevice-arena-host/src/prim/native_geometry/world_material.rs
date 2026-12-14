//! Context-independent native material planner and `BindTables` publisher.
//!
//! Game-semantic part of `ApplyEffectTechniqueBindingsToContext` (`002EBB00`, E7 1.1): for one
//! binding set, one technique selector byte and one pass index, decide which pass runs, which
//! fixed-state values it carries, and which textures, constants and prebuilt-record stamps the
//! bind list moves; then publish them into the native [`BindTables`] / [`FrameRing`]. There is
//! no renderer context: no `CTX_*` address, no TLS read, no title function call, no mirror of
//! the console layout. Per `docs/design/renderer-context.md` the state this service keeps is
//! native ([`MaterialState`]).
//!
//! # API
//!
//! * [`plan_material`]: reads every title input (binding set, parameter layout, bind list,
//!   constant sources, texture handles, tag table, globals) and copies the constant bytes. It
//!   makes no write of any kind and is the only place title memory is read.
//! * [`apply_material`]: publishes a [`MaterialPlan`] through `publish_transient` /
//!   `retain_slot_token` (`Route::GraphicsOnly`) and class-0 texture binds, updates
//!   [`MaterialState`] and writes the prebuilt epoch stamps (the only title writes).
//! * [`serve_material`]: plan + apply; any refusal or apply failure invalidates
//!   [`MaterialState::pass`] (no stale pass or recipe stays valid; the committed fixed values
//!   are retained), is counted and logged once per reason ([`counts`]).
//! * [`EffectCatalogue`]: the seam to the native effect tables. [`OwnedEffects`] is the
//!   production implementation; tests supply a fake with an opaque `()` readiness.
//!
//! # Native identity, no handle dereference
//!
//! `+C78` entries of native effects are opaque 16-byte `PassHandle`s
//! (`startup_row180_passtables`). Stock `002EBB00` reads `[pass+0x30..+0x53]` of them, which is
//! past a native handle. Here the pass is an opaque `usize` identity: it is matched by address
//! (`native_pass_identity`) and never read or written. The technique word and the 24-byte pass
//! row (`+C68` / `+C70` images) come from the typed readiness catalogue
//! (`EffectReadinessEntry::{techniques, pass}` and `catalog().bytes()[pass.record]`), never from
//! the guest arrays. The only guest reads of the effect object are `+0` (parameter layout `L`),
//! `+CFD` (constant parameter-block dwords) and the `+C78[ordinal]` entry, all after
//! `owned_effect_readiness` proved the object is an owner-published effect.
//!
//! # Inputs (ELF-verified offsets, reference `002EBB00.c`)
//!
//! * Binding set `S`: `S+0` effect, `S+8` constant source pointer array (`u64[k3]`), `S+16`
//!   texture handle array (`u64[k0]`), `S+48` optional prebuilt records (16 bytes `{ptr, epoch}`,
//!   `k3 + 1` entries) or 0.
//! * Layout `L = [E+0]`: `L+0` k3 (constants), `L+1` k0 (textures), `L+0x18` constant sizes,
//!   `L+0x28` constant slots, `L+0x30` texture slots, `L+0x58` pass bind-list starts, `L+0x60`
//!   list bytes, `L+0x68` pass count, `L+0x6A` list byte length.
//! * Bind list at `lists + u16[starts + 2*ordinal]`: `{id, flag, nA, A[nA], nD, D[nD]}`; `A[i]`
//!   texture index, `D[i]` constant index.
//! * Fixed state row `rec` (24 bytes), flags `f = rec[10]`: bit 0 raster `rec[6]` (u8); bit 1
//!   depth `rec[7] + 4*(f & 0x40)` (u16); bit 2 color/mask `rec[8] + 2*(f & 0x80)` (u16); bit 3
//!   stencil `rec[9]` (u32). Bits 4+ other than 6 and 7 are ignored, as stock.
//! * Path A (`S+48 == 0`): `flag != 0 && 4*[E+CFD] != 0 && word_E3F5362 != 0` publishes
//!   `4*[E+CFD]` zero bytes to slot `word_E3F5362`; constants from `S+8`, only when slot and
//!   size are nonzero.
//! * Path B (`S+48 != 0`): a proven inactive `id != 0xFF` only stamps the trailing epoch,
//!   regardless of the flag (002EBC2F..002EBD3A). For the constant arm,
//!   `id == 0xFF && flag != 0` publishes the trailing record `prebuilt[k3].ptr` (`4*[E+CFD]`
//!   bytes) to `word_E3F5362` when both are nonzero, then stamps `prebuilt[k3].epoch`;
//!   `id == 0xFF && flag == 0` does neither. Constants come from `prebuilt[D[i]].ptr` (size from `L+0x18`)
//!   when slot and size are nonzero; every `D[i]` entry is stamped, also with a null slot.
//! * Texture handle: plain pointer, or tagged (bit 63; the full u16 index at `[h & ~bit63] + 6`
//!   (retail uses all 16 bits) into the `qword_E76F230` 16-byte entries; `min(entry[12], entry[14]) == 0` is a dead
//!   texture = null; else the record is `[[entry] + 40]`).
//!
//! # Explicit limitation
//!
//! Path B `id != 0xFF`: stock writes `(u32)prebuilt[k3].ptr - RendererLegacyStorageBaseInput` as
//! an SH scalar only for stages accepting that dword. The shared material binder verifies the
//! linked window and every present stage's reflected user-data end. Active or unproven scalars
//! still refuse before any write ([`Refusal::PrebuiltScalarStorageRelative`]). Only the
//! depth-specific planner can additionally extract the verified VS 5136 block. Its consumer
//! must bind the separate payload and cannot apply the generic plan alone.
//!
//! # Failure
//!
//! The plan stage reads everything and validates slot ranges, so [`apply_material`] can fail
//! only in `FrameRing` allocation (or a title write of a stamp). A [`BindTables`] checkpoint of
//! exactly the touched class-0 / class-3 slots (value, pending, sampler, record, dirty bits) is
//! taken before the first write. Constants are published first (the only ring-allocating
//! step), then textures, then stamps, then the pass/fixed state is committed. On any failure
//! the checkpoint is restored (the ring is never rewound: recordings keep their allocations
//! independently), every stamp that was attempted (including a failing, possibly partial one)
//! is restored to the epoch value read at plan time, all restores are best effort and a failing
//! restore is reported in the returned error. No stamp is written when the ring fails. Then
//! [`MaterialState::invalidate`] drops the pass only: the committed fixed values stay.

#![allow(dead_code)] // service awaiting wiring by its owner module

use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use sv_prim::bind_tables::table::{C0_SLOTS, C3_SLOTS};
use sv_prim::bind_tables::{
    BindTables, Bound, FrameRing, Route, SlotClass, publish_transient, retain_slot_token,
};

use super::title_mem::TitleMemory;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_native_pass_slots::native_pass_link;
use crate::startup_output::startup_row180_passtables::{
    native_pass_identity, owned_effect_readiness,
};

// ---------------------------------------------------------------------------- title layout

const E_LAYOUT: usize = 0x0;
/// `+C78`: array of opaque pass handle addresses (only the entry address is read).
const E_PASSES: usize = 0xC78;
/// `+CFD`: constant parameter-block size in dwords (the FXDB side-record flag byte).
const E_PARAM_DWORDS: usize = 0xCFD;
const ROW_BYTES: usize = 24;

const L_K3: usize = 0x00;
const L_K0: usize = 0x01;
const L_CONST_SIZES: usize = 0x18;
const L_CONST_SLOTS: usize = 0x28;
const L_TEXTURE_SLOTS: usize = 0x30;
const L_PASS_STARTS: usize = 0x58;
const L_LISTS: usize = 0x60;
const L_PASS_COUNT: usize = 0x68;
const L_LISTS_LEN: usize = 0x6A;

const SET_EFFECT: usize = 0;
const SET_CONSTANTS: usize = 8;
const SET_TEXTURES: usize = 16;
const SET_PREBUILT: usize = 48;
const PREBUILT_BYTES: usize = 16;
const PREBUILT_EPOCH: usize = 8;

/// `word_E3F5362`: trailing / zero-default constant slot id (`002EC064`, `002EC5A0`).
pub(crate) const TRAILING_SLOT_VA: u32 = 0x0E3F_5362;
/// `qword_E76F230`: tagged texture entry table (`002EC414`, `002EC4E1`).
pub(crate) const TAG_TABLE_VA: u32 = 0x0E76_F230;
/// `RendererFrameEpoch` (`002EBD64`, `002EBE96`).
pub(crate) const FRAME_EPOCH_VA: u32 = 0x0E7B_B964;

const TAG_BIT: u64 = 1 << 63;
const TAG_VIEW: usize = 40;

// ---------------------------------------------------------------------------- refusals

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum Refusal {
    UnreadableInput,
    EffectNotNative,
    SelectorOutOfRange,
    PassOutsideTechnique,
    OrdinalOutOfRange,
    NullPass,
    PassNotNative,
    /// The FXDB owner published no graphics link for the native pass handle.
    NoPassLink,
    NoParameterLayout,
    BindListOutOfRange,
    TextureIndexOutOfRange,
    TextureSlotOutOfRange,
    TaggedTextureNullHandle,
    TaggedTextureNoTable,
    TaggedTextureNullEntry,
    ConstantIndexOutOfRange,
    ConstantSlotOutOfRange,
    NullConstantSource,
    NullPrebuiltRecord,
    /// Path B scalar is active or cannot be proven inactive across all graphics stages.
    PrebuiltScalarStorageRelative,
    ApplyFailed,
}

impl Refusal {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::UnreadableInput => "unreadable-input",
            Self::EffectNotNative => "effect-not-native",
            Self::SelectorOutOfRange => "technique-selector-out-of-range",
            Self::PassOutsideTechnique => "pass-index-outside-technique",
            Self::OrdinalOutOfRange => "pass-ordinal-out-of-range",
            Self::NullPass => "null-pass-entry",
            Self::PassNotNative => "pass-not-native-handle",
            Self::NoPassLink => "no-native-pass-link",
            Self::NoParameterLayout => "no-parameter-layout",
            Self::BindListOutOfRange => "bind-list-out-of-range",
            Self::TextureIndexOutOfRange => "texture-index-out-of-range",
            Self::TextureSlotOutOfRange => "texture-slot-out-of-range",
            Self::TaggedTextureNullHandle => "tagged-texture-null-handle",
            Self::TaggedTextureNoTable => "tagged-texture-no-table",
            Self::TaggedTextureNullEntry => "tagged-texture-null-entry",
            Self::ConstantIndexOutOfRange => "constant-index-out-of-range",
            Self::ConstantSlotOutOfRange => "constant-slot-out-of-range",
            Self::NullConstantSource => "null-constant-source",
            Self::NullPrebuiltRecord => "null-prebuilt-record",
            Self::PrebuiltScalarStorageRelative => "prebuilt-scalar-storage-relative",
            Self::ApplyFailed => "apply-failed",
        }
    }
}

#[derive(Debug)]
pub(crate) struct Skip {
    pub reason: Refusal,
    pub detail: String,
}

fn skip<T>(reason: Refusal, detail: impl Into<String>) -> std::result::Result<T, Skip> {
    Err(Skip {
        reason,
        detail: detail.into(),
    })
}

trait OrSkip {
    fn or_skip(self, what: &str) -> std::result::Result<u64, Skip>;
}

impl<T: Into<u64>> OrSkip for Result<T> {
    fn or_skip(self, what: &str) -> std::result::Result<u64, Skip> {
        self.map(Into::into).map_err(|error| Skip {
            reason: Refusal::UnreadableInput,
            detail: format!("{what}: {error:#}"),
        })
    }
}

static SERVED: AtomicU64 = AtomicU64::new(0);
static COUNTS: Mutex<Option<HashMap<&'static str, u64>>> = Mutex::new(None);

fn note(skip: &Skip) {
    let reason = skip.reason.name();
    {
        let mut guard = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
        *guard
            .get_or_insert_with(HashMap::new)
            .entry(reason)
            .or_default() += 1;
    }
    sv_core::startup_guard_log::observe_once(
        "native-world-material-skip",
        skip.reason as u64,
        || {
            format!(
                "SkylineVice native world material: {reason}: {} (logged once, counted)",
                skip.detail
            )
        },
    );
}

/// Served materials and refusals by name (witness for the boot report).
pub(crate) fn counts() -> (u64, Vec<(&'static str, u64)>) {
    let guard = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
    let mut all: Vec<_> = guard
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
        .unwrap_or_default();
    all.sort();
    (SERVED.load(Ordering::Relaxed), all)
}

// ---------------------------------------------------------------------------- native state

/// Fixed raster/depth/color/stencil values a pass row selects (`None` = not set by any applied pass).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FixedState {
    pub raster: Option<u8>,
    pub depth: Option<u16>,
    pub color: Option<u16>,
    pub stencil: Option<u32>,
}

/// The fixed-state fields one pass row sets (flag bits 0..3 of `rec[10]`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FixedChanges {
    pub raster: Option<u8>,
    pub depth: Option<u16>,
    pub color: Option<u16>,
    pub stencil: Option<u32>,
}

impl FixedChanges {
    /// Decodes a 24-byte pass row exactly as `002EBB79..002EBBE4` / `002EC0ED..002EC218`.
    pub(crate) fn of_row(row: &[u8; ROW_BYTES]) -> Self {
        let f = row[10];
        Self {
            raster: (f & 1 != 0).then(|| row[6]),
            depth: (f & 2 != 0).then(|| u16::from(row[7]) + 4 * u16::from(f & 0x40)),
            color: (f & 4 != 0).then(|| u16::from(row[8]) + 2 * u16::from(f & 0x80)),
            stencil: (f & 8 != 0).then(|| u32::from(row[9])),
        }
    }
}

/// Identity of the pass the last successful material selected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AppliedPass {
    /// Opaque native pass handle address (never dereferenced).
    pub pass: usize,
    pub effect_ordinal: usize,
    pub pass_ordinal: usize,
}

/// Native replacement of the title's per-context "current pass and fixed state" cells.
#[derive(Clone, Debug, Default)]
pub(crate) struct MaterialState {
    /// `None` after any failed material: the previous pass is no longer the bound one.
    pub pass: Option<AppliedPass>,
    pub fixed: FixedState,
    /// Values replaced by the last successful apply (stock `ctx+125E0..125E8`).
    pub previous_fixed: FixedState,
    /// The last successful apply changed the pass identity.
    pub pass_changed: bool,
    /// Successful applies.
    pub applied: u64,
}

impl MaterialState {
    /// Forget the pass / recipe selection only. The committed `fixed` and `previous_fixed`
    /// values are what the last applied material left in effect and stay.
    pub(crate) fn invalidate(&mut self) {
        self.pass = None;
        self.pass_changed = false;
    }
}

// ---------------------------------------------------------------------------- catalogue seam

/// One resolved native pass: everything the planner needs from the effect tables.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedPass<R> {
    pub name: &'static str,
    pub readiness: R,
    pub effect_ordinal: usize,
    pub pass_ordinal: usize,
    /// Opaque pass handle address (identity only).
    pub pass: usize,
    /// 24-byte fixed-state row of the pass (from the readiness catalogue).
    pub row: [u8; ROW_BYTES],
    /// `[E+0]` parameter layout `L`.
    pub layout: usize,
    /// `[E+CFD]` constant parameter-block dwords.
    pub param_dwords: u8,
}

/// Native effect tables. Resolves `(effect, selector, pass_index)` without touching a handle.
pub(crate) trait EffectCatalogue {
    type Readiness: Clone;

    fn inactive_graphics_scalar(&self, _image: usize, _pass: usize, _id: u8) -> bool {
        false
    }

    fn resolve(
        &self,
        mem: &dyn TitleMemory,
        image: usize,
        effect: usize,
        selector: u8,
        pass_index: u32,
    ) -> std::result::Result<ResolvedPass<Self::Readiness>, Skip>;
}

/// The plan succeeds only for a pass the FXDB owner linked (`native_pass_link`); anything else
/// is the named [`Refusal::NoPassLink`]. Generic over the link so tests drive both outcomes.
pub(crate) fn require_pass_link<T>(
    link: Result<Option<T>>,
    name: &str,
    ordinal: usize,
    handle: usize,
) -> std::result::Result<(), Skip> {
    match link {
        Ok(Some(_)) => Ok(()),
        Ok(None) => skip(
            Refusal::NoPassLink,
            format!("{name}: pass {ordinal} handle {handle:#x} has no native pass link"),
        ),
        Err(error) => skip(
            Refusal::NoPassLink,
            format!("{name}: pass {ordinal} handle {handle:#x} link failed: {error:#}"),
        ),
    }
}

/// Production catalogue over the row-180 owner's published effects.
pub(crate) struct OwnedEffects;

impl EffectCatalogue for OwnedEffects {
    type Readiness = Arc<EffectReadiness>;

    fn inactive_graphics_scalar(&self, image: usize, pass: usize, id: u8) -> bool {
        super::material_bind::inactive_graphics_scalar(image, pass, id)
    }

    fn resolve(
        &self,
        mem: &dyn TitleMemory,
        image: usize,
        effect: usize,
        selector: u8,
        pass_index: u32,
    ) -> std::result::Result<ResolvedPass<Self::Readiness>, Skip> {
        let Some((name, readiness)) = owned_effect_readiness(image, effect) else {
            return skip(
                Refusal::EffectNotNative,
                format!("effect {effect:#x} is not an owner-published effect"),
            );
        };
        let Some(entry) = readiness.effect(name) else {
            return skip(
                Refusal::EffectNotNative,
                format!("{name}: no validated readiness entry"),
            );
        };
        let selector = usize::from(selector);
        if selector >= entry.techniques.len() {
            return skip(
                Refusal::SelectorOutOfRange,
                format!(
                    "{name}: selector {selector} of {} techniques",
                    entry.techniques.len()
                ),
            );
        }
        let Some(pass) = entry.pass(selector, pass_index as usize) else {
            let count = entry.techniques[selector].passes.len();
            return skip(
                Refusal::PassOutsideTechnique,
                format!("{name}: pass {pass_index} of {count} in technique {selector}"),
            );
        };
        let ordinal = pass.ordinal;
        // `effect` is owner-published, so its `+C78` array is the owner's own `pairs` box.
        let pairs = mem.u64_at(effect + E_PASSES).or_skip("E+C78")? as usize;
        let handle = mem.u64_at(pairs + 8 * ordinal).or_skip("E+C78 entry")? as usize;
        if handle == 0 {
            return skip(
                Refusal::NullPass,
                format!("{name}: +C78[{ordinal}] is null (compute or unlowered pass)"),
            );
        }
        // Address match only; the handle is never read.
        match native_pass_identity(image, handle) {
            Some((owner, ref pass_ready, e, o))
                if owner == name
                    && e == entry.ordinal
                    && o == ordinal
                    && Arc::ptr_eq(pass_ready, &readiness) => {}
            other => {
                let other = other.map(|(n, _, e, o)| (n, e, o));
                return skip(
                    Refusal::PassNotNative,
                    format!("{name}: +C78[{ordinal}] = {handle:#x} identifies as {other:?}"),
                );
            }
        }
        require_pass_link(native_pass_link(image, handle), name, ordinal, handle)?;
        let Ok(row) =
            <[u8; ROW_BYTES]>::try_from(&readiness.catalog().bytes()[pass.record.clone()])
        else {
            return skip(
                Refusal::OrdinalOutOfRange,
                format!("{name}: pass {ordinal} row is not {ROW_BYTES} bytes"),
            );
        };
        let layout = mem.u64_at(effect + E_LAYOUT).or_skip("E+0")? as usize;
        if layout == 0 {
            return skip(
                Refusal::NoParameterLayout,
                format!("{name}: effect+0 is null (layout refused at registration)"),
            );
        }
        let param_dwords = mem.u8_at(effect + E_PARAM_DWORDS).or_skip("E+CFD")? as u8;
        Ok(ResolvedPass {
            name,
            effect_ordinal: entry.ordinal,
            pass_ordinal: ordinal,
            pass: handle,
            row,
            layout,
            param_dwords,
            readiness,
        })
    }
}

// ---------------------------------------------------------------------------- the plan

/// Resolved texture of one bind: the title handle and the view record it names (0 = null).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TextureRecord {
    /// Handle as stored in the binding set (plain pointer or tagged).
    pub handle: u64,
    /// View record identity (`handle` itself, or `[[entry]+40]` of a live tagged one), 0 = null.
    pub record: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum MaterialOp {
    /// VS 5136 needs the owned 80-byte payload returned by plan_depth_material.
    /// The generic publisher cannot provide this binding.
    DepthPayloadRequired,
    /// Engine-selected parameter bytes. A native descriptor and offset still
    /// have to be resolved before this operation can be consumed.
    PendingScalar { id: u8, record: usize, bytes: Vec<u8> },
    /// Publish `bytes` (copied at plan time) as the transient constant of semantic id `slot`.
    Constant { slot: u16, bytes: Vec<u8> },
    /// Class-0 bind of the texture record at semantic id `slot`.
    Texture { slot: u16, texture: TextureRecord },
    /// Store the plan's epoch into the prebuilt record's epoch cell at `address`; `previous` is
    /// the cell's value read at plan time (restored if the apply fails).
    Stamp { address: usize, previous: u64 },
}

#[derive(Clone)]
pub(crate) struct MaterialPlan<R> {
    /// Binding's exact effect publication namespace/address, not just its name.
    pub image: usize,
    pub effect: usize,
    pub name: &'static str,
    pub readiness: R,
    pub effect_ordinal: usize,
    pub pass_ordinal: usize,
    /// Opaque pass handle address (never dereferenced).
    pub pass: usize,
    pub fixed: FixedChanges,
    /// `RendererFrameEpoch` read at plan time.
    pub epoch: u32,
    /// Stock order: trailing constant, textures, constants / stamps.
    pub ops: Vec<MaterialOp>,
}

impl<R> fmt::Debug for MaterialPlan<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MaterialPlan")
            .field("name", &self.name)
            .field("effect_ordinal", &self.effect_ordinal)
            .field("pass_ordinal", &self.pass_ordinal)
            .field("pass", &format_args!("{:#x}", self.pass))
            .field("fixed", &self.fixed)
            .field("epoch", &self.epoch)
            .field("ops", &self.ops)
            .finish()
    }
}

struct Layout {
    k3: usize,
    k0: usize,
    sizes: usize,
    const_slots: usize,
    texture_slots: usize,
}

struct Cursor<'a, M: TitleMemory> {
    mem: &'a M,
    lists: usize,
    len: usize,
    at: usize,
    name: &'static str,
}

impl<M: TitleMemory> Cursor<'_, M> {
    fn byte(&mut self) -> std::result::Result<u8, Skip> {
        if self.at >= self.len {
            return skip(
                Refusal::BindListOutOfRange,
                format!("{}: bind list byte {} of {}", self.name, self.at, self.len),
            );
        }
        let value = self.mem.u8_at(self.lists + self.at).or_skip("bind list")? as u8;
        self.at += 1;
        Ok(value)
    }
}

fn check_constant_slot(name: &str, slot: u16) -> std::result::Result<(), Skip> {
    if usize::from(slot >> 2) >= C3_SLOTS {
        return skip(
            Refusal::ConstantSlotOutOfRange,
            format!("{name}: constant slot {slot:#x}"),
        );
    }
    Ok(())
}

/// Stock tag resolution (`002EBB00.c:300-315`, `498-512`).
fn resolve_texture<M: TitleMemory>(
    mem: &M,
    name: &str,
    handle: u64,
) -> std::result::Result<TextureRecord, Skip> {
    if handle & TAG_BIT == 0 {
        return Ok(TextureRecord {
            handle,
            record: handle as usize,
        });
    }
    let object = handle & !TAG_BIT;
    if object == 0 {
        return skip(
            Refusal::TaggedTextureNullHandle,
            format!("{name}: tagged texture handle {handle:#x} has no index object"),
        );
    }
    let index = mem.u16_at(object as usize + 6).or_skip("tag index")? as usize;
    let table = mem
        .u64_at(mem.global(TAG_TABLE_VA))
        .or_skip("qword_E76F230")? as usize;
    if table == 0 {
        return skip(
            Refusal::TaggedTextureNoTable,
            format!("{name}: qword_E76F230 is null (tag {index})"),
        );
    }
    let entry = table + 16 * index;
    let live = (mem.u8_at(entry + 12).or_skip("tag entry +12")? as u8)
        .min(mem.u8_at(entry + 14).or_skip("tag entry +14")? as u8);
    if live == 0 {
        return Ok(TextureRecord { handle, record: 0 });
    }
    let owner = mem.u64_at(entry).or_skip("tag entry +0")? as usize;
    if owner == 0 {
        return skip(
            Refusal::TaggedTextureNullEntry,
            format!("{name}: tag entry {index} counts {live} but has no object"),
        );
    }
    let record = mem.u64_at(owner + TAG_VIEW).or_skip("tag object +40")? as usize;
    Ok(TextureRecord { handle, record })
}

/// Copies `bytes` from title memory at `src` (a constant source or prebuilt record).
fn copy_source<M: TitleMemory>(
    mem: &M,
    src: usize,
    bytes: usize,
    what: &str,
) -> std::result::Result<Vec<u8>, Skip> {
    let mut out = vec![0u8; bytes];
    mem.read(src, &mut out).map_err(|error| Skip {
        reason: Refusal::UnreadableInput,
        detail: format!("{what} at {src:#x}: {error:#}"),
    })?;
    Ok(out)
}

/// A stamp of the epoch cell at `address`, with the cell's current value kept for rollback.
fn stamp_op<M: TitleMemory>(mem: &M, address: usize) -> std::result::Result<MaterialOp, Skip> {
    let previous = mem.u64_at(address).or_skip("prebuilt epoch cell")?;
    Ok(MaterialOp::Stamp { address, previous })
}

/// Reads and validates every input of one call and copies the constant bytes. No store is made.
///
/// `set` = binding set, `selector` = technique selector byte (`fs:-0x944` in stock, explicit
/// here), `pass_index` = pass within the technique.
pub(crate) fn plan_material<M: TitleMemory, C: EffectCatalogue>(
    mem: &M,
    catalogue: &C,
    image: usize,
    set: usize,
    selector: u8,
    pass_index: u32,
) -> std::result::Result<MaterialPlan<C::Readiness>, Skip> {
    plan_with_scalar(mem, catalogue, image, set, selector, pass_index, |_, _, _| ScalarAction::Reject)
        .map(|(plan, _)| plan)
}

const DEPTH_EFFECT: &str = "standard_uber_4lyr_dpm_dfm_dm_hbb";

fn depth_payload_proven(
    resolved: &ResolvedPass<Arc<EffectReadiness>>,
    id: u8,
    k3: usize,
    window: Option<(u8, u8)>,
) -> bool {
    use crate::startup_effect_readiness::PassStages;
    if resolved.name != DEPTH_EFFECT || resolved.pass_ordinal != 0 || id != 1
        || k3 != 2 || resolved.param_dwords != 20 || window != Some((10, 2))
    {
        return false;
    }
    let ready = &resolved.readiness;
    let Some(effect) = ready.effect(DEPTH_EFFECT) else { return false };
    if effect.ordinal != resolved.effect_ordinal {
        return false;
    }
    let Some(stages @ PassStages::Graphics { vertex, fragment: None, .. }) =
        effect.passes.first().map(|pass| &pass.stages)
    else { return false };
    if (vertex.family, vertex.ordinal) != (0, 5136) {
        return false;
    }
    let Some(program) = ready.stage(*vertex).and_then(|stage| stage.program.as_ref()) else {
        return false;
    };
    if program.reflection.user_data_dwords.end != 12 {
        return false;
    }
    let Ok(input) = sv_shader::fxdb::pass_stage_input(ready, stages, *vertex) else {
        return false;
    };
    sv_shader::ngg::is_fast_launch(&input)
        && input.code.len() == 5024
        && sv_shader::fnv1a64(input.code) == 0xd76b_d433_eed8_e318
}

/// 002EBC6A: the active scalar selects prebuilt[k3]. Snapshot its contents for
/// the depth consumer, never the guest pointer or its legacy-storage offset.
pub(crate) fn plan_depth_material<M: TitleMemory>(
    cascade: bool,
    mem: &M,
    image: usize,
    set: usize,
    selector: u8,
    pass_index: u32,
) -> std::result::Result<(MaterialPlan<Arc<EffectReadiness>>, Option<[u8; 80]>), Skip> {
    plan_with_scalar(mem, &OwnedEffects, image, set, selector, pass_index, |resolved, id, k3| {
        if cascade {
            return ScalarAction::Capture;
        }
        let Ok(Some(link)) = native_pass_link(image, resolved.pass) else { return ScalarAction::Reject };
        if link.effect == resolved.name && link.ordinal == resolved.pass_ordinal
            && depth_payload_proven(resolved, id, k3,
                crate::startup_native_pass_slots::linked_scalar_window(&link.user)) {
            ScalarAction::Depth
        } else {
            ScalarAction::Reject
        }
    })
}

enum ScalarAction {
    Reject,
    Depth,
    Capture,
}

fn plan_with_scalar<M: TitleMemory, C: EffectCatalogue>(
    mem: &M,
    catalogue: &C,
    image: usize,
    set: usize,
    selector: u8,
    pass_index: u32,
    allow_payload: impl FnOnce(&ResolvedPass<C::Readiness>, u8, usize) -> ScalarAction,
) -> std::result::Result<(MaterialPlan<C::Readiness>, Option<[u8; 80]>), Skip> {
    let mut payload = None;
    let effect = mem.u64_at(set + SET_EFFECT).or_skip("binding set +0")? as usize;
    let resolved = catalogue.resolve(mem, image, effect, selector, pass_index)?;
    let name = resolved.name;
    let ordinal = resolved.pass_ordinal;
    let layout_at = resolved.layout;
    if layout_at == 0 {
        return skip(
            Refusal::NoParameterLayout,
            format!("{name}: parameter layout is null"),
        );
    }
    let layout = Layout {
        k3: mem.u8_at(layout_at + L_K3).or_skip("L+0")? as usize,
        k0: mem.u8_at(layout_at + L_K0).or_skip("L+1")? as usize,
        sizes: mem.u64_at(layout_at + L_CONST_SIZES).or_skip("L+18")? as usize,
        const_slots: mem.u64_at(layout_at + L_CONST_SLOTS).or_skip("L+28")? as usize,
        texture_slots: mem.u64_at(layout_at + L_TEXTURE_SLOTS).or_skip("L+30")? as usize,
    };
    let layout_passes = mem.u16_at(layout_at + L_PASS_COUNT).or_skip("L+68")? as usize;
    if ordinal >= layout_passes {
        return skip(
            Refusal::BindListOutOfRange,
            format!("{name}: ordinal {ordinal} of {layout_passes} layout passes"),
        );
    }
    let lists = mem.u64_at(layout_at + L_LISTS).or_skip("L+60")? as usize;
    let lists_len = mem.u16_at(layout_at + L_LISTS_LEN).or_skip("L+6A")? as usize;
    let starts = mem.u64_at(layout_at + L_PASS_STARTS).or_skip("L+58")? as usize;
    let start = mem.u16_at(starts + 2 * ordinal).or_skip("L+58 entry")? as usize;
    let mut cursor = Cursor {
        mem,
        lists,
        len: lists_len,
        at: start,
        name,
    };

    let id = cursor.byte()?;
    let flag = cursor.byte()?;
    let prebuilt = mem.u64_at(set + SET_PREBUILT).or_skip("binding set +48")? as usize;
    let param_bytes = 4 * usize::from(resolved.param_dwords);
    let trailing = mem
        .u16_at(mem.global(TRAILING_SLOT_VA))
        .or_skip("word_E3F5362")? as u16;
    let epoch = mem
        .u32_at(mem.global(FRAME_EPOCH_VA))
        .or_skip("RendererFrameEpoch")? as u32;
    let mut ops = Vec::new();

    if prebuilt == 0 {
        // Path A: zero default block of the trailing slot.
        if flag != 0 && param_bytes != 0 && trailing != 0 {
            check_constant_slot(name, trailing)?;
            ops.push(MaterialOp::Constant {
                slot: trailing,
                bytes: vec![0; param_bytes],
            });
        }
    } else {
        if id != 0xFF && !catalogue.inactive_graphics_scalar(image, resolved.pass, id) {
            let action = allow_payload(&resolved, id, layout.k3);
            if matches!(action, ScalarAction::Reject) {
                return skip(
                    Refusal::PrebuiltScalarStorageRelative,
                    format!(
                        "{name} pass {ordinal}: legacy-storage-relative scalar {id:#04x} (prebuilt[{}]) is active or lacks reflection proof",
                        layout.k3
                    ),
                );
            }
            let entry = prebuilt.checked_add(PREBUILT_BYTES * layout.k3)
                .filter(|at| at.checked_add(PREBUILT_BYTES).is_some())
                .ok_or_else(|| Skip {
                    reason: Refusal::UnreadableInput,
                    detail: "depth prebuilt record overflow".into(),
                })?;
            let src = mem.u64_at(entry).or_skip("depth prebuilt record")? as usize;
            if src == 0 {
                return skip(Refusal::NullPrebuiltRecord, "depth trailing record is null");
            }
            if param_bytes == 0 || src.checked_add(param_bytes).is_none() {
                return skip(Refusal::UnreadableInput, "invalid prebuilt parameter range");
            }
            if matches!(action, ScalarAction::Capture) {
                let bytes = copy_source(mem, src, param_bytes, "cascade material parameters")?;
                ops.push(MaterialOp::PendingScalar { id, record: layout.k3, bytes });
            } else {
                let mut bytes = [0; 80];
                if param_bytes != bytes.len() {
                    return skip(Refusal::UnreadableInput, "wrong depth payload size");
                }
                mem.read(src, &mut bytes).map_err(|error| Skip {
                    reason: Refusal::UnreadableInput,
                    detail: format!("depth payload: {error:#}"),
                })?;
                payload = Some(bytes);
                ops.push(MaterialOp::DepthPayloadRequired);
            }
        }
        // 002EBC2F..002EBD3A: the scalar path joins the epoch store even
        // when no stage accepts the dword. Only FF publishes a constant.
        if id != 0xFF || flag != 0 {
            let entry = prebuilt + PREBUILT_BYTES * layout.k3;
            if id == 0xFF && param_bytes != 0 && trailing != 0 {
                check_constant_slot(name, trailing)?;
                let src = mem.u64_at(entry).or_skip("prebuilt trailing record")? as usize;
                if src == 0 {
                    return skip(
                        Refusal::NullPrebuiltRecord,
                        format!(
                            "{name} pass {ordinal}: prebuilt[{}] (trailing) is null",
                            layout.k3
                        ),
                    );
                }
                ops.push(MaterialOp::Constant {
                    slot: trailing,
                    bytes: copy_source(mem, src, param_bytes, "trailing record")?,
                });
            }
            ops.push(stamp_op(mem, entry + PREBUILT_EPOCH)?);
        }
    }

    // Textures (identical in both paths).
    let textures = mem.u64_at(set + SET_TEXTURES).or_skip("binding set +16")? as usize;
    let n = cursor.byte()?;
    for _ in 0..n {
        let index = cursor.byte()? as usize;
        if index >= layout.k0 {
            return skip(
                Refusal::TextureIndexOutOfRange,
                format!("{name} pass {ordinal}: texture {index} of {}", layout.k0),
            );
        }
        let slot = mem
            .u16_at(layout.texture_slots + 2 * index)
            .or_skip("L+30 entry")? as u16;
        if slot == 0 {
            continue;
        }
        if usize::from(slot >> 2) >= C0_SLOTS {
            return skip(
                Refusal::TextureSlotOutOfRange,
                format!("{name}: texture slot {slot:#x}"),
            );
        }
        let handle = mem.u64_at(textures + 8 * index).or_skip("texture handle")?;
        let texture = resolve_texture(mem, name, handle)?;
        ops.push(MaterialOp::Texture { slot, texture });
    }

    // Constants.
    let sources = mem.u64_at(set + SET_CONSTANTS).or_skip("binding set +8")? as usize;
    let n = cursor.byte()?;
    for _ in 0..n {
        let index = cursor.byte()? as usize;
        if index >= layout.k3 {
            return skip(
                Refusal::ConstantIndexOutOfRange,
                format!("{name} pass {ordinal}: constant {index} of {}", layout.k3),
            );
        }
        let slot = mem
            .u16_at(layout.const_slots + 2 * index)
            .or_skip("L+28 entry")? as u16;
        let bytes = if slot != 0 {
            mem.u16_at(layout.sizes + 2 * index).or_skip("L+18 entry")? as usize
        } else {
            0
        };
        if prebuilt == 0 {
            if slot == 0 || bytes == 0 {
                continue;
            }
            check_constant_slot(name, slot)?;
            let src = mem.u64_at(sources + 8 * index).or_skip("constant source")? as usize;
            if src == 0 {
                return skip(
                    Refusal::NullConstantSource,
                    format!(
                        "{name} pass {ordinal}: constant {index} slot {slot:#x} has a null source"
                    ),
                );
            }
            ops.push(MaterialOp::Constant {
                slot,
                bytes: copy_source(mem, src, bytes, "constant source")?,
            });
        } else {
            let entry = prebuilt + PREBUILT_BYTES * index;
            if slot != 0 && bytes != 0 {
                check_constant_slot(name, slot)?;
                let src = mem.u64_at(entry).or_skip("prebuilt record")? as usize;
                if src == 0 {
                    return skip(
                        Refusal::NullPrebuiltRecord,
                        format!("{name} pass {ordinal}: prebuilt[{index}] is null"),
                    );
                }
                ops.push(MaterialOp::Constant {
                    slot,
                    bytes: copy_source(mem, src, bytes, "prebuilt record")?,
                });
            }
            ops.push(stamp_op(mem, entry + PREBUILT_EPOCH)?);
        }
    }
    let plan = MaterialPlan {
        image,
        effect,
        name,
        readiness: resolved.readiness,
        effect_ordinal: resolved.effect_ordinal,
        pass_ordinal: ordinal,
        pass: resolved.pass,
        fixed: FixedChanges::of_row(&resolved.row),
        epoch,
        ops,
    };
    Ok((plan, payload))
}

// ---------------------------------------------------------------------------- apply

const ROUTE: Route = Route::GraphicsOnly;

/// Publishes `plan` into the native tables, all or nothing. On any error the touched slots are
/// restored from a checkpoint taken before the first write, every attempted stamp is restored to
/// its plan-time value, `state.pass` is invalidated and the error is returned (extended by the
/// rollback failures, if any). The ring is not rewound: published slices stay owned by whoever
/// recorded them.
pub(crate) fn apply_material<M: TitleMemory, R>(
    plan: &MaterialPlan<R>,
    mem: &mut M,
    tables: &mut BindTables,
    ring: &mut FrameRing,
    state: &mut MaterialState,
) -> Result<()> {
    if plan.ops.iter().any(|op| matches!(op, MaterialOp::PendingScalar { .. })) {
        state.invalidate();
        anyhow::bail!("{} needs a native scalar binding", plan.name);
    }
    if plan.ops.contains(&MaterialOp::DepthPayloadRequired) {
        state.invalidate();
        anyhow::bail!("{} requires a depth draw owner with the VS 5136 payload", plan.name);
    }
    let touched: Vec<(SlotClass, u16)> = plan
        .ops
        .iter()
        .filter_map(|op| match op {
            MaterialOp::Constant { slot, .. } => Some((SlotClass::C3, *slot)),
            MaterialOp::Texture { slot, .. } => Some((SlotClass::C0, *slot)),
            MaterialOp::Stamp { .. } | MaterialOp::DepthPayloadRequired | MaterialOp::PendingScalar { .. } => None,
        })
        .collect();
    let checkpoint = match tables.checkpoint(ROUTE, &touched) {
        Ok(checkpoint) => checkpoint,
        Err(error) => {
            state.invalidate();
            return Err(error.context(format!("{}: checkpoint of touched slots", plan.name)));
        }
    };
    let mut stamps_attempted = 0usize;
    let Err(error) = apply_inner(plan, mem, tables, ring, state, &mut stamps_attempted) else {
        return Ok(());
    };
    // Best effort: every restore is attempted whatever the others return.
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = tables.restore(&checkpoint) {
        failures.push(format!("bind tables: {e:#}"));
    }
    let attempted = plan.ops.iter().filter_map(|op| match op {
        MaterialOp::Stamp { address, previous } => Some((*address, *previous)),
        _ => None,
    });
    for (address, previous) in attempted
        .take(stamps_attempted)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if let Err(e) = mem.put_u64(address, previous) {
            failures.push(format!("stamp at {address:#x}: {e:#}"));
        }
    }
    state.invalidate();
    if failures.is_empty() {
        Err(error)
    } else {
        Err(anyhow::anyhow!(
            "{error:#}; rollback failed: {}",
            failures.join("; ")
        ))
    }
}

fn apply_inner<M: TitleMemory, R>(
    plan: &MaterialPlan<R>,
    mem: &mut M,
    tables: &mut BindTables,
    ring: &mut FrameRing,
    state: &mut MaterialState,
    stamps_attempted: &mut usize,
) -> Result<()> {
    // 1. Constants: the only ring-allocating step. Classes 3 and 0 are independent tables, so
    //    publishing all constants before any texture keeps a ring failure away from the binds.
    for op in &plan.ops {
        if let MaterialOp::Constant { slot, bytes } = op {
            let token = publish_transient(tables, ROUTE, ring, *slot, bytes)
                .with_context(|| format!("{}: publish constant slot {slot:#x}", plan.name))?;
            retain_slot_token(tables, ROUTE, usize::from(*slot >> 2), token)?;
        }
    }
    // 2. Textures (slot ranges were validated by the plan).
    for op in &plan.ops {
        if let MaterialOp::Texture { slot, texture } = op {
            let bound = NonZeroUsize::new(texture.record).map_or(Bound::Null, Bound::Record);
            tables
                .bind(ROUTE, SlotClass::C0, *slot, bound)
                .with_context(|| format!("{}: bind texture slot {slot:#x}", plan.name))?;
        }
    }
    // 3. Title stamps: the only title writes. A failing store may be partial, so it counts as attempted.
    for op in &plan.ops {
        if let MaterialOp::Stamp { address, .. } = op {
            *stamps_attempted += 1;
            mem.put_u64(*address, u64::from(plan.epoch))
                .with_context(|| format!("{}: epoch stamp at {address:#x}", plan.name))?;
        }
    }
    // 4. Pass and fixed state: committed last, so a failure above never touches it.
    let identity = AppliedPass {
        pass: plan.pass,
        effect_ordinal: plan.effect_ordinal,
        pass_ordinal: plan.pass_ordinal,
    };
    let before = state.fixed;
    let mut fixed = before;
    let mut replaced = state.previous_fixed;
    if let Some(v) = plan.fixed.raster {
        replaced.raster = before.raster;
        fixed.raster = Some(v);
    }
    if let Some(v) = plan.fixed.depth {
        replaced.depth = before.depth;
        fixed.depth = Some(v);
    }
    if let Some(v) = plan.fixed.color {
        replaced.color = before.color;
        fixed.color = Some(v);
    }
    if let Some(v) = plan.fixed.stencil {
        replaced.stencil = before.stencil;
        fixed.stencil = Some(v);
    }
    state.pass_changed = state.pass != Some(identity);
    state.pass = Some(identity);
    state.previous_fixed = replaced;
    state.fixed = fixed;
    state.applied += 1;
    Ok(())
}

/// Plan + apply for one call. Every refusal or failure invalidates `state.pass`, is counted and
/// logged once per reason; nothing is applied on a plan refusal.
#[allow(clippy::too_many_arguments)]
pub(crate) fn serve_material<M: TitleMemory, C: EffectCatalogue>(
    mem: &mut M,
    catalogue: &C,
    tables: &mut BindTables,
    ring: &mut FrameRing,
    state: &mut MaterialState,
    image: usize,
    set: usize,
    selector: u8,
    pass_index: u32,
) -> std::result::Result<MaterialPlan<C::Readiness>, Skip> {
    let plan = match plan_material(&*mem, catalogue, image, set, selector, pass_index) {
        Ok(plan) => plan,
        Err(skip) => {
            state.invalidate();
            note(&skip);
            return Err(skip);
        }
    };
    if let Err(error) = apply_material(&plan, mem, tables, ring, state) {
        let skip = Skip {
            reason: Refusal::ApplyFailed,
            detail: format!("{error:#}"),
        };
        note(&skip);
        return Err(skip);
    }
    SERVED.fetch_add(1, Ordering::Relaxed);
    Ok(plan)
}

#[cfg(test)]
mod tests;
