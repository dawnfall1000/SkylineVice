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
//!   (a rebased pointer from `wrapper[+0x30]`, indexed by the effect layout's first byte).
//!   The textured Scaleform passes skip that preload (parameter ID 0xFF). Their sampler index
//!   comes from the interned manager slot at `01A20542` / `01A21946`, staged at `+0x9B50` and
//!   copied at `01A20F05` / `01A21FDA` to user dword `pass[+0x56]` (4 in these passes).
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
//!     table +0E is the cook flag 085146B0 sets, not a sampler count) and need an owner sampler.
//!   - one raw pointer hop `[h]`, byte 0: the 8-byte address at field `h / 8`: table F.
//!   - one V# hop `{h}`, byte 0: the buffer of the V# at field `h / 8`: table A or C.
//! * `k` is the global bank (`pass[+0x54]`): the sampler array and its count are served by
//!   the native sampler registry; other bank regions remain owner claims.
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
use std::sync::Arc;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, Lowered};

use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DescriptorWrite, SlotKey, SlotTarget, Table};
use crate::startup_state_registry as state;
use crate::vk_device::EnabledShaderFeatures;

/// `pass[+0x50+s]`: user dword of engine table stage `s`'s block pointer (0008E30D, 0008F09A).
pub(crate) const PASS_TABLE_USER_DWORD: usize = 0x50;
/// `pass[+0x54]`: user dword of the global descriptor-bank pointer (0008E12C).
pub(crate) const PASS_GLOBAL_USER_DWORD: usize = 0x54;
/// `pass[+0x56]`: first user dword of 32-bit values written by 0009B5AA.
pub(crate) const PASS_VALUE_USER_DWORD: usize = 0x56;
/// Count of scalar dwords (linker 08515353..0851536A).
pub(crate) const PASS_VALUE_COUNT: usize = 0x57;
/// `pass[+0x58]` / `pass[+0x5A]`: (first dword, qword count) of the two inline pointer ranges (0008F4F8, 0008F63D).
pub(crate) const PASS_INLINE_RANGES: [usize; 2] = [0x58, 0x5A];
/// Cell whose value the stock stores at `pass[+0x54]` (0008E140).
pub(crate) static GLOBAL_BANK_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SvBinderGlobalBankCell"));
/// Size of one pass-table field in the block (0008E4AA `lea rcx, [r8+rcx*8]`).
pub(crate) const FIELD_BYTES: u32 = 8;
/// User-data mirror ctx+1E6A8 holds 8 qwords (0008E14A indexes `byte >> 1` next to ctx+1E6E8).
pub(crate) const USER_DWORDS: u16 = 16;
const NONE: u8 = 0xFF;
/// `sv_shader::reflect::DIRECT_MARK`: descriptor words directly in user registers.
const DIRECT_MARK: u32 = u32::MAX;
/// `sv_shader::reflect::INLINE_MARK`: the raw buffer of the packed inline qword in user dwords `k, k+1`.
const INLINE_MARK: u32 = u32::MAX - 1;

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
    /// First value dword and count of scalar user registers (+56/+57).
    pub value_range: Option<(u8, u8)>,
}

fn byte(b: u8) -> Option<u8> {
    (b != NONE).then_some(b)
}

fn decode_value_range(base: u8, count: u8) -> Result<Option<(u8, u8)>> {
    if count == 0 && base == NONE {
        return Ok(None);
    }
    ensure!(count > 0 && u16::from(base) + u16::from(count) <= USER_DWORDS,
        "invalid linked scalar user-data range {base}+{count}");
    Ok(Some((base, count)))
}

/// One graphics preload entry from 0009B4F0..0009B5AA. The first byte of the
/// selected pass parameter record is a scalar *index*, not a count. High bit
/// routes to WriteComputeScalarArguments; 0xFF skips this preload entirely.
/// The 16-byte source is selected by the first byte of the serialized effect,
/// not the pass ordinal. Low dword subtraction matches `sub esi, edx`.
pub(crate) fn decode_graphics_preload(
    user: &PassUserData, argument: u8, effect_index: u8, source_rows: &[u8], ring_base: u64,
) -> Result<Option<(u16, u32)>> {
    if argument == NONE || argument & 0x80 != 0 {
        return Ok(None);
    }
    let (base, count) = user.value_range.context("pass has no scalar user-data range")?;
    ensure!(argument < count, "preloaded scalar index {argument} outside {count} dwords");
    let at = usize::from(effect_index) * 16;
    let word = source_rows.get(at..at + 4).context("scalar preload source row missing")?;
    Ok(Some((u16::from(base) + u16::from(argument), u32::from_le_bytes(word.try_into()?).wrapping_sub(ring_base as u32))))
}

impl PassUserData {
    /// # Safety
    /// `pass` must be a live linked pass object (ctx+121D8).
    pub(crate) unsafe fn read(pass: usize) -> Result<Self> {
        ensure!(pass != 0, "no linked pass");
        let bytes: [u8; 12] = unsafe { rd(pass + PASS_TABLE_USER_DWORD) };
        Self::from_link_bytes(bytes)
    }

    pub(crate) fn from_link_bytes(bytes: [u8; 12]) -> Result<Self> {
        let at = |offset: usize| bytes[offset - PASS_TABLE_USER_DWORD];
        let mut out = PassUserData {
            tables: std::array::from_fn(|s| byte(bytes[s])),
            global: byte(at(PASS_GLOBAL_USER_DWORD)),
            value_range: decode_value_range(at(PASS_VALUE_USER_DWORD), at(PASS_VALUE_COUNT))?,
            ..Default::default()
        };
        for (k, offset) in PASS_INLINE_RANGES.into_iter().enumerate() {
            let count = at(offset + 1);
            if count != 0 {
                out.inline[k] = Some((at(offset), count));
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

    /// Inline range and element for a complete qword with no overlapping producer.
    pub(crate) fn inline_element(&self, dword: u16) -> Option<(usize, u16)> {
        if dword >= USER_DWORDS - 1
            || [dword, dword + 1].into_iter().any(|d| self.pointer_source(d) != Some("inline pointer range"))
        {
            return None;
        }
        let mut found = None;
        for (range, span) in self.inline.iter().copied().enumerate() {
            let Some((first, count)) = span else { continue };
            let first = u16::from(first);
            let end = first + 2 * u16::from(count);
            if count == 0 || first > dword + 1 || end <= dword {
                continue;
            }
            if found.is_some() || first > dword || end <= dword + 1 || (dword - first) % 2 != 0 {
                return None;
            }
            found = Some((range, (dword - first) / 2));
        }
        found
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
    /// Raw inline buffer identified by the first user dword of the linked qword, not a SlotKey.
    InlineBuffer { dword: u16 },
    /// Shader-constant sampler words: immutable sampler.
    StaticSampler([u32; 4]),
    /// The one proved global bank: `pass[+54]` -> V# at +0 -> engine sampler slots.
    GlobalSamplers,
    /// Read-only u32 count for the matching global sampler array.
    GlobalSamplerCount,
    /// Explicit depth material owner. Five T32 reads in mesh 0-5136 bound
    /// the dense image array. The live count travels in a separate buffer.
    MaterialImageBank,
    /// Single 2D view selected by the skinned cascade mesh stage.
    CascadeMeshImage,
    /// MS1631 PC19CC..1A38 indexes the texture at +8C in each 90h ripple row.
    CascadeRippleImages(u32),
    CascadePixelImages(u32),
    CascadePixelSamplers(u32),
    /// One mesh 1D view or four fragment 2D views (PS5996, PS2007/2008).
    ModelImageBank,
    /// Two or three fragment cube views, paired with twelve or eleven flat views.
    ModelCubeImageBank(u32),
    /// Both PS2007/2008 sample paths for word 3 read a 2D array at local index zero.
    ProxyImageBank,
    /// PS2421, PS2438 and PS1967 read five, six and ten flat 2D views respectively.
    /// PS3679/3680 read seven alongside one layered view and the mesh 1D view.
    ProxyFlatImageBank(u32),
    /// PS6063/6064 share one flat 2D array across four material views and
    /// the ripple images selected by the 0x90-byte A227 records at +0x8c.
    GrassImageBank(u32),
    /// PS5197/5198 share each material bank with the terrain views
    /// selected by the flat (+144h) and layered (+164h) constants.
    FourLayerImageBank { count: u32, arrayed: bool },
    /// VS5146 reads six flat D2 views from the shadow material record.
    ShadowMeshImages,
    /// PS5197/5198 use one R16_UINT mip chain and one writable R32_UINT
    /// feedback view. Each is written as a single DescriptorResource::Image.
    TerrainIndirection,
    TerrainFeedback,
    /// A single rebased 2D displacement map for the meshlet setup dispatch.
    CaptureImageBank,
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
    // r63-desc: shader reflection proved the stock packed-qword decode. A native
    // provider joins its dword to the linked range, never to console descriptor bits.
    if path.chain.as_slice() == [(INLINE_MARK, false)] && path.byte == 0 {
        return match d.kind {
            DescKind::StorageBuffer | DescKind::UniformBuffer if d.detail == BindingDetail::Single => {
                Ok(Source::InlineBuffer { dword: path.user_sgpr })
            }
            ref other => Err(format!("{key}: inline buffer used as {other:?}")),
        };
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
                    "{key}: S# in the pass block; the stock emitter has no sampler table (+0E is the cook flag): owner sampler"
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
    /// The engine slot serving it, `None` for inline buffers, samplers and owner claims.
    pub slot: Option<SlotKey>,
    pub immutable: Option<[u32; 4]>,
    pub source: Source,
    /// The reflected bind contract (`BindingDetail::AtomicImageR32Uint`, `TexelStoreChannels`).
    pub detail: BindingDetail,
    pub kind: DescKind,
}

impl PlannedBinding {
    pub(crate) fn immutable_sampler(&self) -> Option<ImmutableSampler> {
        self.immutable.map(|words| ImmutableSampler {
            words,
            comparison: self.detail == BindingDetail::ComparisonSampler,
        })
    }

    fn explicit_image_bank(&self) -> bool {
        matches!(self.source, Source::CascadeRippleImages(_) | Source::CascadePixelImages(_) | Source::CascadeMeshImage
            | Source::MaterialImageBank | Source::ModelImageBank | Source::ModelCubeImageBank(_)
            | Source::ProxyImageBank | Source::ProxyFlatImageBank(_) | Source::GrassImageBank(_)
            | Source::FourLayerImageBank { .. } | Source::ShadowMeshImages | Source::CaptureImageBank
            | Source::TerrainIndirection | Source::TerrainFeedback)
    }

    fn descriptor_count(&self) -> u32 {
        match self.source {
            Source::GlobalSamplers => state::SAMPLER_SLOTS,
            Source::CascadeRippleImages(count) | Source::CascadePixelImages(count) | Source::CascadePixelSamplers(count) => count,
            Source::MaterialImageBank => 5,
            Source::ShadowMeshImages => 6,
            Source::ModelCubeImageBank(count) => count,
            Source::ModelImageBank if self.stages == vk::ShaderStageFlags::FRAGMENT => 4,
            Source::ProxyFlatImageBank(count) | Source::GrassImageBank(count)
            | Source::FourLayerImageBank { count, .. } => count,
            _ => 1,
        }
    }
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
    /// Reflected one-dword `buffer_stride_N` push fields: (field name, absolute push dword). No engine
    /// slot carries them; `BindPlan::push` packs one only from the caller's typed owner and never
    /// defaults it. They stay in `owner_claims`, so `require_complete` still refuses them.
    pub strides: Vec<(String, u32)>,
    /// Mesh stage only: absolute push dword of `sv_shader::ngg::MESHLET_BASE_FIELD`. The meshlet draw owns it
    /// (`native_geometry::mesh_draw`): [`BindPlan::push`] writes 0 and the draw pushes each range's base.
    pub meshlet_base: Option<u32>,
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
    /// Only bind_request establishes the title image from a live draw.
    title_image: Option<usize>,
    /// Valid only for an externally attested shader with one draw-uniform index.
    uniform_sampler: Option<(u16, u32, state::SamplerSpec)>,
    /// r321: user dwords whose published value is a bank sampler id: (stage, dword, id, spec).
    bank_samplers: Vec<(vk::ShaderStageFlags, u16, u32, state::SamplerSpec)>,
    /// A textured UI plan that reads its images by texel fetch: no sampler index, no sampler binding.
    sampler_less_textured: bool,
    /// Scaleform's existing vertex lowerer takes two clip and two UV rows.
    ui_vertex_rows: Option<[u8; 64]>,
    /// Set only after the native provider supplied every typed inline descriptor for this draw.
    inline_bound: bool,
    /// Explicit water and tiled lighting writers only. Keys are relocated bindings, lengths include the sentinel.
    raster_arrays: BTreeMap<u32, u32>,
}

fn is_global_sampler_path(user: &PassUserData, d: &Descriptor) -> bool {
    let path = &d.source;
    user.global.map(u16::from) == Some(path.user_sgpr)
        && user.block_owner(path.user_sgpr).is_none()
        && path.chain == [(0, true)] && path.byte == 0 && path.dynamic && !d.writable
}

fn global_sampler_bindings(user: &PassUserData, stage: &Lowered) -> Result<BTreeMap<u32, Source>> {
    let mut owned = BTreeMap::new();
    for array in &stage.descriptors {
        if array.detail != (BindingDetail::RuntimeSamplerArray { entry_bytes: 16 })
            || array.kind != (DescKind::Sampler { static_words: None })
            || !is_global_sampler_path(user, array)
        {
            continue;
        }
        let mut counts = stage.descriptors.iter().filter(|d| {
            d.detail == (BindingDetail::RuntimeSamplerCount { array_binding: array.binding })
        });
        let Some(count) = counts.next() else { continue };
        ensure!(counts.next().is_none(), "{}: duplicate count for sampler binding {}", stage.key, array.binding);
        if count.kind != DescKind::StorageBuffer || !is_global_sampler_path(user, count) || count.source != array.source {
            continue;
        }
        // Reflection does not encode compare use. Until it proves which array feeds which
        // sample, refuse a module containing Dref operations rather than bind the wrong sampler.
        let mut at = 5;
        while let Some(&word) = stage.spirv.get(at) {
            let size = (word >> 16) as usize;
            ensure!(size != 0 && size <= stage.spirv.len() - at, "{}: malformed SPIR-V", stage.key);
            ensure!(!matches!(word & 0xFFFF, 89 | 90 | 93 | 94 | 97 | 307 | 308 | 311 | 312 | 315),
                "{}: global sampler bank has no depth-compare use proof", stage.key);
            at += size;
        }
        owned.insert(array.binding, Source::GlobalSamplers);
        owned.insert(count.binding, Source::GlobalSamplerCount);
    }
    Ok(owned)
}

/// Join the reflected stages of one linked pass with its decoded slots (`startup_reader_draws::pass_slots`).
pub(crate) fn plan(user: &PassUserData, slots: &[SlotKey], stages: &[StageProgram<'_>]) -> Result<BindPlan> {
    plan_impl(user, slots, stages, false)
}

/// Native world/mesh providers opt in; they must supply the typed writes before layout/use.
pub(crate) fn plan_with_inline(user: &PassUserData, slots: &[SlotKey], stages: &[StageProgram<'_>]) -> Result<BindPlan> {
    plan_impl(user, slots, stages, true)
}

fn plan_impl(user: &PassUserData, slots: &[SlotKey], stages: &[StageProgram<'_>], allow_inline: bool) -> Result<BindPlan> {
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
    let mut out = BindPlan { bindings: vec![], slots: vec![], stages: vec![], owner_claims: vec![], value_dwords: vec![], title_image: None, uniform_sampler: None, bank_samplers: vec![], sampler_less_textured: false, ui_vertex_rows: None, inline_bound: false, raster_arrays: BTreeMap::new() };
    let mut by_slot: BTreeMap<(u8, u8, u16, u16), usize> = BTreeMap::new();
    let mut push_offset = 0u32;
    for stage in stages {
        let lowered = stage.lowered;
        let globals = global_sampler_bindings(user, lowered)?;
        let mut remap = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut roots = std::collections::BTreeSet::new();
        for d in &lowered.descriptors {
            ensure!(d.set == 0, "{}: descriptor set {} (sv-shader emits set 0 only)", lowered.key, d.set);
            ensure!(seen.insert(d.binding), "{}: binding {} declared twice", lowered.key, d.binding);
            // PlannedBinding retains descriptor shape but not the access bit.
            if matches!(d.detail, BindingDetail::RuntimeR32UintImageArray { .. }) {
                ensure!(d.writable, "{}: read-only terrain feedback binding {}", lowered.key, d.binding);
            }
            if matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. })
                && matches!(d.kind, DescKind::SampledImage { comp: sv_shader::Comp::Uint, .. })
            {
                ensure!(!d.writable, "{}: writable sampled UINT binding {}", lowered.key, d.binding);
            }
            let ty = descriptor_type(&d.kind);
            let mut source = match globals.get(&d.binding) {
                Some(source) => source.clone(),
                None => classify(d).map_err(|e| anyhow::anyhow!("{}: {e}", lowered.key))?,
            };
            if let Source::Block { dword, .. } = source {
                roots.insert(dword);
                if user.block_owner(dword).is_none() {
                    source = if user.global.map(u16::from) == Some(dword) {
                        Source::Owner(format!("{}: global descriptor bank at user dword {dword} ({GLOBAL_BANK_CELL:#x})", d.source.key()))
                    } else {
                        bail!("{}: {} is rooted at user dword {dword}, which no pass table, global bank or inline range of this pass feeds ({user:?})", lowered.key, d.source.key());
                    };
                }
            }
            // Preserve the old refusal for non-native callers (including owner-only
            // variants of the inline path). Never disguise it as a pass-table slot.
            if matches!(source, Source::InlineBuffer { .. } | Source::Owner(_))
                && d.source.chain.as_slice() == [(INLINE_MARK, false)]
            {
                let k = d.source.user_sgpr;
                ensure!(user.inline_element(k).is_some(),
                    "{}: {} reads an inline buffer qword at user dwords {k}..{} outside or ambiguous in the pass inline ranges ({user:?})",
                    lowered.key, d.source.key(), u32::from(k) + 1);
                if matches!(source, Source::InlineBuffer { .. }) {
                    if allow_inline {
                        ensure!(!d.writable, "{}: writable inline vertex buffer at user dword {k} is unserved", lowered.key);
                    } else {
                        source = Source::Owner(format!(
                            "{}: inline buffer qword in user dwords {k}..{} (pass +0x58/+0x5A range, ctx+D9C0/+DA00 producer)",
                            d.source.key(), k + 1));
                    }
                }
            }
            if matches!(source, Source::Owner(_)) {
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
                Source::GlobalSamplers | Source::GlobalSamplerCount | Source::InlineBuffer { .. } => {
                    let binding = out.bindings.len() as u32;
                    out.bindings.push(PlannedBinding { binding, ty, stages: stage.flags, slot: None, immutable: None, source: source.clone(), detail: d.detail, kind: d.kind.clone() });
                    binding
                }
                Source::CascadeRippleImages(_) | Source::CascadePixelImages(_) | Source::CascadePixelSamplers(_) | Source::CascadeMeshImage
                | Source::MaterialImageBank | Source::ModelImageBank | Source::ModelCubeImageBank(_) | Source::ProxyImageBank
                | Source::ProxyFlatImageBank(_) | Source::GrassImageBank(_)
                | Source::FourLayerImageBank { .. } | Source::ShadowMeshImages | Source::CaptureImageBank
                | Source::TerrainIndirection | Source::TerrainFeedback =>
                    bail!("material image bank requires an explicit owner"),
                Source::Owner(what) => {
                    out.owner_claims.push((stage.flags, format!("binding {}: {what}", d.binding)));
                    let binding = out.bindings.len() as u32;
                    out.bindings.push(PlannedBinding { binding, ty, stages: stage.flags, slot: None, immutable: None, source: source.clone(), detail: d.detail, kind: d.kind.clone() });
                    binding
                }
            };
            remap.push((d.binding, binding));
        }
        for &(_, binding) in &remap {
            let b = &mut out.bindings[binding as usize];
            if b.source == Source::GlobalSamplerCount {
                let BindingDetail::RuntimeSamplerCount { array_binding } = &mut b.detail else {
                    bail!("{}: global sampler metadata has the wrong binding detail", lowered.key);
                };
                *array_binding = remap.iter().find(|&&(old, _)| old == *array_binding)
                    .map(|&(_, new)| new).context("no relocated global sampler array")?;
            }
        }
        // Push block: the `user` field holds the raw user dwords; other fields need their owner.
        let mut user_dwords = vec![];
        let mut user_at = 0;
        let mut strides = vec![];
        let mut meshlet_base = None;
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
            } else if is_stride_field(&field.name) && field.dwords == 1 {
                strides.push((field.name.clone(), field.at));
            } else if field.name == sv_shader::ngg::MESHLET_BASE_FIELD
                && field.dwords == 1
                && stage.flags == vk::ShaderStageFlags::MESH_EXT
                && lowered.stage == sv_shader::Stage::Mesh
            {
                meshlet_base = Some(field.at);
            } else {
                out.owner_claims.push((stage.flags, format!("push field {} ({} dwords at {}): no engine slot carries it", field.name, field.dwords, field.at)));
            }
        }
        // A lowered stage that declares no fields still has `user` = max(1) per sv-shader ctx.rs.
        // A stride is keyed by absolute dword, so it is owner-suppliable only when that key cannot alias a
        // user-dword key of the same stage; otherwise it stays an unsupplied push-field claim.
        strides.retain(|(name, at)| {
            let keyed = user_at == 0 && *at as usize >= user_dwords.len() && *at < lowered.push.dwords;
            out.owner_claims.push((
                stage.flags,
                if keyed {
                    stride_claim(name, *at)
                } else {
                    format!("push field {name} (1 dwords at {at}): no engine slot carries it")
                },
            ));
            keyed
        });
        out.stages.push(StagePlan { flags: stage.flags, remap, push_offset, push_dwords: lowered.push.dwords, user: user_dwords, user_at, strides, meshlet_base });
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

const STRIDE_CLAIM: &str = "push stride";

fn stride_claim(name: &str, at: u32) -> String {
    format!("{STRIDE_CLAIM} {name} (1 dword at {at}): only its typed buffer owner supplies it")
}

/// sv-shader names the field after the stage-local descriptor number. The
/// draw packet holds the relocated binding, which may be shared across stages.
fn range81_stride_binding(stage: &StagePlan, name: &str) -> Result<u32> {
    let local = name.strip_prefix("buffer_stride_").context("range-81 stride field")?.parse::<u32>()?;
    let mut bindings = stage.remap.iter().filter(|(slot, _)| *slot == local);
    let &(_, binding) = bindings.next().with_context(|| format!("range-81 {:?} {name} lacks a descriptor", stage.flags))?;
    ensure!(bindings.next().is_none(), "range-81 {:?} {name} has ambiguous bindings", stage.flags);
    Ok(binding)
}

/// MV-15 P9/P10 and R4 acquire their own S3 table snapshots. Admit a stride
/// only for a single storage buffer whose aliases all read that same slot.
/// The byte stride itself belongs to the per-draw snapshot, never the pipeline.
pub(crate) fn range81_plan(user: &PassUserData, slots: &[SlotKey], programs: &[StageProgram<'_>]) -> Result<BindPlan> {
    graphics_stride_plan(user, slots, programs, false)
}

/// PS6175 and siblings also read typed views (e.g. USER2+40).
/// The mapped native format must supply that view's byte stride.
pub(crate) fn graphics_stride_plan(
    user: &PassUserData, slots: &[SlotKey], programs: &[StageProgram<'_>], texels: bool,
) -> Result<BindPlan> {
    let mut plan = plan_with_inline(user, slots, programs)?;
    let mut keys = std::collections::BTreeSet::new();
    for stage in &plan.stages {
        for (name, at) in &stage.strides {
            ensure!(keys.insert((stage.flags.as_raw(), *at)), "range-81 {:?} duplicate stride dword {at}", stage.flags);
            let binding = range81_stride_binding(stage, name)?;
            let slot = plan.bindings[binding as usize].slot.with_context(|| format!("range-81 {name} lacks a table slot"))?;
            let typed = texels && plan.bindings[binding as usize].ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER
                && plan.bindings.iter().filter(|b| b.slot == Some(slot)).all(|b|
                    b.detail == BindingDetail::Single && b.ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER
                        && reflected_buffer_reads(&plan, programs, b.binding, true));
            ensure!(typed || read_only_storage_buffer(&plan, programs, slot),
                "range-81 {name} requires read-only storage at {slot:?}");
            let claim = (stage.flags, stride_claim(name, *at));
            let index = plan.owner_claims.iter().position(|c| c == &claim)
                .with_context(|| format!("range-81 missing claim {claim:?}"))?;
            plan.owner_claims.swap_remove(index);
        }
    }
    Ok(plan)
}

fn range81_stride(
    ty: vk::DescriptorType, element_stride: Option<u32>, format: Option<vk::Format>,
) -> Result<u32> {
    if ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER {
        // Typed reads advance by one texel even when the native alias did
        // not publish a separate structured element stride.
        let format = format.context("missing texel format")?;
        let bytes = crate::startup_texel_views::texel_bytes(format)
            .with_context(|| format!("unknown texel size for {format:?}"))?;
        ensure!(element_stride.is_none_or(|s| s == bytes),
            "texel {format:?} stride {element_stride:?} differs from {bytes}");
        return Ok(bytes);
    }
    element_stride.filter(|&s| s != 0).context("missing explicit buffer stride")
}

fn range81_stride_values(
    plan: &BindPlan,
    native: &BTreeMap<u32, crate::startup_reader_chokes::NativeBinding>,
) -> Result<BTreeMap<(u32, u32), u32>> {
    use crate::startup_reader_chokes::NativeBinding;
    let mut values = BTreeMap::new();
    for stage in &plan.stages {
        for (name, at) in &stage.strides {
            let binding = range81_stride_binding(stage, name)?;
            let Some(NativeBinding::Buffer { element_stride, format, .. }) = native.get(&binding) else {
                bail!("range-81 {:?} {name} has no typed stride at binding {binding}", stage.flags);
            };
            let ty = plan.bindings.get(binding as usize).context("missing range-81 binding")?.ty;
            let stride = range81_stride(ty, *element_stride, *format)
                .with_context(|| format!("range-81 {:?} {name} at binding {binding}", stage.flags))?;
            ensure!(values.insert((stage.flags.as_raw(), *at), stride).is_none(),
                "range-81 {:?} duplicate stride dword {at}", stage.flags);
        }
    }
    Ok(values)
}

pub(crate) fn range81_push(
    plan: &BindPlan,
    native: &BTreeMap<u32, crate::startup_reader_chokes::NativeBinding>,
) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
    let values = range81_stride_values(plan, native)?;
    plan.push(|stage, word| values.get(&(stage.as_raw(), u32::from(word))).copied())
}

/// MV-14: 063D4B97 calls 00920E20 before the indirect draw at 063D4BA9.
/// VS6348 reads [30 * group + tile, variant + 1] from USER6/7 (s14/s15).
pub(crate) fn tiled_lighting_push(
    plan: &BindPlan,
    native: &BTreeMap<u32, crate::startup_reader_chokes::NativeBinding>,
    scalar: [u32; 2],
) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
    let vertex = vk::ShaderStageFlags::VERTEX;
    ensure!(scalar[0] < 120 && (1..=2).contains(&scalar[1]), "invalid tiled lighting scalars {scalar:?}");
    ensure!(
        plan.value_dwords.len() == 2 && [6, 7].iter().all(|&word| plan.value_dwords.contains(&(vertex, word))),
        "unexpected tiled lighting scalar inputs {:?}", plan.value_dwords
    );
    let reflected = plan.stages.iter().flat_map(|stage| {
        stage.user.iter().enumerate().filter_map(move |(word, source)| source.is_none().then_some((stage.flags, word)))
    });
    ensure!(reflected.eq([(vertex, 6), (vertex, 7)]), "tiled lighting needs exactly VS USER6 and USER7");
    let mut values = range81_stride_values(plan, native)?;
    for (word, value) in [(6, scalar[0]), (7, scalar[1])] {
        ensure!(values.insert((vertex.as_raw(), word), value).is_none(),
            "tiled lighting stride collides with vertex USER{word}");
    }
    plan.push(|stage, word| values.get(&(stage.as_raw(), u32::from(word))).copied())
}

/// WMG_RasterizeHW pass 12 indexes the live image bank in both stages.
/// The secondary pass 13 and orthographic pass 27 index it only in PS6827
/// and PS6836 respectively.
/// Each consumer declares one array and count. Keep local count references for
/// reflection and use only relocated binding numbers in the Vulkan layout.
pub(crate) fn water_bank_plan(
    plan: &BindPlan,
    programs: &[StageProgram<'_>],
    capacity: u32,
    strides: &BTreeMap<(u32, u32), u32>,
) -> Result<BindPlan> {
    use sv_shader::{Comp, ImageDim, Stage};
    use vk::ShaderStageFlags as Flags;
    ensure!(capacity >= 1, "WMG image bank needs a sentinel");
    ensure!(programs.len() == 2 && plan.stages.len() == 2 && plan.raster_arrays.is_empty()
        && !plan.has_inline_buffers(),
        "WMG needs a fresh VS/PS plan without inline buffers");
    let pair = (programs[0].lowered.key.ordinal, programs[1].lowered.key.ordinal);
    ensure!(matches!(pair, (6764, 6826) | (6765, 6827) | (6779, 6836)), "unverified WMG pair {pair:?}");
    // 062CFD83 publishes the first row at USER6 for both direct draws.
    let values: &[(Flags,u16)] = if matches!(pair.0, 6765 | 6779) { &[(Flags::VERTEX, 6)] } else { &[] };
    ensure!(plan.value_dwords == values, "WMG {pair:?} unexpected scalar inputs {:?}", plan.value_dwords);
    let mut out = plan.clone();
    let mut remaining = strides.clone();
    let mut expected = Vec::new();
    let mut visited = std::collections::BTreeSet::new();
    for (stage, program) in plan.stages.iter().zip(programs) {
        let flags = stage.flags;
        let l = program.lowered;
        let slots: &[u32] = match (flags, l.stage, l.key.family, l.key.ordinal) {
            (Flags::VERTEX, Stage::Vertex, 0, 6765 | 6779) => &[0],
            (Flags::FRAGMENT, Stage::Pixel, 1, 6827) => &[2, 4],
            (Flags::FRAGMENT, Stage::Pixel, 1, 6836) => &[0, 2, 5],
            (Flags::VERTEX, Stage::Vertex, 0, 6764) => &[0, 1, 4, 6, 40],
            (Flags::FRAGMENT, Stage::Pixel, 1, 6826) => &[4, 6],
            _ => bail!("unsupported WMG stage {flags:?} {}", l.key),
        };
        ensure!(flags == program.flags && visited.insert(flags.as_raw())
            && stage.remap.len() == l.descriptors.len() && stage.push_dwords == l.push.dwords
            && stage.user.iter().enumerate().all(|(i,source)| source.is_none() == values.contains(&(flags, i as u16))),
            "WMG stage mismatch at {}", l.key);
        let mut array = None;
        let mut count_for = None;
        for (d, &(local, relocated)) in l.descriptors.iter().zip(&stage.remap) {
            let b = plan.bindings.get(relocated as usize).context("WMG missing relocated binding")?;
            ensure!(d.set == 0 && d.binding == local && b.binding == relocated && b.stages.contains(flags)
                && b.kind == d.kind && b.ty == descriptor_type(&d.kind) && b.detail == d.detail,
                "WMG binding mismatch at {}:{local}", l.key);
            let Source::Owner(what) = &b.source else {
                ensure!(b.slot.is_some() || b.immutable.is_some(), "WMG unserved binding {}:{local}", l.key);
                continue;
            };
            ensure!(b.stages == flags && b.slot.is_none() && b.immutable.is_none() && !d.writable
                && d.source.user_sgpr == 0 && d.source.chain == [(0x10, true)]
                && d.source.byte == 0 && d.source.dynamic && classify(d).as_ref() == Ok(&b.source),
                "WMG bank source mismatch at {}:{local}", l.key);
            match (&d.kind, d.detail) {
                (DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float },
                    BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 }) => {
                    ensure!(array.replace(local).is_none() && out.raster_arrays.insert(relocated, capacity).is_none(),
                        "duplicate WMG image bank at {}", l.key);
                }
                (DescKind::StorageBuffer, BindingDetail::RuntimeSampledImageCount { array_binding }) => {
                    if l.key.ordinal == 6827 {
                        ensure!((local, array_binding) == (11, 3), "PS6827 bank count {local} targets {array_binding}");
                    }
                    ensure!(count_for.replace(array_binding).is_none(), "duplicate WMG count at {}", l.key);
                }
                _ => bail!("WMG unserved binding {}:{local} ({what})", l.key),
            }
            expected.push((flags, format!("binding {local}: {what}")));
        }
        ensure!(array.is_some() == !matches!(l.key.ordinal, 6765 | 6779) && array == count_for,
            "WMG missing or mismatched count at {}", l.key);
        ensure!(stage.strides.len() == slots.len(), "WMG stride count changed at {}", l.key);
        for slot in slots {
            let name = format!("buffer_stride_{slot}");
            let field = l.push.field(&name).context("WMG missing reflected stride")?;
            let word = field.at;
            if pair == (6765, 6827) {
                let expected_word = if flags == Flags::FRAGMENT && *slot == 2 { 6 } else { 7 };
                ensure!(word == expected_word, "WMG pass 13 misplaced {}:{name} at {word}", l.key);
            }
            ensure!(field.dwords == 1 && word < stage.push_dwords && stage.strides.contains(&(name.clone(), word))
                && remaining.remove(&(flags.as_raw(), word)).is_some_and(|value| value != 0),
                "WMG missing or invalid typed stride {}:{name} at {word}", l.key);
            expected.push((flags, stride_claim(&name, word)));
        }
    }
    ensure!(remaining.is_empty(), "WMG surplus stride keys {remaining:?}");
    for claim in expected {
        let index = out.owner_claims.iter().position(|c| c == &claim)
            .with_context(|| format!("WMG missing owner claim {claim:?}"))?;
        out.owner_claims.swap_remove(index);
    }
    ensure!(out.owner_claims.is_empty(), "WMG unserved claims {:?}", out.owner_claims);
    Ok(out)
}

/// MV-14 PS6175. The mounted pass owner verifies the USER0+10h T32 paths
/// and passes relocated (images, count) pairs in 2D and cube order. The
/// count's reflected array reference still uses the local fragment binding.
pub(crate) fn tiled_lighting_arrays(plan: &BindPlan, slots: [(u32, u32); 2], capacity: u32) -> Result<BindPlan> {
    use sv_shader::ImageDim;
    use vk::ShaderStageFlags as Flags;

    // At most two indices per active light and one shared zero sentinel.
    ensure!((1..=384 * 2 + 1).contains(&capacity), "invalid tiled image capacity {capacity}");
    ensure!(plan.raster_arrays.is_empty(), "tiled image arrays already assigned");
    let mut fragments = plan.stages.iter().filter(|s| s.flags == Flags::FRAGMENT);
    let ps = fragments.next().context("missing tiled fragment remap")?;
    ensure!(fragments.next().is_none(), "multiple tiled fragment remaps");
    let mut out = plan.clone();
    let mut seen = std::collections::BTreeSet::new();
    let mut claim = |binding: u32, kind: DescKind, detail: BindingDetail| -> Result<u32> {
        ensure!(seen.insert(binding), "duplicate tiled binding {binding}");
        let b = plan.bindings.get(binding as usize).context("missing relocated tiled binding")?;
        ensure!(b.binding == binding && b.stages == Flags::FRAGMENT && b.slot.is_none() && b.immutable.is_none()
            && b.ty == descriptor_type(&kind) && b.kind == kind && b.detail == detail,
            "unexpected tiled descriptor {binding}: {b:?}");
        let Source::Owner(what) = &b.source else { bail!("tiled binding {binding} already served") };
        let mut locals = ps.remap.iter().filter(|&&(_, relocated)| relocated == binding);
        let &(local, _) = locals.next().context("unmapped tiled fragment binding")?;
        ensure!(locals.next().is_none() && ps.remap.iter().filter(|&&(n, _)| n == local).count() == 1,
            "ambiguous tiled fragment binding {local} -> {binding}");
        let expected = (Flags::FRAGMENT, format!("binding {local}: {what}"));
        let at = out.owner_claims.iter().position(|c| c == &expected)
            .with_context(|| format!("missing tiled owner claim {expected:?}"))?;
        out.owner_claims.swap_remove(at);
        Ok(local)
    };
    for ((images, count), dim) in slots.into_iter().zip([ImageDim::D2, ImageDim::Cube]) {
        let local = claim(images, DescKind::SampledImage { dim, arrayed: false, ms: false, comp: Comp::Float },
            BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim })?;
        claim(count, DescKind::StorageBuffer, BindingDetail::RuntimeSampledImageCount { array_binding: local })?;
        out.raster_arrays.insert(images, capacity);
    }
    ensure!(out.owner_claims.is_empty(), "unserved tiled claims {:?}", out.owner_claims);
    Ok(out)
}

/// `buffer_stride_<slot>` as emitted by sv-shader for an idxen MUBUF descriptor.
fn is_stride_field(name: &str) -> bool {
    name.strip_prefix("buffer_stride_").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
impl BindPlan {
    /// Test fixture: a plan with no live title image (only `bind_request` sets one).
    pub(crate) fn fixture(
        bindings: Vec<PlannedBinding>,
        slots: Vec<(SlotKey, SlotTarget)>,
        stages: Vec<StagePlan>,
        owner_claims: Vec<(vk::ShaderStageFlags, String)>,
        value_dwords: Vec<(vk::ShaderStageFlags, u16)>,
    ) -> Self {
        Self { bindings, slots, stages, owner_claims, value_dwords, title_image: None, uniform_sampler: None, bank_samplers: vec![], sampler_less_textured: false, ui_vertex_rows: None, inline_bound: false, raster_arrays: BTreeMap::new() }
    }
}

impl BindPlan {
    pub(crate) fn water_array_count(&self) -> usize {
        self.raster_arrays.len()
    }
    pub(crate) fn descriptor_count(&self, b: &PlannedBinding) -> u32 {
        self.raster_arrays.get(&b.binding).copied().unwrap_or_else(|| b.descriptor_count())
    }

    pub(crate) fn has_inline_buffers(&self) -> bool {
        self.bindings.iter().any(|b| matches!(b.source, Source::InlineBuffer { .. }))
    }

    /// The native provider supplies one actual buffer per planned inline binding.
    pub(crate) fn bind_inline_buffers(
        &mut self, mut resolve: impl FnMut(&PlannedBinding, u16) -> Result<BufferSlice>,
    ) -> Result<Vec<DescriptorWrite>> {
        ensure!(!self.inline_bound, "inline buffers already supplied for this draw");
        let mut writes = Vec::new();
        for binding in &self.bindings {
            let Source::InlineBuffer { dword } = binding.source else { continue };
            let slice = resolve(binding, dword)?;
            writes.push(DescriptorWrite { set: 0, binding: binding.binding, ty: binding.ty,
                sampler: vk::Sampler::null(), resource: DescriptorResource::Buffer(slice) });
        }
        self.inline_bound = !writes.is_empty();
        Ok(writes)
    }

    fn require_inline_bound(&self) -> Result<()> {
        ensure!(!self.has_inline_buffers() || self.inline_bound, "sv-shader binder: inline buffer bindings need a native item provider");
        Ok(())
    }

    /// r124: an owner that planned a linked pass itself (no reader request) names
    /// the live title image whose sampler registry the global bank reads.
    pub(crate) fn set_title_image(&mut self, image: usize) -> Result<()> {
        ensure!(image != 0 && self.title_image.is_none_or(|known| known == image), "bind plan title image changed");
        self.title_image = Some(image);
        Ok(())
    }

    /// The caller attests the exact shader's only bank access is indexed by
    /// this fragment dword. Other plans still require the complete stock bank.
    pub(crate) fn set_draw_uniform_sampler(&mut self, dword: u16, id: u32, spec: state::SamplerSpec) -> Result<()> {
        ensure!(id < state::SAMPLER_SLOTS && self.value_dwords == [(vk::ShaderStageFlags::FRAGMENT, dword)],
            "draw-uniform sampler does not cover the planned scalar values {:?}", self.value_dwords);
        for source in [Source::GlobalSamplers, Source::GlobalSamplerCount] {
            let mut matching = self.bindings.iter().filter(|binding| binding.source == source);
            ensure!(matching.next().is_some_and(|binding| binding.stages == vk::ShaderStageFlags::FRAGMENT)
                && matching.next().is_none(), "draw-uniform sampler does not cover {source:?}");
        }
        self.uniform_sampler = Some((dword, id, spec));
        Ok(())
    }

    /// r321 (G3): the Scaleform null-context draw publishes `[HAL+9B60]` words from
    /// `[HAL+9B50]` into consecutive user dwords from the pass value base
    /// (01A1FFA0.c:1562-1637); every word a bind stores there is a bank sampler id
    /// (01A1FFA0.c:779, :1443, 08CF5660.c:28). The caller attests which planned user
    /// dwords carry such an id; each indexed bank element gets that id's sampler. Any
    /// stage may read the bank (stock publishes the same words to VS and PS).
    pub(crate) fn set_bank_samplers(&mut self, samplers: Vec<(vk::ShaderStageFlags, u16, u32, state::SamplerSpec)>) -> Result<()> {
        ensure!(self.uniform_sampler.is_none() && self.bank_samplers.is_empty() && !self.sampler_less_textured, "bind plan already textured");
        ensure!(!samplers.is_empty(), "no user dword indexes the global sampler bank");
        for source in [Source::GlobalSamplers, Source::GlobalSamplerCount] {
            ensure!(self.bindings.iter().any(|b| b.source == source), "bank samplers without a planned {source:?} binding");
        }
        for (i, &(stage, dword, id, spec)) in samplers.iter().enumerate() {
            ensure!(id < state::SAMPLER_SLOTS, "bank sampler id {id} of {stage:?} user dword {dword} is outside the bank");
            ensure!(self.value_dwords.contains(&(stage, dword)), "{stage:?} user dword {dword} is not a planned scalar value {:?}", self.value_dwords);
            for &(other_stage, other_dword, other_id, other_spec) in &samplers[..i] {
                ensure!((other_stage, other_dword) != (stage, dword), "{stage:?} user dword {dword} attested twice");
                ensure!(other_id != id || other_spec == spec, "bank sampler id {id} attested with two specs");
            }
        }
        self.bank_samplers = samplers;
        Ok(())
    }

    /// r302: attest a textured plan whose lowered program reads its sampled images by texel
    /// fetch (`OpImageFetch`): no global sampler bank and no SAMPLER / COMBINED_IMAGE_SAMPLER
    /// binding in the reflection. r321: scalar user dwords are plain values the caller
    /// supplies through `values` (`push` refuses one without a value). Anything else refuses.
    pub(crate) fn set_sampler_less_textured(&mut self) -> Result<()> {
        ensure!(self.uniform_sampler.is_none() && self.bank_samplers.is_empty() && !self.sampler_less_textured, "bind plan already textured");
        let sampler_like = |b: &PlannedBinding| matches!(b.source, Source::GlobalSamplers | Source::GlobalSamplerCount)
            || matches!(b.ty, vk::DescriptorType::SAMPLER | vk::DescriptorType::COMBINED_IMAGE_SAMPLER);
        ensure!(!self.bindings.iter().any(sampler_like), "sampler-less textured plan reflects a sampler binding");
        self.sampler_less_textured = true;
        Ok(())
    }

    pub(crate) fn set_ui_vertex_rows(&mut self, rows: [u8; 64]) -> Result<()> {
        ensure!(self.ui_vertex_rows.is_none() && (self.uniform_sampler.is_some() || !self.bank_samplers.is_empty() || self.sampler_less_textured), "not a textured UI bind plan");
        let [fragment] = self.stages.as_mut_slice() else { bail!("not a fragment-only plan") };
        ensure!(fragment.flags == vk::ShaderStageFlags::FRAGMENT && fragment.push_offset == 0
            && 4 * fragment.push_dwords <= 64, "fragment push range cannot follow the UI vertex rows");
        fragment.push_offset = 64;
        self.ui_vertex_rows = Some(rows);
        Ok(())
    }

    fn require_automatic_images(&self) -> Result<()> {
        ensure!(self.raster_arrays.is_empty() && !self.bindings.iter().any(PlannedBinding::explicit_image_bank),
            "material image bank requires explicit descriptor writes");
        Ok(())
    }

    /// Refuse while any binding or push field needs an owner, or a user dword has no producer.
    pub(crate) fn require_complete(&self) -> Result<()> {
        ensure!(!self.has_inline_buffers(), "sv-shader binder: inline buffers need a native item provider");
        self.require_automatic_images()?;
        ensure!(
            self.owner_claims.is_empty() && self.value_dwords.is_empty(),
            "sv-shader binder: unserved {:?}; user value dwords without producer {:?}",
            self.owner_claims,
            self.value_dwords
        );
        Ok(())
    }

    /// Push constants: proven pointer dwords are zero; `values(stage, dword)` supplies the rest.
    ///
    /// User dwords are keyed by their index in the `user` field. A reflected `buffer_stride_N` field is
    /// keyed by its absolute push dword (`StagePlan::strides`, disjoint from the user keys by `plan`) and
    /// must come from the caller's typed buffer owner: absent or zero is a refusal, never a default.
    /// Every other non-user push field still refuses.
    pub(crate) fn push(&self, values: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
        self.pack_push(values, &[])
    }

    /// 063487D0 publishes a null V# for an absent billboard stream. The stream
    /// owner checks nullDescriptor and supplies the matching write and zero stride.
    pub(crate) fn push_billboard(
        &self,
        writes: &[DescriptorWrite],
        values: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
    ) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
        self.pack_push(values, writes)
    }

    fn null_billboard_stream(&self, stage: &StagePlan, name: &str, writes: &[DescriptorWrite]) -> bool {
        if writes.is_empty() || stage.flags != vk::ShaderStageFlags::VERTEX {
            return false;
        }
        let Ok(binding) = range81_stride_binding(stage, name) else { return false };
        let Some(b) = self.bindings.get(binding as usize) else { return false };
        if b.binding != binding || !b.stages.contains(stage.flags) || b.ty != vk::DescriptorType::STORAGE_BUFFER
            || b.kind != DescKind::StorageBuffer || b.detail != BindingDetail::Single
            || !b.slot.is_some_and(|key| key.table == Table::A)
        {
            return false;
        }
        let mut matching = writes.iter().filter(|w| w.set == 0 && w.binding == binding);
        let Some(write) = matching.next() else { return false };
        matching.next().is_none() && write.ty == b.ty
            && matches!(&write.resource, DescriptorResource::Buffer(slice)
                if slice.buffer == vk::Buffer::null() && slice.offset == 0 && slice.range == vk::WHOLE_SIZE)
    }

    fn pack_push(
        &self,
        values: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
        billboard_writes: &[DescriptorWrite],
    ) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
        ensure!(self.owner_claims.iter().all(|(_, w)| !w.starts_with("push field")), "push fields without owner: {:?}", self.owner_claims);
        let mut out = vec![];
        if let Some(rows) = &self.ui_vertex_rows {
            out.push((vk::ShaderStageFlags::VERTEX, 0, rows.to_vec()));
        }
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
            for (name, at) in &stage.strides {
                let value = values(stage.flags, *at as u16)
                    .with_context(|| format!("{:?} push field {name} (dword {at}) has no typed buffer owner in this pass", stage.flags))?;
                ensure!(value != 0 || self.null_billboard_stream(stage, name, billboard_writes),
                    "{:?} push field {name} (dword {at}): owner supplied a zero stride", stage.flags);
                words[*at as usize] = value;
            }
            out.push((stage.flags, stage.push_offset, words.iter().flat_map(|w| w.to_le_bytes()).collect()));
        }
        Ok(out)
    }

    pub(crate) fn push_ranges(&self) -> Vec<vk::PushConstantRange> {
        let vertex = self.ui_vertex_rows.is_some().then(|| vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX).offset(0).size(64));
        vertex.into_iter().chain(self.stages
            .iter()
            .filter(|s| s.push_dwords != 0)
            .map(|s| vk::PushConstantRange::default().stage_flags(s.flags).offset(s.push_offset).size(4 * s.push_dwords)))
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
    let user = unsafe { request_user_data(request)? };
    bind_request(request, stages, &user)
}

/// World provider: return the same linked user layout the native inline join used.
///
/// # Safety
/// `request.pass` must be the live linked pass of `request.ctx`.
pub(crate) unsafe fn plan_request_with_inline(request: &crate::startup_reader_draws::PipelineRequest<'_>, stages: &[LoweredStage]) -> Result<(PassUserData, BindPlan)> {
    let user = unsafe { request_user_data(request)? };
    let keys: Vec<_> = request.slots.iter().map(|(key, _)| *key).collect();
    let programs: Vec<_> = stages.iter().map(LoweredStage::program).collect();
    let plan = plan_with_inline(&user, &keys, &programs).with_context(|| format!("sv-shader binder for pass {:#x}", request.pass))?;
    Ok((user, bind_request_views(request, &programs, plan)?))
}

/// Native handles are 16-byte identities, not linked objects. Use the same
/// FXDB linker result as the reader's SlotKeys, including the stock table
/// *index* (not shader family), global bank and scalar/inline spans.
unsafe fn request_user_data(request: &crate::startup_reader_draws::PipelineRequest<'_>) -> Result<PassUserData> {
    if !crate::startup_config_bind::pass_is_native(request.image, request.pass) {
        return unsafe { PassUserData::read(request.pass) };
    }
    let link = crate::startup_native_pass_slots::native_pass_link(request.image, request.pass)?
        .context("no mounted linker metadata for native pass identity")?;
    PassUserData::from_link_bytes(link.user)
}

pub(crate) fn bind_request(request: &crate::startup_reader_draws::PipelineRequest<'_>, stages: &[LoweredStage], user: &PassUserData) -> Result<BindPlan> {
    let keys: Vec<SlotKey> = request.slots.iter().map(|(k, _)| *k).collect();
    let programs: Vec<StageProgram<'_>> = stages.iter().map(LoweredStage::program).collect();
    let plan = plan(user, &keys, &programs).with_context(|| format!("sv-shader binder for pass {:#x}", request.pass))?;
    bind_request_views(request, &programs, plan)
}

/// Resolve the current view-dependent checks of an already joined link/reflect plan.
/// The request keys must be those of `plan`, with the same stage programs.
pub(crate) fn bind_request_views(request: &crate::startup_reader_draws::PipelineRequest<'_>, programs: &[StageProgram<'_>], plan: BindPlan) -> Result<BindPlan> {
    bind_request_views_with(request, programs, plan, check_native)
}

/// [`bind_request_views`] without the component-type check: for owners that choose the draw's
/// [`CompSignature`] from these views and then run [`check_components`] on the specialized plan.
pub(crate) fn bind_request_views_deferred(request: &crate::startup_reader_draws::PipelineRequest<'_>, programs: &[StageProgram<'_>], plan: BindPlan) -> Result<BindPlan> {
    bind_request_views_with(request, programs, plan, check_native_shape)
}

fn bind_request_views_with(
    request: &crate::startup_reader_draws::PipelineRequest<'_>, programs: &[StageProgram<'_>], mut plan: BindPlan,
    check_native: fn(&PlannedBinding, &crate::startup_reader_chokes::NativeBinding) -> Result<()>,
) -> Result<BindPlan> {
    plan.require_automatic_images()?;
    plan.title_image = Some(request.image);
    for (key, view) in request.slots {
        if matches!(view, crate::startup_reader_draws::SlotView::Null) {
            if let Some(target) = frame_root_target(&plan, programs, *key) {
                if let Some((_, current)) = plan.slots.iter_mut().find(|(slot, _)| slot == key) {
                    *current = target;
                }
            }
        }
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

// Inspect all reflected aliases of the merged binding, not only the first
// stage: a later writable alias disqualifies this CPU-owned root.
fn frame_root_target(plan: &BindPlan, programs: &[StageProgram<'_>], key: SlotKey) -> Option<SlotTarget> {
    if key.table != Table::A {
        return None;
    }
    read_only_frame_buffer(plan, programs, key)
}

pub(crate) fn read_only_frame_buffer(plan: &BindPlan, programs: &[StageProgram<'_>], key: SlotKey) -> Option<SlotTarget> {
    let b = plan.bindings.iter().find(|b| b.slot == Some(key))?;
    if b.detail != BindingDetail::Single
        || !matches!(b.ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER)
    {
        return None;
    }
    reflected_buffer_reads(plan, programs, b.binding, false)
        .then_some(SlotTarget::ReadOnlyFrameRoot { binding: b.binding, ty: b.ty })
}

/// A selected exposure root has no element stride. Check every alias,
/// including uniform views of the same read-only frame publication.
pub(crate) fn read_only_exposure_buffer(plan: &BindPlan, programs: &[StageProgram<'_>], key: SlotKey) -> bool {
    let mut matched = false;
    for b in plan.bindings.iter().filter(|b| b.slot == Some(key)) {
        if b.detail != BindingDetail::Single
            || !matches!(b.ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER)
            || !reflected_buffer_reads(plan, programs, b.binding, false)
        {
            return false;
        }
        matched = true;
    }
    matched
}

/// The storage owner supplies the element stride. Every alias must still
/// consume the same read-only storage view, including aliases in other stages.
pub(crate) fn read_only_storage_buffer(plan: &BindPlan, programs: &[StageProgram<'_>], key: SlotKey) -> bool {
    let mut matched = false;
    for b in plan.bindings.iter().filter(|b| b.slot == Some(key)) {
        if b.detail != BindingDetail::Single || b.ty != vk::DescriptorType::STORAGE_BUFFER
            || !reflected_buffer_reads(plan, programs, b.binding, true)
        {
            return false;
        }
        matched = true;
    }
    matched
}

fn reflected_buffer_reads(plan: &BindPlan, programs: &[StageProgram<'_>], binding: u32, allow_stride: bool) -> bool {
    if programs.len() != plan.stages.len() {
        return false;
    }
    let mut read = false;
    for (program, stage) in programs.iter().zip(&plan.stages) {
        for &(local, merged) in &stage.remap {
            if merged != binding {
                continue;
            }
            let Some(descriptor) = program.lowered.descriptors.iter().find(|d| d.binding == local) else {
                return false;
            };
            if descriptor.writable || (!allow_stride && stage.strides.iter().any(|(name, _)| {
                name.strip_prefix("buffer_stride_").and_then(|n| n.parse().ok()) == Some(local)
            })) {
                return false;
            }
            read = true;
        }
    }
    read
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
/// family, the reflected single-slot contracts, then the shared component-type check
/// ([`check_component`]). A mismatch is a focused refusal, never a silently wrong descriptor.
pub(crate) fn check_native(b: &PlannedBinding, native: &crate::startup_reader_chokes::NativeBinding) -> Result<()> {
    check_native_shape(b, native)?;
    if let Some(view) = BoundView::of_native(b.binding, native) {
        check_component(b, &view)?;
    }
    Ok(())
}

/// [`check_native`] without the component-type check. Only for owners that resolve a draw's views
/// before choosing its component signature ([`component_signature`]); they must call
/// [`check_components`] on the specialized plan before recording.
pub(crate) fn check_native_shape(b: &PlannedBinding, native: &crate::startup_reader_chokes::NativeBinding) -> Result<()> {
    use crate::startup_reader_chokes::NativeBinding;
    match (b.ty, native) {
        (vk::DescriptorType::SAMPLED_IMAGE, NativeBinding::Image { usage, format, range, .. }) => {
            ensure!(usage.contains(vk::ImageUsageFlags::SAMPLED), "sampled binding {} on an image without SAMPLED usage", b.binding);
            if b.source == Source::TerrainIndirection {
                ensure!(*format == vk::Format::R16_UINT && range.layer_count == 1 && range.level_count != 0,
                    "terrain indirection binding {} needs a single-layer R16_UINT view", b.binding);
            }
        }
        (vk::DescriptorType::STORAGE_IMAGE, NativeBinding::Image { usage, format, range, .. }) => {
            ensure!(usage.contains(vk::ImageUsageFlags::STORAGE), "storage binding {} on an image without STORAGE usage", b.binding);
            if b.source == Source::TerrainFeedback {
                ensure!(*format == vk::Format::R32_UINT && range.layer_count == 1 && range.level_count == 1,
                    "terrain feedback binding {} needs a single-layer single-mip R32_UINT view", b.binding);
            }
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

// ------------------------------------------------------------------ component types (VUID-*-format-07753)

/// Numeric class of a view format: the `Sampled Type` the shader's `OpTypeImage` must declare for it.
/// Depth, packed float, normalized, sRGB and compressed formats are `Float`.
pub(crate) fn format_component(format: vk::Format) -> Comp {
    use vk::Format as F;
    match format {
        F::R8_UINT | F::R8G8_UINT | F::R8G8B8_UINT | F::B8G8R8_UINT | F::R8G8B8A8_UINT | F::B8G8R8A8_UINT
        | F::A8B8G8R8_UINT_PACK32 | F::A2R10G10B10_UINT_PACK32 | F::A2B10G10R10_UINT_PACK32
        | F::R16_UINT | F::R16G16_UINT | F::R16G16B16_UINT | F::R16G16B16A16_UINT
        | F::R32_UINT | F::R32G32_UINT | F::R32G32B32_UINT | F::R32G32B32A32_UINT
        | F::R64_UINT | F::R64G64_UINT | F::R64G64B64_UINT | F::R64G64B64A64_UINT | F::S8_UINT => Comp::Uint,
        F::R8_SINT | F::R8G8_SINT | F::R8G8B8_SINT | F::B8G8R8_SINT | F::R8G8B8A8_SINT | F::B8G8R8A8_SINT
        | F::A8B8G8R8_SINT_PACK32 | F::A2R10G10B10_SINT_PACK32 | F::A2B10G10R10_SINT_PACK32
        | F::R16_SINT | F::R16G16_SINT | F::R16G16B16_SINT | F::R16G16B16A16_SINT
        | F::R32_SINT | F::R32G32_SINT | F::R32G32B32_SINT | F::R32G32B32A32_SINT
        | F::R64_SINT | F::R64G64_SINT | F::R64G64B64_SINT | F::R64G64B64A64_SINT => Comp::Sint,
        _ => Comp::Float,
    }
}

/// Typed storage declaration for an integer storage view (`ReflectOptions::storage_formats`).
pub(crate) fn storage_image_format(format: vk::Format) -> Option<sv_shader::reflect::StorageImageFormat> {
    use sv_shader::reflect::StorageImageFormat as S;
    Some(match format {
        vk::Format::R8_UINT => S::R8Uint,
        vk::Format::R16_UINT => S::R16Uint,
        vk::Format::R32_UINT => S::R32Uint,
        vk::Format::R32G32_UINT => S::Rg32Uint,
        _ => return None,
    })
}

/// Component type a descriptor declares (`None`: buffers and samplers carry none).
pub(crate) fn declared_component(kind: &DescKind) -> Option<Comp> {
    match kind {
        DescKind::SampledImage { comp, .. } | DescKind::StorageImage { comp, .. } | DescKind::TexelBuffer { comp, .. } => Some(*comp),
        _ => None,
    }
}

fn with_component(kind: &DescKind, value: Comp) -> DescKind {
    let mut kind = kind.clone();
    if let DescKind::SampledImage { comp, .. } | DescKind::StorageImage { comp, .. } | DescKind::TexelBuffer { comp, .. } = &mut kind {
        *comp = value;
    }
    kind
}

/// One view the draw binds at a planned binding (a single descriptor or one array element).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BoundView {
    pub binding: u32,
    pub format: vk::Format,
    pub comp: Comp,
    pub owner: &'static str,
}

impl BoundView {
    /// Image views (a stencil-only aspect reads unsigned integers) and typed buffer views.
    pub(crate) fn of_native(binding: u32, native: &crate::startup_reader_chokes::NativeBinding) -> Option<Self> {
        use crate::startup_reader_chokes::NativeBinding;
        let (format, comp, owner) = match native {
            NativeBinding::Image { format, range, owner, .. } => {
                let comp = if range.aspect_mask == vk::ImageAspectFlags::STENCIL { Comp::Uint } else { format_component(*format) };
                (*format, comp, *owner)
            }
            NativeBinding::Buffer { format: Some(format), owner, .. } => (*format, format_component(*format), *owner),
            NativeBinding::Buffer { format: None, .. } => return None,
        };
        (format != vk::Format::UNDEFINED).then_some(Self { binding, format, comp, owner })
    }
}

/// The set-0 image and texel views of owner-assembled descriptor writes.
pub(crate) fn bound_views<'a>(writes: impl IntoIterator<Item = &'a DescriptorWrite>) -> Vec<BoundView> {
    let mut out = Vec::new();
    for w in writes.into_iter().filter(|w| w.set == 0) {
        match &w.resource {
            DescriptorResource::Image { binding, .. } => out.extend(BoundView::of_native(w.binding, binding)),
            DescriptorResource::ImageArray(views) => out.extend(views.iter().filter_map(|v| BoundView::of_native(w.binding, v))),
            DescriptorResource::Texel(texel) if texel.format != vk::Format::UNDEFINED => out.push(BoundView {
                binding: w.binding, format: texel.format, comp: format_component(texel.format), owner: "texel view",
            }),
            _ => {}
        }
    }
    out
}

/// The native views behind slot-served bindings of `plan`.
pub(crate) fn slot_views(plan: &BindPlan, views: &[(SlotKey, crate::startup_reader_draws::SlotView)]) -> Vec<BoundView> {
    let mut out = Vec::new();
    for (key, view) in views {
        let crate::startup_reader_draws::SlotView::Native(native) = view else { continue };
        for b in plan.bindings.iter().filter(|b| b.slot == Some(*key)) {
            out.extend(BoundView::of_native(b.binding, native));
        }
    }
    out
}

/// Shared component-type refusal: the declared `Sampled Type` must be the numeric class of the bound
/// view's format (VUID-vkCmdDraw*/Dispatch*-format-07753). Never submit the mismatched draw.
pub(crate) fn check_component(b: &PlannedBinding, view: &BoundView) -> Result<()> {
    let Some(declared) = declared_component(&b.kind) else { return Ok(()) };
    ensure!(
        declared == view.comp,
        "component type refusal: binding {} ({:?}, source {:?}, slot {:?}) declares {declared:?} components; the bound {} view is {:?} ({:?})",
        b.binding, b.ty, b.source, b.slot, view.owner, view.format, view.comp
    );
    Ok(())
}

/// [`check_component`] for every bound view of the draw; all mismatches are reported together.
pub(crate) fn check_components(plan: &BindPlan, views: &[BoundView]) -> Result<()> {
    let mut refused = Vec::new();
    for view in views {
        for b in plan.bindings.iter().filter(|b| b.binding == view.binding) {
            if let Err(e) = check_component(b, view) {
                let text = format!("{e:#}");
                if !refused.contains(&text) {
                    refused.push(text);
                }
            }
        }
    }
    ensure!(refused.is_empty(), "{}", refused.join("; "));
    Ok(())
}

/// One non-Float component a stage must declare for a resource path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CompHint {
    /// `vk::ShaderStageFlags` of the planned stage.
    pub stage: u32,
    /// `ResourcePath::key()` of the stage's descriptor.
    pub path: String,
    pub comp: Comp,
    /// Exact typed storage format for a static storage image (`ReflectOptions::storage_formats`).
    pub storage: Option<vk::Format>,
}

/// Per-draw component signature: the resource paths whose bound view is not Float, sorted by
/// (stage, path). Empty = the all-Float default every prewarm lowers. Part of program and pipeline keys.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct CompSignature(pub Vec<CompHint>);

impl CompSignature {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Add this signature's hints for one stage to its owner hints (the bound type wins).
    pub(crate) fn apply(&self, opts: &mut sv_shader::reflect::ReflectOptions, stage: vk::ShaderStageFlags) {
        for hint in self.0.iter().filter(|h| h.stage == stage.as_raw()) {
            opts.comp_hints.insert(hint.path.clone(), hint.comp);
            if let Some(format) = hint.storage.and_then(storage_image_format) {
                opts.storage_formats.insert(hint.path.clone(), format);
            }
        }
    }

    /// Whether any hint targets `stage`.
    pub(crate) fn touches(&self, stage: vk::ShaderStageFlags) -> bool {
        self.0.iter().any(|h| h.stage == stage.as_raw())
    }
}

/// The component signature of one draw/dispatch from the views it binds to `plan`'s bindings.
/// Views of one path in one stage must share a numeric class (one declaration serves all elements).
pub(crate) fn component_signature(plan: &BindPlan, programs: &[StageProgram<'_>], views: &[BoundView]) -> Result<CompSignature> {
    ensure!(programs.len() == plan.stages.len(), "component signature: {} programs for {} planned stages", programs.len(), plan.stages.len());
    let mut hints: BTreeMap<(u32, String), (Comp, Option<vk::Format>)> = BTreeMap::new();
    let mut conflicts = Vec::new();
    for view in views.iter().filter(|v| v.comp != Comp::Float) {
        let Some(b) = plan.bindings.iter().find(|b| b.binding == view.binding) else { continue };
        if declared_component(&b.kind).is_none() {
            continue;
        }
        for (program, stage) in programs.iter().zip(&plan.stages) {
            for &(local, merged) in stage.remap.iter().filter(|(_, merged)| *merged == view.binding) {
                let d = program.lowered.descriptors.iter().find(|d| d.binding == local).with_context(|| {
                    format!("{}: planned binding {merged} remaps missing descriptor {local}", program.lowered.key)
                })?;
                let storage = (matches!(d.kind, DescKind::StorageImage { .. }) && !d.source.dynamic
                    && storage_image_format(view.format).is_some()).then_some(view.format);
                // The lowering already declares this descriptor with the bound type (e.g. the typed
                // terrain views RuntimeUintMip / RuntimeR32Store share their path with the filtered
                // Float view of the same T#): a hint would retype the shared path (live2g PS5197).
                if declared_component(&d.kind) == Some(view.comp) && storage.is_none() {
                    continue;
                }
                let key = (stage.flags.as_raw(), d.source.key());
                match hints.get(&key) {
                    Some(&previous) if previous != (view.comp, storage) => conflicts.push(format!(
                        "{} {}: bound views disagree ({previous:?} and {:?} {:?})", program.lowered.key, key.1, view.comp, view.format)),
                    Some(_) => {}
                    None => {
                        hints.insert(key, (view.comp, storage));
                    }
                }
            }
        }
    }
    ensure!(conflicts.is_empty(), "component signature: {}", conflicts.join("; "));
    Ok(CompSignature(hints.into_iter().map(|((stage, path), (comp, storage))| CompHint { stage, path, comp, storage }).collect()))
}

/// Adopt the component types of `variant` (the same stages lowered for a [`CompSignature`]) into
/// `plan`, which was joined against `base`. Every other descriptor and push fact must be identical,
/// so the draw's resolved writes and layouts stay valid; anything else is a named refusal.
pub(crate) fn specialize(plan: &mut BindPlan, base: &[StageProgram<'_>], variant: &[StageProgram<'_>]) -> Result<()> {
    ensure!(base.len() == variant.len() && base.len() == plan.stages.len(), "component variant stage count changed");
    let mut adopted: BTreeMap<u32, Comp> = BTreeMap::new();
    for ((b, v), stage) in base.iter().zip(variant).zip(&plan.stages) {
        let (bl, vl) = (b.lowered, v.lowered);
        ensure!(b.flags == v.flags && bl.push == vl.push && bl.workgroup == vl.workgroup
            && bl.descriptors.len() == vl.descriptors.len(),
            "{}: component variant changed the stage interface", vl.key);
        for (bd, vd) in bl.descriptors.iter().zip(&vl.descriptors) {
            ensure!(bd.set == vd.set && bd.binding == vd.binding && bd.source == vd.source && bd.writable == vd.writable
                && bd.detail == vd.detail && with_component(&bd.kind, Comp::Float) == with_component(&vd.kind, Comp::Float),
                "{}: component variant changed descriptor {} ({:?} -> {:?})", vl.key, bd.binding, bd.kind, vd.kind);
        }
        for &(local, merged) in &stage.remap {
            let Some(comp) = vl.descriptors.iter().find(|d| d.binding == local).and_then(|d| declared_component(&d.kind)) else { continue };
            if let Some(previous) = adopted.insert(merged, comp) {
                ensure!(previous == comp, "binding {merged}: stages declare {previous:?} and {comp:?}");
            }
        }
    }
    for b in &mut plan.bindings {
        if let Some(&comp) = adopted.get(&b.binding) {
            b.kind = with_component(&b.kind, comp);
        }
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
    static_sampler_with_limit(device, words, None)
}

fn static_sampler_params(words: [u32; 4]) -> sv_shader::reflect::SamplerParams {
    sv_shader::reflect::SamplerDesc::from_words(words).params(false, false)
}

fn validate_static_sampler(
    words: [u32; 4],
    enabled_limit: Option<f32>,
) -> Result<sv_shader::reflect::SamplerParams> {
    let p = static_sampler_params(words);
    ensure!(
        !p.approximate && !p.unnormalized && p.reduction == 0 && p.anisotropy
            .is_none_or(|a| enabled_limit.is_some_and(|limit| limit.is_finite() && a <= limit)),
        "static sampler {words:08x?} needs an encoding the binder does not admit ({p:?})"
    );
    Ok(p)
}

pub(crate) fn static_sampler_with_limit(device: &Device, words: [u32; 4], enabled_limit: Option<f32>) -> Result<vk::Sampler> {
    ImmutableSampler { words, comparison: false }.create(device, enabled_limit)
}

/// Dref use selects comparison. The S# bits supply the operation, including NEVER.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ImmutableSampler {
    words: [u32; 4],
    comparison: bool,
}

impl ImmutableSampler {
    pub(crate) fn from_static(words: [u32; 4], detail: BindingDetail) -> Result<Self> {
        ensure!(matches!(detail, BindingDetail::Single | BindingDetail::ComparisonSampler),
            "unsupported fixed sampler detail {detail:?}");
        Ok(Self { words, comparison: detail == BindingDetail::ComparisonSampler })
    }

    fn info(self, enabled_limit: Option<f32>) -> Result<vk::SamplerCreateInfo<'static>> {
        let p = validate_static_sampler(self.words, enabled_limit)?;
        let mut info = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::from_raw(p.mag_filter))
            .min_filter(vk::Filter::from_raw(p.min_filter))
            .mipmap_mode(vk::SamplerMipmapMode::from_raw(p.mipmap_mode))
            .address_mode_u(vk::SamplerAddressMode::from_raw(p.address[0]))
            .address_mode_v(vk::SamplerAddressMode::from_raw(p.address[1]))
            .address_mode_w(vk::SamplerAddressMode::from_raw(p.address[2]))
            .mip_lod_bias(p.mip_lod_bias)
            .min_lod(p.min_lod)
            .max_lod(p.max_lod)
            .border_color(vk::BorderColor::from_raw(p.border_color))
            .anisotropy_enable(p.anisotropy.is_some())
            .max_anisotropy(p.anisotropy.unwrap_or(1.0));
        if self.comparison {
            info = info.compare_enable(true).compare_op(vk::CompareOp::from_raw(p.compare_op));
        }
        Ok(info)
    }

    pub(crate) fn create(self, device: &Device, enabled_limit: Option<f32>) -> Result<vk::Sampler> {
        let info = self.info(enabled_limit)?;
        Ok(unsafe { device.create_sampler(&info, None)? })
    }
}

/// # Safety
/// `device` must outlive the returned layouts' users (pipelines and recorded draws).
pub(crate) unsafe fn create_layouts(device: &Device, plan: &BindPlan) -> Result<Layouts> {
    unsafe { create_layouts_with_limit(device, plan, None) }
}

fn check_material_image_limits(plan: &BindPlan, limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    use sv_shader::ImageDim;
    for b in plan.bindings.iter().filter(|b| b.explicit_image_bank()) {
        if matches!(b.source, Source::TerrainIndirection | Source::TerrainFeedback) {
            let dim = ImageDim::D2;
            let comp = sv_shader::Comp::Uint;
            let (kind, detail) = if b.source == Source::TerrainIndirection {
                (DescKind::SampledImage { dim, arrayed: false, ms: false, comp },
                    BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim })
            } else {
                (DescKind::StorageImage { dim, arrayed: false, comp },
                    BindingDetail::RuntimeR32UintImageArray { entry_bytes: 32 })
            };
            ensure!(b.stages == vk::ShaderStageFlags::FRAGMENT && b.ty == descriptor_type(&kind)
                && b.kind == kind && b.detail == detail && b.slot.is_none() && b.immutable.is_none(),
                "invalid terrain image layout at binding {}", b.binding);
            continue;
        }
        let dim = match (&b.source, b.stages) {
            (Source::CaptureImageBank, vk::ShaderStageFlags::COMPUTE) => ImageDim::D2,
            (Source::ShadowMeshImages, vk::ShaderStageFlags::MESH_EXT) => ImageDim::D2,
            (Source::MaterialImageBank | Source::CascadeMeshImage, vk::ShaderStageFlags::MESH_EXT) => ImageDim::D2,
            (Source::CascadeRippleImages(count), vk::ShaderStageFlags::MESH_EXT | vk::ShaderStageFlags::VERTEX) => {
                ensure!(*count != 0, "empty cascade ripple image bank at binding {}", b.binding);
                ImageDim::D2
            }
            (Source::CascadePixelImages(count), vk::ShaderStageFlags::FRAGMENT) => {
                ensure!((1..=44).contains(count), "cascade image count {count}");
                ImageDim::D2
            }
            (Source::ModelCubeImageBank(count), vk::ShaderStageFlags::FRAGMENT) => {
                ensure!(matches!(*count, 2 | 3), "unsupported model cube image count {count} at binding {}", b.binding);
                ImageDim::Cube
            }
            (Source::ModelImageBank, vk::ShaderStageFlags::MESH_EXT) => ImageDim::D1,
            (Source::ModelImageBank | Source::ProxyImageBank, vk::ShaderStageFlags::FRAGMENT) => ImageDim::D2,
            (Source::ProxyFlatImageBank(count), vk::ShaderStageFlags::FRAGMENT) => {
                ensure!(matches!(*count, 5 | 6 | 7 | 10 | 11 | 12), "unsupported proxy flat image count {count} at binding {}", b.binding);
                ImageDim::D2
            }
            (Source::GrassImageBank(count), vk::ShaderStageFlags::FRAGMENT) => {
                ensure!(*count >= 4, "grass image count {count} lacks the four material views at binding {}", b.binding);
                ImageDim::D2
            }
            (Source::FourLayerImageBank { count, arrayed: false }, vk::ShaderStageFlags::MESH_EXT) => {
                // MS5142 and MS5160 use the flat T32 indices shared with the
                // pixel program. Slot zero is reserved before the 16 material views.
                ensure!(*count >= 17, "four-layer mesh image count {count} lacks seed or material views at binding {}", b.binding);
                ImageDim::D2
            }
            (Source::FourLayerImageBank { count, arrayed }, vk::ShaderStageFlags::FRAGMENT) => {
                let minimum = if *arrayed { 1 } else { 16 };
                ensure!(*count >= minimum,
                    "four-layer image count {count} below {minimum} material views at binding {}", b.binding);
                ImageDim::D2
            }
            _ => bail!("invalid material image bank stage {:?} at binding {}", b.stages, b.binding),
        };
        let arrayed = matches!(b.source, Source::ProxyImageBank | Source::FourLayerImageBank { arrayed: true, .. });
        ensure!(
            b.ty == vk::DescriptorType::SAMPLED_IMAGE
                && b.slot.is_none() && b.immutable.is_none()
                && b.detail == (BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim })
                && (b.source == Source::MaterialImageBank || b.kind == (DescKind::SampledImage {
                    dim, arrayed, ms: false, comp: sv_shader::Comp::Float,
                })),
            "invalid material image bank layout at binding {}", b.binding
        );
    }
    let sampled = |stages: vk::ShaderStageFlags| -> Result<u32> {
        plan.bindings.iter().filter(|b| b.stages.intersects(stages) && matches!(b.ty,
            vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::COMBINED_IMAGE_SAMPLER
                | vk::DescriptorType::UNIFORM_TEXEL_BUFFER
        )).map(|b| plan.descriptor_count(b)).try_fold(0u32, u32::checked_add)
            .context("material sampled image count overflow")
    };
    let total = sampled(vk::ShaderStageFlags::ALL)?;
    ensure!(total <= limits.max_descriptor_set_sampled_images,
        "material set needs {total} sampled images, above maxDescriptorSetSampledImages");
    let storage = |stages: vk::ShaderStageFlags| -> Result<u32> {
        plan.bindings.iter().filter(|b| b.stages.intersects(stages) && matches!(b.ty,
            vk::DescriptorType::STORAGE_IMAGE | vk::DescriptorType::STORAGE_TEXEL_BUFFER
        )).map(|b| plan.descriptor_count(b)).try_fold(0u32, u32::checked_add)
            .context("material storage image count overflow")
    };
    let total = storage(vk::ShaderStageFlags::ALL)?;
    ensure!(total <= limits.max_descriptor_set_storage_images,
        "material set needs {total} storage images, above maxDescriptorSetStorageImages");
    for stage in &plan.stages {
        let count = sampled(stage.flags)?;
        ensure!(count <= limits.max_per_stage_descriptor_sampled_images,
            "{:?} needs {count} sampled images, above maxPerStageDescriptorSampledImages", stage.flags);
        let count = storage(stage.flags)?;
        ensure!(count <= limits.max_per_stage_descriptor_storage_images,
            "{:?} needs {count} storage images, above maxPerStageDescriptorStorageImages", stage.flags);
    }
    Ok(())
}

unsafe fn create_layouts_with_limit(device: &Device, plan: &BindPlan, enabled_limit: Option<f32>) -> Result<Layouts> {
    ensure!(plan.owner_claims.is_empty(), "sv-shader layout has unserved {:?}", plan.owner_claims);
    plan.require_inline_bound()?;
    let material = !plan.raster_arrays.is_empty() || plan.bindings.iter().any(PlannedBinding::explicit_image_bank);
    if material {
        crate::vk_device::with_startup_device(|instance, physical, owner| {
            ensure!(owner.handle() == device.handle(), "material bank has a different Vulkan owner");
            // SAFETY: the live startup owner supplies the physical device of this layout.
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            check_material_image_limits(plan, &limits)
        })?;
    }
    let mut out = Layouts { device: device.clone(), set_layout: vk::DescriptorSetLayout::null(), pipeline_layout: vk::PipelineLayout::null(), samplers: vec![] };
    let mut immutable: Vec<(u32, usize)> = vec![];
    for b in &plan.bindings {
        if let Some(sampler) = b.immutable_sampler() {
            out.samplers.push(sampler.create(device, enabled_limit)?);
            immutable.push((b.binding, out.samplers.len() - 1));
        }
    }
    let layout_bindings: Vec<vk::DescriptorSetLayoutBinding<'_>> = plan
        .bindings
        .iter()
        .map(|b| {
            let mut l = vk::DescriptorSetLayoutBinding::default().binding(b.binding).descriptor_count(plan.descriptor_count(b)).descriptor_type(b.ty).stage_flags(b.stages);
            if let Some(&(_, i)) = immutable.iter().find(|(binding, _)| *binding == b.binding) {
                l = l.immutable_samplers(std::slice::from_ref(&out.samplers[i]));
            }
            l
        })
        .collect();
    unsafe {
        if !layout_bindings.is_empty() {
            let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&layout_bindings);
            if material || plan.bindings.iter().any(|b| b.source == Source::GlobalSamplers) {
                let mut support = vk::DescriptorSetLayoutSupport::default();
                device.get_descriptor_set_layout_support(&info, &mut support);
                ensure!(support.supported == vk::TRUE, "device cannot lay out the descriptor bank");
            }
            out.set_layout = device.create_descriptor_set_layout(&info, None)?;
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
    lower_pass_with(readiness, pass, enabled, &CompSignature::default())
}

/// [`lower_pass`] for one per-draw component signature (empty = the all-Float default).
pub(crate) fn lower_pass_with(
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    pass: &crate::startup_effect_readiness::PassStages,
    enabled: crate::vk_device::EnabledShaderFeatures,
    comps: &CompSignature,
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
            let lowered = super::lower_pass_stage_adjusted(readiness, pass, id, enabled, &|hints| comps.apply(hints, flags))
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
    pub raster: vk::PipelineRasterizationStateCreateInfo<'static>,
    pub blend: &'a [vk::PipelineColorBlendAttachmentState],
    pub blend_constants: [f32; 4],
    pub depth: &'a vk::PipelineDepthStencilStateCreateInfo<'a>,
    pub color_formats: &'a [vk::Format],
    pub depth_format: vk::Format,
    pub stencil_format: vk::Format,
    pub samples: vk::SampleCountFlags,
    /// Conservative rasterization, overestimate mode (PA_SC_CONSERVATIVE_RASTERIZATION_CNTL.OVER_RAST_ENABLE).
    pub overestimate: bool,
}

/// A graphics pipeline built from sv-shader modules through a [`BindPlan`]; owns its layouts.
pub(crate) struct SvPipeline {
    pub wind_probe: Option<u32>,
    pub layouts: Layouts,
    pub pipeline: vk::Pipeline,
    sampler_count: Option<BufferSlice>,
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

    pub(crate) fn sampler_writes(&self, plan: &BindPlan, bank: Option<Arc<[vk::Sampler]>>) -> Result<Vec<DescriptorWrite>> {
        plan.bindings.iter().filter_map(|b| {
            let resource = match b.source {
                Source::GlobalSamplers => bank.as_ref().map(|bank| DescriptorResource::SamplerArray(bank.clone())),
                Source::GlobalSamplerCount => self.sampler_count.as_ref().map(|count| DescriptorResource::Buffer(count.clone())),
                _ => return None,
            };
            Some(resource.context("global sampler binding has no native resource").map(|resource| DescriptorWrite {
                set: 0, binding: b.binding, ty: b.ty, sampler: vk::Sampler::null(), resource,
            }))
        }).collect()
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
    let needs_anisotropy = plan.bindings.iter().filter_map(|b| b.immutable)
        .any(|words| static_sampler_params(words).anisotropy.is_some());
    let enabled_limit = if needs_anisotropy {
        sampler_device(device)?.1.anisotropy
    } else {
        None
    };
    unsafe { build_graphics_with_limit(device, plan, stages, fixed, enabled, enabled_limit, None) }
}

impl FixedGraphics<'_> {
    pub(crate) fn fill(cull: vk::CullModeFlags, face: vk::FrontFace) -> vk::PipelineRasterizationStateCreateInfo<'static> {
        vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(cull)
            .front_face(face)
            .line_width(1.0)
    }
}

unsafe fn build_graphics_with_limit(
    device: &Device, plan: &BindPlan, stages: &[LoweredStage], fixed: &FixedGraphics<'_>,
    enabled: crate::vk_device::EnabledShaderFeatures, enabled_limit: Option<f32>, ui_vertex: Option<&[u32]>,
) -> Result<SvPipeline> {
    for stage in stages {
        super::check_enabled_features(&stage.lowered, enabled)?;
    }
    // A mesh pipeline (VK_EXT_mesh_shader): mesh + fragment stages, no vertex input or input assembly state
    // (the spec ignores both when a mesh stage is present; they are left null here).
    let mesh = stages.iter().any(|s| s.flags == vk::ShaderStageFlags::MESH_EXT);
    if mesh {
        let caps = enabled.mesh_shader()?;
        ensure!(
            stages.iter().all(|s| matches!(s.flags, f if f == vk::ShaderStageFlags::MESH_EXT || f == vk::ShaderStageFlags::FRAGMENT)),
            "mesh pipeline stages must be one mesh and at most one fragment stage"
        );
        ensure!(ui_vertex.is_none() && fixed.vertex_bindings.is_empty() && fixed.vertex_attributes.is_empty(),
            "mesh pipeline with vertex input state");
        for stage in stages.iter().filter(|s| s.flags == vk::ShaderStageFlags::MESH_EXT) {
            ensure!(stage.lowered.stage == sv_shader::Stage::Mesh, "{}: MESH_EXT stage is not a lowered mesh stage", stage.lowered.key);
            let params = stage.lowered.outputs.iter().filter(|o| o.builtin.is_none()).count() as u32;
            caps.check_stage(params, 4 * stage.lowered.uses_lds_dwords)
                .with_context(|| format!("{}: mesh stage limits", stage.lowered.key))?;
        }
    }
    check_vertex_inputs(stages, fixed.vertex_attributes)?;
    let programs: Vec<StageProgram<'_>> = stages.iter().map(LoweredStage::program).collect();
    // A diagnostic descriptor belongs only to the instrumented module. Keep
    // the engine plan and all reflected title slots intact.
    let mut extended;
    let mut wind_probe = None;
    let plan = if let Some(index) = stages.iter().position(|s| s.lowered.notes.iter().any(|n| n == sv_shader::WIND_PROBE_NOTE)) {
        extended = plan.clone();
        let stage = extended.stages.get_mut(index).context("missing wind mesh plan")?;
        ensure!(stage.flags == vk::ShaderStageFlags::MESH_EXT, "wind probe requires mesh stage");
        let binding = extended.bindings.iter().map(|b| b.binding).max().unwrap_or(0).checked_add(1).context("wind binding overflow")?;
        stage.remap.push((sv_shader::WIND_PROBE_BINDING, binding));
        extended.bindings.push(PlannedBinding {
            binding, ty: vk::DescriptorType::STORAGE_BUFFER, stages: stage.flags,
            slot: None, immutable: None, source: Source::Owner(sv_shader::WIND_PROBE_NOTE.into()),
            detail: BindingDetail::Single, kind: DescKind::StorageBuffer,
        });
        wind_probe = Some(binding);
        &extended
    } else { plan };
    let mut code = relocated_modules(plan, &programs)?;
    ensure!(ui_vertex.is_some() == plan.ui_vertex_rows.is_some(), "missing UI vertex stage or rows");
    if let Some(vertex) = ui_vertex {
        code.insert(0, (vk::ShaderStageFlags::VERTEX, vertex.to_vec()));
    }
    let sampler_count = if plan.bindings.iter().any(|b| b.source == Source::GlobalSamplers) {
        Some(sampler_count_buffer(device, plan)?)
    } else {
        None
    };
    let layouts = unsafe { create_layouts_with_limit(device, plan, enabled_limit)? };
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
    let mut coverage = vk::PipelineRasterizationConservativeStateCreateInfoEXT::default()
        .conservative_rasterization_mode(vk::ConservativeRasterizationModeEXT::OVERESTIMATE)
        .extra_primitive_overestimation_size(0.0);
    let mut raster = fixed.raster;
    if fixed.overestimate {
        ensure!(enabled.conservative_rasterization, "overestimate raster state requires VK_EXT_conservative_rasterization, which the device did not enable");
        raster = raster.push_next(&mut coverage);
    }
    let sample_mask = [u32::MAX];
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(fixed.samples).sample_mask(&sample_mask);
    let color_blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(fixed.blend).blend_constants(fixed.blend_constants);
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(fixed.color_formats)
        .depth_attachment_format(fixed.depth_format)
        .stencil_attachment_format(fixed.stencil_format);
    let info = vk::GraphicsPipelineCreateInfo::default().stages(&infos);
    let info = if mesh { info } else { info.vertex_input_state(&vertex).input_assembly_state(&assembly) };
    let info = info
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .depth_stencil_state(fixed.depth)
        .color_blend_state(&color_blend)
        .dynamic_state(&dynamic)
        .layout(layouts.pipeline_layout)
        .push_next(&mut rendering);
    let origins: Vec<_> = ui_vertex.map(|_| super::ShaderOrigin::Hand("Scaleform typed vertex rows")).into_iter()
        .chain(stages.iter().map(|s| super::ShaderOrigin::SvShader(s.lowered.clone()))).collect();
    unsafe { super::check_create_info(&origins, &info)? };
    let pipeline = match unsafe { device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), std::slice::from_ref(&info), None) } {
        Ok(pipelines) => pipelines[0],
        Err((partial, error)) => {
            for pipeline in partial.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                unsafe { device.destroy_pipeline(pipeline, None) };
            }
            bail!("sv-shader graphics pipeline: {error:?}");
        }
    };
    Ok(SvPipeline { layouts, pipeline, sampler_count, wind_probe })
}

fn sampler_count_buffer(device: &Device, plan: &BindPlan) -> Result<BufferSlice> {
    crate::vk_device::with_startup_device(|instance, physical, owner| {
        ensure!(owner.handle() == device.handle(), "global sampler count has a different Vulkan owner");
        // SAFETY: the owner supplies this live physical/logical device pair. The buffer
        // is initialized once, before any recording, and leased by the pipeline and sets.
        unsafe {
            let limits = instance.get_physical_device_properties(physical).limits;
            let samplers: u32 = plan.bindings.iter().filter(|b| b.ty == vk::DescriptorType::SAMPLER)
                .map(|b| plan.descriptor_count(b)).sum();
            ensure!(samplers <= limits.max_descriptor_set_samplers,
                "pass needs {samplers} samplers, above maxDescriptorSetSamplers");
            for stage in &plan.stages {
                let samplers: u32 = plan.bindings.iter().filter(|b| b.stages.intersects(stage.flags) && b.ty == vk::DescriptorType::SAMPLER)
                    .map(|b| plan.descriptor_count(b)).sum();
                ensure!(samplers <= limits.max_per_stage_descriptor_samplers,
                    "{:?} needs {samplers} samplers, above maxPerStageDescriptorSamplers", stage.flags);
            }
            let memory = instance.get_physical_device_memory_properties(physical);
            let bytes = state::SAMPLER_SLOTS.to_le_bytes();
            let range = bytes.len() as vk::DeviceSize;
            let mut buffer = crate::vk_buffers::OwnedBuffer::allocate(
                owner, &memory, range, vk::BufferUsageFlags::STORAGE_BUFFER, vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            buffer.write_full(&bytes)?;
            Ok(BufferSlice { buffer: buffer.handle(), offset: 0, range, lease: Arc::new(buffer) })
        }
    })
}

pub(crate) fn sampler_device(device: &Device) -> Result<(EnabledShaderFeatures, state::SamplerCaps)> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing renderer for global sampler bank")?;
    ensure!(pool.device.handle() == device.handle(), "global sampler bank has a different Vulkan owner");
    let enabled = pool.enabled_shader_features;
    let limits = unsafe { pool.owner.instance.get_physical_device_properties(pool.physical).limits };
    Ok((enabled, state::SamplerCaps {
        anisotropy: (pool.core_features.sampler_anisotropy == vk::TRUE).then_some(limits.max_sampler_anisotropy),
        max_lod_bias: limits.max_sampler_lod_bias,
        minmax: enabled.sampler_filter_minmax(),
        mirror_clamp: enabled.sampler_mirror_clamp_to_edge(),
        custom_border: false, // No custom-border features are enabled by this owner.
    }))
}

// ------------------------------------------------------------------ provider route

/// One sv-shader route for a reader-draw provider: the pass's lowered stages (lowered once, off the frame
/// path) and the pipelines built for each engine fixed-state key.
pub(crate) struct SvRoute<K> {
    pub stages: Vec<LoweredStage>,
    pub enabled: crate::vk_device::EnabledShaderFeatures,
    /// None unless the typed device owner proved the feature was enabled.
    pub sampler_anisotropy_limit: Option<f32>,
    /// Hand vertex stage for a route whose authored VS is replaced by a verified
    /// lowering of that same stage's code (`scaleform_textured` only).
    ui_vertex: Option<Vec<u32>>,
    /// r56-a6: pipelines of the one pass identity `stages` were lowered for. A
    /// render-state key alone does not name the modules (pixel 1-87 is linked by
    /// two Scaleform passes and lowers per pass), so lookups go through the identity.
    pipelines: crate::startup_menu_sv_routes::StageBoundPipelines<K, (std::sync::Arc<SvPipeline>, Signature)>,
}

/// Layout-relevant part of a plan; a cached pipeline is reused only for an identical signature.
pub(crate) type Signature = (
    Vec<(u32, vk::DescriptorType, u32, vk::ShaderStageFlags, Option<ImmutableSampler>)>,
    Vec<(u32, u32, u32)>,
    Vec<Vec<(u32, u32)>>,
);

pub(crate) fn signature(plan: &BindPlan) -> Signature {
    (
        plan.bindings.iter().map(|b| (b.binding, b.ty, plan.descriptor_count(b), b.stages, b.immutable_sampler())).collect(),
        plan.push_ranges().iter().map(|r| (r.stage_flags.as_raw(), r.offset, r.size)).collect(),
        plan.stages.iter().map(|s| s.remap.clone()).collect(),
    )
}

/// The global sampler array written for this draw. It is a per-draw descriptor
/// write (`sampler_writes`), never pipeline or cache state, so a cached pipeline
/// cannot carry an earlier draw's sampler. A draw-uniform plan reads only the
/// element its pushed index selects: that published slot is re-validated under
/// the registry lock and fills every element, without claiming other stock slots.
///
/// r321: a plan with attested bank samplers (`set_bank_samplers`) gets, per attested
/// id, that id's sampler at its element; every other element holds the first attested
/// sampler so each element of the statically used array is a valid descriptor
/// (VUID-vkCmdDrawIndexed-None-08114). No element falls back to the stock bank.
fn draw_sampler_bank(
    plan: &BindPlan,
    values: &impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
    mut selected: impl FnMut(u32, &state::SamplerSpec) -> Result<vk::Sampler>,
    stock: impl FnOnce() -> Result<Arc<[vk::Sampler]>>,
) -> Result<Arc<[vk::Sampler]>> {
    if !plan.bank_samplers.is_empty() {
        let mut by_id: Vec<(u32, vk::Sampler)> = vec![];
        for &(stage, dword, id, spec) in &plan.bank_samplers {
            ensure!(values(stage, dword) == Some(id), "global sampler selection differs from the pushed {stage:?} user dword {dword}");
            if by_id.iter().any(|&(known, _)| known == id) {
                continue;
            }
            let sampler = selected(id, &spec)?;
            ensure!(sampler != vk::Sampler::null(), "published sampler ID {id} has no native handle");
            by_id.push((id, sampler));
        }
        let fill = by_id[0].1;
        return Ok((0..state::SAMPLER_SLOTS)
            .map(|i| by_id.iter().find(|&&(id, _)| id == i).map_or(fill, |&(_, s)| s))
            .collect::<Vec<_>>()
            .into());
    }
    let Some((dword, id, spec)) = plan.uniform_sampler else { return stock() };
    ensure!(values(vk::ShaderStageFlags::FRAGMENT, dword) == Some(id),
        "global sampler selection differs from the pushed draw index");
    let sampler = selected(id, &spec)?;
    ensure!(sampler != vk::Sampler::null(), "published sampler ID {id} has no native handle");
    Ok(vec![sampler; state::SAMPLER_SLOTS as usize].into())
}

impl<K: std::hash::Hash + Eq + Clone> SvRoute<K> {
    /// Lower the mounted pass of `effect` that links `vertex` (CPU only; call at registration).
    pub(crate) fn lower(
        readiness: &crate::startup_effect_readiness::EffectReadiness,
        effect: &str,
        vertex: crate::startup_effect_readiness::StageId,
        enabled: crate::vk_device::EnabledShaderFeatures,
    ) -> Result<Self> {
        // r56-a6: the vertex stage must name exactly one pass (no first-match pass_of).
        let identity = crate::startup_menu_sv_routes::PassIdentity::linking(readiness, effect, vertex)?;
        Self::for_identity(readiness, identity, enabled)
    }

    /// Lower the mounted pass `identity` names (CPU only; call at registration).
    pub(crate) fn for_identity(
        readiness: &crate::startup_effect_readiness::EffectReadiness,
        identity: crate::startup_menu_sv_routes::PassIdentity,
        enabled: crate::vk_device::EnabledShaderFeatures,
    ) -> Result<Self> {
        let pass = identity.pass(readiness)?;
        let stages = lower_pass(readiness, &pass.stages, enabled)?;
        identity.check_lowered(stages.iter().map(|s| (s.flags, s.lowered.key.family, s.lowered.key.ordinal)))?;
        Ok(Self {
            stages,
            enabled,
            sampler_anisotropy_limit: None,
            ui_vertex: None,
            pipelines: crate::startup_menu_sv_routes::StageBoundPipelines::new(identity),
        })
    }

    /// A pass record the caller already located (native pass handles). Its identity is the
    /// record's stages under `(effect, technique, variation)` as the caller proved them.
    pub(crate) fn from_pass(
        readiness: &crate::startup_effect_readiness::EffectReadiness,
        effect: &str,
        technique: usize,
        variation: usize,
        pass: &crate::startup_effect_readiness::PassStages,
        enabled: crate::vk_device::EnabledShaderFeatures,
    ) -> Result<Self> {
        let identity = crate::startup_menu_sv_routes::PassIdentity::of_stages(readiness, effect, technique, variation, pass)?;
        let stages = lower_pass(readiness, pass, enabled)?;
        identity.check_lowered(stages.iter().map(|s| (s.flags, s.lowered.key.family, s.lowered.key.ordinal)))?;
        Ok(Self {
            stages,
            enabled,
            sampler_anisotropy_limit: None,
            ui_vertex: None,
            pipelines: crate::startup_menu_sv_routes::StageBoundPipelines::new(identity),
        })
    }

    pub(crate) fn identity(&self) -> &crate::startup_menu_sv_routes::PassIdentity {
        self.pipelines.identity()
    }

    /// The authored VS 42 dynamically reformats its fetch descriptor. Use
    /// the already audited native vertex fetch/row lowerer, not that V#.
    /// `identity` is the mounted SF_TexTG pass: its VS 0-42 is the stage whose
    /// verified code `vertex` was lowered from, its PS 1-87 is lowered here, and
    /// the cache admits only draws claiming that exact pass (not SF_BatchTexTG's 0-92/1-87).
    pub(crate) fn scaleform_textured(
        readiness: &crate::startup_effect_readiness::EffectReadiness,
        identity: crate::startup_menu_sv_routes::PassIdentity,
        vertex: Vec<u32>,
    ) -> Result<Self> {
        use crate::startup_effect_readiness::{PassStages, StageId};
        ensure!(identity.stage_keys() == [(0, 42), (1, 87)], "{identity} is not the audited SF_TexTG pair");
        let pass = &identity.pass(readiness)?.stages;
        let PassStages::Graphics { vertex: StageId { family: 0, ordinal: 42 },
            fragment: Some(id @ StageId { family: 1, ordinal: 87 }), .. } = pass else {
            bail!("not the audited SF_TexTG pair");
        };
        let lowered = super::lower_pass_stage(readiness, pass, *id)?;
        ensure!((lowered.key.family, lowered.key.ordinal) == (1, 87), "SF_TexTG pixel lowered as {}", lowered.key);
        let inputs: Vec<_> = lowered.inputs.iter().filter(|i| i.builtin.is_none()).collect();
        ensure!(inputs.len() == 1 && inputs[0].location == 0 && inputs[0].components == 4 && !inputs[0].flat,
            "SF_TexTG pixel interface does not accept the audited UV varying");
        let user_end = readiness.stage(*id).and_then(|s| s.program.as_ref())
            .context("no SF_TexTG fragment program")?.reflection.user_data_dwords.end;
        Ok(Self {
            stages: vec![LoweredStage { flags: vk::ShaderStageFlags::FRAGMENT, lowered: Arc::new(lowered), vertex_tables: vec![], user_end }],
            enabled: Default::default(), sampler_anisotropy_limit: None, ui_vertex: Some(vertex),
            pipelines: crate::startup_menu_sv_routes::StageBoundPipelines::new(identity),
        })
    }

    pub(crate) fn retire_pipelines(&mut self) -> bool {
        self.pipelines.retire()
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
        requested: &crate::startup_menu_sv_routes::PassIdentity,
    ) -> Result<crate::startup_reader_draws::NativePipeline> {
        let user = unsafe { request_user_data(request)? };
        let plan = bind_request(request, &self.stages, &user)?;
        self.finish_pipeline(device, requested, key, fixed, viewport, scissor, extra_vertex, plan, |_, _| None)
    }

    /// Finish an already typed plan. Values must come from the matching
    /// engine producer; an unset value is refused before creating a pipeline.
    pub(crate) fn finish_pipeline(
        &mut self,
        device: &Device,
        requested: &crate::startup_menu_sv_routes::PassIdentity,
        key: &K,
        fixed: &FixedGraphics<'_>,
        viewport: vk::Viewport,
        scissor: vk::Rect2D,
        extra_vertex: Vec<(u32, crate::startup_reader_draws::BufferSlice)>,
        plan: BindPlan,
        values: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
    ) -> Result<crate::startup_reader_draws::NativePipeline> {
        // r56-a6: refuse a draw whose claimed pass is not the one these modules were lowered for.
        crate::startup_menu_sv_routes::admit(self.pipelines.identity(), requested)?;
        ensure!(plan.owner_claims.is_empty(), "sv-shader binder: unserved {:?}", plan.owner_claims);
        plan.require_inline_bound()?;
        plan.require_automatic_images()?;
        let push = plan.push(&values)?;
        let (enabled, anisotropy, bank) = if plan.bindings.iter().any(|b| b.source == Source::GlobalSamplers) {
            let image = plan.title_image.context("global sampler bank requires a bound title pass")?;
            let (enabled, caps) = sampler_device(device)?;
            for stage in &self.stages {
                super::check_enabled_features(&stage.lowered, enabled)?;
            }
            let bank = draw_sampler_bank(&plan, &values,
                |id, spec| state::sampler_for_published_slot(device, &caps, image, id, spec),
                || state::sampler_bank(device, &caps, image))?;
            (enabled, caps.anisotropy, Some(bank))
        } else {
            (self.enabled, self.sampler_anisotropy_limit, None)
        };
        let sig = signature(&plan);
        let pipeline = match self.pipelines.get(requested, key)? {
            Some((p, known)) => {
                ensure!(*known == sig, "sv-shader route: pass layout changed for a cached pipeline key ({known:?} -> {sig:?})");
                p.clone()
            }
            None => {
                let built = Arc::new(unsafe { build_graphics_with_limit(device, &plan, &self.stages, fixed, enabled, anisotropy, self.ui_vertex.as_deref())? });
                eprintln!(
                    "[sv-binder] pipeline created for {}{}: bindings {:?}",
                    if self.ui_vertex.is_some() { "hand VS 0-42 + " } else { "" },
                    self.stages.iter().map(|s| s.lowered.key.to_string()).collect::<Vec<_>>().join("+"),
                    plan.bindings.iter().map(|b| (b.binding, b.ty, b.slot)).collect::<Vec<_>>()
                );
                self.pipelines.insert(requested, key.clone(), (built.clone(), sig))?;
                built
            }
        };
        Ok(crate::startup_reader_draws::NativePipeline {
            pipeline: pipeline.pipeline,
            layout: pipeline.layouts.pipeline_layout,
            set_layouts: pipeline.set_layouts(),
            immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
            extra_descriptors: pipeline.sampler_writes(&plan, bank)?,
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

    #[test]
    fn static_sampler_comparison_follows_dref_use_in_layout_and_signature() -> Result<()> {
        // PS5996 uses 0x3092 for image_sample_c_lz. Zero function bits still select NEVER for Dref.
        for (first, op) in [(0x3092, vk::CompareOp::LESS_OR_EQUAL), (0x0092, vk::CompareOp::NEVER)] {
            let words = [first, 0x00ff_f000, 0x0a50_0000, 0];
            let plan_for = |detail| {
                let mut stage = sampler_bank_stage();
                let kind = DescKind::Sampler { static_words: Some(words) };
                stage.descriptors = vec![Descriptor { detail, ..desc(0, kind, 0, vec![], 0) }];
                plan(&PassUserData::default(), &[], &[StageProgram {
                    flags: vk::ShaderStageFlags::FRAGMENT,
                    lowered: &stage,
                    vertex_tables: vec![],
                    user_end: 0,
                }])
            };
            let plain = plan_for(BindingDetail::Single)?;
            let comparison = plan_for(BindingDetail::ComparisonSampler)?;
            assert_ne!(signature(&plain), signature(&comparison));
            let ordinary = plain.bindings[0].immutable_sampler().unwrap().info(None)?;
            let dref = comparison.bindings[0].immutable_sampler().unwrap().info(None)?;
            assert_eq!(ordinary.compare_enable, vk::FALSE);
            assert_eq!(ordinary.compare_op, vk::CompareOp::NEVER);
            assert_eq!(dref.compare_enable, vk::TRUE);
            assert_eq!(dref.compare_op, op);
            assert_eq!(dref.min_filter, ordinary.min_filter);
            assert_eq!(dref.mag_filter, ordinary.mag_filter);
            assert_eq!(dref.mipmap_mode, ordinary.mipmap_mode);
        }
        Ok(())
    }

    #[test]
    fn mesh_static_sampler_requires_enabled_fourfold_anisotropy() -> Result<()> {
        let words = [0x0000_0400, 0x00ff_f000, 0x0af0_0000, 0];
        for limit in [4.0, 16.0] {
            let p = validate_static_sampler(words, Some(limit))?;
            assert_eq!(p.anisotropy, Some(4.0));
            assert_eq!((p.mag_filter, p.min_filter, p.mipmap_mode), (1, 1, 1));
        }
        for limit in [None, Some(2.0), Some(f32::NAN), Some(f32::INFINITY), Some(f32::NEG_INFINITY)] {
            assert!(validate_static_sampler(words, limit).is_err(), "limit {limit:?}");
        }
        Ok(())
    }

    #[test]
    fn mesh_static_sampler_linear_filtering_needs_no_anisotropy() -> Result<()> {
        // Same ratio bits as the mesh descriptor, with ordinary linear min/mag filters.
        let words = [0x0000_0400, 0x00ff_f000, 0x0a50_0000, 0];
        let p = validate_static_sampler(words, None)?;
        assert_eq!(p.anisotropy, None);
        assert_eq!((p.mag_filter, p.min_filter, p.mipmap_mode), (1, 1, 1));
        assert_eq!(validate_static_sampler(words, Some(16.0))?, p);
        Ok(())
    }

    fn desc(binding: u32, kind: DescKind, user: u16, chain: Vec<(u32, bool)>, byte: u32) -> Descriptor {
        Descriptor { set: 0, binding, kind, source: ResourcePath { user_sgpr: user, chain, byte, dynamic: false }, writable: false, detail: BindingDetail::Single }
    }

    fn sampler_bank_stage() -> Lowered {
        let mut array = desc(17, DescKind::Sampler { static_words: None }, 0, vec![(0, true)], 0);
        array.source.dynamic = true;
        array.detail = BindingDetail::RuntimeSamplerArray { entry_bytes: 16 };
        let count = Descriptor { binding: 13, kind: DescKind::StorageBuffer,
            detail: BindingDetail::RuntimeSamplerCount { array_binding: 17 }, ..array.clone() };
        Lowered {
            stage: sv_shader::Stage::Pixel, key: sv_shader::StageKey { family: 1, ordinal: 87 },
            spirv: vec![0x0723_0203, 0x0001_0600, 0, 1, 0, (2 << 16) | 17, 5302, (2 << 16) | 17, 5307],
            workgroup: None, wave: sv_shader::WaveModel::Subgroup, required_subgroup_size: None,
            descriptors: vec![count, array], push: Default::default(), vertex_inputs: vec![],
            vertex_fetches: vec![], inputs: vec![], outputs: vec![], uses_lds_dwords: 0, fingerprint: 0,
            notes: vec![], single_sample_contract: false, requires_fragment_quad_control: false,
        }
    }

    #[test]
    fn tiled_lighting_preserves_vertex_values_and_pairs_local_image_counts() -> Result<()> {
        use sv_shader::{ImageDim, PushField, Stage, StageKey};
        use vk::ShaderStageFlags as Flags;
        let mut vs = sampler_bank_stage();
        vs.stage = Stage::Vertex;
        vs.key = StageKey { family: 0, ordinal: 6348 };
        vs.descriptors.clear();
        vs.push.dwords = 8;
        vs.push.fields.push(PushField { name: "user".into(), at: 0, dwords: 8 });
        let mut ps = sampler_bank_stage();
        ps.key = StageKey { family: 1, ordinal: 6175 };
        ps.descriptors.clear();
        for (local, count, dim) in [(5, 15, ImageDim::D2), (7, 17, ImageDim::Cube)] {
            let mut array = desc(local, DescKind::SampledImage {
                dim, arrayed: false, ms: false, comp: Comp::Float,
            }, 0, vec![(0x10, true)], 0);
            array.source.dynamic = true;
            array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
            ps.descriptors.push(Descriptor { binding: count, kind: DescKind::StorageBuffer,
                detail: BindingDetail::RuntimeSampledImageCount { array_binding: local }, ..array.clone() });
            ps.descriptors.push(array);
        }
        let programs = [
            StageProgram { flags: Flags::VERTEX, lowered: &vs, vertex_tables: vec![2, 4], user_end: 8 },
            StageProgram { flags: Flags::FRAGMENT, lowered: &ps, vertex_tables: vec![], user_end: 2 },
        ];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let generic = plan(&user, &[], &programs)?;
        let original = generic.clone();
        let slots = [(1, 0), (3, 2)];
        let bound = tiled_lighting_arrays(&generic, slots, 769)?;
        assert_eq!(generic, original);
        assert!(bound.owner_claims.is_empty());
        assert_eq!(bound.value_dwords, [(Flags::VERTEX, 6), (Flags::VERTEX, 7)]);
        assert_eq!(bound.bindings, generic.bindings);
        assert_eq!(bound.stages, generic.stages);
        assert!(bound.require_automatic_images().is_err());
        assert_eq!(signature(&bound).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 769, 1, 769]);
        let mut limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 1538, max_per_stage_descriptor_sampled_images: 1538,
            ..Default::default()
        };
        check_material_image_limits(&bound, &limits)?;
        limits.max_per_stage_descriptor_sampled_images -= 1;
        assert!(check_material_image_limits(&bound, &limits).is_err());
        assert!(tiled_lighting_arrays(&generic, slots, 1)?.require_automatic_images().is_err());
        assert!(tiled_lighting_arrays(&bound, slots, 1).is_err());
        for capacity in [0, 770] {
            assert!(tiled_lighting_arrays(&generic, slots, capacity).is_err());
        }
        for bad in [[(3, 2), (1, 0)], [(1, 2), (3, 0)], [(1, 0), (3, 0)], [(1, 0), (3, 4)]] {
            assert!(tiled_lighting_arrays(&generic, bad, 1).is_err());
        }
        let refuses = |edit: fn(&mut BindPlan)| {
            let mut bad = generic.clone();
            edit(&mut bad);
            assert!(tiled_lighting_arrays(&bad, slots, 1).is_err());
        };
        refuses(|p| p.bindings[0].detail = BindingDetail::RuntimeSampledImageCount { array_binding: 1 });
        refuses(|p| p.bindings[1].stages = Flags::VERTEX);
        refuses(|p| p.bindings[2].ty = vk::DescriptorType::UNIFORM_BUFFER);
        refuses(|p| p.stages[1].remap.push((5, 3)));
        refuses(|p| p.owner_claims[0].1.push('!'));
        refuses(|p| p.owner_claims.push((Flags::VERTEX, "unrelated".into())));
        Ok(())
    }

    #[test]
    fn water_bank_requires_paired_counts_and_exact_typed_strides() -> Result<()> {
        use sv_shader::{Comp, ImageDim, PushField, Stage, StageKey};
        use vk::ShaderStageFlags as Flags;
        let stage = |kind, family, ordinal, slots: &[u32]| {
            let mut l = sampler_bank_stage();
            l.stage = kind;
            l.key = StageKey { family, ordinal };
            let mut array = desc(5, DescKind::SampledImage {
                dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
            }, 0, vec![(0x10, true)], 0);
            array.source.dynamic = true;
            array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 };
            let count = Descriptor { binding: 15, kind: DescKind::StorageBuffer,
                detail: BindingDetail::RuntimeSampledImageCount { array_binding: 5 }, ..array.clone() };
            let sampler = desc(3, DescKind::Sampler { static_words: Some([0; 4]) }, 0, vec![], 0);
            l.descriptors = vec![count, array, sampler];
            l.push.dwords = 6 + slots.len() as u32;
            for (i, slot) in slots.iter().enumerate() {
                l.push.fields.push(PushField { name: format!("buffer_stride_{slot}"), at: 6 + i as u32, dwords: 1 });
            }
            l
        };
        let vs = stage(Stage::Vertex, 0, 6764, &[0, 1, 4, 6, 40]);
        let pixel = || stage(Stage::Pixel, 1, 6826, &[4, 6]);
        let fs = pixel();
        let user = PassUserData { global: Some(0), ..Default::default() };
        let strides = BTreeMap::from([
            ((1, 6), 8), ((1, 7), 84), ((1, 8), 16), ((1, 9), 32), ((1, 10), 496),
            ((16, 6), 84), ((16, 7), 32),
        ]);
        let build = |fragment: &Lowered, capacity, values: &BTreeMap<(u32, u32), u32>| -> Result<_> {
            let programs = [
                StageProgram { flags: Flags::VERTEX, lowered: &vs, vertex_tables: vec![], user_end: 2 },
                StageProgram { flags: Flags::FRAGMENT, lowered: fragment, vertex_tables: vec![], user_end: 2 },
            ];
            let generic = plan(&user, &[], &programs)?;
            let explicit = water_bank_plan(&generic, &programs, capacity, values)?;
            assert_eq!(generic.stages, explicit.stages);
            assert_eq!(generic.bindings, explicit.bindings);
            assert_eq!(generic.owner_claims.len(), 11);
            Ok(explicit)
        };
        let bound = build(&fs, 9, &strides)?;
        assert!(bound.owner_claims.is_empty());
        assert!(bound.require_complete().is_err());
        assert_eq!(signature(&bound).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 9, 1, 1, 9, 1]);
        assert_ne!(signature(&bound), signature(&build(&fs, 10, &strides)?));
        let push = bound.push(|flags, word| strides.get(&(flags.as_raw(), u32::from(word))).copied())?;
        assert_eq!(&push[1].2[24..28], &84u32.to_le_bytes());
        let mut limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 18, max_per_stage_descriptor_sampled_images: 9, ..Default::default()
        };
        check_material_image_limits(&bound, &limits)?;
        limits.max_descriptor_set_sampled_images = 17;
        assert!(check_material_image_limits(&bound, &limits).is_err());
        assert!(build(&fs, 0, &strides).is_err());
        assert!(build(&fs, 1, &strides).is_ok());
        let mut wrong = strides.clone();
        wrong.insert((16, 6), 0);
        assert!(build(&fs, 9, &wrong).is_err());
        wrong.remove(&(16, 6));
        wrong.insert((16, 8), 84);
        assert!(build(&fs, 9, &wrong).is_err());
        let mut bad = pixel();
        bad.descriptors[0].detail = BindingDetail::RuntimeSampledImageCount { array_binding: 6 };
        assert!(build(&bad, 9, &strides).is_err());
        let mut bad = pixel();
        bad.descriptors[1].source.chain[0].0 = 0x20;
        assert!(build(&bad, 9, &strides).is_err());
        let mut bad = pixel();
        bad.key.ordinal += 1;
        assert!(build(&bad, 9, &strides).is_err());

        // The orthographic VS uses one scalar and no bank. Its stride
        // follows the scalar, while the fragment stage owns the only array.
        let mut quad = stage(Stage::Vertex, 0, 6779, &[0]);
        quad.descriptors.clear();
        quad.push.dwords = 8;
        quad.push.fields[0].at = 7;
        quad.push.fields.insert(0, PushField { name: "user".into(), at: 0, dwords: 7 });
        let height = stage(Stage::Pixel, 1, 6836, &[0, 2, 5]);
        let programs = [
            StageProgram { flags: Flags::VERTEX, lowered: &quad, vertex_tables: vec![], user_end: 7 },
            StageProgram { flags: Flags::FRAGMENT, lowered: &height, vertex_tables: vec![], user_end: 6 },
        ];
        let direct = PassUserData { tables: [Some(2), Some(4), None, None],
            global: Some(0), value_range: Some((6, 1)), ..Default::default() };
        let generic = plan(&direct, &[], &programs)?;
        let strides = BTreeMap::from([((1, 7), 84), ((16, 6), 84), ((16, 7), 496), ((16, 8), 32)]);
        let grid = water_bank_plan(&generic, &programs, 9, &strides)?;
        assert_eq!(grid.water_array_count(), 1);
        let stride = |flags: Flags, word: u16| strides.get(&(flags.as_raw(), u32::from(word))).copied();
        assert!(grid.push(stride).is_err());
        let push = grid.push(|flags, word| if (flags, word) == (Flags::VERTEX, 6) {
            Some(27)
        } else { stride(flags, word) })?;
        assert_eq!(&push[0].2[24..28], &27u32.to_le_bytes());
        assert_eq!(&push[0].2[28..32], &84u32.to_le_bytes());

        // 062DA4E7 uses VS6765 with PS6827 and a nonzero first row.
        let mut scene = stage(Stage::Pixel, 1, 6827, &[2, 4]);
        scene.descriptors[0].binding = 11;
        scene.descriptors[0].detail = BindingDetail::RuntimeSampledImageCount { array_binding: 3 };
        scene.descriptors[1].binding = 3;
        scene.descriptors[2].binding = 5;
        let secondary = |vertex: &Lowered, pixel: &Lowered, values: &BTreeMap<(u32, u32), u32>| {
            let programs = [
                StageProgram { flags: Flags::VERTEX, lowered: vertex, vertex_tables: vec![], user_end: 7 },
                StageProgram { flags: Flags::FRAGMENT, lowered: pixel, vertex_tables: vec![], user_end: 6 },
            ];
            let generic = plan(&direct, &[], &programs)?;
            water_bank_plan(&generic, &programs, 9, values)
        };
        let mut values = BTreeMap::from([((1, 7), 84), ((16, 6), 496), ((16, 7), 32)]);
        assert!(secondary(&quad, &scene, &values).is_err());
        quad.key.ordinal = 6765;
        assert!(secondary(&quad, &height, &strides).is_err());
        let draw = secondary(&quad, &scene, &values)?;
        assert_eq!(draw.water_array_count(), 1);
        let push = draw.push(|flags, word| if (flags, word) == (Flags::VERTEX, 6) {
            Some(127)
        } else { values.get(&(flags.as_raw(), u32::from(word))).copied() })?;
        assert_eq!(&push[0].2[24..28], &127u32.to_le_bytes());
        assert_eq!(&push[0].2[28..32], &84u32.to_le_bytes());
        assert_eq!(&push[1].2[24..28], &496u32.to_le_bytes());
        assert_eq!(&push[1].2[28..32], &32u32.to_le_bytes());
        values.insert((16, 6), 0);
        assert!(secondary(&quad, &scene, &values).is_err());
        values.insert((16, 6), 496);
        scene.push.fields.swap(0, 1);
        scene.push.fields[0].at = 6;
        scene.push.fields[1].at = 7;
        assert!(secondary(&quad, &scene, &values).is_err());
        scene.push.fields[0].at = 7;
        scene.push.fields[1].at = 6;
        scene.descriptors[0].binding = 10;
        assert!(secondary(&quad, &scene, &values).is_err());
        Ok(())
    }

    #[test]
    fn material_image_bank_counts_all_five_views_only_after_owner_claim() -> Result<()> {
        let flags = vk::ShaderStageFlags::MESH_EXT;
        let mut stage = sampler_bank_stage();
        stage.stage = sv_shader::Stage::Mesh;
        let mut array = desc(8, DescKind::SampledImage {
            dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Float,
        }, 0, vec![(0x10, true)], 0);
        array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: sv_shader::ImageDim::D2 };
        array.source.dynamic = true;
        stage.descriptors = vec![array];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let mut plan = plan(&user, &[], &[StageProgram { flags, lowered: &stage, vertex_tables: vec![], user_end: 2 }])?;
        assert!(matches!(plan.bindings[0].source, Source::Owner(_)));
        assert_eq!(signature(&plan).0[0].2, 1);
        plan.owner_claims.clear();
        plan.bindings[0].source = Source::MaterialImageBank;
        assert_eq!(signature(&plan).0[0].2, 5);
        assert!(plan.require_complete().is_err());
        let mut limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 5, max_per_stage_descriptor_sampled_images: 5, ..Default::default()
        };
        check_material_image_limits(&plan, &limits)?;
        limits.max_descriptor_set_sampled_images = 4;
        assert!(check_material_image_limits(&plan, &limits).is_err());
        limits.max_descriptor_set_sampled_images = 5;
        limits.max_per_stage_descriptor_sampled_images = 4;
        assert!(check_material_image_limits(&plan, &limits).is_err());
        Ok(())
    }

    #[test]
    fn cascade_ripple_images_use_the_mesh_bank_count_and_flat_t32_views() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let mut mesh = sampler_bank_stage();
        mesh.stage = sv_shader::Stage::Mesh;
        let dim = ImageDim::D2;
        let mut array = desc(22, DescKind::SampledImage {
            dim, arrayed: false, ms: false, comp: Comp::Float,
        }, 0, vec![(0x10, true)], 0);
        array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
        array.source.dynamic = true;
        mesh.descriptors = vec![array];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let flags = vk::ShaderStageFlags::MESH_EXT;
        let mut plan = plan(&user, &[], &[StageProgram { flags, lowered: &mesh, vertex_tables: vec![], user_end: 2 }])?;
        assert!(matches!(plan.bindings[0].source, Source::Owner(_)));
        plan.owner_claims.clear();
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 4, max_per_stage_descriptor_sampled_images: 3, ..Default::default()
        };
        for count in [0, 1, 3, 4] {
            plan.bindings[0].source = Source::CascadeRippleImages(count);
            assert_eq!(signature(&plan).0[0].2, count);
            assert_eq!(check_material_image_limits(&plan, &limits).is_ok(), matches!(count, 1 | 3));
        }
        plan.bindings[0].source = Source::CascadeRippleImages(2);
        plan.bindings[0].stages = vk::ShaderStageFlags::FRAGMENT;
        assert!(check_material_image_limits(&plan, &limits).is_err());
        plan.bindings[0].stages = flags;
        plan.bindings[0].detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 16, dim };
        assert!(check_material_image_limits(&plan, &limits).is_err());
        plan.bindings[0].detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
        plan.bindings[0].kind = DescKind::SampledImage { dim, arrayed: true, ms: false, comp: Comp::Float };
        assert!(check_material_image_limits(&plan, &limits).is_err());
        Ok(())
    }

    #[test]
    fn model_image_bank_layout_separates_mesh_and_fragment_views() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let stage = |kind, binding, dim| {
            let mut stage = sampler_bank_stage();
            stage.stage = kind;
            let mut array = desc(binding, DescKind::SampledImage {
                dim, arrayed: false, ms: false, comp: Comp::Float,
            }, 0, vec![(0x10, true)], 0);
            array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
            array.source.dynamic = true;
            stage.descriptors = vec![array];
            stage
        };
        let mesh = stage(sv_shader::Stage::Mesh, 6, ImageDim::D1);
        let pixel = stage(sv_shader::Stage::Pixel, 4, ImageDim::D2);
        let user = PassUserData { global: Some(0), ..Default::default() };
        let mut plan = plan(&user, &[], &[
            StageProgram { flags: vk::ShaderStageFlags::MESH_EXT, lowered: &mesh, vertex_tables: vec![], user_end: 2 },
            StageProgram { flags: vk::ShaderStageFlags::FRAGMENT, lowered: &pixel, vertex_tables: vec![], user_end: 2 },
        ])?;
        assert_eq!(plan.owner_claims.len(), 2);
        plan.owner_claims.clear();
        for b in &mut plan.bindings {
            assert!(matches!(b.source, Source::Owner(_)));
            b.source = Source::ModelImageBank;
        }
        assert_eq!(signature(&plan).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 4]);
        assert!(plan.require_automatic_images().is_err());
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 5, max_per_stage_descriptor_sampled_images: 4, ..Default::default()
        };
        check_material_image_limits(&plan, &limits)?;
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 4, ..limits
        }).is_err());
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_sampled_images: 3, ..limits
        }).is_err());
        let rejects = |index: usize, change: fn(&mut PlannedBinding)| {
            let mut bad = plan.clone();
            change(&mut bad.bindings[index]);
            assert!(check_material_image_limits(&bad, &limits).is_err());
        };
        rejects(0, |b| b.stages |= vk::ShaderStageFlags::FRAGMENT);
        rejects(1, |b| b.stages = vk::ShaderStageFlags::MESH_EXT);
        rejects(0, |b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 });
        rejects(1, |b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 16, dim: ImageDim::D2 });
        rejects(0, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D1, arrayed: true, ms: false, comp: Comp::Float });
        rejects(1, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: true, comp: Comp::Float });
        rejects(1, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Uint });
        rejects(0, |b| b.ty = vk::DescriptorType::STORAGE_IMAGE);
        rejects(1, |b| b.immutable = Some([0; 4]));
        rejects(0, |b| b.slot = Some(SlotKey { stage: 0, table: Table::A, slot: 1, dword: 0 }));
        Ok(())
    }

    fn proxy_image_plan(flat: Source) -> Result<BindPlan> {
        use sv_shader::{Comp, ImageDim};
        let array = |binding, dim, arrayed| {
            let mut d = desc(binding, DescKind::SampledImage { dim, arrayed, ms: false, comp: Comp::Float },
                0, vec![(0x10, true)], 0);
            d.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
            d.source.dynamic = true;
            d
        };
        let mut mesh = sampler_bank_stage();
        mesh.stage = sv_shader::Stage::Mesh;
        mesh.descriptors = vec![array(6, ImageDim::D1, false)];
        let mut pixel = sampler_bank_stage();
        pixel.descriptors = vec![array(4, ImageDim::D2, false), array(5, ImageDim::D2, true)];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let mut plan = plan(&user, &[], &[
            StageProgram { flags: vk::ShaderStageFlags::MESH_EXT, lowered: &mesh, vertex_tables: vec![], user_end: 2 },
            StageProgram { flags: vk::ShaderStageFlags::FRAGMENT, lowered: &pixel, vertex_tables: vec![], user_end: 2 },
        ])?;
        assert_eq!(plan.owner_claims.len(), 3);
        plan.owner_claims.clear();
        plan.bindings[0].source = Source::ModelImageBank;
        plan.bindings[1].source = flat;
        plan.bindings[2].source = Source::ProxyImageBank;
        Ok(plan)
    }

    #[test]
    fn terrain_single_image_roles_validate_access_types_and_independent_limits() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let dim = ImageDim::D2;
        let comp = Comp::Uint;
        let mut indirection = desc(8, DescKind::SampledImage { dim, arrayed: false, ms: false, comp },
            0, vec![(0x10, true)], 0);
        indirection.source.dynamic = true;
        indirection.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
        let mut feedback = desc(12, DescKind::StorageImage { dim, arrayed: false, comp },
            0, vec![(0x10, true)], 0);
        feedback.source.dynamic = true;
        feedback.writable = true;
        feedback.detail = BindingDetail::RuntimeR32UintImageArray { entry_bytes: 32 };
        let build = |sample, store| {
            let mut stage = sampler_bank_stage();
            stage.descriptors = vec![sample, store];
            let user = PassUserData { global: Some(0), ..Default::default() };
            plan(&user, &[], &[StageProgram {
                flags: vk::ShaderStageFlags::FRAGMENT, lowered: &stage, vertex_tables: vec![], user_end: 2,
            }])
        };
        assert!(build(Descriptor { writable: true, ..indirection.clone() }, feedback.clone()).is_err());
        assert!(build(indirection.clone(), Descriptor { writable: false, ..feedback.clone() }).is_err());
        let mut images = build(indirection, feedback)?;
        assert_eq!(images.owner_claims.len(), 2);
        images.owner_claims.clear();
        images.bindings[0].source = Source::TerrainIndirection;
        images.bindings[1].source = Source::TerrainFeedback;
        assert!(images.require_automatic_images().is_err());
        assert_eq!(signature(&images).0.iter().map(|b| (b.1, b.2)).collect::<Vec<_>>(), [
            (vk::DescriptorType::SAMPLED_IMAGE, 1), (vk::DescriptorType::STORAGE_IMAGE, 1),
        ]);
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 1, max_per_stage_descriptor_sampled_images: 1,
            max_descriptor_set_storage_images: 1, max_per_stage_descriptor_storage_images: 1,
            ..Default::default()
        };
        check_material_image_limits(&images, &limits)?;
        for short in [
            vk::PhysicalDeviceLimits { max_descriptor_set_storage_images: 0, ..limits },
            vk::PhysicalDeviceLimits { max_per_stage_descriptor_storage_images: 0, ..limits },
            vk::PhysicalDeviceLimits { max_descriptor_set_sampled_images: 0, ..limits },
            vk::PhysicalDeviceLimits { max_per_stage_descriptor_sampled_images: 0, ..limits },
        ] {
            assert!(check_material_image_limits(&images, &short).is_err());
        }
        for i in [0, 1] {
            let rejects = |change: fn(&mut PlannedBinding)| {
                let mut bad = images.clone();
                change(&mut bad.bindings[i]);
                assert!(check_material_image_limits(&bad, &limits).is_err());
            };
            rejects(|b| b.stages = vk::ShaderStageFlags::MESH_EXT);
            rejects(|b| b.ty = vk::DescriptorType::STORAGE_BUFFER);
            rejects(|b| b.detail = BindingDetail::Single);
            rejects(|b| b.kind = DescKind::SampledImage {
                dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
            });
        }
        let mut extra = images.bindings[1].clone();
        extra.binding += 1;
        images.bindings.push(extra);
        assert!(check_material_image_limits(&images, &limits).is_err());
        Ok(())
    }

    #[test]
    fn shadow_mesh_images_require_six_flat_d2_views_and_mesh_limits() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let dim = ImageDim::D2;
        let mut array = desc(9, DescKind::SampledImage { dim, arrayed: false, ms: false, comp: Comp::Float },
            0, vec![(0x10, true)], 0);
        array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
        array.source.dynamic = true;
        let mut mesh = sampler_bank_stage();
        mesh.stage = sv_shader::Stage::Mesh;
        mesh.descriptors = vec![array];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let mut plan = plan(&user, &[], &[
            StageProgram { flags: vk::ShaderStageFlags::MESH_EXT, lowered: &mesh, vertex_tables: vec![], user_end: 2 },
        ])?;
        assert_eq!(plan.owner_claims.len(), 1);
        plan.owner_claims.clear();
        plan.bindings[0].source = Source::ShadowMeshImages;
        assert!(plan.require_automatic_images().is_err());
        assert_eq!(signature(&plan).0[0].2, 6);
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 6,
            max_per_stage_descriptor_sampled_images: 6,
            ..Default::default()
        };
        check_material_image_limits(&plan, &limits)?;
        for short in [
            vk::PhysicalDeviceLimits { max_descriptor_set_sampled_images: 5, ..limits },
            vk::PhysicalDeviceLimits { max_per_stage_descriptor_sampled_images: 5, ..limits },
        ] {
            assert!(check_material_image_limits(&plan, &short).is_err());
        }
        let rejects = |change: fn(&mut PlannedBinding)| {
            let mut bad = plan.clone();
            change(&mut bad.bindings[0]);
            assert!(check_material_image_limits(&bad, &limits).is_err());
        };
        rejects(|b| b.stages = vk::ShaderStageFlags::FRAGMENT);
        rejects(|b| b.stages |= vk::ShaderStageFlags::FRAGMENT);
        rejects(|b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D1 });
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, ms: false, comp: Comp::Float });
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::Cube, arrayed: false, ms: false, comp: Comp::Float });
        rejects(|b| b.source = Source::FourLayerImageBank { count: 6, arrayed: false });
        Ok(())
    }

    #[test]
    fn four_layer_image_banks_tessellated_mesh_requires_seed_and_flat_d2() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let bank = |count, arrayed| Source::FourLayerImageBank { count, arrayed };
        let mut plan = proxy_image_plan(bank(17, false))?;
        plan.bindings[2].source = bank(1, true);
        plan.bindings[0].source = bank(17, false);
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 35,
            max_per_stage_descriptor_sampled_images: 18,
            ..Default::default()
        };
        assert!(check_material_image_limits(&plan, &limits).is_err()); // D1
        let dim = ImageDim::D2;
        plan.bindings[0].detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim };
        plan.bindings[0].kind = DescKind::SampledImage { dim, arrayed: false, ms: false, comp: Comp::Float };
        check_material_image_limits(&plan, &limits)?;
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 34, ..limits
        }).is_err());
        plan.bindings[0].source = bank(19, false);
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 37, ..limits
        }).is_err());
        plan.bindings[0].source = bank(16, false);
        assert!(check_material_image_limits(&plan, &limits).is_err());
        plan.bindings[0].source = bank(17, true);
        plan.bindings[0].kind = DescKind::SampledImage { dim, arrayed: true, ms: false, comp: Comp::Float };
        assert!(check_material_image_limits(&plan, &limits).is_err());
        Ok(())
    }

    #[test]
    fn four_layer_image_banks_count_terrain_views_and_validate_both_dimensions() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let bank = |count, arrayed| Source::FourLayerImageBank { count, arrayed };
        let mut plan = proxy_image_plan(bank(16, false))?;
        // Retain the unrelated mesh view to distinguish set and stage budgets.
        for (flat, layers) in [(16, 1), (17, 3), (24, 2)] {
            plan.bindings[1].source = bank(flat, false);
            plan.bindings[2].source = bank(layers, true);
            assert!(plan.require_automatic_images().is_err());
            assert_eq!(signature(&plan).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, flat, layers]);
            let limits = vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: flat + layers + 1,
                max_per_stage_descriptor_sampled_images: flat + layers,
                ..Default::default()
            };
            check_material_image_limits(&plan, &limits)?;
            assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: flat + layers, ..limits
            }).is_err());
            assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
                max_per_stage_descriptor_sampled_images: flat + layers - 1, ..limits
            }).is_err());
        }
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: u32::MAX,
            max_per_stage_descriptor_sampled_images: u32::MAX,
            ..Default::default()
        };
        for (i, arrayed, short) in [(1, false, 15), (2, true, 0)] {
            let mut bad = plan.clone();
            bad.bindings[i].source = bank(short, arrayed);
            assert!(check_material_image_limits(&bad, &limits).is_err());
            bad.bindings[i].source = bank(16, !arrayed);
            assert!(check_material_image_limits(&bad, &limits).is_err());
            bad.bindings[i].source = bank(u32::MAX, arrayed);
            assert!(check_material_image_limits(&bad, &limits).unwrap_err().to_string().contains("overflow"));
            bad.bindings[i].source = bank(16, arrayed);
            bad.bindings[i].stages = vk::ShaderStageFlags::MESH_EXT;
            assert!(check_material_image_limits(&bad, &limits).is_err());
            bad.bindings[i].stages = vk::ShaderStageFlags::FRAGMENT;
            bad.bindings[i].kind = DescKind::SampledImage { dim: ImageDim::Cube, arrayed, ms: false, comp: Comp::Float };
            assert!(check_material_image_limits(&bad, &limits).is_err());
            bad.bindings[i].kind = plan.bindings[i].kind.clone();
            bad.bindings[i].detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D1 };
            assert!(check_material_image_limits(&bad, &limits).is_err());
        }
        Ok(())
    }

    #[test]
    fn proxy_image_bank_layout_grass_counts_material_and_ripple_views_together() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let mut stage = sampler_bank_stage();
        let mut array = desc(4, DescKind::SampledImage {
            dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float,
        }, 0, vec![(0x10, true)], 0);
        array.source.dynamic = true;
        array.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 };
        stage.descriptors = vec![array];
        let user = PassUserData { global: Some(0), ..Default::default() };
        let mut grass = plan(&user, &[], &[StageProgram {
            flags: vk::ShaderStageFlags::FRAGMENT, lowered: &stage, vertex_tables: vec![], user_end: 2,
        }])?;
        grass.owner_claims.clear();
        for count in [4, 5, 6, 7, 13] {
            grass.bindings[0].source = Source::GrassImageBank(count);
            assert!(grass.require_automatic_images().is_err());
            assert_eq!(signature(&grass).0[0].2, count);
            let limits = vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: count, max_per_stage_descriptor_sampled_images: count,
                ..Default::default()
            };
            check_material_image_limits(&grass, &limits)?;
            assert!(check_material_image_limits(&grass, &vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: count - 1, ..limits
            }).is_err());
            assert!(check_material_image_limits(&grass, &vk::PhysicalDeviceLimits {
                max_per_stage_descriptor_sampled_images: count - 1, ..limits
            }).is_err());
        }
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: u32::MAX, max_per_stage_descriptor_sampled_images: u32::MAX,
            ..Default::default()
        };
        for count in 0..4 {
            grass.bindings[0].source = Source::GrassImageBank(count);
            assert!(check_material_image_limits(&grass, &limits).is_err());
        }
        grass.bindings[0].source = Source::GrassImageBank(6);
        let rejects = |change: fn(&mut PlannedBinding)| {
            let mut bad = grass.clone();
            change(&mut bad.bindings[0]);
            assert!(check_material_image_limits(&bad, &limits).is_err());
        };
        rejects(|b| b.stages = vk::ShaderStageFlags::MESH_EXT);
        rejects(|b| b.stages |= vk::ShaderStageFlags::MESH_EXT);
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, ms: false, comp: Comp::Float });
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D1, arrayed: false, ms: false, comp: Comp::Float });
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Uint });
        rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: true, comp: Comp::Float });
        rejects(|b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 16, dim: ImageDim::D2 });
        rejects(|b| b.detail = BindingDetail::Single);
        rejects(|b| b.immutable = Some([0; 4]));
        rejects(|b| b.ty = vk::DescriptorType::STORAGE_IMAGE);
        rejects(|b| b.slot = Some(SlotKey { stage: 0, table: Table::B, slot: 1, dword: 0 }));
        // Even a maximal device limit cannot accept a wrapped set total.
        let overflow = proxy_image_plan(Source::GrassImageBank(u32::MAX))?;
        assert!(check_material_image_limits(&overflow, &limits).unwrap_err().to_string().contains("overflow"));
        Ok(())
    }

    #[test]
    fn model_image_bank_layout_distinguishes_cube_and_flat_counts() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 16, max_per_stage_descriptor_sampled_images: 15,
            ..Default::default()
        };
        let mut plan = proxy_image_plan(Source::ProxyFlatImageBank(12))?;
        let mut cube = plan.bindings[1].clone();
        cube.binding = plan.bindings.iter().map(|b| b.binding).max().unwrap() + 1;
        cube.kind = DescKind::SampledImage { dim: ImageDim::Cube, arrayed: false, ms: false, comp: Comp::Float };
        cube.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::Cube };
        cube.source = Source::ModelCubeImageBank(2);
        plan.bindings.push(cube);
        check_material_image_limits(&plan, &limits)?;
        let original = signature(&plan);
        assert_eq!(original.0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 12, 1, 2]);
        plan.bindings[3].source = Source::ModelCubeImageBank(3);
        assert!(check_material_image_limits(&plan, &limits).is_err());
        plan.bindings[1].source = Source::ProxyFlatImageBank(11);
        check_material_image_limits(&plan, &limits)?;
        let mixed = signature(&plan);
        assert_eq!(mixed.0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 11, 1, 3]);
        assert_ne!(original, mixed);
        for count in [0, 1, 4, u32::MAX] {
            plan.bindings[3].source = Source::ModelCubeImageBank(count);
            assert!(check_material_image_limits(&plan, &limits).is_err());
        }
        plan.bindings[3].source = Source::ModelCubeImageBank(3);
        plan.bindings[3].stages = vk::ShaderStageFlags::MESH_EXT;
        assert!(check_material_image_limits(&plan, &limits).is_err());
        Ok(())
    }

    #[test]
    fn proxy_image_bank_layout_counts_supported_flat_views_and_one_layered_view() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        for count in [5, 6, 7, 10, 11, 12] {
            let plan = proxy_image_plan(Source::ProxyFlatImageBank(count))?;
            assert!(plan.require_automatic_images().is_err());
            assert_eq!(signature(&plan).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, count, 1]);
            let limits = vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: count + 2,
                max_per_stage_descriptor_sampled_images: count + 1,
                ..Default::default()
            };
            check_material_image_limits(&plan, &limits)?;
            assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
                max_descriptor_set_sampled_images: count + 1, ..limits
            }).is_err());
            assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
                max_per_stage_descriptor_sampled_images: count, ..limits
            }).is_err());
            let rejects = |change: fn(&mut PlannedBinding)| {
                let mut bad = plan.clone();
                change(&mut bad.bindings[1]);
                assert!(check_material_image_limits(&bad, &limits).is_err());
            };
            rejects(|b| b.stages = vk::ShaderStageFlags::MESH_EXT);
            rejects(|b| b.stages |= vk::ShaderStageFlags::MESH_EXT);
            rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, ms: false, comp: Comp::Float });
            rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D1, arrayed: false, ms: false, comp: Comp::Float });
            rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Uint });
            rejects(|b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: true, comp: Comp::Float });
            rejects(|b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 16, dim: ImageDim::D2 });
            rejects(|b| b.detail = BindingDetail::Single);
            rejects(|b| b.ty = vk::DescriptorType::STORAGE_IMAGE);
            rejects(|b| b.immutable = Some([0; 4]));
            rejects(|b| b.slot = Some(SlotKey { stage: 0, table: Table::B, slot: 1, dword: 0 }));
        }
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 64, max_per_stage_descriptor_sampled_images: 64,
            ..Default::default()
        };
        for count in [0, 1, 2, 3, 4, 8, 9, u32::MAX] {
            let plan = proxy_image_plan(Source::ProxyFlatImageBank(count))?;
            assert!(check_material_image_limits(&plan, &limits).is_err());
        }
        Ok(())
    }

    #[test]
    fn proxy_image_bank_layout_separates_word_three_from_four_regular_fragment_views() -> Result<()> {
        use sv_shader::{Comp, ImageDim};
        let plan = proxy_image_plan(Source::ModelImageBank)?;
        assert!(plan.require_automatic_images().is_err());
        assert_eq!(signature(&plan).0.iter().map(|b| b.2).collect::<Vec<_>>(), [1, 4, 1]);
        let limits = vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 6, max_per_stage_descriptor_sampled_images: 5, ..Default::default()
        };
        check_material_image_limits(&plan, &limits)?;
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_descriptor_set_sampled_images: 5, ..limits
        }).is_err());
        assert!(check_material_image_limits(&plan, &vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_sampled_images: 4, ..limits
        }).is_err());
        let rejects = |index: usize, change: fn(&mut PlannedBinding)| {
            let mut bad = plan.clone();
            change(&mut bad.bindings[index]);
            assert!(check_material_image_limits(&bad, &limits).is_err());
        };
        rejects(1, |b| b.stages = vk::ShaderStageFlags::MESH_EXT);
        rejects(2, |b| b.stages |= vk::ShaderStageFlags::MESH_EXT);
        rejects(2, |b| b.stages = vk::ShaderStageFlags::MESH_EXT);
        rejects(2, |b| b.detail = BindingDetail::RuntimeSampledImageArray { entry_bytes: 16, dim: ImageDim::D2 });
        rejects(1, |b| b.detail = BindingDetail::Single);
        rejects(1, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D1, arrayed: false, ms: false, comp: Comp::Float });
        rejects(2, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, ms: true, comp: Comp::Float });
        rejects(2, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: true, ms: false, comp: Comp::Uint });
        rejects(1, |b| b.slot = Some(SlotKey { stage: 0, table: Table::B, slot: 1, dword: 0 }));
        rejects(1, |b| b.ty = vk::DescriptorType::STORAGE_IMAGE);
        rejects(2, |b| b.immutable = Some([0; 4]));
        rejects(1, |b| b.source = Source::ProxyImageBank);
        rejects(2, |b| b.kind = DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float });
        rejects(2, |b| b.source = Source::ModelImageBank);
        let mut swapped = plan.clone();
        let regular = swapped.bindings[1].kind.clone();
        swapped.bindings[1].kind = swapped.bindings[2].kind.clone();
        swapped.bindings[2].kind = regular;
        swapped.bindings[1].source = Source::ProxyImageBank;
        swapped.bindings[2].source = Source::ModelImageBank;
        check_material_image_limits(&swapped, &limits)?;
        assert_ne!(signature(&swapped), signature(&plan));
        Ok(())
    }

    #[test]
    fn sampler_bank_plan_claims_only_paired_global_bank_descriptors() -> Result<()> {
        let user = PassUserData { global: Some(0), ..Default::default() };
        let plan_for = |lowered: &Lowered| plan(&user, &[], &[StageProgram {
            flags: vk::ShaderStageFlags::FRAGMENT, lowered, vertex_tables: vec![], user_end: 2,
        }]);
        let mut stage = sampler_bank_stage();
        let admitted = plan_for(&stage)?;
        admitted.require_complete()?;
        assert_eq!(admitted.stages[0].remap, [(13, 0), (17, 1)]);
        assert_eq!(admitted.bindings[0].detail, BindingDetail::RuntimeSamplerCount { array_binding: 1 });
        for descriptor in &mut stage.descriptors {
            descriptor.source.chain = vec![(0x10, true)];
        }
        assert!(plan_for(&stage).and_then(|p| p.require_complete()).is_err());
        let mut stage = sampler_bank_stage();
        stage.descriptors[0].detail = BindingDetail::RuntimeSamplerCount { array_binding: 99 };
        assert!(plan_for(&stage).and_then(|p| p.require_complete()).is_err());
        let mut stage = sampler_bank_stage();
        stage.descriptors.pop();
        assert!(plan_for(&stage).and_then(|p| p.require_complete()).is_err());
        Ok(())
    }

    #[test]
    fn tiled_lighting_preserves_stage_local_strides_and_orders_vertex_scalars() -> Result<()> {
        use crate::startup_reader_chokes::NativeBinding;
        use ash::vk::Handle;
        use sv_shader::PushField;
        use vk::ShaderStageFlags as Flags;
        let user = PassUserData {
            tables: [Some(0), Some(2), Some(4), None],
            value_range: Some((6, 2)),
            ..Default::default()
        };
        let slots = [SlotKey { stage: 0, table: Table::A, slot: 143, dword: 10 }];
        let mut vs = sampler_bank_stage();
        vs.stage = sv_shader::Stage::Vertex;
        vs.descriptors = vec![desc(3, DescKind::StorageBuffer, 0, vec![], 0x50)];
        vs.push.dwords = 9;
        vs.push.fields = vec![
            PushField { name: "user".into(), at: 0, dwords: 8 },
            PushField { name: "buffer_stride_3".into(), at: 8, dwords: 1 },
        ];
        let mut ps = sampler_bank_stage();
        ps.descriptors = vec![desc(0, DescKind::StorageBuffer, 0, vec![], 0x50)];
        ps.push.dwords = 7;
        ps.push.fields = vec![
            PushField { name: "user".into(), at: 0, dwords: 6 },
            PushField { name: "buffer_stride_0".into(), at: 6, dwords: 1 },
        ];
        let mut plan = range81_plan(&user, &slots, &[
            StageProgram { flags: Flags::VERTEX, lowered: &vs, vertex_tables: vec![], user_end: 8 },
            StageProgram { flags: Flags::FRAGMENT, lowered: &ps, vertex_tables: vec![], user_end: 6 },
        ])?;
        let native = BTreeMap::from([(0, NativeBinding::Buffer {
            owner: "tiled test", buffer: vk::Buffer::from_raw(1), offset: 0, range: 2048,
            shader_offset: 0, element_stride: Some(32), format: None, lease: Arc::new(()),
        })]);
        plan.value_dwords.reverse();
        assert!(range81_push(&plan, &native).is_err());
        for scalar in [[0, 1], [119, 2]] {
            let pushes = tiled_lighting_push(&plan, &native, scalar)?;
            assert_eq!(&pushes[0].2[24..28], &scalar[0].to_le_bytes());
            assert_eq!(&pushes[0].2[28..32], &scalar[1].to_le_bytes());
            assert_eq!(&pushes[0].2[32..36], &32u32.to_le_bytes());
            assert_eq!(pushes[1].1, 36);
            assert_eq!(&pushes[1].2[24..28], &32u32.to_le_bytes());
        }
        for invalid in [[120, 1], [1, 0], [1, 3]] {
            assert!(tiled_lighting_push(&plan, &native, invalid).is_err());
        }
        assert!(tiled_lighting_push(&plan, &BTreeMap::new(), [0, 1]).is_err());
        let v6 = (Flags::VERTEX, 6);
        let v7 = (Flags::VERTEX, 7);
        let f6 = (Flags::FRAGMENT, 6);
        for wrong in [vec![v6], vec![v6, v6], vec![f6, v7], vec![v6, v7, f6]] {
            let mut other = plan.clone();
            other.value_dwords = wrong;
            assert!(tiled_lighting_push(&other, &native, [0, 1]).is_err());
        }
        let mut hidden = plan.clone();
        hidden.stages[0].user[6] = Some("pointer");
        assert!(tiled_lighting_push(&hidden, &native, [0, 1]).is_err());
        plan.stages[0].strides[0].1 = 7;
        assert!(tiled_lighting_push(&plan, &native, [0, 1]).is_err());
        Ok(())
    }

    #[test]
    fn range81_infers_only_uniform_texel_strides_from_known_formats() -> Result<()> {
        use vk::DescriptorType as Ty;
        let texel = Ty::UNIFORM_TEXEL_BUFFER;
        let format = Some(vk::Format::R32_UINT);
        assert_eq!(range81_stride(texel, None, format)?, 4);
        assert_eq!(range81_stride(texel, Some(4), format)?, 4);
        assert!(range81_stride(texel, Some(8), format).is_err());
        assert!(range81_stride(texel, Some(4), None).is_err());
        assert!(range81_stride(texel, None, Some(vk::Format::UNDEFINED)).is_err());
        assert!(range81_stride(Ty::STORAGE_BUFFER, None, format).is_err());
        assert!(range81_stride(Ty::STORAGE_BUFFER, Some(0), None).is_err());
        assert_eq!(range81_stride(Ty::STORAGE_BUFFER, Some(60), None)?, 60);
        Ok(())
    }

    #[test]
    fn billboard_zero_stride_requires_its_relocated_null_storage_write() -> Result<()> {
        use ash::vk::Handle;
        use sv_shader::PushField;
        use vk::ShaderStageFlags as Flags;
        let user = PassUserData { tables: [Some(0), None, None, None], ..Default::default() };
        let slot = SlotKey { stage: 0, table: Table::A, slot: 733, dword: 10 };
        let mut vs = sampler_bank_stage();
        vs.stage = sv_shader::Stage::Vertex;
        vs.descriptors = vec![desc(4, DescKind::StorageBuffer, 0, vec![], 0x50)];
        vs.push.dwords = 10;
        vs.push.fields = vec![
            PushField { name: "user".into(), at: 0, dwords: 9 },
            PushField { name: "buffer_stride_4".into(), at: 9, dwords: 1 },
        ];
        let mut plan = plan_with_inline(&user, &[slot], &[StageProgram {
            flags: Flags::VERTEX, lowered: &vs, vertex_tables: vec![], user_end: 2,
        }])?;
        assert_eq!(plan.stages[0].remap, [(4, 0)]);
        let write = DescriptorWrite {
            set: 0, binding: 0, ty: vk::DescriptorType::STORAGE_BUFFER, sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(BufferSlice {
                buffer: vk::Buffer::null(), offset: 0, range: vk::WHOLE_SIZE, lease: Arc::new(()),
            }),
        };
        let zero = |_: Flags, at: u16| (at == 9).then_some(0u32);
        let writes = std::slice::from_ref(&write);
        assert!(plan.push(zero).is_err());
        assert!(plan.push_billboard(&[], zero).is_err());
        assert!(plan.push_billboard(writes, |_, _| None).is_err());
        let push = plan.push_billboard(writes, zero)?;
        assert_eq!(&push[0].2[36..40], &0u32.to_le_bytes());
        assert!(plan.push_billboard(&[write.clone(), write.clone()], zero).is_err());
        for wrong in [
            DescriptorWrite { binding: 4, ..write.clone() },
            DescriptorWrite { set: 1, ..write.clone() },
            DescriptorWrite { ty: vk::DescriptorType::UNIFORM_BUFFER, ..write.clone() },
        ] {
            assert!(plan.push_billboard(&[wrong], zero).is_err());
        }
        for (buffer, offset, range) in [(1, 0, vk::WHOLE_SIZE), (0, 4, vk::WHOLE_SIZE), (0, 0, 64)] {
            let mut wrong = write.clone();
            let DescriptorResource::Buffer(slice) = &mut wrong.resource else { unreachable!() };
            slice.buffer = vk::Buffer::from_raw(buffer);
            slice.offset = offset;
            slice.range = range;
            assert!(plan.push_billboard(&[wrong], zero).is_err());
        }
        plan.stages[0].remap.push((4, 0));
        assert!(plan.push_billboard(writes, zero).is_err());
        plan.stages[0].remap.clear();
        assert!(plan.push_billboard(writes, zero).is_err());
        plan.stages[0].remap.push((4, 0));
        plan.stages[0].flags = Flags::FRAGMENT;
        plan.bindings[0].stages = Flags::FRAGMENT;
        assert!(plan.push_billboard(writes, zero).is_err());
        Ok(())
    }

    #[test]
    fn range81_strides_follow_relocated_draw_buffers_and_stage_dwords() -> Result<()> {
        use crate::startup_reader_chokes::NativeBinding;
        use ash::vk::Handle;
        use sv_shader::PushField;
        use vk::ShaderStageFlags as Flags;
        let user = PassUserData { tables: [Some(0), None, None, None], ..Default::default() };
        let slots = [
            SlotKey { stage: 0, table: Table::A, slot: 143, dword: 10 },
            SlotKey { stage: 0, table: Table::A, slot: 144, dword: 12 },
        ];
        let mut vs = sampler_bank_stage();
        vs.stage = sv_shader::Stage::Vertex;
        vs.descriptors = vec![
            desc(3, DescKind::StorageBuffer, 0, vec![], 0x60),
            desc(0, DescKind::StorageBuffer, 0, vec![], 0x50),
        ];
        vs.push.dwords = 6;
        vs.push.fields = vec![
            PushField { name: "user".into(), at: 0, dwords: 4 },
            PushField { name: "buffer_stride_0".into(), at: 4, dwords: 1 },
            PushField { name: "buffer_stride_3".into(), at: 5, dwords: 1 },
        ];
        let mut ps = sampler_bank_stage();
        ps.descriptors = vec![desc(0, DescKind::StorageBuffer, 0, vec![], 0x60)];
        ps.push.dwords = 5;
        ps.push.fields = vs.push.fields[..2].to_vec();
        let build = |vertex: &Lowered, pixel: &Lowered| {
            range81_plan(&user, &slots, &[
                StageProgram { flags: Flags::VERTEX, lowered: vertex, vertex_tables: vec![], user_end: 2 },
                StageProgram { flags: Flags::FRAGMENT, lowered: pixel, vertex_tables: vec![], user_end: 2 },
            ])
        };
        let plan = build(&vs, &ps)?;
        plan.require_complete()?;
        let buffer = |element_stride| NativeBinding::Buffer {
            owner: "range81 test", buffer: vk::Buffer::from_raw(1), offset: 0, range: 2048,
            shader_offset: 0, element_stride, format: None, lease: Arc::new(()),
        };
        let mut inputs = BTreeMap::from([(0, buffer(Some(4))), (1, buffer(Some(64)))]);
        let pushes = range81_push(&plan, &inputs)?;
        assert_eq!(&pushes[0].2[16..20], &64u32.to_le_bytes());
        assert_eq!(&pushes[0].2[20..24], &4u32.to_le_bytes());
        assert_eq!(pushes[1].1, 24);
        assert_eq!(&pushes[1].2[16..20], &4u32.to_le_bytes());
        inputs.insert(1, buffer(Some(32)));
        assert_eq!(&range81_push(&plan, &inputs)?[0].2[16..20], &32u32.to_le_bytes());
        for invalid in [buffer(None), buffer(Some(0)), comp_image(vk::Format::R8_UNORM)] {
            inputs.insert(1, invalid);
            assert!(range81_push(&plan, &inputs).is_err());
        }
        inputs.remove(&1);
        assert!(range81_push(&plan, &inputs).is_err());
        ps.descriptors[0].writable = true;
        ps.push.fields.truncate(1);
        assert!(build(&vs, &ps).is_err(), "writable alias without its own stride");
        ps.descriptors[0].writable = false;
        vs.push.fields[2].at = 4;
        assert!(build(&vs, &ps).is_err(), "duplicate dword");
        vs.push.fields[2].at = 5;
        vs.push.fields[2].name = "buffer_stride_9".into();
        assert!(build(&vs, &ps).is_err(), "no local descriptor 9");
        vs.push.fields[2].name = "unrelated".into();
        let unserved = build(&vs, &ps)?;
        assert_eq!(unserved.owner_claims.len(), 1);
        assert!(unserved.require_complete().is_err());
        Ok(())
    }

    #[test]
    fn instance_records_allow_strides_only_for_read_only_storage_aliases() -> Result<()> {
        let user = PassUserData { tables: [Some(0), None, None, None], ..Default::default() };
        let key = SlotKey { stage: 0, table: Table::A, slot: 143, dword: 10 };
        let mut reader = sampler_bank_stage();
        reader.descriptors = vec![desc(8, DescKind::StorageBuffer, 0, vec![], 0x50)];
        let mut alias = sampler_bank_stage();
        alias.descriptors = vec![desc(3, DescKind::StorageBuffer, 0, vec![], 0x50)];
        let check = |alias: &Lowered, expected: bool| -> Result<()> {
            let programs = [
                StageProgram { flags: vk::ShaderStageFlags::MESH_EXT, lowered: &reader, vertex_tables: vec![], user_end: 2 },
                StageProgram { flags: vk::ShaderStageFlags::FRAGMENT, lowered: alias, vertex_tables: vec![], user_end: 2 },
            ];
            let mut joined = plan(&user, &[key], &programs)?;
            assert_eq!(read_only_exposure_buffer(&joined, &programs, key), expected);
            joined.stages[0].strides.push(("buffer_stride_8".into(), 12));
            assert!(!read_only_exposure_buffer(&joined, &programs, key));
            assert_eq!(read_only_frame_buffer(&joined, &programs, key), None);
            assert_eq!(read_only_storage_buffer(&joined, &programs, key), expected);
            assert!(!read_only_storage_buffer(&joined, &programs[..1], key));
            assert!(!read_only_storage_buffer(&joined, &programs, SlotKey { dword: 4, ..key }));
            let mut other = joined.bindings[0].clone();
            other.ty = vk::DescriptorType::UNIFORM_BUFFER;
            joined.bindings.push(other);
            assert!(!read_only_storage_buffer(&joined, &programs, key));
            Ok(())
        };
        check(&alias, true)?;
        alias.descriptors[0].writable = true;
        check(&alias, false)
    }

    #[test]
    fn rotating_root_lifetime_admits_only_reflected_read_only_table_a() -> Result<()> {
        let user = PassUserData {
            tables: [Some(0), None, None, None],
            ..Default::default()
        };
        let root = SlotKey {
            stage: 0,
            table: Table::A,
            slot: 0x248 >> 2,
            dword: 8,
        };
        let unused = SlotKey {
            slot: 0x250 >> 2,
            dword: 10,
            ..root
        };
        let mut reader = sampler_bank_stage();
        reader.descriptors = vec![desc(5, DescKind::StorageBuffer, 0, vec![], 0x40)];
        let mut writer = sampler_bank_stage();
        writer.descriptors = vec![Descriptor {
            writable: true,
            ..reader.descriptors[0].clone()
        }];
        let verdict =
            |stages: &[StageProgram<'_>]| -> Result<(Option<SlotTarget>, Option<SlotTarget>)> {
                let joined = plan(&user, &[root, unused], stages)?;
                Ok((
                    frame_root_target(&joined, stages, root),
                    frame_root_target(&joined, stages, unused),
                ))
            };
        let read = StageProgram {
            flags: vk::ShaderStageFlags::VERTEX,
            lowered: &reader,
            vertex_tables: vec![],
            user_end: 2,
        };
        let write = StageProgram {
            flags: vk::ShaderStageFlags::FRAGMENT,
            lowered: &writer,
            vertex_tables: vec![],
            user_end: 2,
        };
        assert_eq!(
            verdict(std::slice::from_ref(&read))?,
            (
                Some(SlotTarget::ReadOnlyFrameRoot {
                    binding: 0,
                    ty: vk::DescriptorType::STORAGE_BUFFER
                }),
                None
            )
        );
        assert_eq!(verdict(&[read, write])?, (None, None));
        Ok(())
    }

    fn uniform_spec(id: u32) -> state::SamplerSpec {
        let filter = if id % 2 == 0 { vk::Filter::NEAREST } else { vk::Filter::LINEAR };
        state::SamplerSpec {
            mag: filter, min: filter, mipmap: vk::SamplerMipmapMode::NEAREST,
            address: [vk::SamplerAddressMode::CLAMP_TO_EDGE; 3], lod_bias_sixteenths: 0, anisotropy: None,
            compare: None, border: state::Border::TransparentBlack, reduction: vk::SamplerReductionMode::WEIGHTED_AVERAGE,
        }
    }

    /// r58: SF_TexTG's draw-uniform sampler. The selected engine slot is a
    /// per-draw descriptor write, so a pipeline cached by a first draw (same
    /// signature) never carries its sampler into a later draw with another ID.
    #[test]
    fn draw_uniform_sampler_is_per_draw_and_never_stale() -> Result<()> {
        use ash::vk::Handle;
        use std::cell::Cell;
        const FRAGMENT: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
        let user = PassUserData { global: Some(0), ..Default::default() };
        let stage = sampler_bank_stage();
        let base = || plan(&user, &[], &[StageProgram { flags: FRAGMENT, lowered: &stage, vertex_tables: vec![], user_end: 2 }]);
        let draw = |id: u32| -> Result<BindPlan> {
            let mut p = base()?;
            p.value_dwords = vec![(FRAGMENT, 4)];
            p.set_draw_uniform_sampler(4, id, uniform_spec(id))?;
            Ok(p)
        };
        let pushed = |id: u32| move |stage: vk::ShaderStageFlags, dword: u16| (stage == FRAGMENT && dword == 4).then_some(id);
        let (first, second) = (vk::Sampler::from_raw(0xA0), vk::Sampler::from_raw(0xB0));
        let no_stock = || -> Result<Arc<[vk::Sampler]>> { bail!("a draw-uniform plan must not write the stock bank") };

        let (a, b) = (draw(3)?, draw(9)?);
        assert_eq!(signature(&a), signature(&b), "both draws reuse one cached pipeline; the sampler is not layout state");
        let bank_a = draw_sampler_bank(&a, &pushed(3), |id, spec| {
            assert_eq!((id, *spec), (3, uniform_spec(3)));
            Ok(first)
        }, no_stock)?;
        let bank_b = draw_sampler_bank(&b, &pushed(9), |id, spec| {
            assert_eq!((id, *spec), (9, uniform_spec(9)));
            Ok(second)
        }, no_stock)?;
        assert_eq!(bank_a.len(), state::SAMPLER_SLOTS as usize);
        assert!(bank_a.iter().all(|s| *s == first));
        assert!(bank_b.iter().all(|s| *s == second), "the later draw must not see the first draw's sampler");

        // A push that still carries the earlier index is refused before any slot is resolved.
        let resolved = Cell::new(false);
        assert!(draw_sampler_bank(&b, &pushed(3), |_, _| { resolved.set(true); Ok(first) }, no_stock).is_err());
        assert!(!resolved.get(), "a stale push index must not select a sampler");
        // A slot republished with another spec (or retired) refuses; it never falls back to the stock bank.
        assert!(draw_sampler_bank(&b, &pushed(9), |_, _| bail!("published sampler ID 9 does not match"), no_stock).is_err());
        assert!(draw_sampler_bank(&b, &pushed(9), |_, _| Ok(vk::Sampler::null()), no_stock).is_err());

        // Plans that are not exactly one fragment scalar index keep the complete stock bank.
        let stock = base()?;
        let full: Arc<[vk::Sampler]> = vec![second; state::SAMPLER_SLOTS as usize].into();
        let served = draw_sampler_bank(&stock, &pushed(9), |_, _| bail!("no uniform selection"), || Ok(full.clone()))?;
        assert!(Arc::ptr_eq(&served, &full));
        let mut unattested = base()?;
        assert!(unattested.set_draw_uniform_sampler(4, 9, uniform_spec(9)).is_err(), "no planned scalar dword 4");
        unattested.value_dwords = vec![(FRAGMENT, 4), (FRAGMENT, 5)];
        assert!(unattested.set_draw_uniform_sampler(4, 9, uniform_spec(9)).is_err(), "a second scalar may index the bank");
        let mut outside = base()?;
        outside.value_dwords = vec![(FRAGMENT, 4)];
        assert!(outside.set_draw_uniform_sampler(4, state::SAMPLER_SLOTS, uniform_spec(0)).is_err());
        Ok(())
    }

    /// r321 (G3): two user dwords carrying two bank ids (kinds 9/10, 08CF5660) each select
    /// their own sampler; other elements hold a valid sampler; never the stock bank.
    #[test]
    fn bank_samplers_fill_each_attested_id() -> Result<()> {
        use ash::vk::Handle;
        const FRAGMENT: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
        let user = PassUserData { global: Some(0), ..Default::default() };
        let stage = sampler_bank_stage();
        let mut p = plan(&user, &[], &[StageProgram { flags: FRAGMENT, lowered: &stage, vertex_tables: vec![], user_end: 2 }])?;
        p.value_dwords = vec![(FRAGMENT, 4), (FRAGMENT, 5)];
        assert!(p.clone().set_bank_samplers(vec![]).is_err(), "nothing indexes the bank");
        assert!(p.clone().set_bank_samplers(vec![(FRAGMENT, 6, 3, uniform_spec(3))]).is_err(), "not a planned scalar");
        p.set_bank_samplers(vec![(FRAGMENT, 4, 3, uniform_spec(3)), (FRAGMENT, 5, 8, uniform_spec(8))])?;
        let pushed = |stage: vk::ShaderStageFlags, dword: u16| match (stage, dword) {
            (FRAGMENT, 4) => Some(3),
            (FRAGMENT, 5) => Some(8),
            _ => None,
        };
        let (a, b) = (vk::Sampler::from_raw(0xA0), vk::Sampler::from_raw(0xB0));
        let bank = draw_sampler_bank(&p, &pushed, |id, _| Ok(if id == 3 { a } else { b }), || bail!("never the stock bank"))?;
        assert_eq!(bank.len(), state::SAMPLER_SLOTS as usize);
        assert_eq!((bank[3], bank[8], bank[0]), (a, b, a));
        let stale = |stage: vk::ShaderStageFlags, dword: u16| (stage == FRAGMENT && dword == 4).then_some(3);
        assert!(draw_sampler_bank(&p, &stale, |_, _| Ok(a), || bail!("never")).is_err(), "dword 5 must push its id");
        Ok(())
    }

    #[test]
    fn sampler_bank_lowered_module_refuses_unenabled_descriptor_indexing() {
        let error = super::super::check_enabled_features(&sampler_bank_stage(), Default::default())
            .expect_err("a module declaring runtime nonuniform samplers requires enabled features");
        assert!(error.to_string().contains("runtimeDescriptorArray"));
    }

    #[test]
    fn scalar_preload_selects_effect_row_and_writes_one_wrapping_dword() -> Result<()> {
        let user = PassUserData { value_range: decode_value_range(4, 3)?, ..Default::default() };
        let mut rows = [0u8; 32];
        rows[16..20].copy_from_slice(&0x10u32.to_le_bytes());
        assert_eq!(decode_graphics_preload(&user, 2, 1, &rows, 0x1_0000_0020)?, Some((6, 0xffff_fff0)));
        assert_eq!(decode_graphics_preload(&user, 0x82, 1, &[], 0)?, None);
        assert_eq!(decode_graphics_preload(&user, 0xff, 1, &[], 0)?, None);
        assert!(decode_graphics_preload(&user, 3, 1, &rows, 0).is_err());
        assert!(decode_graphics_preload(&user, 0, 2, &rows, 0).is_err());
        assert!(decode_value_range(15, 2).is_err());
        assert_eq!(decode_value_range(0xff, 0)?, None);
        Ok(())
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
    fn only_exact_static_buffer_paths_are_inline_bindings() {
        let inline = desc(0, DescKind::StorageBuffer, 8, vec![(INLINE_MARK, false)], 0);
        assert_eq!(classify(&inline), Ok(Source::InlineBuffer { dword: 8 }));
        let uniform = Descriptor { kind: DescKind::UniformBuffer, ..inline.clone() };
        assert_eq!(classify(&uniform), Ok(Source::InlineBuffer { dword: 8 }));
        let mut other = inline.clone();
        other.source.dynamic = true;
        assert!(matches!(classify(&other), Ok(Source::Owner(_))));
        other.source.dynamic = false;
        other.source.byte = 4;
        assert!(matches!(classify(&other), Ok(Source::Owner(_))));
        let image = desc(0, DescKind::SampledImage { dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Float }, 8, vec![(INLINE_MARK, false)], 0);
        assert!(classify(&image).is_err());
        assert_eq!(INLINE_MARK, sv_shader::reflect::INLINE_MARK);
    }

    #[test]
    fn inline_plan_needs_a_whole_linked_qword_and_never_uses_a_slot() -> Result<()> {
        let mut lowered = sampler_bank_stage();
        lowered.descriptors = vec![desc(17, DescKind::StorageBuffer, 8, vec![(INLINE_MARK, false)], 0)];
        let program = StageProgram { flags: vk::ShaderStageFlags::VERTEX, lowered: &lowered, vertex_tables: vec![], user_end: 16 };
        let plan_for = |user: &PassUserData| plan_with_inline(user, &[], std::slice::from_ref(&program));
        let user = PassUserData { inline: [Some((6, 2)), None], ..Default::default() };
        let mut joined = plan_for(&user)?;
        assert!(joined.owner_claims.is_empty());
        assert!(joined.slots.is_empty());
        assert_eq!(joined.bindings[0].source, Source::InlineBuffer { dword: 8 });
        assert_eq!(joined.stages[0].remap, [(17, 0)]);
        assert!(joined.require_complete().is_err());
        assert!(joined.require_inline_bound().is_err());
        let writes = joined.bind_inline_buffers(|b, dword| {
            assert_eq!((b.binding, dword), (0, 8));
            Ok(BufferSlice { buffer: vk::Buffer::null(), offset: 256, range: 32, lease: Arc::new(()) })
        })?;
        assert_eq!((writes[0].set, writes[0].binding, writes[0].ty), (0, 0, vk::DescriptorType::STORAGE_BUFFER));
        joined.require_inline_bound()?;
        assert!(joined.require_complete().is_err(), "generic callers cannot assume the provider's writes");
        let legacy = plan(&user, &[], std::slice::from_ref(&program))?;
        assert!(legacy.require_complete().is_err());
        assert!(legacy.owner_claims[0].1.contains("inline buffer qword in user dwords 8..9"));
        for missing in [None, Some((6, 1)), Some((7, 2))] {
            assert!(plan_for(&PassUserData { inline: [missing, None], ..Default::default() }).is_err());
        }
        let global = PassUserData { global: Some(8), ..user };
        assert!(plan_for(&global).is_err());
        Ok(())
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

    // ---------------------------------------------------------- AA3b component types

    fn comp_stage(comp: Comp) -> Lowered {
        let mut stage = sampler_bank_stage();
        stage.stage = sv_shader::Stage::Compute;
        let dim = sv_shader::ImageDim::D2;
        let mut storage = desc(7, DescKind::StorageImage { dim, arrayed: false, comp }, 2, vec![(0x10, false), (0x40, false)], 0);
        storage.writable = true;
        stage.descriptors = vec![
            desc(3, DescKind::SampledImage { dim, arrayed: false, ms: false, comp }, 2, vec![(0x10, false), (0x20, false)], 0),
            desc(5, DescKind::StorageBuffer, 2, vec![(0x10, false), (0x30, false)], 0),
            storage,
        ];
        stage
    }

    fn comp_program(stage: &Lowered) -> StageProgram<'_> {
        StageProgram { flags: vk::ShaderStageFlags::COMPUTE, lowered: stage, vertex_tables: vec![], user_end: 0 }
    }

    fn comp_image(format: vk::Format) -> crate::startup_reader_chokes::NativeBinding {
        use ash::vk::Handle;
        crate::startup_reader_chokes::NativeBinding::Image {
            owner: "test", role: crate::startup_reader_chokes::ImageRole::Sampled,
            image: vk::Image::from_raw(1), view: vk::ImageView::from_raw(2), format,
            extent: vk::Extent3D { width: 4, height: 4, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            dimensions: (1, 1), clear: None, lease: Arc::new(()),
        }
    }

    fn binding_of(plan: &BindPlan, ty: vk::DescriptorType) -> u32 {
        plan.bindings.iter().find(|b| b.ty == ty).expect("planned binding").binding
    }

    #[test]
    fn format_component_maps_integer_formats_and_defaults_to_float() {
        use vk::Format as F;
        for (format, comp) in [
            (F::R8_UINT, Comp::Uint), (F::R16_UINT, Comp::Uint), (F::R32G32_UINT, Comp::Uint),
            (F::R16G16B16A16_UINT, Comp::Uint), (F::A2B10G10R10_UINT_PACK32, Comp::Uint), (F::S8_UINT, Comp::Uint),
            (F::R8_SINT, Comp::Sint), (F::R16_SINT, Comp::Sint), (F::R32G32B32A32_SINT, Comp::Sint),
            (F::R16_SFLOAT, Comp::Float), (F::R32_SFLOAT, Comp::Float), (F::R8G8B8A8_UNORM, Comp::Float),
            (F::R8_SNORM, Comp::Float), (F::R8G8B8A8_SRGB, Comp::Float), (F::B10G11R11_UFLOAT_PACK32, Comp::Float),
            (F::D16_UNORM, Comp::Float), (F::D32_SFLOAT_S8_UINT, Comp::Float), (F::BC1_RGBA_UNORM_BLOCK, Comp::Float),
        ] {
            assert_eq!(format_component(format), comp, "{format:?}");
        }
        // A combined depth/stencil view reads depth as Float and the stencil aspect as Uint.
        let mut view = comp_image(F::D32_SFLOAT_S8_UINT);
        let crate::startup_reader_chokes::NativeBinding::Image { range, .. } = &mut view else { unreachable!() };
        range.aspect_mask = vk::ImageAspectFlags::DEPTH;
        assert_eq!(BoundView::of_native(0, &view).map(|v| v.comp), Some(Comp::Float));
        let crate::startup_reader_chokes::NativeBinding::Image { range, .. } = &mut view else { unreachable!() };
        range.aspect_mask = vk::ImageAspectFlags::STENCIL;
        assert_eq!(BoundView::of_native(0, &view).map(|v| v.comp), Some(Comp::Uint));
        assert_eq!(BoundView::of_native(0, &comp_image(F::UNDEFINED)), None);
        assert_eq!(storage_image_format(F::R8_UINT), Some(sv_shader::reflect::StorageImageFormat::R8Uint));
        assert_eq!(storage_image_format(F::R16_UINT), Some(sv_shader::reflect::StorageImageFormat::R16Uint));
        assert_eq!(storage_image_format(F::R16_SFLOAT), None);
        // Owner texel writes carry their view format.
        use ash::vk::Handle;
        let write = DescriptorWrite {
            set: 0, binding: 4, ty: vk::DescriptorType::UNIFORM_TEXEL_BUFFER, sampler: vk::Sampler::null(),
            resource: DescriptorResource::Texel(crate::startup_reader_draws::TexelBinding {
                view: vk::BufferView::from_raw(9), format: F::R16_UINT, lease: Arc::new(()),
            }),
        };
        assert_eq!(bound_views([&write]), [BoundView { binding: 4, format: F::R16_UINT, comp: Comp::Uint, owner: "texel view" }]);
    }

    #[test]
    fn component_mismatch_is_refused_by_name_and_the_shape_check_defers_it() -> Result<()> {
        let stage = comp_stage(Comp::Float);
        let plan = plan(&PassUserData::default(), &[], &[comp_program(&stage)])?;
        let sampled = binding_of(&plan, vk::DescriptorType::SAMPLED_IMAGE);
        let b = plan.bindings.iter().find(|b| b.binding == sampled).expect("sampled binding");
        let uint = comp_image(vk::Format::R16_UINT);
        let error = format!("{:#}", check_native(b, &uint).unwrap_err());
        assert!(error.contains("component type refusal") && error.contains("R16_UINT") && error.contains("Float"), "{error}");
        check_native_shape(b, &uint)?;
        check_native(b, &comp_image(vk::Format::R8G8B8A8_UNORM))?;
        let storage = binding_of(&plan, vk::DescriptorType::STORAGE_IMAGE);
        let views = [
            BoundView::of_native(sampled, &uint).expect("view"),
            BoundView::of_native(storage, &comp_image(vk::Format::R8_UINT)).expect("view"),
        ];
        // Both mismatches are reported together.
        let error = format!("{:#}", check_components(&plan, &views).unwrap_err());
        assert!(error.contains("R16_UINT") && error.contains("R8_UINT"), "{error}");
        Ok(())
    }

    #[test]
    fn component_signature_keys_each_variant_and_specialize_adopts_it() -> Result<()> {
        use std::hash::{Hash, Hasher};
        let base = comp_stage(Comp::Float);
        let programs = [comp_program(&base)];
        let mut plan = plan(&PassUserData::default(), &[], &programs)?;
        let sampled = binding_of(&plan, vk::DescriptorType::SAMPLED_IMAGE);
        let storage = binding_of(&plan, vk::DescriptorType::STORAGE_IMAGE);
        let view = |binding, format| BoundView::of_native(binding, &comp_image(format)).expect("view");
        let float = component_signature(&plan, &programs, &[view(sampled, vk::Format::R8G8B8A8_UNORM)])?;
        assert!(float.is_empty());
        assert_eq!(float, CompSignature::default());
        let uint = component_signature(&plan, &programs, &[view(sampled, vk::Format::R16_UINT)])?;
        let sampled_path = base.descriptors[0].source.key();
        assert_eq!(uint.0, [CompHint {
            stage: vk::ShaderStageFlags::COMPUTE.as_raw(), path: sampled_path.clone(), comp: Comp::Uint, storage: None,
        }]);
        let sint = component_signature(&plan, &programs, &[view(sampled, vk::Format::R16_SINT)])?;
        let hash = |s: &CompSignature| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            s.hash(&mut h);
            h.finish()
        };
        assert!(uint != float && uint != sint && hash(&uint) != hash(&float));
        // One declaration serves every element bound at one path.
        assert!(component_signature(&plan, &programs,
            &[view(sampled, vk::Format::R16_UINT), view(sampled, vk::Format::R16_SINT)]).is_err());
        // Storage images also select the typed storage declaration.
        let both = component_signature(&plan, &programs,
            &[view(sampled, vk::Format::R16_UINT), view(storage, vk::Format::R8_UINT)])?;
        let storage_path = base.descriptors[2].source.key();
        let mut opts = sv_shader::reflect::ReflectOptions::default();
        both.apply(&mut opts, vk::ShaderStageFlags::COMPUTE);
        assert_eq!(opts.comp_hints.get(&sampled_path), Some(&Comp::Uint));
        assert_eq!(opts.comp_hints.get(&storage_path), Some(&Comp::Uint));
        assert!(!opts.storage_formats.contains_key(&sampled_path));
        assert_eq!(opts.storage_formats.get(&storage_path), Some(&sv_shader::reflect::StorageImageFormat::R8Uint));
        let mut other = sv_shader::reflect::ReflectOptions::default();
        both.apply(&mut other, vk::ShaderStageFlags::FRAGMENT);
        assert!(other.comp_hints.is_empty() && !both.touches(vk::ShaderStageFlags::FRAGMENT));
        // The variant lowered for the signature becomes the plan's declaration.
        let variant = comp_stage(Comp::Uint);
        let mut changed = comp_stage(Comp::Uint);
        changed.descriptors[1].writable = true;
        assert!(specialize(&mut plan.clone(), &programs, &[comp_program(&changed)]).is_err());
        specialize(&mut plan, &programs, &[comp_program(&variant)])?;
        let b = plan.bindings.iter().find(|b| b.binding == sampled).expect("sampled binding");
        assert_eq!(declared_component(&b.kind), Some(Comp::Uint));
        check_native(b, &comp_image(vk::Format::R16_UINT))?;
        check_components(&plan, &[view(sampled, vk::Format::R16_UINT), view(storage, vk::Format::R8_UINT)])?;
        assert!(check_components(&plan, &[view(sampled, vk::Format::R8G8B8A8_UNORM)]).is_err());
        Ok(())
    }
}
