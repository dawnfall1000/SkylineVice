//! Slot tables and user-dword layout of *native* linked passes (r54-p7 contract, r55-n1 owner).
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence: `tools/census/r55_n1_pass_slots.py`.
//!
//! # Why this exists
//!
//! Effects served by the native registry (`startup_row180_passtables`, for example
//! `ShallowWaterSim`, `water_shading_surface_detail`, `terrain_virtual_texture`, `shadowSmartBlit`)
//! publish `+C78` entries that are 16-byte `repr(C)` [`PassHandle`]s, and
//! `BindRenderConfigurationToContext` (`0197A7F0`, native arm in `startup_config_bind`) stores such
//! a handle at `ctx+121D8`. A handle has neither the per-stage resource tables (`[pass+0x30+8s]`)
//! nor the user-dword layout bytes (`[pass+0x50..0x5B]`) that the reader-draw entries
//! (`startup_reader_draws::pass_slots`) and the binder (`startup_sv_binder::PassUserData`) read
//! from a stock linked pass. This module is the one owner that produces both, for every native
//! pass, from the mounted FXDB; nothing here reads or writes a console object.
//!
//! # Stock contract (static, ELF; byte-checked by the census tool)
//!
//! * **Which tables.** `LinkRetailFxdbGraphicsPass` (`0851E830`) passes
//!   `InternShaderStageCombination` (`08514DC0`) a 4-qword stack array (`0851FBEC lea r10,[rbx+0xA0]`,
//!   `0851FC6E push r10`): entry `s` = effect `+CE8[row[18+s]]`, null for `0xFF`
//!   (`0851FB6F..0851FBF3`). `+CE8` is the effect's side-record list in file order (`0851F03E..`,
//!   inline records or shared references by key). The linker stores the four pointers at
//!   `pass+0x30..+0x48` (`085152B8..08515317`). For compute the indices are stage `+0x88..+0x8B`
//!   (`0851F96F..0851F9E6`) = metadata `[0x58..0x5C]` (the stage object copies the 0x90-byte FXDB
//!   metadata to `+0x30`, `08505CCB/08505D3C`). `sv_effects` already decodes both as
//!   `PassReadiness::side_indices`.
//! * **Cooking.** Before linking, `0851F840..0851F87D` runs `CookRetailFxdbSideRecordSlots`
//!   (`085146B0`) once on every record whose byte `+0E` is 0; it sets `+0E = 1` (`08514AF4`).
//!   Raw record: `u16 [+08]` block qword count (the emitter pops that many qwords, `0008E42A`),
//!   counts `+0A..+0D` (A, B, C, D) and `+0F` (F), then 8-byte entries from `+18` in A, B, C, D, F
//!   order: `u32 hash, u8 kind, u8 flags, u16 dword`. Each entry is cooked in place to a `u32` whose
//!   bits 0..10 are `bextr(id, 2, 11)` of `id = 0299ADE0(hash, class)` with class 0 for A/B, 1 for
//!   C/D and 3 for F, and bits 16..25 are `dword & 0x3FF`. A kind above `0x0E` traps
//!   (`int 0x41` at `08514748`). The emitter consumes only those two fields (`0008E4DC and esi,0x7FF`,
//!   `0008E4A5 bextr 0xA10`), which is exactly [`SlotKey`]'s `slot` and `dword`.
//! * **User dwords.** `08514DC0` ORs the four fields of `[stage+0x38]` (metadata `[8..16]`) over the
//!   linked stages (`08514E44..0851509B`): bank `>>62`, value count `>>58 & 0xF`, inline range A
//!   `>>53 & 7`, inline range B `>>47 & 7`, and lays out `+0x50..+0x5B` (`08515283..0851536A`,
//!   `08515EE3`); compute writes the same twelve bytes at stage `+0xF0..+0xFB` (`0851FA08..0851FB64`,
//!   `0851FCAD`). See [`user_layout`].
//!
//! # Contract of the answer
//!
//! [`SlotKey::stage`] is the **engine table index** `s` (0..3), exactly as `pass_slots` reports it
//! for a stock pass and as `startup_sv_binder::PassUserData::block_owner` consumes it. It is not a
//! shader stage: the hardware stages of a pass all read the same user-data mirror (r54-p5), so one
//! table can feed both VS and PS. (The r54-p7 note that native stage 0/1 = VS/PS was an inference;
//! [`NATIVE_STAGE_VERTEX`] / [`NATIVE_STAGE_PIXEL`] are kept only so their importer still builds.)
//!
//! Semantic ids are answered as the engine answers them at `0299ADE0` with the r53 fallback
//! installed (`attach_ps5_row180_next2.py`): the stock primary and fallback class tables first
//! (`0E3A6AF8`, `0E3A6B38`), then the mounted FXDB registry. A miss everywhere cooks slot 0 exactly
//! as stock does; such a table is not cached and the miss is listed in [`NativePassLink::misses`].
//! Reading the stock tables has the same precondition as every stock `0299ADE0` caller: no
//! concurrent registration rehash.
//!
//! Registered [`NativeSlotSource`]s keep precedence (callsite owners); every other native pass is
//! answered by the FXDB owner.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry, PassStages, SideSource, StageId};
use crate::startup_output::startup_row180_passtables::{self as passtables, PassHandle};
use crate::startup_reader_draws::{SlotKey, Table};

const PE_SHIFT: usize = 0x10000;
/// `FxdbSemanticPrimaryClassTables` (`0299ADEC lea rax,[rip+..]`): 16 bytes per class,
/// `u32` capacity, `u64` entries of `{u32 hash, u16 id}` (8-byte stride).
static SEMANTIC_PRIMARY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("FxdbSemanticPrimaryClassTables"));
/// `FxdbSemanticFallbackClassTables`: second probe on a primary miss (`0299AEAB lea r8,[rip+..]`),
/// same shape.
static SEMANTIC_ALIAS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("FxdbSemanticFallbackClassTables"));
const SEMANTIC_CLASSES: u8 = 4;

/// Deprecated (r54-p7 inference, superseded): native slot keys carry the engine table index.
pub(crate) const NATIVE_STAGE_VERTEX: u8 = 0;
pub(crate) const NATIVE_STAGE_PIXEL: u8 = 1;

/// Pass tables per linked pass (`pass+0x30..+0x48`, row bytes 18..21).
pub(crate) const PASS_TABLES: usize = 4;
/// Bytes `pass+0x50..+0x5B` (graphics) / `stage+0xF0..+0xFB` (compute).
pub(crate) const USER_LAYOUT_BYTES: usize = 12;
const NONE: u8 = 0xFF;
/// User dwords of the mirror the emitter fills (`startup_sv_binder::USER_DWORDS`).
const USER_DWORDS: u16 = 16;

// ------------------------------------------------------------------ registered sources

/// `Ok(None)` = not my pass. `Ok(Some(keys))` in the stock consumption order (A, B, C, D, F per table).
pub(crate) type NativeSlotSource = fn(image: usize, pass: usize) -> Result<Option<Vec<SlotKey>>>;
static SOURCES: Mutex<Vec<NativeSlotSource>> = Mutex::new(Vec::new());

pub(crate) fn register_native_slot_source(source: NativeSlotSource) -> Result<()> {
    let mut all = SOURCES.lock().ok().context("native pass slot source lock poisoned")?;
    if !all.iter().any(|known| *known as usize == source as usize) {
        all.push(source);
    }
    Ok(())
}

/// Ordinal of a passtables pass handle, read only after the owner admitted the address.
pub(crate) fn handle_ordinal(image: usize, pass: usize) -> Option<usize> {
    passtables::native_pass_key(image, pass)?;
    // SAFETY: the passtables owner published this address as a live `PassHandle`.
    Some(unsafe { (pass as *const PassHandle).read().ordinal })
}

// ------------------------------------------------------------------ pure lowering of the linker

/// One cooked pass table (`085146B0` over one side record).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NativeSlotTable {
    /// Engine table index `s` (row byte `18+s`, `pass+0x30+8s`).
    pub stage: u8,
    /// Index into the effect's side records (`+CE8`).
    pub side_index: u8,
    /// `u16 [record+8]`: qwords of the block the emitter pops for this table.
    pub block_qwords: u16,
    pub keys: Vec<SlotKey>,
}

/// What `08514DC0` (graphics) or `0851FA08` (compute) derives for one native pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NativePassLink {
    pub effect: &'static str,
    /// Pass ordinal (graphics) or `u32::MAX`-free compute stage ordinal, for messages only.
    pub ordinal: usize,
    pub tables: Vec<NativeSlotTable>,
    /// `pass+0x50..+0x5B`: tables 0..3, bank, 0xFF, value base, value count, inline A (first,
    /// qwords), inline B (first, qwords). 0xFF = absent.
    pub user: [u8; USER_LAYOUT_BYTES],
    /// Entries whose semantic hash no registry knows (cooked as slot 0, like stock).
    pub misses: Vec<(u8, Table, u32)>,
}

impl NativePassLink {
    /// Slot entries in the stock consumption order (`pass_slots`).
    pub(crate) fn keys(&self) -> Vec<SlotKey> {
        self.tables.iter().flat_map(|t| t.keys.iter().copied()).collect()
    }
}

/// Qwords one field of each table kind occupies in the block (V# 16 B, T# 32 B, address 8 B).
fn field_qwords(table: Table) -> u16 {
    match table {
        Table::A | Table::C => 2,
        Table::B | Table::D => 4,
        Table::F => 1,
    }
}

/// `0299ADE0` class of each table (`085146D8`, `085147AF`: 0; `08514882`, `08514958`: 1; `08514A2F`: 3).
pub(crate) fn semantic_class(table: Table) -> u8 {
    match table {
        Table::A | Table::B => 0,
        Table::C | Table::D => 1,
        Table::F => 3,
    }
}

/// `085146B0` over a raw (uncooked) side record, read-only. `semantic(class, hash)` answers as
/// `0299ADE0` does (0 = unregistered).
pub(crate) fn cook_side_record(
    stage: u8,
    side_index: u8,
    record: &[u8],
    semantic: &mut dyn FnMut(u8, u32) -> u16,
    misses: &mut Vec<(u8, Table, u32)>,
) -> Result<NativeSlotTable> {
    ensure!(record.len() >= 0x18, "side record {side_index} is {} bytes, shorter than its header", record.len());
    // The stock cook runs only on `+0E == 0` (0851F850) and then marks it; a raw FXDB record with a
    // nonzero `+0E` is not a slot table the linker would cook.
    ensure!(record[0x0E] == 0, "side record {side_index} has +0E = {:#x}: not an uncooked slot table", record[0x0E]);
    let block_qwords = u16::from_le_bytes([record[8], record[9]]);
    let counts = [
        (Table::A, record[0x0A]),
        (Table::B, record[0x0B]),
        (Table::C, record[0x0C]),
        (Table::D, record[0x0D]),
        (Table::F, record[0x0F]),
    ];
    let total: usize = counts.iter().map(|&(_, n)| usize::from(n)).sum();
    ensure!(
        0x18 + 8 * total <= record.len(),
        "side record {side_index}: {total} entries overrun its {} bytes",
        record.len()
    );
    let mut keys = Vec::with_capacity(total);
    let mut at = 0x18;
    for (table, count) in counts {
        for _ in 0..count {
            let entry = &record[at..at + 8];
            at += 8;
            let hash = u32::from_le_bytes(entry[0..4].try_into().expect("four bytes"));
            let kind = entry[4];
            let dword = u16::from_le_bytes([entry[6], entry[7]]) & 0x3FF;
            ensure!(kind <= 0x0E, "side record {side_index}: {table:?} entry kind {kind:#x} traps in the stock cook (08514748)");
            ensure!(
                dword + field_qwords(table) <= block_qwords,
                "side record {side_index}: {table:?} field {dword} lies outside its {block_qwords}-qword block"
            );
            let id = semantic(semantic_class(table), hash);
            if id == 0 {
                misses.push((stage, table, hash));
            }
            keys.push(SlotKey { stage, table, slot: (id >> 2) & 0x7FF, dword });
        }
    }
    Ok(NativeSlotTable { stage, side_index, block_qwords, keys })
}

/// `08514DC0` `+0x50..+0x5B` (and `0851FA08` `+0xF0..+0xFB`) from the linked stages' metadata
/// `[8..16]` words and which of the four tables exist.
pub(crate) fn user_layout(flag_words: &[u64], present: [bool; PASS_TABLES]) -> [u8; USER_LAYOUT_BYTES] {
    let (mut bank, mut values, mut inline_a, mut inline_b) = (0u64, 0u8, 0u8, 0u8);
    for &word in flag_words {
        bank |= word >> 62;
        values |= ((word >> 58) & 0xF) as u8;
        inline_a |= ((word >> 53) & 7) as u8;
        inline_b |= ((word >> 47) & 7) as u8;
    }
    let mut out = [NONE; USER_LAYOUT_BYTES];
    let mut next: u8 = if bank != 0 { 2 } else { 0 };
    out[4] = if bank != 0 { 0 } else { NONE };
    out[5] = NONE;
    for (s, &here) in present.iter().enumerate() {
        if here {
            out[s] = next;
            next += 2;
        }
    }
    out[8] = if inline_a != 0 { next } else { NONE };
    out[9] = inline_a;
    let mut after = next + 2 * inline_a;
    if inline_b != 0 {
        out[10] = after;
        after += 2 * inline_b;
    }
    out[11] = inline_b;
    out[6] = if values != 0 { after } else { NONE };
    out[7] = values;
    out
}

/// The linked value window `(first dword, count)` of a layout: bytes 6/7, i.e. compute stage
/// `+0xF6`/`+0xF7` (graphics `pass+0x56`/`+0x57`), which [`user_layout`] places after the table
/// pointers, the bank pair and both inline ranges. This is the base the CN-C scalar writers
/// `WriteComputeScalarArguments 001537B0` / `SetAcbShUserDataRangeShadowed 00855100` add to their
/// `base` argument (`a4 + [stage+0xF6]`). `None` = the stage links no value dwords.
pub(crate) fn linked_scalar_window(layout: &[u8; USER_LAYOUT_BYTES]) -> Option<(u8, u8)> {
    (layout[6] != NONE).then_some((layout[6], layout[7]))
}

/// User dwords the layout occupies (pointers, inline ranges and value dwords).
pub(crate) fn user_dwords(layout: &[u8; USER_LAYOUT_BYTES]) -> u16 {
    let mut end = 0u16;
    for s in 0..PASS_TABLES {
        if layout[s] != NONE {
            end = end.max(u16::from(layout[s]) + 2);
        }
    }
    if layout[4] != NONE {
        end = end.max(u16::from(layout[4]) + 2);
    }
    for at in [8, 10] {
        if layout[at] != NONE {
            end = end.max(u16::from(layout[at]) + 2 * u16::from(layout[at + 1]));
        }
    }
    if layout[6] != NONE {
        end = end.max(u16::from(layout[6]) + u16::from(layout[7]));
    }
    end
}

fn side_bytes<'a>(bytes: &'a [u8], source: &SideSource) -> &'a [u8] {
    match source {
        SideSource::Inline(range) | SideSource::Shared { bytes: range, .. } => &bytes[range.clone()],
    }
}

fn flag_word(ready: &EffectReadiness, id: StageId) -> Result<u64> {
    let stage = ready.stage(id).with_context(|| format!("stage {}-{} is not mounted", id.family, id.ordinal))?;
    let bytes = &ready.catalog().bytes()[stage.metadata.clone()];
    ensure!(bytes.len() >= 0x10, "stage {}-{} metadata is truncated", id.family, id.ordinal);
    Ok(u64::from_le_bytes(bytes[8..16].try_into().expect("eight bytes")))
}

fn link(
    ready: &EffectReadiness,
    effect: &EffectReadinessEntry,
    name: &'static str,
    ordinal: usize,
    side_indices: [Option<u8>; PASS_TABLES],
    stages: &[StageId],
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<NativePassLink> {
    let bytes = ready.catalog().bytes();
    let mut misses = Vec::new();
    let mut tables = Vec::new();
    for (s, index) in side_indices.iter().enumerate() {
        let Some(index) = *index else { continue };
        let source = effect
            .side_records
            .get(usize::from(index))
            .with_context(|| format!("{name} pass {ordinal}: side index {index} outside {} records", effect.side_records.len()))?;
        tables.push(
            cook_side_record(s as u8, index, side_bytes(bytes, source), semantic, &mut misses)
                .with_context(|| format!("{name} pass {ordinal} table {s}"))?,
        );
    }
    let flags = stages.iter().map(|&id| flag_word(ready, id)).collect::<Result<Vec<_>>>()?;
    let user = user_layout(&flags, side_indices.map(|i| i.is_some()));
    let dwords = user_dwords(&user);
    ensure!(dwords <= USER_DWORDS, "{name} pass {ordinal}: user-data layout needs {dwords} dwords, the mirror has {USER_DWORDS}");
    Ok(NativePassLink { effect: name, ordinal, tables, user, misses })
}

/// Graphics pass `ordinal` of the mounted effect, as `0851FB6F..0851FC70` + `08514DC0` link it.
pub(crate) fn link_graphics_pass(
    ready: &EffectReadiness,
    effect: &EffectReadinessEntry,
    name: &'static str,
    ordinal: usize,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<NativePassLink> {
    let pass = effect.passes.get(ordinal).with_context(|| format!("{name}: no pass {ordinal}"))?;
    let stages = match &pass.stages {
        PassStages::Graphics { vertex, fragment, .. } => {
            let mut v = vec![*vertex];
            v.extend(*fragment);
            v
        }
        PassStages::Compute(_) => bail!("{name} pass {ordinal} is compute, not a +C78 graphics pass"),
        PassStages::Unlowered(reason) => bail!("{name} pass {ordinal} is unlowered: {reason}"),
    };
    link(ready, effect, name, ordinal, pass.side_indices, &stages, semantic)
}

/// Compute stage `id` of the mounted effect, as `0851F94E..0851FB6A` link it (stage `+0xD0..+0xFB`).
pub(crate) fn link_compute_stage(
    ready: &EffectReadiness,
    effect: &EffectReadinessEntry,
    name: &'static str,
    id: StageId,
    semantic: &mut dyn FnMut(u8, u32) -> u16,
) -> Result<NativePassLink> {
    ensure!(id.family == 5, "{name}: stage {}-{} is not a compute stage", id.family, id.ordinal);
    let stage = ready.stage(id).with_context(|| format!("{name}: compute stage {} is not mounted", id.ordinal))?;
    let metadata = &ready.catalog().bytes()[stage.metadata.clone()];
    ensure!(metadata.len() >= 0x5C, "{name}: compute stage {} metadata is truncated", id.ordinal);
    let side_indices: [Option<u8>; PASS_TABLES] = std::array::from_fn(|s| Some(metadata[0x58 + s]).filter(|&b| b != NONE));
    link(ready, effect, name, id.ordinal as usize, side_indices, &[id], semantic)
}

// ------------------------------------------------------------------ engine semantic ids

fn fmix32(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// One open-addressed class table of `0299ADE0` (linear probe, empty = hash 0).
///
/// # Safety
/// `table` is the guest address of a live `{u32 capacity, u64 entries}` class header.
unsafe fn probe(table: usize, hash: u32) -> Option<u16> {
    let capacity = unsafe { (table as *const u32).read_unaligned() };
    if capacity == 0 || !capacity.is_power_of_two() {
        return None;
    }
    let entries = unsafe { ((table + 8) as *const usize).read_unaligned() };
    if entries == 0 {
        return None;
    }
    let mask = capacity - 1;
    let mut index = fmix32(hash) & mask;
    for _ in 0..capacity {
        let entry = entries + 8 * index as usize;
        let key = unsafe { (entry as *const u32).read_unaligned() };
        if key == 0 {
            return None;
        }
        if key == hash {
            return Some(unsafe { ((entry + 4) as *const u16).read_unaligned() });
        }
        index = (index + 1) & mask;
    }
    None
}

/// The mounted registry the `0299ADE0` fallback answers from (full FXDB, else the init seed).
fn mounted_semantic(class: u8, hash: u32) -> Option<u16> {
    let archive = crate::startup_archive_mount::ARCHIVE_STARTUP.lock().ok()?;
    let archive = archive.as_ref()?;
    if let Some(full) = &archive.composition.full_effects {
        return full.semantics().lookup(class, hash).map(|id| id.value());
    }
    archive.composition.effects.as_ref()?.semantics.lookup(class, hash).map(|id| id.value())
}

/// `0299ADE0(hash, class)` as the title sees it with the row-180 fallback installed.
pub(crate) fn engine_semantic_id(image: usize, class: u8, hash: u32) -> u16 {
    if hash == 0 || class >= SEMANTIC_CLASSES {
        return 0;
    }
    let offset = 16 * usize::from(class);
    if image != 0 {
        // SAFETY: fixed .bss class headers of the mapped title image; same read as the stock probe.
        let stock = unsafe {
            probe(image + PE_SHIFT + *SEMANTIC_PRIMARY + offset, hash)
                .or_else(|| probe(image + PE_SHIFT + *SEMANTIC_ALIAS + offset, hash))
        };
        if let Some(id) = stock.filter(|&id| id != 0) {
            return id;
        }
    }
    mounted_semantic(class, hash).unwrap_or(0)
}

// ------------------------------------------------------------------ the owner

struct CachedLink<R> {
    readiness: std::sync::Weak<R>,
    link: Arc<NativePassLink>,
}

static LINKS: std::sync::LazyLock<Mutex<HashMap<(usize, usize), CachedLink<EffectReadiness>>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
static COMPUTE_LINKS: std::sync::LazyLock<Mutex<HashMap<(usize, usize), CachedLink<EffectReadiness>>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

fn cached<R>(
    cache: &Mutex<HashMap<(usize, usize), CachedLink<R>>>,
    key: (usize, usize),
    readiness: &Arc<R>,
    build: impl FnOnce() -> Result<NativePassLink>,
) -> Result<Arc<NativePassLink>> {
    let matches = |entry: &CachedLink<R>| entry.readiness.upgrade().is_some_and(|r| Arc::ptr_eq(&r, readiness));
    if let Some(entry) = cache.lock().ok().context("native pass link cache poisoned")?.get(&key).filter(|e| matches(e)) {
        return Ok(Arc::clone(&entry.link));
    }
    let link = Arc::new(build()?);
    if !link.misses.is_empty() {
        // Witness for the next boot; not cached so a later registration is picked up.
        eprintln!(
            "SkylineVice native pass slots '{}' {}: {} semantic misses cooked as slot 0 (first {:?})",
            link.effect,
            link.ordinal,
            link.misses.len(),
            link.misses[0]
        );
        return Ok(link);
    }
    let mut guard = cache.lock().ok().context("native pass link cache poisoned")?;
    // Another builder of this publication may have won while the lock was released.
    if let Some(entry) = guard.get(&key).filter(|e| matches(e)) {
        return Ok(entry.link.clone());
    }
    guard.insert(key, CachedLink { readiness: Arc::downgrade(readiness), link: link.clone() });
    Ok(link)
}

/// The FXDB owner's link for a native `+C78` pass handle bound at `ctx+121D8`. `Ok(None)` when the
/// passtables owner did not publish `pass`.
pub(crate) fn native_pass_link(image: usize, pass: usize) -> Result<Option<Arc<NativePassLink>>> {
    let Some((name, ready, effect_ordinal, ordinal)) = passtables::native_pass_identity(image, pass) else {
        return Ok(None);
    };
    cached(&LINKS, (image, pass), &ready, || {
        let effect = ready
            .effects()
            .iter()
            .find(|e| e.ordinal == effect_ordinal)
            .with_context(|| format!("{name}: effect ordinal {effect_ordinal} left the mounted readiness"))?;
        link_graphics_pass(&ready, effect, name, ordinal, &mut |class, hash| engine_semantic_id(image, class, hash))
    })
    .map(Some)
}

/// The FXDB owner's link for a published `+C60` compute entry (a Rust `StageReadiness` address or
/// its zeroed shell): the tables and the `+0xF0..+0xFB` layout stock would have stored on the stage.
pub(crate) fn native_compute_link(image: usize, stage: usize) -> Result<Option<Arc<NativePassLink>>> {
    let Some((name, ready, id, _shell)) = passtables::native_compute_stage(image, stage) else {
        return Ok(None);
    };
    cached(&COMPUTE_LINKS, (image, stage), &ready, || {
        let effect = ready.effect(name).with_context(|| format!("{name}: effect left the mounted readiness"))?;
        link_compute_stage(&ready, effect, name, id, &mut |class, hash| engine_semantic_id(image, class, hash))
    })
    .map(Some)
}

type TypedLayoutKey = (usize, usize, &'static str, StageId);
static TYPED_COMPUTE_LAYOUTS: std::sync::LazyLock<Mutex<HashMap<TypedLayoutKey, [u8; USER_LAYOUT_BYTES]>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// The `0851FA08` user layout (stage `+0xF0..+0xFB`) of compute stage `id` of the mounted effect
/// `name` in `ready`: the typed-program form of [`native_compute_link`] (compute items select by
/// readiness + stage id, never by a stage address). The layout depends only on the linked
/// stage's metadata and which tables exist, so it is cached even when a semantic id misses.
pub(crate) fn compute_stage_layout(
    image: usize,
    ready: &Arc<EffectReadiness>,
    name: &'static str,
    id: StageId,
) -> Result<[u8; USER_LAYOUT_BYTES]> {
    let key = (image, Arc::as_ptr(ready) as usize, name, id);
    if let Some(layout) = TYPED_COMPUTE_LAYOUTS.lock().ok().context("compute layout cache poisoned")?.get(&key) {
        return Ok(*layout);
    }
    let effect = ready.effect(name).with_context(|| format!("{name}: effect left the mounted readiness"))?;
    let link = link_compute_stage(ready, effect, name, id, &mut |class, hash| engine_semantic_id(image, class, hash))?;
    TYPED_COMPUTE_LAYOUTS.lock().ok().context("compute layout cache poisoned")?.insert(key, link.user);
    Ok(link.user)
}

/// `pass+0x50..+0x5B` for a native pass handle (what `startup_sv_binder::PassUserData::read` reads
/// from a stock pass). `None` = not a native pass this owner can link.
pub(crate) fn native_pass_user_bytes(image: usize, pass: usize) -> Option<[u8; USER_LAYOUT_BYTES]> {
    native_pass_link(image, pass).ok().flatten().map(|link| link.user)
}

/// Slot entries for a native pass bound at `ctx+121D8`. Never walks the handle as a stock pass.
pub(crate) fn native_pass_slots(image: usize, pass: usize) -> Result<Vec<SlotKey>> {
    let sources = SOURCES.lock().ok().context("native pass slot source lock poisoned")?.clone();
    for source in sources {
        if let Some(keys) = source(image, pass)? {
            return Ok(keys);
        }
    }
    if let Some(link) = native_pass_link(image, pass)? {
        return Ok(link.keys());
    }
    match handle_ordinal(image, pass) {
        Some(ordinal) => bail!(
            "native pass handle {pass:#x} (effect pass ordinal {ordinal}) is not a passtables graphics pass \
             with a mounted readiness entry"
        ),
        None => bail!(
            "native pass {pass:#x} (row-180 interner identity) is not a passtables +C78 handle: no FXDB pass \
             tables to link"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(block: u16, entries: &[(Table, u32, u8, u16)]) -> Vec<u8> {
        let mut r = vec![0u8; 0x18];
        r[8..10].copy_from_slice(&block.to_le_bytes());
        for table in [Table::A, Table::B, Table::C, Table::D, Table::F] {
            let at = match table {
                Table::A => 0x0A,
                Table::B => 0x0B,
                Table::C => 0x0C,
                Table::D => 0x0D,
                Table::F => 0x0F,
            };
            r[at] = entries.iter().filter(|e| e.0 == table).count() as u8;
        }
        for table in [Table::A, Table::B, Table::C, Table::D, Table::F] {
            for &(t, hash, kind, dword) in entries.iter().filter(|e| e.0 == table) {
                let _ = t;
                r.extend(hash.to_le_bytes());
                r.push(kind);
                r.push(0x04);
                r.extend(dword.to_le_bytes());
            }
        }
        r
    }

    #[test]
    fn link_cache_replaces_same_handle_after_readiness_publication() -> Result<()> {
        let cache = Mutex::new(HashMap::new());
        let ready = Arc::new(());
        let weak = Arc::downgrade(&ready);
        let link = || NativePassLink { effect: "fixture", ordinal: 1, tables: vec![], user: [0; USER_LAYOUT_BYTES], misses: vec![] };
        let first = cached(&cache, (1, 2), &ready, || Ok(link()))?;
        let hit = cached(&cache, (1, 2), &ready, || bail!("must hit"))?;
        assert!(Arc::ptr_eq(&first, &hit));
        drop(ready);
        assert!(weak.upgrade().is_none(), "link cache must not pin retired readiness");
        let replacement = Arc::new(());
        let next = cached(&cache, (1, 2), &replacement, || Ok(link()))?;
        assert!(!Arc::ptr_eq(&first, &next));
        assert_eq!(cache.lock().map_err(|_| anyhow::anyhow!("poison"))?.len(), 1);
        Ok(())
    }

    #[test]
    fn cooks_slot_and_dword_like_085146b0() {
        // shadowSmartBlit side 2 shape: B0, D4, F8 in a 9-qword block.
        let raw = record(9, &[(Table::B, 0xC6C6_CF3D, 2, 0), (Table::D, 0xCE84_7843, 0xC, 4), (Table::F, 0x3BE1_AE8B, 0, 8)]);
        let mut seen = Vec::new();
        let mut misses = Vec::new();
        let table = cook_side_record(1, 2, &raw, &mut |class, hash| {
            seen.push((class, hash));
            0x0123 + u16::from(class)
        }, &mut misses)
        .unwrap();
        assert_eq!(seen, [(0, 0xC6C6_CF3D), (1, 0xCE84_7843), (3, 0x3BE1_AE8B)]);
        assert_eq!(table.block_qwords, 9);
        assert_eq!(
            table.keys,
            [
                SlotKey { stage: 1, table: Table::B, slot: 0x0123 >> 2, dword: 0 },
                SlotKey { stage: 1, table: Table::D, slot: 0x0124 >> 2, dword: 4 },
                SlotKey { stage: 1, table: Table::F, slot: 0x0126 >> 2, dword: 8 },
            ]
        );
        assert!(misses.is_empty());
    }

    #[test]
    fn refuses_what_stock_traps_or_skips() {
        let mut ids = |_: u8, _: u32| 4u16;
        let mut misses = Vec::new();
        let bad_kind = record(4, &[(Table::A, 1, 0xF, 0)]);
        assert!(cook_side_record(0, 0, &bad_kind, &mut ids, &mut misses).is_err());
        let outside = record(4, &[(Table::B, 1, 2, 1)]);
        assert!(cook_side_record(0, 0, &outside, &mut ids, &mut misses).is_err());
        let mut cooked = record(4, &[(Table::B, 1, 2, 0)]);
        cooked[0x0E] = 1;
        assert!(cook_side_record(0, 0, &cooked, &mut ids, &mut misses).is_err());
        let mut short = record(4, &[(Table::B, 1, 2, 0)]);
        short.truncate(0x1F);
        assert!(cook_side_record(0, 0, &short, &mut ids, &mut misses).is_err());
        let miss = record(2, &[(Table::C, 7, 6, 0)]);
        let t = cook_side_record(3, 0, &miss, &mut |_, _| 0, &mut misses).unwrap();
        assert_eq!(t.keys[0].slot, 0);
        assert_eq!(misses, [(3, Table::C, 7)]);
    }

    #[test]
    fn user_layout_matches_08514dc0() {
        // No bank, table 1 only (shadowSmartBlit / ShallowWaterSim census rows).
        assert_eq!(user_layout(&[0], [false, true, false, false]), [0xFF, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0xFF, 0, 0xFF, 0]);
        // ShallowWaterSim pass 4 (census row): four value dwords after the table pointer.
        let values = 4u64 << 58;
        let got = user_layout(&[values], [false, true, false, false]);
        assert_eq!(got, [0xFF, 0, 0xFF, 0xFF, 0xFF, 0xFF, 2, 4, 0xFF, 0, 0xFF, 0]);
        assert_eq!(user_dwords(&got), 6);
        // Bank in one stage, tables 0 and 2, both inline ranges, OR across stages.
        let vs = (1u64 << 62) | (1 << 53);
        let ps = (2u64 << 47) | (3 << 58);
        let got = user_layout(&[vs, ps], [true, false, true, false]);
        assert_eq!(got, [2, 0xFF, 4, 0xFF, 0, 0xFF, 12, 3, 6, 1, 8, 2]);
        assert_eq!(user_dwords(&got), 15);
    }

    #[test]
    fn linked_stock_slots_require_cooked_side_record() -> Result<()> {
        use crate::startup_reader_draws::pass_slots;

        let mut table = [0u8; 0x1C];
        table[0x0B] = 1; // One B entry, not an E count at +0E.
        table[0x18..0x1C].copy_from_slice(&(7u32 | (4 << 16)).to_le_bytes());
        let mut pass = [0u8; 0x5C];
        pass[0x50..0x54].copy_from_slice(&[0xFF, 0, 0xFF, 0xFF]);
        for flag in [0, 2, 1] {
            table[0x0E] = flag;
            let table_ptr = std::ptr::from_ref(&table).expose_provenance();
            pass[0x38..0x40].copy_from_slice(&table_ptr.to_le_bytes());
            // SAFETY: pass and its only present table are backed by the arrays above.
            let slots = unsafe { pass_slots(std::ptr::from_ref(&pass).expose_provenance()) };
            if flag == 1 {
                assert_eq!(slots?, [SlotKey { stage: 1, table: Table::B, slot: 7, dword: 4 }]);
            } else {
                let error = slots.expect_err("an uncooked or invalid flag must be refused");
                assert!(error.to_string().contains("+0E"), "{error:#}");
            }
        }
        Ok(())
    }

    #[test]
    fn probe_follows_0299ade0() {
        let mut entries = vec![0u64; 8];
        let mask = 7u32;
        for (hash, id) in [(0x1234_5678u32, 0x40u16), (0x9ABC_DEF0, 0x44)] {
            let mut i = fmix32(hash) & mask;
            while entries[i as usize] != 0 {
                i = (i + 1) & mask;
            }
            entries[i as usize] = u64::from(hash) | (u64::from(id) << 32);
        }
        let mut header = [0u8; 16];
        header[0..4].copy_from_slice(&8u32.to_le_bytes());
        header[8..16].copy_from_slice(&(entries.as_ptr() as usize).to_le_bytes());
        let table = header.as_ptr() as usize;
        assert_eq!(unsafe { probe(table, 0x1234_5678) }, Some(0x40));
        assert_eq!(unsafe { probe(table, 0x9ABC_DEF0) }, Some(0x44));
        assert_eq!(unsafe { probe(table, 0x0BAD_F00D) }, None);
    }
}
