//! Meshlet geometry on `VK_EXT_mesh_shader`: DW-1 `0001F280 DrawRetailDirectIndexAuto` in visibility
//! mode 0, tier below 0xC, linked pass with a mesh stage (`pass+0x20` or `+0x28` nonzero).
//! The stock caller restores primitive byte 4 after the draw (E4); MeshEXT emits triangles directly.
//!
//! Evidence (static, `target/wk-r385-nggdiag/report.md` sections 1, 3, 5; pseudo-C `002E2040.c`):
//! * The pass's vertex stage is a fast-launch NGG program (`VGT_SHADER_STAGES_EN 0x82030`; 78 programs incl.
//!   standard_rdp_base `MS_VS_TransformRDP*`, `MSNC_VS_TransformSkinRDP*`, ReflectionGBuffer,
//!   `MS_VS_CascadeShadows_draw*`). It neither culls nor compacts: one `GS_ALLOC_REQ` with the counts of the
//!   selected meshlet record, LDS only broadcasts the group ID. `sv_shader::ngg::lower_mesh_stage` lowers it to
//!   one `MeshEXT` stage, workgroup 128 invocations (two console Wave64 waves) per meshlet.
//! * Meshlet buffer (V# at SRT+0x30 for RDP/skin, SRT+0x0 for cascade; SRT = user dwords 4,5): header dword 0
//!   bits 16:0 = meshlet count M, dword 1 = u16 vertex-index region offset in dwords from `DATA_BASE`; record
//!   `i` at `0xC + 16 i` (dword 0: vcount-1 6:0, pcount-1 13:7, vertex-start bit 16 in 14, primitive-start
//!   bit 16 in 15; dword 1: the two low 16-bit starts). `DATA_BASE = 0xC + 16 M`.
//! * The stage clamps `gid >= M` to meshlet 0, so the native draw launches exactly `M` groups:
//!   `vkCmdDrawMeshTasksEXT(M, 1, 1)`, push = the stage's user dwords + `meshlet_base` with the list-mode
//!   selector (user bit 28 of the dword `lower_mesh` reports) clear. The title passes
//!   `((hdr[+8] & 0x7FFF) + 31) >> 5` to `0001F280`: a count of 32-meshlet blocks (`00312A10` culling prep),
//!   not the group count; the two are cross-checked once ([`group_count`]).
//! * The meshlet buffer reaches the stage through the pass's table-A bind slot `word_E3D036A >> 2`
//!   (`ctx+0x40` slot table), set per geometry in `002E2040` l.826..841 to `[[geom+0x40]] + 0x28`
//!   ([`meshlet_buffer_object`]); the binder's slot join serves it like any other table-A buffer.
//!
//! Fallback without `VK_EXT_mesh_shader`: the named device-init refusal of
//! `sv_vkcore::vk_device::MeshShaderSupport` (no emulation).

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::resource_access::{Access, AccessOp, NativeAccess, Range};
use sv_shader::PushLayout;

use super::model_items::meshlet_groups;
use super::title_mem::TitleMemory;

/// Header bytes before the first meshlet record.
pub(crate) const HEADER_BYTES: u64 = 0xC;
/// One meshlet record (dwords 0,1 read by the stages; 2,3 unread).
pub(crate) const RECORD_BYTES: u64 = 16;
/// `hdr0 & 0x1FFFF`: the meshlet count the stage clamps its group ID against.
pub(crate) const MESHLET_COUNT_MASK: u32 = 0x1_FFFF;
/// Largest meshlet: 7-bit `count - 1` fields.
pub(crate) const MAX_MESHLET_VERTICES: u32 = 128;
pub(crate) const MAX_MESHLET_PRIMITIVES: u32 = 128;
/// `geom+0x40`: meshlet wrapper (`PlaceModelGeometryArray 01356D80` relocates it; `[wrapper+8] & 0x7FFF` = n).
pub(crate) const GEOMETRY_MESHLET_WRAPPER: usize = 0x40;
/// `[[wrapper]] + 0x28`: the engine buffer object bound to the meshlet slot (`002E2040` l.826).
pub(crate) const MESHLET_OBJECT_FIELD: usize = 0x28;

/// The meshlet buffer header (`s_buffer_load_dword` at V#+0 and +4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MeshletHeader {
    /// `hdr0 & 0x1FFFF`.
    pub count: u32,
    /// `hdr1`: dword offset of the u16 vertex-index region, from [`Self::data_base`].
    pub vertex_index_dwords: u32,
}

impl MeshletHeader {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 8, "meshlet header needs 8 bytes, got {}", bytes.len());
        let dword = |i: usize| u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().expect("4 bytes"));
        Ok(MeshletHeader { count: dword(0) & MESHLET_COUNT_MASK, vertex_index_dwords: dword(1) })
    }

    /// `0xC + 16 M`: base of the triangle words and of the vertex-index region.
    pub(crate) fn data_base(&self) -> u64 {
        HEADER_BYTES + RECORD_BYTES * u64::from(self.count)
    }

    pub(crate) fn record_offset(&self, index: u32) -> Result<u64> {
        ensure!(index < self.count, "meshlet record {index} outside the header count {}", self.count);
        Ok(HEADER_BYTES + RECORD_BYTES * u64::from(index))
    }

    /// Byte offset of the u16 vertex-index region.
    pub(crate) fn vertex_index_base(&self) -> u64 {
        self.data_base() + 4 * u64::from(self.vertex_index_dwords)
    }
}

/// Dwords 0,1 of one meshlet record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MeshletRecord {
    pub vertices: u32,
    pub primitives: u32,
    /// First u16 vertex index (u16 units, 17 bits).
    pub vertex_start: u32,
    /// First triangle word (u32 units, 17 bits).
    pub primitive_start: u32,
}

impl MeshletRecord {
    pub(crate) fn decode(d0: u32, d1: u32) -> Self {
        MeshletRecord {
            vertices: (d0 & 0x7F) + 1,
            primitives: ((d0 >> 7) & 0x7F) + 1,
            vertex_start: (d1 & 0xFFFF) | ((d0 >> 14) & 1) << 16,
            primitive_start: (d1 >> 16) | ((d0 >> 15) & 1) << 16,
        }
    }

    /// Byte offsets (from the V# base) of the triangle words and the u16 vertex indices this record reads.
    pub(crate) fn extents(&self, header: &MeshletHeader) -> (std::ops::Range<u64>, std::ops::Range<u64>) {
        let tri = header.data_base() + 4 * u64::from(self.primitive_start);
        let idx = header.vertex_index_base() + 2 * u64::from(self.vertex_start);
        (tri..tri + 4 * u64::from(self.primitives), idx..idx + 2 * u64::from(self.vertices))
    }
}

/// Triangle word: three 7-bit meshlet-local vertex indices (`w[6:0]`, `w[13:7]`, `w[20:14]`).
pub(crate) fn triangle(word: u32) -> [u32; 3] {
    [word & 0x7F, (word >> 7) & 0x7F, (word >> 14) & 0x7F]
}

/// Reads the header at the meshlet buffer's CPU-visible base (model blob in title memory).
pub(crate) fn read_header(mem: &dyn TitleMemory, base: usize) -> Result<MeshletHeader> {
    let mut bytes = [0u8; 8];
    mem.read(base, &mut bytes).with_context(|| format!("meshlet header at {base:#x}"))?;
    MeshletHeader::decode(&bytes)
}

/// `[[geom + 0x40]] + 0x28`: the engine buffer object `002E2040` stores into the meshlet bind slot
/// (table A, slot `word_E3D036A >> 2`). It is the S1 declaration key of the meshlet buffer.
pub(crate) fn meshlet_buffer_object(mem: &dyn TitleMemory, geometry: usize) -> Result<usize> {
    let wrapper = mem.u64_at(geometry + GEOMETRY_MESHLET_WRAPPER)? as usize;
    ensure!(wrapper != 0, "geometry {geometry:#x} has no meshlet wrapper (+0x40)");
    let head = mem.u64_at(wrapper)? as usize;
    ensure!(head != 0, "meshlet wrapper {wrapper:#x} has no buffer record");
    let object = mem.u64_at(head + MESHLET_OBJECT_FIELD)? as usize;
    ensure!(object != 0, "meshlet buffer record {head:#x} has no object at +0x28");
    Ok(object)
}

/// The group count of one draw and its agreement with the title's block count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GroupCount {
    /// `M` from the meshlet buffer header: the number of mesh workgroups.
    pub groups: u32,
    /// The title's `0001F280` argument: `((hdr[+8] & 0x7FFF) + 31) >> 5` (32-meshlet blocks).
    pub title_blocks: u32,
    /// `ceil(M / 32) == title_blocks` (the wrapper count `n` agrees with the buffer header).
    pub consistent: bool,
}

pub(crate) fn group_count(header: &MeshletHeader, title_blocks: u32) -> GroupCount {
    // meshlet_groups masks 15 bits; M is 17 bits, so compute the block count directly.
    let blocks = ((u64::from(header.count) + 31) >> 5) as u32;
    debug_assert!(header.count > 0x7FFF || blocks == meshlet_groups(header.count));
    GroupCount { groups: header.count, title_blocks, consistent: blocks == title_blocks }
}

static INCONSISTENT: AtomicU64 = AtomicU64::new(0);
static LOGGED: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);

fn log_once(tag: &'static str, line: impl FnOnce() -> String) {
    let mut guard = LOGGED.lock().unwrap_or_else(|p| p.into_inner());
    if guard.get_or_insert_with(HashSet::new).insert(tag) {
        eprintln!("SkylineVice native geometry: meshlet draw: {} (logged once)", line());
    }
}

/// Logs once (and counts) a draw whose header `M` disagrees with the title's block count. Not a refusal:
/// the draw launches `M` groups, which is what the stage's own clamp makes exact.
pub(crate) fn note_group_count(count: &GroupCount) {
    if !count.consistent {
        INCONSISTENT.fetch_add(1, Ordering::Relaxed);
        log_once("group-count", || {
            format!(
                "meshlet header M = {} but the title passed {} 32-meshlet blocks to 0001F280 (ceil(M/32) = {}); drawing M groups",
                count.groups,
                count.title_blocks,
                (u64::from(count.groups) + 31) >> 5
            )
        });
    }
}

pub(crate) fn inconsistent_group_counts() -> u64 {
    INCONSISTENT.load(Ordering::Relaxed)
}

/// `(meshlet_base, groups)` ranges of at most `maxMeshWorkGroupCount[0]` groups each. One range when
/// `M <= max_x` (the normal case: `vkCmdDrawMeshTasksEXT(M, 1, 1)`); the stage's `v5 = meshlet_base +
/// WorkgroupID.x` keeps split ranges exact.
pub(crate) fn group_ranges(groups: u32, max_x: u32, max_total: u32) -> Result<Vec<(u32, u32)>> {
    ensure!(max_x != 0 && max_total != 0, "mesh work-group count limits are zero");
    let step = max_x.min(max_total);
    let mut out = Vec::with_capacity(groups.div_ceil(step) as usize);
    let mut base = 0;
    while base < groups {
        let n = step.min(groups - base);
        out.push((base, n));
        base += n;
    }
    Ok(out)
}

/// One stage's push block as pipeline-layout words.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PackedPush {
    pub words: Vec<u32>,
    /// Dword of `meshlet_base` inside `words`.
    pub meshlet_base_at: u32,
    /// Required-zero user bits that were set and cleared: `(user dword, bits)`.
    pub cleared: Vec<(u32, u32)>,
}

/// Applies the mesh-stage push contract to a stage push block whose `user` field already holds the user
/// dwords (`BindPlan::push`): clears `required_zero_user_bits` (list-mode selector, bit 28 of the RDP
/// programs' dword 8) and writes `meshlet_base`.
pub(crate) fn apply_push_contract(words: &mut [u32], layout: &PushLayout, required_zero: &[(u32, u32)], meshlet_base: u32) -> Result<PackedPush> {
    ensure!(words.len() == layout.dwords as usize, "push block has {} dwords, layout {}", words.len(), layout.dwords);
    let user = layout.field("user").context("mesh stage push layout has no user field")?;
    let base = layout.field(sv_shader::ngg::MESHLET_BASE_FIELD).context("mesh stage push layout has no meshlet_base field")?;
    ensure!(base.dwords == 1, "meshlet_base is {} dwords", base.dwords);
    let mut cleared = vec![];
    for &(dword, mask) in required_zero {
        ensure!(dword < user.dwords, "required-zero user dword {dword} outside the {}-dword user field", user.dwords);
        let at = (user.at + dword) as usize;
        if words[at] & mask != 0 {
            cleared.push((dword, words[at] & mask));
            words[at] &= !mask;
        }
    }
    words[base.at as usize] = meshlet_base;
    Ok(PackedPush { words: words.to_vec(), meshlet_base_at: base.at, cleared })
}

/// Packs a mesh stage push block from raw user dwords (missing dwords are zero).
pub(crate) fn pack_push(layout: &PushLayout, user: &[u32], required_zero: &[(u32, u32)], meshlet_base: u32) -> Result<PackedPush> {
    let field = layout.field("user").context("mesh stage push layout has no user field")?;
    ensure!(user.len() <= field.dwords as usize, "{} user dwords for a {}-dword user field", user.len(), field.dwords);
    let mut words = vec![0u32; layout.dwords as usize];
    words[field.at as usize..field.at as usize + user.len()].copy_from_slice(user);
    let packed = apply_push_contract(&mut words, layout, required_zero, meshlet_base)?;
    if !packed.cleared.is_empty() {
        log_once("list-mode-bit", || {
            format!("list-mode selector bits {:x?} were set in the pushed user dwords; cleared (direct meshlet selection)", packed.cleared)
        });
    }
    Ok(packed)
}

/// S1 declarations of the resources a meshlet draw reads (meshlet buffer and the pass's other buffers),
/// keyed by engine object, ordered before the draw on the graphics lane.
pub(crate) fn read_declares(lane: u8, keys: &[u64]) -> Vec<AccessOp> {
    let mut seen = HashSet::new();
    keys.iter()
        .filter(|k| **k != 0 && seen.insert(**k))
        .map(|&key| AccessOp { lane, key, range: Range::Whole, access: Access::Native(NativeAccess::MeshShaderRead) })
        .collect()
}

// ------------------------------------------------------------------ pipeline

use crate::startup_sv_pixel_binding::binder::{self, BindPlan, FixedGraphics, LoweredStage, SvPipeline};

/// The lowered stages of one meshlet pass: the vertex stage as `MESH_EXT`, the paired pixel stage as
/// `FRAGMENT`, and the user bits the draw must leave clear.
pub(crate) struct MeshPass {
    pub stages: Vec<LoweredStage>,
    pub required_zero_user_bits: Vec<(u32, u32)>,
    // The full mounted hash includes the trailer, unlike Lowered::fingerprint.
    pub(super) shadow_banks: bool,
}

impl MeshPass {
    pub(crate) fn mesh(&self) -> &LoweredStage {
        self.stages.iter().find(|s| s.flags == vk::ShaderStageFlags::MESH_EXT).expect("MeshPass has a mesh stage")
    }
}

/// Lowers a linked graphics pass whose vertex stage is a fast-launch NGG program (off the frame path).
pub(crate) fn lower_pass_mesh(
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    pass: &crate::startup_effect_readiness::PassStages,
    enabled: crate::vk_device::EnabledShaderFeatures,
) -> Result<MeshPass> {
    lower_mesh_variant(readiness, pass, enabled, Selection::Direct)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Selection {
    Direct,
    /// Array casters preserve both list lookups and their outer selector.
    CasterList,
    Proxy,
    Cleared,
    Model,
    /// Same engine list, different sampled-image contract and pipeline layout.
    ModelBaseCube,
}

pub(crate) fn lower_mesh_variant(
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    pass: &crate::startup_effect_readiness::PassStages,
    enabled: crate::vk_device::EnabledShaderFeatures,
    selection: Selection,
) -> Result<MeshPass> {
    lower_mesh_variant_with(readiness, pass, enabled, selection, &binder::CompSignature::default())
}

fn missing_proxy_selector(key: sv_shader::StageKey, material_word: Option<bool>) -> anyhow::Error {
    // A cleared material load cannot supply the primary list for 001AE14C.
    // Leave the selected draw unrecorded without substituting a zero word.
    if material_word == Some(true) {
        return super::mesh_route::DrawInputOmission(format!(
            "{key} cleared material has no proven mesh list selector for the primary draw"
        )).into();
    }
    anyhow::anyhow!("no proven mesh list selector")
}

/// [`lower_mesh_variant`] for one per-draw component signature (`binder::component_signature`):
/// each stage declares the numeric class of the views the draw binds. Empty = the prewarmed default.
pub(crate) fn lower_mesh_variant_with(
    readiness: &crate::startup_effect_readiness::EffectReadiness,
    pass: &crate::startup_effect_readiness::PassStages,
    enabled: crate::vk_device::EnabledShaderFeatures,
    selection: Selection,
    comps: &binder::CompSignature,
) -> Result<MeshPass> {
    use crate::startup_effect_readiness::PassStages;
    use crate::native_geometry::mesh_route::proxy_contract;
    let PassStages::Graphics { vertex, fragment, .. } = pass else { bail!("meshlet pass is not a graphics pass") };
    let mut input = sv_shader::fxdb::pass_stage_input(readiness, pass, *vertex)?;
    ensure!(sv_shader::ngg::is_fast_launch(&input), "stage {}-{} is not a fast-launch NGG stage", vertex.family, vertex.ordinal);
    let material = match selection {
        Selection::Proxy => proxy_contract::material_code(&input, false),
        Selection::Cleared => proxy_contract::material_code(&input, true),
        Selection::Direct | Selection::CasterList | Selection::Model | Selection::ModelBaseCube => None,
    };
    if let Some(code) = material.as_deref() {
        input.code = code;
    }
    let options = sv_shader::Options::default();
    if selection == Selection::Proxy {
        // A catalog ordinal identifies a complete shader, not its shared
        // engine list contract. Each variant keeps its own body and linkage.
        let selector = sv_shader::ngg::mesh_list_selector(&input)?
            .ok_or_else(|| missing_proxy_selector(input.key, proxy_contract::material_word(&input)))?;
        ensure!(vertex.family == 0 && selector.user_dword == 10 && selector.mask == 1 << 28,
            "unsupported primary selector {selector:?} for {}", input.key);
        let program = sv_shader::decode(input.code)?;
        let branch = program.ins.iter().position(|i| i.pc == selector.branch_pc)
            .context("missing list branch")?;
        let body = &program.ins[branch+1..];
        let split = body.get(2).context("incomplete list selector")?;
        let primary = body.get(3..body.partition_point(|i| i.pc < split.branch_target())).context("invalid primary list arm")?;
        // The native queue view and its single index cell cover just the
        // primary lookup. The private/alternate engine source is separate.
        for (opcode, literal) in [
            ("s_and_b32", 0x1fff_fffc), ("s_and_b32", 0x7fff),
            ("s_and_b32", 0x7fff0), ("s_buffer_load_dword", 0xfa00_07f8),
        ] {
            ensure!(primary.iter().any(|i| i.name == opcode && i.nw == 2 && i.w[1] == literal),
                "{} missing primary list {opcode} operand {literal:#x}", input.key);
        }
    }
    use sv_shader::ngg::mesh_lower::{MeshSelection, needs_mesh_link, lower_mesh_pair_with_pixel_reflection};
    let mut reflection = sv_shader::reflect::ReflectOptions::default();
    if matches!(selection, Selection::Proxy | Selection::CasterList | Selection::Model | Selection::ModelBaseCube) {
        reflection.runtime_typed_vsharp.insert("USER[0]{0x20}+0x0[]".into(), sv_shader::Comp::Uint);
    }
    // Both halves of a packed varying and P0 mirrors must agree before
    // either program enters the cache. Keep the chosen list route intact.
    let pixel = fragment.map(|id| sv_shader::fxdb::pass_stage_input(readiness, pass, id)).transpose()?;
    let mut pixel_reflection = sv_shader::reflect::ReflectOptions::default();
    let shadow_banks = selection == Selection::Direct
        && pixel.is_none()
        && input.stage == sv_shader::Stage::Vertex
        && (input.key.family, input.key.ordinal) == (0, 5146)
        && sv_shader::fnv1a64(input.code) == 0xe2e0_84eb_a232_af10;
    if shadow_banks {
        // Effect 684 pass 23 relocates the CS674 metadata and pool inputs.
        // Binding 11 reads the BC851C9B scene image (B199, R16_UINT) at +4E0.
        for path in ["USER[2]+0x100", "USER[2]+0x4e0", "USER[2]+0xb20"] {
            reflection.comp_hints.insert(path.into(), sv_shader::Comp::Uint);
        }
    } else if selection == Selection::ModelBaseCube {
        let ps = pixel.as_ref().context("missing base cube fragment")?;
        ensure!(vertex.family == 0 && ps.key.family == 1, "unexpected base cube stages");
        let sites = super::material_bind::interior_gradient_sites(
            (vertex.ordinal, sv_shader::fnv1a64(input.code)),
            (ps.key.ordinal, sv_shader::fnv1a64(ps.code)),
        ).context("unverified base cube shader pair")?;
        pixel_reflection.base_cube_gradients.extend(sites);
    } else if selection == Selection::Model
        && let Some(ps) = pixel.as_ref()
        && let Some((loads, store)) = super::material_bind::four_layer_sites(&input, ps)
    {
        pixel_reflection.runtime_uint_mip_loads.extend(loads);
        pixel_reflection.runtime_r32_stores.insert(store);
    } else if matches!(selection, Selection::Direct | Selection::Model)
        && let Some(ps) = pixel.as_ref()
        && let Some(pair) = super::terrain_pair::by_stages(&input, ps)
        && (selection == Selection::Direct || super::terrain_pair::MODELS.contains(pair))
    {
        let [first, second, store] = pair.sites;
        pixel_reflection.runtime_uint_mip_loads.extend([first, second]);
        pixel_reflection.runtime_r32_stores.insert(store);
        if super::terrain_pair::shared_record(pair.mesh.0, pair.pixel.0)
            && !super::terrain_pair::MODELS.contains(pair) {
            // 029940E6 / 02994159 publish R32_UINT views for the mounted
            // 4DC1BCCC and E75C234D semantics. Other direct pairs retain defaults.
            for path in ["USER[2]+0x1a0", "USER[2]+0x1160"] {
                reflection.comp_hints.insert(path.into(), sv_shader::Comp::Uint);
            }
        }
    }
    comps.apply(&mut reflection, vk::ShaderStageFlags::MESH_EXT);
    comps.apply(&mut pixel_reflection, vk::ShaderStageFlags::FRAGMENT);
    let route = match selection {
        Selection::Model | Selection::ModelBaseCube => MeshSelection::Model(&reflection),
        Selection::Proxy | Selection::CasterList => MeshSelection::Proxy(&reflection),
        Selection::Direct | Selection::Cleared
            if !reflection.comp_hints.is_empty() || !reflection.storage_formats.is_empty() =>
            MeshSelection::DirectWithReflection(&reflection),
        Selection::Direct | Selection::Cleared => MeshSelection::Direct,
    };
    let (mesh, paired_pixel) = if let Some(ps) = pixel.as_ref() && needs_mesh_link(&input, ps)? {
        // Offline inventories have no negotiated device. The live path
        // selects its interface before either stage enters the device cache.
        let budget = enabled.mesh_shader().map_or(u32::MAX, |caps| caps.param_budget());
        let (mesh, pixel) = crate::startup_sv_pixel_binding::lower_stage(ps, &options, enabled,
            |pixel, opts| lower_mesh_pair_with_pixel_reflection(&input, pixel, &options, opts, route, budget, &pixel_reflection))?;
        (mesh, Some(pixel))
    } else {
        let fragment = if selection == Selection::ModelBaseCube || !pixel_reflection.runtime_r32_stores.is_empty()
            || comps.touches(vk::ShaderStageFlags::FRAGMENT)
        {
            let ps = pixel.as_ref().context("missing typed model PS")?;
            Some(crate::startup_sv_pixel_binding::lower_stage_with_reflection(ps, &options, &pixel_reflection, enabled)?)
        } else { None };
        (route.lower_stage(&input, &options)?, fragment)
    };
    let user_end = |id: crate::startup_effect_readiness::StageId| -> Result<u16> {
        let program = readiness.stage(id).and_then(|s| s.program.as_ref())
            .with_context(|| format!("stage {}-{} has no mounted program", id.family, id.ordinal))?;
        Ok(program.reflection.user_data_dwords.end)
    };
    let mut stages = vec![LoweredStage {
        flags: vk::ShaderStageFlags::MESH_EXT,
        lowered: std::sync::Arc::new(mesh.lowered),
        // No vertex tables: a mesh stage fetches its streams itself through the SRT.
        vertex_tables: vec![],
        user_end: user_end(*vertex)?,
    }];
    if let Some(fragment) = fragment {
        let lowered = match paired_pixel {
            Some(pixel) => pixel,
            None => crate::startup_sv_pixel_binding::lower_pass_stage_with_features(readiness, pass, *fragment, enabled)
                .with_context(|| format!("paired pixel stage {}-{}", fragment.family, fragment.ordinal))?,
        };
        stages.push(LoweredStage { flags: vk::ShaderStageFlags::FRAGMENT, lowered: std::sync::Arc::new(lowered), vertex_tables: vec![], user_end: user_end(*fragment)? });
    }
    check_interface(&stages)?;
    Ok(MeshPass { stages, required_zero_user_bits: mesh.required_zero_user_bits, shadow_banks })
}

/// Every non-builtin fragment input location is written by the mesh stage.
pub(crate) fn check_interface(stages: &[LoweredStage]) -> Result<()> {
    let mesh = stages.iter().find(|s| s.flags == vk::ShaderStageFlags::MESH_EXT).context("no mesh stage")?;
    ensure!(mesh.lowered.stage == sv_shader::Stage::Mesh, "{}: not a lowered mesh stage", mesh.lowered.key);
    ensure!(mesh.lowered.workgroup == Some([128, 1, 1]), "{}: mesh workgroup {:?}, expected 128x1x1", mesh.lowered.key, mesh.lowered.workgroup);
    for fragment in stages.iter().filter(|s| s.flags == vk::ShaderStageFlags::FRAGMENT) {
        for input in fragment.lowered.inputs.iter().filter(|i| i.builtin.is_none()) {
            ensure!(
                mesh.lowered.outputs.iter().any(|o| o.builtin.is_none() && o.location == input.location),
                "{}: fragment input location {} (semantic {:#x}) has no mesh output",
                fragment.lowered.key, input.location, input.semantic
            );
        }
    }
    Ok(())
}

/// Builds the mesh + fragment graphics pipeline through the shared sv-shader binder path
/// (`binder::build_graphics`: layouts, relocation, dynamic rendering formats of the current target set,
/// viewport/scissor dynamic). `fixed` comes from the S2 interner tables exactly as for other native draws
/// and carries no vertex input (a mesh pipeline has none).
///
/// # Safety
/// As [`binder::build_graphics`].
pub(crate) unsafe fn build_pipeline(
    device: &ash::Device,
    plan: &BindPlan,
    pass: &MeshPass,
    fixed: &FixedGraphics<'_>,
    enabled: crate::vk_device::EnabledShaderFeatures,
) -> Result<SvPipeline> {
    enabled.mesh_shader()?;
    ensure!(fixed.vertex_bindings.is_empty() && fixed.vertex_attributes.is_empty(), "mesh pipeline with a vertex declaration");
    ensure!(fixed.topology == vk::PrimitiveTopology::TRIANGLE_LIST, "mesh stage emits triangle lists, fixed state says {:?}", fixed.topology);
    let mesh_plan = plan.stage(vk::ShaderStageFlags::MESH_EXT)?;
    ensure!(mesh_plan.meshlet_base.is_some(), "bind plan has no meshlet_base push dword for the mesh stage");
    unsafe { binder::build_graphics(device, plan, &pass.stages, fixed, enabled) }
}

/// The per-draw Vulkan inputs [`super::vk_record::plan`] needs for a meshlet draw, from a built pipeline,
/// its bound descriptor set and the binder's push blocks.
pub(crate) fn draw_inputs(
    plan: &BindPlan,
    pipeline: &SvPipeline,
    set: Option<vk::DescriptorSet>,
    pushes: &[(vk::ShaderStageFlags, u32, Vec<u8>)],
    pass: &MeshPass,
    header: &MeshletHeader,
    caps: &crate::vk_device::MeshShaderCaps,
) -> Result<super::vk_record::MeshDraw> {
    use super::vk_record::{MeshDraw, PushBlock};
    let mesh_plan = plan.stage(vk::ShaderStageFlags::MESH_EXT)?;
    let base_at = mesh_plan.meshlet_base.context("no meshlet_base push dword")?;
    let mut blocks = [None, None];
    ensure!(pushes.len() <= blocks.len(), "{} push blocks for a mesh pipeline", pushes.len());
    for (slot, (flags, offset, bytes)) in blocks.iter_mut().zip(pushes) {
        ensure!(bytes.len() % 4 == 0, "push block of {} bytes", bytes.len());
        let mut words: Vec<u32> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().expect("4"))).collect();
        if *flags == vk::ShaderStageFlags::MESH_EXT {
            apply_push_contract(&mut words, &pass.mesh().lowered.push, &pass.required_zero_user_bits, 0)?;
        }
        *slot = Some(PushBlock::new(*flags, *offset, &words)?);
    }
    Ok(MeshDraw {
        layout: pipeline.layouts.pipeline_layout,
        set,
        pushes: blocks,
        meshlet_base_offset: mesh_plan.push_offset + 4 * base_at,
        meshlets: header.count,
        max_groups_x: caps.max_work_group_count[0],
        max_groups_total: caps.max_work_group_total_count,
    })
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;
    use sv_shader::PushField;

    #[test]
    fn missing_proxy_selector_omits_only_cleared_material() {
        let key = sv_shader::StageKey { family: 0, ordinal: 2221 };
        let error = missing_proxy_selector(key, Some(true)).context("mesh program");
        assert!(super::super::mesh_route::is_input_omission(&error));
        let reason = format!("{error:#}");
        assert!(reason.contains("0-2221") && reason.contains("cleared material"));
    }

    #[test]
    fn missing_proxy_selector_keeps_primary_and_unknown_failures() {
        let key = sv_shader::StageKey { family: 0, ordinal: 2221 };
        for material in [Some(false), None] {
            let error = missing_proxy_selector(key, material);
            assert!(!super::super::mesh_route::is_input_omission(&error));
            assert_eq!(error.to_string(), "no proven mesh list selector");
        }
    }

    fn le(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn header_and_record_decode() {
        // count field is 17 bits; the high bits are not part of it
        let h = MeshletHeader::decode(&le(&[0xFFFE_0000 | 0x1_0005, 0x40])).unwrap();
        assert_eq!(h, MeshletHeader { count: 0x1_0005, vertex_index_dwords: 0x40 });
        let h = MeshletHeader::decode(&le(&[3, 10])).unwrap();
        assert_eq!(h.data_base(), 0xC + 48);
        assert_eq!(h.record_offset(2).unwrap(), 0xC + 32);
        assert!(h.record_offset(3).is_err());
        assert_eq!(h.vertex_index_base(), 0xC + 48 + 40);
        assert!(MeshletHeader::decode(&[0; 7]).is_err());
        // vcount-1 = 127, pcount-1 = 63, both start bit 16s set
        let d0 = 0x7F | (63 << 7) | (1 << 14) | (1 << 15);
        let r = MeshletRecord::decode(d0, 0xBEEF_1234);
        assert_eq!(r, MeshletRecord { vertices: 128, primitives: 64, vertex_start: 0x1_1234, primitive_start: 0x1_BEEF });
        let r = MeshletRecord::decode(0, 0x0002_0001);
        assert_eq!((r.vertices, r.primitives, r.vertex_start, r.primitive_start), (1, 1, 1, 2));
        let (tri, idx) = r.extents(&h);
        assert_eq!(tri, h.data_base() + 8..h.data_base() + 12);
        assert_eq!(idx, h.vertex_index_base() + 2..h.vertex_index_base() + 4);
        assert_eq!(triangle(5 | 6 << 7 | 127 << 14 | 0xFFE0_0000), [5, 6, 127]);
    }

    #[test]
    fn header_and_object_from_title_memory() {
        let mut mem = FakeMemory::default();
        let buffer = 0x4000_0000usize;
        mem.put_u32(buffer, 0x0002_0021).unwrap();
        mem.put_u32(buffer + 4, 7).unwrap();
        assert_eq!(read_header(&mem, buffer).unwrap(), MeshletHeader { count: 0x2_0021 & MESHLET_COUNT_MASK, vertex_index_dwords: 7 });
        let (geom, wrapper, head, object) = (0x5000_0000usize, 0x5100_0000usize, 0x5200_0000usize, 0x5300_0000u64);
        mem.put_u64(geom + 0x40, wrapper as u64).unwrap();
        mem.put_u64(wrapper, head as u64).unwrap();
        mem.put_u64(head + 0x28, object).unwrap();
        assert_eq!(meshlet_buffer_object(&mem, geom).unwrap(), object as usize);
        mem.put_u64(head + 0x28, 0).unwrap();
        assert!(meshlet_buffer_object(&mem, geom).is_err());
    }

    #[test]
    fn group_count_against_title_blocks() {
        let h = |count| MeshletHeader { count, vertex_index_dwords: 0 };
        // the title passes ceil(n/32) blocks; M = n is consistent
        for n in [1u32, 31, 32, 33, 64, 0x7FFF] {
            let g = group_count(&h(n), meshlet_groups(n));
            assert_eq!(g.groups, n, "groups = M, never the block count");
            assert!(g.consistent, "{n}");
        }
        let g = group_count(&h(33), 1);
        assert!(!g.consistent);
        let before = inconsistent_group_counts();
        note_group_count(&g);
        assert_eq!(inconsistent_group_counts(), before + 1);
        // 17-bit counts beyond the title's 15-bit wrapper field
        assert_eq!(group_count(&h(0x1_0000), 0x800).groups, 0x1_0000);
        assert!(group_count(&h(0x1_0000), 0x800).consistent);
    }

    #[test]
    fn ranges_split_only_above_the_limit() {
        assert_eq!(group_ranges(100, 65535, 1 << 22).unwrap(), [(0, 100)]);
        assert_eq!(group_ranges(65535, 65535, 1 << 22).unwrap(), [(0, 65535)]);
        assert_eq!(group_ranges(0x1_FFFF, 65535, 1 << 22).unwrap(), [(0, 65535), (65535, 65535), (131070, 1)]);
        assert!(group_ranges(0, 65535, 1).unwrap().is_empty());
        assert!(group_ranges(5, 0, 1).is_err());
    }

    fn rdp_layout() -> PushLayout {
        // RDP: [user 0..8 @0, meshlet_base @9] (r385 report 1.5)
        PushLayout {
            dwords: 10,
            fields: vec![PushField { name: "user".into(), at: 0, dwords: 9 }, PushField { name: "meshlet_base".into(), at: 9, dwords: 1 }],
        }
    }

    #[test]
    fn push_packing_clears_the_list_bit_and_sets_the_base() {
        let user: Vec<u32> = (0..9).map(|k| 0x100 + k).collect();
        let p = pack_push(&rdp_layout(), &user, &[(8, 1 << 28)], 0).unwrap();
        assert_eq!(&p.words[..9], &user[..]);
        assert_eq!((p.words[9], p.meshlet_base_at), (0, 9));
        assert!(p.cleared.is_empty());
        let mut listed = user.clone();
        listed[8] |= 1 << 28 | 0x3FF;
        let p = pack_push(&rdp_layout(), &listed, &[(8, 1 << 28)], 70_000).unwrap();
        assert_eq!(p.words[8], 0x108 | 0x3FF, "only the selector bit is cleared");
        assert_eq!(p.cleared, [(8, 1 << 28)]);
        assert_eq!(p.words[9], 70_000);
        // skin: [user 0..7, meshlet_base @8, buffer_stride_3 @9]
        let skin = PushLayout {
            dwords: 10,
            fields: vec![
                PushField { name: "user".into(), at: 0, dwords: 8 },
                PushField { name: "meshlet_base".into(), at: 8, dwords: 1 },
                PushField { name: "buffer_stride_3".into(), at: 9, dwords: 1 },
            ],
        };
        let p = pack_push(&skin, &[1; 8], &[], 3).unwrap();
        assert_eq!(p.words, [1, 1, 1, 1, 1, 1, 1, 1, 3, 0]);
        assert!(pack_push(&rdp_layout(), &[0; 10], &[], 0).is_err(), "more user dwords than the field");
        assert!(pack_push(&rdp_layout(), &[0; 9], &[(9, 1)], 0).is_err(), "required-zero dword outside the field");
        let no_base = PushLayout { dwords: 9, fields: vec![PushField { name: "user".into(), at: 0, dwords: 9 }] };
        assert!(pack_push(&no_base, &[0; 9], &[], 0).is_err());
    }

    #[test]
    fn declares_are_mesh_reads_once_per_object() {
        let d = read_declares(0, &[0x10, 0, 0x20, 0x10]);
        assert_eq!(d.len(), 2);
        assert!(d.iter().all(|op| op.access == Access::Native(NativeAccess::MeshShaderRead) && op.range == Range::Whole && op.lane == 0));
        let state = NativeAccess::MeshShaderRead.state();
        assert!(state.stage.contains(vk::PipelineStageFlags2::MESH_SHADER_EXT));
        assert!(!state.is_write());
    }
}
