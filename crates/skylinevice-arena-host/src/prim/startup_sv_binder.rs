//! Shader resource binder (r54-p5): the one primitive that joins sv-shader reflection
//! (`api::Descriptor::source`, a `ResourcePath` of user dword, pointer chain and byte) to the engine
//! pass-table slot (`startup_reader_draws::SlotKey`) that feeds the same bytes, for push blocks,
//! buffers, images and samplers. Mounted as `startup_sv_pixel_binding::binder`.
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence (retail ELF disassembly, `target/handoff-r54-p5.md`):
//!
//! # What the stock draw emitter does with a linked pass (`RendererDrawIndexed` 0008DF30)
//!
//! * `0008E30D..0008E44A`: for each engine table stage `s` in 0..4 whose byte `pass[+0x50+s]` is not
//!   0xFF, a block of `table[+8]` (u16) **qwords** is popped from the ring at ctx+12628.
//! * `0008E4A0`/`0008EA20`/`0008EA70`/`0008EAC0`/`0008EB49`: entry word `w` of tables A, B, C, D, F is
//!   written at `block + 8 * ((w >> 16) & 0x3FF)` (`bextr` control 0xA10, then `lea [r8+rcx*8]`): a 16-byte
//!   V# (A, C), a 32-byte T# (B, D) or an 8-byte address (F). `SlotKey::dword` is therefore the
//!   **8-byte field** index inside the block, not a user-data dword (the name predates this proof).
//!   Pending CPU constants (A at 0008E4F2, F at 0008EB74) are copied to the ring first and the slot then
//!   holds the ring record; [`crate::startup_reader_draws`] reports them as `SlotView::Cpu`.
//! * `0008E2B6`: the block pointer is stored in the 16-dword user-data mirror at ctx+1E6A8, qword
//!   `pass[+0x50+s] >> 1`, i.e. user dwords `pass[+0x50+s]`, `+1`.
//! * `0008E12C..0008E1C5`: `pass[+0x54]` (0xFF = none) receives the global descriptor-bank pointer
//!   `[0E3BF130]` (`g_retailLegacyRendererContextDescriptorBank + 0x10`).
//! * `0008F4F8`/`0008F63D`: `pass[+0x58]`/`+0x59` and `pass[+0x5A]`/`+0x5B` are (first dword, qword
//!   count) of inline buffer pointers built from ctx+D9C0/+D9E0 and ctx+DA00/+DA20.
//! * `0009B571..0009B5AA` (a separate bind path): `pass[+0x56] + i` receives a 32-bit **value**
//!   (`[table + 16*i] - [global]`), not a pointer.
//! * `0008F76D..0008FB60`: every hardware stage header of the pass (+0x158/+0x160, +0x168/+0x170,
//!   +0x178) emits user data from the **same** mirror up to its own user-data end (`hdr[+3]`) through
//!   `0x8F68F60`. Vertex and pixel stages therefore see identical user dwords: user dword `k` names the
//!   same engine object in every stage. This is why SF_Solid VS 188 reads `USER[2][0x0]` and PS 187 reads
//!   `USER[2][0x8]`: two F fields of one block.
//!
//! The inline SRT of a retail stage starts at user dword `direct[1]` (always 0 on the menu path) and is
//! `srt_dwords` long (`sv_effects::startup_effect_readiness::Reflection`).
//!
//! # Join rule
//!
//! A reflected descriptor rooted at user dword `k`:
//! * `k` is a table block (`pass[+0x50+s] == k`; when several stages name `k`, the last one in the stock
//!   loop order owns the final pointer and their tables must be identical, else the stock contents depend
//!   on dirty-bit order and the binder refuses):
//!   - empty chain, byte `b`: descriptor words at field `b / 8`: V# from table A or C (buffers, texel
//!     buffers), T# from table B or D (images). Sampler words in a block have no engine table (the stock
//!     table +0E count is never consumed) and need an owner sampler.
//!   - one raw pointer hop `[h]`, byte 0: the 8-byte address at field `h / 8`: table F.
//!   - one V# hop `{h}`, byte 0: the buffer of the V# at field `h / 8`: table A or C.
//! * `k` is the global bank (`pass[+0x54]`): bindless arrays, owned by the descriptor-table registry
//!   (package z1), reported as an owner claim.
//! * static samplers (shader constants) become immutable samplers.
//! * anything else is a typed refusal naming the path.
//!
//! VS and PS share one descriptor set: per-stage binding numbers are relocated so that one engine slot
//! read by both stages is one binding with both stage flags (one `SlotTarget` per `SlotKey`). Push blocks
//! are placed back to back (VS first) and their SPIR-V member offsets shifted.
//!
//! The push field `user` of each stage holds the raw user dwords. Every dword proven to carry an engine
//! pointer (table block, global bank, inline ranges, the stage's vertex tables) is zero: console
//! addresses have no PC meaning and the lowered program reads those resources through descriptors and
//! vertex fetch. Any other user dword is a value the binder cannot source; it is listed in
//! [`BindPlan::value_dwords`] and the caller must supply it or refuse.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use sv_shader::{BindingDetail, DescKind, Descriptor, Lowered};

use crate::startup_reader_draws::{SlotKey, SlotTarget, Table};

/// `pass[+0x50+s]`: user dword of engine table stage `s`'s block pointer (0008E30D, 0008F09A).
pub(crate) const PASS_TABLE_USER_DWORD: usize = 0x50;
/// `pass[+0x54]`: user dword of the global descriptor-bank pointer (0008E12C).
pub(crate) const PASS_GLOBAL_USER_DWORD: usize = 0x54;
/// `pass[+0x56]`: first user dword of 32-bit values written by 0009B5AA.
pub(crate) const PASS_VALUE_USER_DWORD: usize = 0x56;
/// `pass[+0x58]` / `pass[+0x5A]`: (first dword, qword count) of the two inline pointer ranges (0008F4F8, 0008F63D).
pub(crate) const PASS_INLINE_RANGES: [usize; 2] = [0x58, 0x5A];
/// Cell whose value the stock stores at `pass[+0x54]` (0008E140).
pub(crate) const GLOBAL_BANK_CELL: usize = 0x0E3B_F130;
/// Size of one pass-table field in the block (0008E4AA `lea rcx, [r8+rcx*8]`).
pub(crate) const FIELD_BYTES: u32 = 8;
/// User-data mirror ctx+1E6A8 holds 8 qwords (0008E14A indexes `byte >> 1` next to ctx+1E6E8).
pub(crate) const USER_DWORDS: u16 = 16;
const NONE: u8 = 0xFF;
/// `sv_shader::reflect::DIRECT_MARK`: descriptor words directly in user registers.
const DIRECT_MARK: u32 = u32::MAX;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------ pass user data

/// Which user dwords the linked pass feeds, read from the pass object (engine CPU data).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PassUserData {
    /// Per engine table stage: user dword of its block pointer.
    pub tables: [Option<u8>; 4],
    /// User dword of the global descriptor-bank pointer.
    pub global: Option<u8>,
    /// Inline pointer ranges: (first dword, qword count).
    pub inline: [Option<(u8, u8)>; 2],
    /// First value dword of the 0009B5AA path (0xFF = none). Diagnostic only: its count is not decoded.
    pub value_base: Option<u8>,
}

fn byte(b: u8) -> Option<u8> {
    (b != NONE).then_some(b)
}

impl PassUserData {
    /// # Safety
    /// `pass` must be a live linked pass object (ctx+121D8).
    pub(crate) unsafe fn read(pass: usize) -> Result<Self> {
        ensure!(pass != 0, "no linked pass");
        let mut out = PassUserData::default();
        unsafe {
            for s in 0..4 {
                out.tables[s] = byte(rd::<u8>(pass + PASS_TABLE_USER_DWORD + s));
            }
            out.global = byte(rd::<u8>(pass + PASS_GLOBAL_USER_DWORD));
            out.value_base = byte(rd::<u8>(pass + PASS_VALUE_USER_DWORD));
            for (k, at) in PASS_INLINE_RANGES.iter().enumerate() {
                let count = rd::<u8>(pass + at + 1);
                if count != 0 {
                    out.inline[k] = Some((rd::<u8>(pass + at), count));
                }
            }
        }
        out.validate()?;
        Ok(out)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        let pointer = |what: &str, d: u8| -> Result<()> {
            ensure!(d % 2 == 0 && u16::from(d) + 2 <= USER_DWORDS, "pass {what} user dword {d} is not a qword of the 16-dword mirror");
            Ok(())
        };
        for (s, d) in self.tables.iter().enumerate() {
            if let Some(d) = d {
                pointer(&format!("table stage {s}"), *d)?;
            }
        }
        if let Some(d) = self.global {
            pointer("global bank", d)?;
        }
        for (first, count) in self.inline.iter().flatten() {
            ensure!(
                u16::from(*first) + 2 * u16::from(*count) <= USER_DWORDS,
                "pass inline range {first}+{count} qwords exceeds the user-data mirror"
            );
        }
        Ok(())
    }

    /// The engine table stage whose block pointer the mirror holds at `dword` after the stock loop
    /// (stages run 0..4, a later stage overwrites the qword).
    pub(crate) fn block_owner(&self, dword: u16) -> Option<u8> {
        (0..4u8).rev().find(|&s| self.tables[s as usize].map(u16::from) == Some(dword))
    }

    /// Whether user dword `d` carries an engine pointer of this pass, and which.
    pub(crate) fn pointer_source(&self, d: u16) -> Option<&'static str> {
        let qword = d & !1;
        if self.tables.iter().flatten().any(|&t| u16::from(t) == qword) {
            return Some("table block");
        }
        if self.global.map(u16::from) == Some(qword) {
            return Some("global bank");
        }
        if self.inline.iter().flatten().any(|&(first, count)| {
            let first = u16::from(first);
            d >= first && d < first + 2 * u16::from(count)
        }) {
            return Some("inline pointer range");
        }
        None
    }
}

// ------------------------------------------------------------------ classification

/// Engine entry class the stock writes into a block field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Class {
    /// 16-byte V# (tables A and C).
    Buffer16,
    /// 32-byte T# (tables B and D).
    Image32,
    /// 8-byte address (table F).
    Address8,
}

impl Class {
    pub(crate) fn admits(self, table: Table) -> bool {
        matches!(
            (self, table),
            (Class::Buffer16, Table::A | Table::C) | (Class::Image32, Table::B | Table::D) | (Class::Address8, Table::F)
        )
    }
}

/// Where one reflected descriptor is served from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// Field `field` of the block whose pointer is in user dword `dword`.
    Block { dword: u16, field: u16, class: Class },
    /// Shader-constant sampler words: immutable sampler.
    StaticSampler([u32; 4]),
    /// No engine slot can serve it; the named owner must claim the binding.
    Owner(String),
}

pub(crate) fn descriptor_type(kind: &DescKind) -> vk::DescriptorType {
    match kind {
        DescKind::StorageBuffer => vk::DescriptorType::STORAGE_BUFFER,
        DescKind::UniformBuffer => vk::DescriptorType::UNIFORM_BUFFER,
        DescKind::SampledImage { .. } => vk::DescriptorType::SAMPLED_IMAGE,
        DescKind::StorageImage { .. } => vk::DescriptorType::STORAGE_IMAGE,
        DescKind::Sampler { .. } => vk::DescriptorType::SAMPLER,
        DescKind::TexelBuffer { storage: false, .. } => vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
        DescKind::TexelBuffer { storage: true, .. } => vk::DescriptorType::STORAGE_TEXEL_BUFFER,
    }
}

fn is_buffer(kind: &DescKind) -> bool {
    matches!(kind, DescKind::StorageBuffer | DescKind::UniformBuffer | DescKind::TexelBuffer { .. })
}

fn field_of(byte: u32, key: &str) -> std::result::Result<u16, String> {
    if byte % FIELD_BYTES != 0 {
        return Err(format!("{key}: byte {byte:#x} is not on an 8-byte pass-table field"));
    }
    u16::try_from(byte / FIELD_BYTES)
        .ok()
        .filter(|&f| f < 0x400)
        .ok_or_else(|| format!("{key}: field {} exceeds the 10-bit pass-table field", byte / FIELD_BYTES))
}

/// Classify one reflected descriptor without pass data (stage side of the join).
pub(crate) fn classify(d: &Descriptor) -> std::result::Result<Source, String> {
    let path = &d.source;
    let key = path.key();
    if let DescKind::Sampler { static_words: Some(words) } = d.kind {
        return Ok(Source::StaticSampler(words));
    }
    // Single-slot bind contracts stay slot-served (checked by `check_native` at bind); runtime arrays and
    // their metadata buffers are global descriptor-bank state.
    if !matches!(d.detail, BindingDetail::Single | BindingDetail::AtomicImageR32Uint | BindingDetail::TexelStoreChannels { .. }) {
        return Ok(Source::Owner(format!("{key}: {:?} (global descriptor-bank array; descriptor-table registry)", d.detail)));
    }
    if path.dynamic {
        return Ok(Source::Owner(format!("{key}: runtime-indexed descriptor without array metadata")));
    }
    if path.chain.first().is_some_and(|&(b, _)| b == DIRECT_MARK) {
        return Err(format!("{key}: descriptor words directly in user dwords (no engine table writes them)"));
    }
    let dword = path.user_sgpr;
    if dword >= USER_DWORDS {
        return Err(format!("{key}: root user dword {dword} outside the 16-dword mirror"));
    }
    match (path.chain.as_slice(), path.byte) {
        ([], byte) => {
            let field = field_of(byte, &key)?;
            match &d.kind {
                k if is_buffer(k) => Ok(Source::Block { dword, field, class: Class::Buffer16 }),
                DescKind::SampledImage { .. } | DescKind::StorageImage { .. } => {
                    Ok(Source::Block { dword, field, class: Class::Image32 })
                }
                DescKind::Sampler { static_words: None } => Ok(Source::Owner(format!(
                    "{key}: S# in the pass block; the stock emitter has no sampler table (table +0E unused): owner sampler"
                ))),
                other => Err(format!("{key}: {other:?} has no pass-table class")),
            }
        }
        ([(hop, false)], 0) if matches!(d.kind, DescKind::StorageBuffer | DescKind::UniformBuffer) => {
            Ok(Source::Block { dword, field: field_of(*hop, &key)?, class: Class::Address8 })
        }
        ([(hop, true)], 0) if is_buffer(&d.kind) => {
            Ok(Source::Block { dword, field: field_of(*hop, &key)?, class: Class::Buffer16 })
        }
        _ => Ok(Source::Owner(format!("{key}: pointer chain beyond one pass-table hop (owner must claim the region)"))),
    }
}

// ------------------------------------------------------------------ plan

/// One lowered stage of the pass.
pub(crate) struct StageProgram<'a> {
    pub flags: vk::ShaderStageFlags,
    pub lowered: &'a Lowered,
    /// First user dwords of the stage's direct vertex tables (AGC direct kinds 8 and 10), 2 dwords each.
    pub vertex_tables: Vec<u16>,
    /// End of the stage's user-data range (header specials +0x16). The lowered `user` push field is
    /// `max(1, user_end)` dwords; dwords at or past `user_end` are padding.
    pub user_end: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlannedBinding {
    pub binding: u32,
    pub ty: vk::DescriptorType,
    pub stages: vk::ShaderStageFlags,
    /// The engine slot serving it, `None` for immutable samplers and owner claims.
    pub slot: Option<SlotKey>,
    pub immutable: Option<[u32; 4]>,
    pub source: Source,
    /// The reflected bind contract (`BindingDetail::AtomicImageR32Uint`, `TexelStoreChannels`).
    pub detail: BindingDetail,
    pub kind: DescKind,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StagePlan {
    pub flags: vk::ShaderStageFlags,
    /// (sv-shader binding, relocated binding) for every set-0 descriptor of the stage.
    pub remap: Vec<(u32, u32)>,
    /// Byte offset of the stage's push block in the pipeline layout.
    pub push_offset: u32,
    pub push_dwords: u32,
    /// Raw user dwords at the start of the push block (`user` field), with the pointer source of each.
    pub user: Vec<Option<&'static str>>,
    pub user_at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BindPlan {
    pub bindings: Vec<PlannedBinding>,
    pub slots: Vec<(SlotKey, SlotTarget)>,
    pub stages: Vec<StagePlan>,
    /// Bindings or push fields no engine slot serves: (stage, description).
    pub owner_claims: Vec<(vk::ShaderStageFlags, String)>,
    /// User dwords with no proven pointer producer: (stage, dword).
    pub value_dwords: Vec<(vk::ShaderStageFlags, u16)>,
}

/// Join the reflected stages of one linked pass with its decoded slots (`startup_reader_draws::pass_slots`).
pub(crate) fn plan(user: &PassUserData, slots: &[SlotKey], stages: &[StageProgram<'_>]) -> Result<BindPlan> {
    user.validate()?;
    // Tables sharing one user dword must be identical, else the stock block depends on dirty order.
    for dword in user.tables.iter().flatten().copied() {
        let owners: Vec<u8> = (0..4u8).filter(|&s| user.tables[s as usize] == Some(dword)).collect();
        if owners.len() > 1 {
            let entries = |s: u8| {
                let mut v: Vec<_> = slots.iter().filter(|k| k.stage == s).map(|k| (format!("{:?}", k.table), k.slot, k.dword)).collect();
                v.sort();
                v
            };
            let first = entries(owners[0]);
            for &s in &owners[1..] {
                ensure!(
                    entries(s) == first,
                    "engine table stages {owners:?} all publish their block at user dword {dword} with different entries; \
                     the stock block then depends on per-stage dirty order (witness pass+0x50 and the dirty mask at 0008E31B)"
                );
            }
        }
    }
    let mut out = BindPlan { bindings: vec![], slots: vec![], stages: vec![], owner_claims: vec![], value_dwords: vec![] };
    let mut by_slot: BTreeMap<(u8, u8, u16, u16), usize> = BTreeMap::new();
    let mut push_offset = 0u32;
    for stage in stages {
        let lowered = stage.lowered;
        let mut remap = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut roots = std::collections::BTreeSet::new();
        for d in &lowered.descriptors {
            ensure!(d.set == 0, "{}: descriptor set {} (sv-shader emits set 0 only)", lowered.key, d.set);
            ensure!(seen.insert(d.binding), "{}: binding {} declared twice", lowered.key, d.binding);
            let ty = descriptor_type(&d.kind);
            let mut source = classify(d).map_err(|e| anyhow::anyhow!("{}: {e}", lowered.key))?;
            if let Source::Block { dword, .. } = source {
                roots.insert(dword);
                if user.block_owner(dword).is_none() {
                    source = if user.global.map(u16::from) == Some(dword) {
                        Source::Owner(format!("{}: global descriptor bank at user dword {dword} ({GLOBAL_BANK_CELL:#x})", d.source.key()))
                    } else {
                        bail!("{}: {} is rooted at user dword {dword}, which no pass table, global bank or inline range of this pass feeds ({user:?})", lowered.key, d.source.key());
                    };
                }
            } else if let Source::Owner(_) = source {
                roots.insert(d.source.user_sgpr);
            }
            let binding = match &source {
                Source::Block { dword, field, class } => {
                    let owner = user.block_owner(*dword).expect("checked above");
                    let mut found = slots.iter().filter(|k| k.stage == owner && k.dword == *field);
                    let slot = *found.next().with_context(|| {
                        format!("{}: {} wants a {class:?} entry at field {field} of the block at user dword {dword} (table stage {owner}); the pass has none", lowered.key, d.source.key())
                    })?;
                    ensure!(found.next().is_none(), "{}: two table-stage-{owner} entries write field {field}", lowered.key);
                    ensure!(class.admits(slot.table), "{}: {} wants {class:?} but field {field} is a table {:?} entry ({slot:?})", lowered.key, d.source.key(), slot.table);
                    let id = (slot.stage, slot.table as u8, slot.slot, slot.dword);
                    match by_slot.get(&id) {
                        Some(&i) => {
                            let b = &mut out.bindings[i];
                            ensure!(b.ty == ty && b.kind == d.kind && b.detail == d.detail, "{}: slot {slot:?} is read as {:?}/{:?} and {:?}/{:?}", lowered.key, b.kind, b.detail, d.kind, d.detail);
                            b.stages |= stage.flags;
                            b.binding
                        }
                        None => {
                            let binding = out.bindings.len() as u32;
                            by_slot.insert(id, out.bindings.len());
                            out.bindings.push(PlannedBinding { binding, ty, stages: stage.flags, slot: Some(slot), immutable: None, source: source.clone(), detail: d.detail, kind: d.kind.clone() });
                            binding
                        }
                    }
                }
                Source::StaticSampler(words) => {
                    let binding = out.bindings.len() as u32;
                    out.bindings.push(PlannedBinding { binding, ty, stages: stage.flags, slot: None, immutable: Some(*words), source: source.clone(), detail: d.detail, kind: d.kind.clone() });
                    binding
                }
                Source::Owner(what) => {
                    out.owner_claims.push((stage.flags, format!("binding {}: {what}", d.binding)));
                    let binding = out.bindings.len() as u32;
                    out.bindings.push(PlannedBinding { binding, ty, stages: stage.flags, slot: None, immutable: None, source: source.clone(), detail: d.detail, kind: d.kind.clone() });
                    binding
                }
            };
            remap.push((d.binding, binding));
        }
        // Push block: the `user` field holds the raw user dwords; other fields need their owner.
        let mut user_dwords = vec![];
        let mut user_at = 0;
        for field in &lowered.push.fields {
            if field.name == "user" {
                user_at = field.at;
                for k in 0..field.dwords {
                    let k = k as u16;
                    let source = user.pointer_source(k).or_else(|| {
                        if stage.vertex_tables.iter().any(|&v| k == v || k == v + 1) {
                            Some("vertex table")
                        } else if roots.contains(&(k & !1)) {
                            Some("descriptor root")
                        } else {
                            None
                        }
                    });
                    let source = if k >= stage.user_end { Some("padding") } else { source };
                    if source.is_none() {
                        out.value_dwords.push((stage.flags, k));
                    }
                    user_dwords.push(source);
                }
            } else {
                out.owner_claims.push((stage.flags, format!("push field {} ({} dwords at {}): no engine slot carries it", field.name, field.dwords, field.at)));
            }
        }
        // A lowered stage that declares no fields still has `user` = max(1) per sv-shader ctx.rs.
        out.stages.push(StagePlan { flags: stage.flags, remap, push_offset, push_dwords: lowered.push.dwords, user: user_dwords, user_at });
        push_offset += 4 * lowered.push.dwords;
    }
    ensure!(push_offset <= 128, "combined push blocks are {push_offset} bytes (Vulkan guarantees 128)");
    for key in slots {
        let target = out
            .bindings
            .iter()
            .find(|b| b.slot == Some(*key))
            .map(|b| SlotTarget::Descriptor { set: 0, binding: b.binding, ty: b.ty, sampler: vk::Sampler::null(), shader_offset_ok: false })
            .unwrap_or(SlotTarget::Unused);
        out.slots.push((*key, target));
    }
    Ok(out)
}

impl BindPlan {
    /// Refuse while any binding or push field needs an owner, or a user dword has no producer.
    pub(crate) fn require_complete(&self) -> Result<()> {
        ensure!(
            self.owner_claims.is_empty() && self.value_dwords.is_empty(),
            "sv-shader binder: unserved {:?}; user value dwords without producer {:?}",
            self.owner_claims,
            self.value_dwords
        );
        Ok(())
    }

    /// Push constants: proven pointer dwords are zero; `values(stage, dword)` supplies the rest.
    pub(crate) fn push(&self, values: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
        ensure!(self.owner_claims.iter().all(|(_, w)| !w.starts_with("push field")), "push fields without owner: {:?}", self.owner_claims);
        let mut out = vec![];
        for stage in &self.stages {
            if stage.push_dwords == 0 {
                continue;
            }
            let mut words = vec![0u32; stage.push_dwords as usize];
            for (k, source) in stage.user.iter().enumerate() {
                if source.is_none() {
                    let value = values(stage.flags, k as u16)
                        .with_context(|| format!("{:?} user dword {k} has no producer in this pass", stage.flags))?;
                    words[stage.user_at as usize + k] = value;
                }
            }
            out.push((stage.flags, stage.push_offset, words.iter().flat_map(|w| w.to_le_bytes()).collect()));
        }
        Ok(out)
    }

    pub(crate) fn push_ranges(&self) -> Vec<vk::PushConstantRange> {
        self.stages
            .iter()
            .filter(|s| s.push_dwords != 0)
            .map(|s| vk::PushConstantRange::default().stage_flags(s.flags).offset(s.push_offset).size(4 * s.push_dwords))
            .collect()
    }

    pub(crate) fn stage(&self, flags: vk::ShaderStageFlags) -> Result<&StagePlan> {
        self.stages.iter().find(|s| s.flags == flags).with_context(|| format!("no {flags:?} stage in the bind plan"))
    }
}

// ------------------------------------------------------------------ request entry and bind checks

/// Plan the bound pass of a reader-draw request: reads the pass user-data bytes and joins the request's
/// slot keys (`startup_reader_draws::pass_slots` order).
///
/// # Safety
/// `request.pass` must be the live linked pass of `request.ctx`.
pub(crate) unsafe fn plan_request(request: &crate::startup_reader_draws::PipelineRequest<'_>, stages: &[LoweredStage]) -> Result<BindPlan> {
    let user = unsafe { PassUserData::read(request.pass)? };
    let keys: Vec<SlotKey> = request.slots.iter().map(|(k, _)| *k).collect();
    let programs: Vec<StageProgram<'_>> = stages.iter().map(LoweredStage::program).collect();
    let plan = plan(&user, &keys, &programs).with_context(|| format!("sv-shader binder for pass {:#x}", request.pass))?;
    for (key, view) in request.slots {
        if let (Some(b), crate::startup_reader_draws::SlotView::Native(native)) = (plan.bindings.iter().find(|b| b.slot == Some(*key)), view) {
            check_native(b, native).with_context(|| format!("{key:?}"))?;
        }
        if let (Some(b), crate::startup_reader_draws::SlotView::Cpu { .. }) = (plan.bindings.iter().find(|b| b.slot == Some(*key)), view) {
            ensure!(
                matches!(b.ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER),
                "{key:?}: pending CPU constants cannot back a {:?} descriptor",
                b.ty
            );
        }
    }
    Ok(plan)
}

fn format_channels(format: vk::Format) -> Option<u8> {
    use vk::Format as F;
    Some(match format {
        F::R8_UNORM | F::R8_SNORM | F::R8_UINT | F::R8_SINT | F::R16_UNORM | F::R16_SNORM | F::R16_UINT | F::R16_SINT
        | F::R16_SFLOAT | F::R32_UINT | F::R32_SINT | F::R32_SFLOAT => 1,
        F::R8G8_UNORM | F::R8G8_SNORM | F::R8G8_UINT | F::R8G8_SINT | F::R16G16_UNORM | F::R16G16_SNORM | F::R16G16_UINT
        | F::R16G16_SINT | F::R16G16_SFLOAT | F::R32G32_UINT | F::R32G32_SINT | F::R32G32_SFLOAT => 2,
        F::B10G11R11_UFLOAT_PACK32 | F::R32G32B32_UINT | F::R32G32B32_SINT | F::R32G32B32_SFLOAT => 3,
        F::R8G8B8A8_UNORM | F::R8G8B8A8_SNORM | F::R8G8B8A8_UINT | F::R8G8B8A8_SINT | F::B8G8R8A8_UNORM
        | F::A2B10G10R10_UNORM_PACK32 | F::R16G16B16A16_UNORM | F::R16G16B16A16_SNORM | F::R16G16B16A16_UINT
        | F::R16G16B16A16_SINT | F::R16G16B16A16_SFLOAT | F::R32G32B32A32_UINT | F::R32G32B32A32_SINT
        | F::R32G32B32A32_SFLOAT => 4,
        _ => return None,
    })
}

/// Bind-time guard for one slot-served binding against the native view behind the slot: descriptor
/// family, then the reflected single-slot contracts. A mismatch is a focused refusal, never a silently
/// wrong descriptor.
pub(crate) fn check_native(b: &PlannedBinding, native: &crate::startup_reader_chokes::NativeBinding) -> Result<()> {
    use crate::startup_reader_chokes::NativeBinding;
    match (b.ty, native) {
        (vk::DescriptorType::SAMPLED_IMAGE, NativeBinding::Image { usage, .. }) => {
            ensure!(usage.contains(vk::ImageUsageFlags::SAMPLED), "sampled binding {} on an image without SAMPLED usage", b.binding)
        }
        (vk::DescriptorType::STORAGE_IMAGE, NativeBinding::Image { usage, format, range, .. }) => {
            ensure!(usage.contains(vk::ImageUsageFlags::STORAGE), "storage binding {} on an image without STORAGE usage", b.binding);
            if b.detail == BindingDetail::AtomicImageR32Uint {
                ensure!(
                    *format == vk::Format::R32_UINT && range.level_count == 1,
                    "binding {} is updated with image atomics: needs a single-mip R32_UINT view, has {format:?} mips {}",
                    b.binding,
                    range.level_count
                );
            }
        }
        (vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER, NativeBinding::Buffer { .. }) => {}
        (vk::DescriptorType::UNIFORM_TEXEL_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER, NativeBinding::Buffer { format, .. }) => {
            let format = format.with_context(|| format!("texel binding {} on an untyped buffer view", b.binding))?;
            if let BindingDetail::TexelStoreChannels { channels } = b.detail {
                let have = format_channels(format).with_context(|| format!("texel store binding {}: channel count of {format:?} not tabled", b.binding))?;
                ensure!(have <= channels, "texel store binding {} writes {channels} channels; the native view {format:?} has {have}", b.binding);
            }
        }
        (ty, native) => bail!("binding {} ({ty:?}) cannot be served by {native:?}", b.binding),
    }
    Ok(())
}

// ------------------------------------------------------------------ SPIR-V relocation

const OP_TYPE_POINTER: u32 = 32;
const OP_VARIABLE: u32 = 59;
const OP_DECORATE: u32 = 71;
const OP_MEMBER_DECORATE: u32 = 72;
const SC_PUSH_CONSTANT: u32 = 9;
const DECO_BINDING: u32 = 33;
const DECO_DESCRIPTOR_SET: u32 = 34;
const DECO_OFFSET: u32 = 35;

/// Rewrite descriptor binding numbers (`remap`) and shift the push block's member offsets by `push_offset`.
pub(crate) fn relocate(spirv: &[u32], remap: &[(u32, u32)], push_offset: u32) -> Result<Vec<u32>> {
    let mut code = spirv.to_vec();
    ensure!(code.len() >= 5 && code[0] == 0x0723_0203, "SPIR-V header missing");
    let mut instructions = vec![];
    let mut pointers = BTreeMap::new();
    let mut push_ptr = None;
    let mut at = 5;
    while at < code.len() {
        let n = (code[at] >> 16) as usize;
        ensure!(n != 0 && n <= code.len() - at, "SPIR-V instruction truncated at word {at}");
        let op = code[at] & 0xFFFF;
        instructions.push((at, op, n));
        if op == OP_TYPE_POINTER && n == 4 && code[at + 2] == SC_PUSH_CONSTANT {
            pointers.insert(code[at + 1], code[at + 3]);
        }
        if op == OP_VARIABLE && n >= 4 && code[at + 3] == SC_PUSH_CONSTANT {
            ensure!(push_ptr.replace(code[at + 1]).is_none(), "more than one push block");
        }
        at += n;
    }
    let push_struct = push_ptr.and_then(|p| pointers.get(&p).copied());
    let mut rebound = std::collections::BTreeSet::new();
    for (at, op, n) in instructions {
        if op == OP_DECORATE && n == 4 && code[at + 2] == DECO_DESCRIPTOR_SET {
            ensure!(code[at + 3] == 0, "descriptor set {} (binder expects set 0)", code[at + 3]);
        } else if op == OP_DECORATE && n == 4 && code[at + 2] == DECO_BINDING {
            let old = code[at + 3];
            let new = remap.iter().find(|(o, _)| *o == old).map(|(_, n)| *n).with_context(|| format!("SPIR-V binding {old} has no planned binding"))?;
            code[at + 3] = new;
            rebound.insert(old);
        } else if op == OP_MEMBER_DECORATE && n == 5 && code[at + 3] == DECO_OFFSET && push_struct == Some(code[at + 1]) {
            code[at + 4] = code[at + 4].checked_add(push_offset).context("push offset overflow")?;
        }
    }
    ensure!(
        remap.iter().all(|(o, _)| rebound.contains(o)),
        "planned bindings {:?} not all decorated in the module (decorated {rebound:?})",
        remap
    );
    Ok(code)
}

// ------------------------------------------------------------------ Vulkan objects

/// Descriptor set layout, pipeline layout and immutable samplers of a plan; destroyed on drop.
pub(crate) struct Layouts {
    device: Device,
    pub set_layout: vk::DescriptorSetLayout,
    pub pipeline_layout: vk::PipelineLayout,
    pub samplers: Vec<vk::Sampler>,
}

impl Drop for Layouts {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline_layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.pipeline_layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.set_layout, None);
            }
            for &s in &self.samplers {
                self.device.destroy_sampler(s, None);
            }
        }
    }
}

/// An immutable sampler for shader-constant S# words. Refuses encodings the Vulkan mapping approximates.
pub(crate) fn static_sampler(device: &Device, words: [u32; 4]) -> Result<vk::Sampler> {
    let p = sv_shader::reflect::SamplerDesc::from_words(words).params(false, false);
    ensure!(
        !p.approximate && !p.unnormalized && p.anisotropy.is_none() && p.reduction == 0,
        "static sampler {words:08x?} needs an encoding the binder does not admit ({p:?})"
    );
    Ok(unsafe {
        device.create_sampler(
            &vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::from_raw(p.mag_filter))
                .min_filter(vk::Filter::from_raw(p.min_filter))
                .mipmap_mode(vk::SamplerMipmapMode::from_raw(p.mipmap_mode))
                .address_mode_u(vk::SamplerAddressMode::from_raw(p.address[0]))
                .address_mode_v(vk::SamplerAddressMode::from_raw(p.address[1]))
                .address_mode_w(vk::SamplerAddressMode::from_raw(p.address[2]))
                .mip_lod_bias(p.mip_lod_bias)
                .min_lod(p.min_lod)
                .max_lod(p.max_lod)
                .border_color(vk::BorderColor::from_raw(p.border_color)),
            None,
        )?
    })
}

/// # Safety
/// `device` must outlive the returned layouts' users (pipelines and recorded draws).
pub(crate) unsafe fn create_layouts(device: &Device, plan: &BindPlan) -> Result<Layouts> {
    plan.require_complete()?;
    let mut out = Layouts { device: device.clone(), set_layout: vk::DescriptorSetLayout::null(), pipeline_layout: vk::PipelineLayout::null(), samplers: vec![] };
    let mut immutable: Vec<(u32, usize)> = vec![];
    for b in &plan.bindings {
        if let Some(words) = b.immutable {
            out.samplers.push(static_sampler(device, words)?);
            immutable.push((b.binding, out.samplers.len() - 1));
        }
    }
    let layout_bindings: Vec<vk::DescriptorSetLayoutBinding<'_>> = plan
        .bindings
        .iter()
        .map(|b| {
            let mut l = vk::DescriptorSetLayoutBinding::default().binding(b.binding).descriptor_count(1).descriptor_type(b.ty).stage_flags(b.stages);
            if let Some(&(_, i)) = immutable.iter().find(|(binding, _)| *binding == b.binding) {
                l = l.immutable_samplers(std::slice::from_ref(&out.samplers[i]));
            }
            l
        })
        .collect();
    unsafe {
        if !layout_bindings.is_empty() {
            out.set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&layout_bindings), None)?;
        }
        let sets: Vec<vk::DescriptorSetLayout> = (out.set_layout != vk::DescriptorSetLayout::null()).then_some(out.set_layout).into_iter().collect();
        let ranges = plan.push_ranges();
        out.pipeline_layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges), None)?;
    }
    Ok(out)
}

/// Relocated SPIR-V for every planned stage, in plan order.
pub(crate) fn relocated_modules(plan: &BindPlan, stages: &[StageProgram<'_>]) -> Result<Vec<(vk::ShaderStageFlags, Vec<u32>)>> {
    ensure!(plan.stages.len() == stages.len(), "plan/stage count mismatch");
    plan.stages
        .iter()
        .zip(stages)
        .map(|(p, s)| Ok((p.flags, relocate(&s.lowered.spirv, &p.remap, p.push_offset).with_context(|| format!("{}", s.lowered.key))?)))
        .collect()
}

/// A stage lowered for the binder, with the header facts the join needs.
pub(crate) struct LoweredStage {
    pub flags: vk::ShaderStageFlags,
    pub lowered: std::sync::Arc<Lowered>,
    pub vertex_tables: Vec<u16>,
    pub user_end: u16,
}

impl LoweredStage {
    pub(crate) fn program(&self) -> StageProgram<'_> {
        StageProgram { flags: self.flags, lowered: &self.lowered, vertex_tables: self.vertex_tables.clone(), user_end: self.user_end }
    }
}

/// Lower every stage of one mounted graphics or compute pass through the shared policy
/// (`lower_pass_stage_with_features`) and read the header facts of each.
pub(crate) fn lower_pass(
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    pass: &crate::startup_effect_readiness::PassStages,
    enabled: crate::vk_device::EnabledShaderFeatures,
) -> Result<Vec<LoweredStage>> {
    use crate::startup_effect_readiness::PassStages;
    let ids = match pass {
        PassStages::Graphics { vertex, fragment, .. } => {
            let mut ids = vec![(vk::ShaderStageFlags::VERTEX, *vertex)];
            ids.extend(fragment.map(|f| (vk::ShaderStageFlags::FRAGMENT, f)));
            ids
        }
        PassStages::Compute(id) => vec![(vk::ShaderStageFlags::COMPUTE, *id)],
        PassStages::Unlowered(_) => bail!("pass is not lowered natively (unlowered stage)"),
    };
    ids.into_iter()
        .map(|(flags, id)| {
            let lowered = super::lower_pass_stage_with_features(readiness, pass, id, enabled)
                .with_context(|| format!("stage {}-{}", id.family, id.ordinal))?;
            let program = readiness
                .stage(id)
                .and_then(|s| s.program.as_ref())
                .with_context(|| format!("stage {}-{} has no mounted program", id.family, id.ordinal))?;
            let reflection = &program.reflection;
            Ok(LoweredStage {
                flags,
                lowered: std::sync::Arc::new(lowered),
                vertex_tables: [8usize, 10].iter().filter_map(|&k| reflection.direct_user_dwords[k]).collect(),
                user_end: reflection.user_data_dwords.end,
            })
        })
        .collect()
}

// ------------------------------------------------------------------ graphics pipeline

/// Engine-derived fixed state of one graphics pipeline (the provider reads it from the engine
/// declaration, recipe and render configuration, exactly as for its hand-lowered pipeline).
pub(crate) struct FixedGraphics<'a> {
    pub vertex_bindings: &'a [vk::VertexInputBindingDescription],
    pub vertex_attributes: &'a [vk::VertexInputAttributeDescription],
    pub topology: vk::PrimitiveTopology,
    pub cull: vk::CullModeFlags,
    pub front_face: vk::FrontFace,
    pub blend: &'a [vk::PipelineColorBlendAttachmentState],
    pub blend_constants: [f32; 4],
    pub depth: &'a vk::PipelineDepthStencilStateCreateInfo<'a>,
    pub color_formats: &'a [vk::Format],
    pub depth_format: vk::Format,
    pub stencil_format: vk::Format,
    pub samples: vk::SampleCountFlags,
}

/// A graphics pipeline built from sv-shader modules through a [`BindPlan`]; owns its layouts.
pub(crate) struct SvPipeline {
    pub layouts: Layouts,
    pub pipeline: vk::Pipeline,
}

impl Drop for SvPipeline {
    fn drop(&mut self) {
        if self.pipeline != vk::Pipeline::null() {
            unsafe { self.layouts.device.destroy_pipeline(self.pipeline, None) };
        }
    }
}

impl SvPipeline {
    pub(crate) fn set_layouts(&self) -> Vec<vk::DescriptorSetLayout> {
        (self.layouts.set_layout != vk::DescriptorSetLayout::null()).then_some(self.layouts.set_layout).into_iter().collect()
    }
}

/// Every non-builtin vertex-stage input location must be fed by the engine declaration.
pub(crate) fn check_vertex_inputs(stages: &[LoweredStage], attributes: &[vk::VertexInputAttributeDescription]) -> Result<()> {
    for stage in stages.iter().filter(|s| s.flags == vk::ShaderStageFlags::VERTEX) {
        for input in stage.lowered.inputs.iter().filter(|i| i.builtin.is_none()) {
            ensure!(
                attributes.iter().any(|a| a.location == input.location),
                "{}: vertex input location {} (semantic {}) has no attribute in the engine declaration {attributes:?}",
                stage.lowered.key,
                input.location,
                input.semantic
            );
        }
    }
    Ok(())
}

/// # Safety
/// `device` must be the logical device whose enabled features are `enabled`; the returned pipeline must
/// be retired after the last recording that uses it.
pub(crate) unsafe fn build_graphics(
    device: &Device,
    plan: &BindPlan,
    stages: &[LoweredStage],
    fixed: &FixedGraphics<'_>,
    enabled: crate::vk_device::EnabledShaderFeatures,
) -> Result<SvPipeline> {
    for stage in stages {
        super::check_enabled_features(&stage.lowered, enabled)?;
    }
    check_vertex_inputs(stages, fixed.vertex_attributes)?;
    let programs: Vec<StageProgram<'_>> = stages.iter().map(LoweredStage::program).collect();
    let code = relocated_modules(plan, &programs)?;
    let layouts = unsafe { create_layouts(device, plan)? };
    struct Modules<'d>(&'d Device, Vec<vk::ShaderModule>);
    impl Drop for Modules<'_> {
        fn drop(&mut self) {
            for &m in &self.1 {
                unsafe { self.0.destroy_shader_module(m, None) };
            }
        }
    }
    let mut modules = Modules(device, vec![]);
    for (_, words) in &code {
        modules.1.push(unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)? });
    }
    let infos: Vec<vk::PipelineShaderStageCreateInfo<'_>> = code
        .iter()
        .zip(&modules.1)
        .map(|((flags, _), &module)| vk::PipelineShaderStageCreateInfo::default().stage(*flags).module(module).name(c"main"))
        .collect();
    let vertex = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(fixed.vertex_bindings)
        .vertex_attribute_descriptions(fixed.vertex_attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(fixed.topology);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(fixed.cull)
        .front_face(fixed.front_face)
        .line_width(1.0);
    let sample_mask = [u32::MAX];
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(fixed.samples).sample_mask(&sample_mask);
    let color_blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(fixed.blend).blend_constants(fixed.blend_constants);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(fixed.color_formats)
        .depth_attachment_format(fixed.depth_format)
        .stencil_attachment_format(fixed.stencil_format);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&infos)
        .vertex_input_state(&vertex)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .depth_stencil_state(fixed.depth)
        .color_blend_state(&color_blend)
        .dynamic_state(&dynamic)
        .layout(layouts.pipeline_layout)
        .push_next(&mut rendering);
    let origins: Vec<super::ShaderOrigin> = stages.iter().map(|s| super::ShaderOrigin::SvShader(s.lowered.clone())).collect();
    unsafe { super::check_create_info(&origins, &info)? };
    let pipeline = unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), std::slice::from_ref(&info), None) }
        .map_err(|(_, e)| anyhow::anyhow!("sv-shader graphics pipeline: {e:?}"))?[0];
    Ok(SvPipeline { layouts, pipeline })
}

// ------------------------------------------------------------------ provider route

/// One sv-shader route for a reader-draw provider: the pass's lowered stages (lowered once, off the frame
/// path) and the pipelines built for each engine fixed-state key.
pub(crate) struct SvRoute<K> {
    pub stages: Vec<LoweredStage>,
    pub enabled: crate::vk_device::EnabledShaderFeatures,
    pipelines: std::collections::HashMap<K, (std::sync::Arc<SvPipeline>, Signature)>,
}

/// Layout-relevant part of a plan; a cached pipeline is reused only for an identical signature.
type Signature = (Vec<(u32, vk::DescriptorType, vk::ShaderStageFlags, Option<[u32; 4]>)>, Vec<(u32, u32, u32)>);

fn signature(plan: &BindPlan) -> Signature {
    (
        plan.bindings.iter().map(|b| (b.binding, b.ty, b.stages, b.immutable)).collect(),
        plan.push_ranges().iter().map(|r| (r.stage_flags.as_raw(), r.offset, r.size)).collect(),
    )
}

impl<K: std::hash::Hash + Eq + Clone> SvRoute<K> {
    /// Lower the mounted pass of `effect` that links `vertex` (CPU only; call at registration).
    pub(crate) fn lower(
        readiness: &crate::startup_effect_readiness::EffectReadiness,
        effect: &str,
        vertex: crate::startup_effect_readiness::StageId,
        enabled: crate::vk_device::EnabledShaderFeatures,
    ) -> Result<Self> {
        let pass = super::pass_of(readiness, effect, vertex)?;
        Ok(Self { stages: lower_pass(readiness, pass, enabled)?, enabled, pipelines: Default::default() })
    }

    /// The provider answer for one draw: slot targets and push constants from the bind plan of the bound
    /// pass, the pipeline for `key` (built on first use from `fixed`), and `extra_vertex` streams.
    ///
    /// # Safety
    /// `request` must describe the live bound pass; `device` must be the recording's device.
    pub(crate) unsafe fn native_pipeline(
        &mut self,
        request: &crate::startup_reader_draws::PipelineRequest<'_>,
        device: &Device,
        key: &K,
        fixed: &FixedGraphics<'_>,
        viewport: vk::Viewport,
        scissor: vk::Rect2D,
        extra_vertex: Vec<(u32, crate::startup_reader_draws::BufferSlice)>,
    ) -> Result<crate::startup_reader_draws::NativePipeline> {
        let plan = unsafe { plan_request(request, &self.stages)? };
        plan.require_complete()?;
        let push = plan.push(|_, _| None)?;
        let sig = signature(&plan);
        let pipeline = match self.pipelines.get(key) {
            Some((p, known)) => {
                ensure!(*known == sig, "sv-shader route: pass layout changed for a cached pipeline key ({known:?} -> {sig:?})");
                p.clone()
            }
            None => {
                let built = std::sync::Arc::new(unsafe { build_graphics(device, &plan, &self.stages, fixed, self.enabled)? });
                eprintln!(
                    "[sv-binder] pipeline created for {}: bindings {:?}",
                    self.stages.iter().map(|s| s.lowered.key.to_string()).collect::<Vec<_>>().join("+"),
                    plan.bindings.iter().map(|b| (b.binding, b.ty, b.slot)).collect::<Vec<_>>()
                );
                self.pipelines.insert(key.clone(), (built.clone(), sig));
                built
            }
        };
        Ok(crate::startup_reader_draws::NativePipeline {
            pipeline: pipeline.pipeline,
            layout: pipeline.layouts.pipeline_layout,
            set_layouts: pipeline.set_layouts(),
            slots: plan.slots,
            viewport,
            scissor,
            push,
            lease: pipeline,
            call: None,
            extra_vertex,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::ResourcePath;

    fn desc(binding: u32, kind: DescKind, user: u16, chain: Vec<(u32, bool)>, byte: u32) -> Descriptor {
        Descriptor { set: 0, binding, kind, source: ResourcePath { user_sgpr: user, chain, byte, dynamic: false }, writable: false, detail: BindingDetail::Single }
    }

    #[test]
    fn sf_solid_paths_are_two_f_fields_of_one_block() {
        let vs = desc(0, DescKind::StorageBuffer, 2, vec![(0x0, false)], 0);
        let ps = desc(0, DescKind::StorageBuffer, 2, vec![(0x8, false)], 0);
        assert_eq!(classify(&vs).unwrap(), Source::Block { dword: 2, field: 0, class: Class::Address8 });
        assert_eq!(classify(&ps).unwrap(), Source::Block { dword: 2, field: 1, class: Class::Address8 });
    }

    #[test]
    fn im_paths_are_a_v_sharp_and_an_f_address() {
        let a = desc(0, DescKind::StorageBuffer, 0, vec![], 0);
        let f = desc(1, DescKind::StorageBuffer, 0, vec![(0x10, false)], 0);
        assert_eq!(classify(&a).unwrap(), Source::Block { dword: 0, field: 0, class: Class::Buffer16 });
        assert_eq!(classify(&f).unwrap(), Source::Block { dword: 0, field: 2, class: Class::Address8 });
        let t = desc(0, DescKind::SampledImage { dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Float }, 0, vec![], 0x10);
        assert_eq!(classify(&t).unwrap(), Source::Block { dword: 0, field: 2, class: Class::Image32 });
    }

    #[test]
    fn misaligned_and_direct_paths_refuse() {
        assert!(classify(&desc(0, DescKind::StorageBuffer, 2, vec![], 4)).is_err());
        assert!(classify(&desc(0, DescKind::StorageBuffer, 2, vec![(DIRECT_MARK, false)], 0)).is_err());
    }

    #[test]
    fn shared_dword_owner_is_last_stage() {
        let user = PassUserData { tables: [Some(2), Some(2), None, None], global: Some(0), ..Default::default() };
        assert_eq!(user.block_owner(2), Some(1));
        assert_eq!(user.pointer_source(1), Some("global bank"));
        assert_eq!(user.pointer_source(3), Some("table block"));
        assert_eq!(user.pointer_source(4), None);
    }

    #[test]
    fn relocation_rewrites_bindings_and_push_offsets() {
        // header + OpTypePointer %p PushConstant %s + OpVariable %p %v PushConstant
        // + OpDecorate %b Binding 0 + OpMemberDecorate %s 0 Offset 0
        let words = vec![
            0x0723_0203, 0x0001_0600, 0, 100, 0,
            (4 << 16) | OP_TYPE_POINTER, 10, SC_PUSH_CONSTANT, 11,
            (4 << 16) | OP_VARIABLE, 10, 12, SC_PUSH_CONSTANT,
            (4 << 16) | OP_DECORATE, 13, DECO_BINDING, 0,
            (5 << 16) | OP_MEMBER_DECORATE, 11, 0, DECO_OFFSET, 0,
        ];
        let out = relocate(&words, &[(0, 3)], 32).unwrap();
        assert_eq!(out[16], 3);
        assert_eq!(out[21], 32);
        assert!(relocate(&words, &[(1, 3)], 0).is_err());
    }
}
