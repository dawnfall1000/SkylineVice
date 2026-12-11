//! Source-pinned TAA2/U CFG specialization. No native resource or initialization is fabricated.
//! See the original-ELF recipe in temporal_access_evidence/FIX-PLAN.md.
use crate::decode::{Enc, Program};
use crate::reflect::{ReflectOptions, StorageImageFormat};
use crate::{Comp, DescKind, Descriptor, Lowered, Options, ResourcePath, Stage, StageInput};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub const TRANSFORM: &str = "taa2-original-cfg-typed-v3";
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TemporalVariant {
    pub integer_output: bool,
    pub optional_history: bool,
    pub entity_enabled: bool,
    pub current_entity_inputs: bool,
    pub packed_history_black: bool,
}
impl TemporalVariant {
    pub fn from_a(a: &[u8]) -> Result<Self> {
        ensure!(
            a.len() == 208,
            "temporal A must be exactly 208 immutable bytes"
        );
        let word = |at| u32::from_le_bytes(a[at..at + 4].try_into().expect("checked A extent"));
        let entity_enabled = word(0x48) != 0;
        Ok(Self {
            integer_output: word(0x68) != 0,
            optional_history: word(0xa4) != 0,
            entity_enabled,
            current_entity_inputs: entity_enabled && word(0x60) == 0,
            packed_history_black: entity_enabled && word(0x64) != 0,
        })
    }
}

/// Supplied by the mounted-readiness owner, never reconstructed from a pass pointer or ordinal.
/// Retain this Arc together with the owner's actual catalogue/readiness lease through recording.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MountedTemporalReadiness {
    pub archive: String,
    pub member: String,
    pub effect: String,
    pub technique: u32,
    pub relative_recipe: u32,
    pub mount_generation: u64,
    pub readiness_publication: u64,
    pub stage_metadata_sha256: String,
}
/// Pins the real readiness owner's publication, not just its numeric address/generation.
/// The constructor's owner must be the actual mounted catalogue/readiness lease.
pub struct MountedTemporalLease {
    identity: MountedTemporalReadiness,
    _owner: Arc<dyn std::any::Any + Send + Sync>,
}
impl MountedTemporalLease {
    pub fn new<T: std::any::Any + Send + Sync>(
        identity: MountedTemporalReadiness,
        owner: Arc<T>,
    ) -> Self {
        Self {
            identity,
            _owner: owner,
        }
    }
    pub fn identity(&self) -> &MountedTemporalReadiness {
        &self.identity
    }
}
impl std::fmt::Debug for MountedTemporalLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.identity.fmt(f)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceIdentity {
    pub epoch: u64,
    /// Digest of the logical device's final enabled feature mask, NOT physical support.
    pub enabled_features_sha256: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackedHistoryBinding {
    Unused,
    RealUintPair,
    ExistingFloatBlack,
}
/// The CPU binder attests its same-publication A snapshot and selected packed-history route.
/// This is NOT a view/lifetime/initialization proof; the consumer still obtains those atomically.
#[derive(Clone, Debug)]
pub struct TemporalBindingPublication {
    pub publication: u64,
    pub constant_a_sha256: String,
    pub variant: TemporalVariant,
    pub packed_history: PackedHistoryBinding,
}
impl TemporalBindingPublication {
    pub fn new(
        publication: u64,
        a: &[u8; 208],
        packed_history: PackedHistoryBinding,
    ) -> Result<Self> {
        ensure!(publication != 0, "missing CPU binding publication");
        Ok(Self {
            publication,
            constant_a_sha256: sha(a),
            variant: TemporalVariant::from_a(a)?,
            packed_history,
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewFormatRequirement {
    /// Reuses the sole shared format enum; for sampled views this does not select storage emission.
    Exact(StorageImageFormat),
    Rgba8Unorm,
    Rgba16Float,
    /// Consumer validates the selected Float primary format; integer history is RGB9E5 Float
    /// over the same mutable R32_UINT backing, except producer-selected scene fallback on reset.
    PrimaryHistoryFloat,
    PrimaryOutputFloat,
    /// Exact source-selected DEPTH-only view with Float numeric class, not COLOR or STENCIL.
    /// Recorder proves input176+08 / BF1A428 owner, format, subresource, initialization,
    /// generation, dependencies and GPU lifetime; combined backing alone is insufficient.
    DepthAspectFloat,
    StencilAspectUint,
    /// Float sampling only, NOT permission to bind an arbitrary Float-compatible view.
    /// The recorder must match the actual source-selected owner lease, format, generation,
    /// initialization and lifetime. Main USER2+0x50 selects the real R8_UNORM history bank
    /// or, on reset, the existing opaque-black default owner (never a fabricated image).
    /// That selection follows fresh raw A64 / effective copied input3D, even when entity
    /// disabling canonicalizes packed_history_black away and reset/live share a pipeline.
    SourceSelectedFloat,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatProof {
    pub source: ResourcePath,
    pub comp: Comp,
    pub storage_format: Option<StorageImageFormat>,
    /// Parsed from the actual final OpTypeImage, checked against the selected recipe.
    pub emitted_image_format: u32,
    pub effective_view: ViewFormatRequirement,
    /// Source-proved role. The recorder must prove the real effective view, aspect and generation.
    pub role: &'static str,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessSummary {
    pub descriptor_loads: u32,
    pub queries: u32,
    pub texel_reads: u32,
    pub writes: u32,
    pub buffer_reads: u32,
    pub buffer_writes: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredBinding {
    pub descriptor: Descriptor,
    pub access: AccessSummary,
    pub format_proof: Option<FormatProof>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinalAccess {
    pub word_offset: usize,
    pub opcode: u16,
    pub set: u32,
    pub binding: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingRemap {
    pub source: ResourcePath,
    pub original_set: u32,
    pub original_binding: u32,
    pub native_set: u32,
    pub native_binding: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PcRelocation {
    pub original_pc: u32,
    pub specialized_pc: u32,
    pub original_mnemonic: &'static str,
    pub unchanged_bytes: bool,
    pub original_branch_target: Option<u32>,
    pub specialized_branch_target: Option<u32>,
    pub black_x_substitution: bool,
    pub taken_decision: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporalIdentity {
    pub source_sha256: String,
    pub metadata_sha256: String,
    pub transform: &'static str,
    pub transformed_sha256: String,
    pub module_sha256: String,
    pub manifest_sha256: String,
    /// Full shape/readiness/device/options identity; resource generations remain per-record proofs.
    pub cache_sha256: String,
}
/// Immutable selected module, final actual access/layout receipts and retained readiness identity.
/// Accessors intentionally do not permit changing SPIR-V independently of the manifest.
#[derive(Debug)]
pub struct SelectedTemporalProgram {
    lowered: Lowered,
    identity: TemporalIdentity,
    variant: TemporalVariant,
    a: Option<[u8; 208]>,
    readiness: Arc<MountedTemporalLease>,
    device: DeviceIdentity,
    required: Vec<RequiredBinding>,
    accesses: Vec<FinalAccess>,
    remap: Vec<BindingRemap>,
    relocation: Vec<PcRelocation>,
    recipe: Recipe,
}
impl SelectedTemporalProgram {
    pub fn lowered(&self) -> &Lowered {
        &self.lowered
    }
    pub fn identity(&self) -> &TemporalIdentity {
        &self.identity
    }
    pub fn variant(&self) -> TemporalVariant {
        self.variant
    }
    pub fn constant_a(&self) -> Option<&[u8; 208]> {
        self.a.as_ref()
    }
    pub fn readiness(&self) -> &Arc<MountedTemporalLease> {
        &self.readiness
    }
    pub fn required_bindings(&self) -> &[RequiredBinding] {
        &self.required
    }
    pub fn accesses(&self) -> &[FinalAccess] {
        &self.accesses
    }
    pub fn original_to_native(&self) -> &[BindingRemap] {
        &self.remap
    }
    pub fn pc_relocations(&self) -> &[PcRelocation] {
        &self.relocation
    }
    /// Call immediately before recording, alongside variant/A and atomic resource proofs.
    pub fn verify_context(
        &self,
        mounted: &MountedTemporalLease,
        device: &DeviceIdentity,
    ) -> Result<()> {
        ensure!(
            self.readiness.identity == mounted.identity
                && Arc::ptr_eq(&self.readiness._owner, &mounted._owner),
            "temporal mounted readiness publication/owner changed"
        );
        ensure!(
            self.device == *device,
            "temporal logical-device epoch/features changed"
        );
        Ok(())
    }
    /// Use for a cached pipeline and freshly published A. Raw numeric lanes are never rewritten.
    /// This checks the packed-history route only, not optional sampled USER2+0x50's owner.
    /// The recorder must independently prove that source selection for every fresh A/publication,
    /// including entity-disabled reset/live cache hits; see SourceSelectedFloat.
    pub fn verify_variant(&self, a: &[u8], publication: &TemporalBindingPublication) -> Result<()> {
        ensure!(
            self.recipe.main(),
            "this temporal recipe does not consume A; validate its real B/local constants in the recorder"
        );
        let actual = TemporalVariant::from_a(a)?;
        ensure!(
            publication.publication != 0 && publication.constant_a_sha256 == sha(a),
            "temporal A/CPU binding publication mismatch"
        );
        ensure!(
            publication.variant == actual,
            "temporal A/CPU binding variant mismatch"
        );
        ensure!(
            self.recipe.canonical(actual) == self.variant,
            "temporal cached variant/A mismatch"
        );
        if self.recipe.main() {
            let expected = if !actual.entity_enabled {
                PackedHistoryBinding::Unused
            } else if actual.packed_history_black {
                PackedHistoryBinding::ExistingFloatBlack
            } else {
                PackedHistoryBinding::RealUintPair
            };
            ensure!(
                publication.packed_history == expected,
                "temporal packed history CPU binding route mismatch"
            );
        }
        Ok(())
    }
    /// An uncached result's upload must be the exact original immutable snapshot.
    pub fn verify_bound_a(&self, a: &[u8], publication: &TemporalBindingPublication) -> Result<()> {
        self.verify_variant(a, publication)?;
        ensure!(
            Some(a) == self.a.as_ref().map(|a| a.as_slice()),
            "temporal selected/uploaded A bytes differ"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recipe {
    Resolve,
    Upscale,
    Pack,
    Unpack,
    Prepare,
    Sharpen,
}
impl Recipe {
    fn main(self) -> bool {
        matches!(self, Self::Resolve | Self::Upscale)
    }
    fn relative(self) -> u32 {
        match self {
            Self::Resolve | Self::Upscale => 0,
            Self::Pack => 1,
            Self::Unpack => 2,
            Self::Prepare => 6,
            Self::Sharpen => 8,
        }
    }
    fn canonical(self, v: TemporalVariant) -> TemporalVariant {
        if self.main() {
            v
        } else {
            TemporalVariant::default()
        }
    }
    fn workgroup(self) -> [u32; 3] {
        if matches!(self, Self::Pack | Self::Unpack) {
            [16, 16, 1]
        } else {
            [8, 8, 1]
        }
    }
}
/// Canonical digest covers every StageInput metadata field (including register order), but no payload.
/// The transform version pins this serialization; callers use this helper for their mounted receipt.
pub fn metadata_sha256(input: &StageInput<'_>) -> String {
    let mut m = input.clone();
    m.code = &[];
    sha(format!("{m:?}").as_bytes())
}
fn unsupported(reason: String) -> anyhow::Error {
    crate::Unsupported {
        pc: 0,
        enc: None,
        mnemonic: "temporal-source",
        reason,
    }
    .into()
}
fn source_requirement(condition: bool, reason: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(unsupported(reason.into()))
    }
}
fn identify(input: &StageInput<'_>) -> Result<Recipe> {
    source_requirement(
        input.stage == Stage::Compute && input.key.family == 5,
        "Unsupported temporal stage/family",
    )?;
    let digest = sha(input.code);
    let (recipe, ordinal, bytes) = match digest.as_str() {
        "80b51588d62a37ebad82ba7d50ce778f8e1976c58f775931ac87f3e31fea8b5e" => {
            (Recipe::Resolve, 2640, 7760)
        }
        "d373ba76f6febe93708cae32646e8055f4b38fd001ff06aeee47a04c50b24eb6" => {
            (Recipe::Upscale, 2646, 14688)
        }
        "408f72d638cba0d22d142140a2725244848df90dc8632be36a8ba9fe65d2b828" => {
            (Recipe::Pack, 2641, 1104)
        }
        "2a821e177c0ad40b5697ab5ab4cdeb9d13e9795f4788270ce2e286d354e323ff" => {
            (Recipe::Unpack, 2642, 736)
        }
        "17c14bdb4dad2d6e84c646630e7630994816c14216d230cffb81a60dbbc833ef" => {
            (Recipe::Prepare, 2644, 1472)
        }
        "1a1daad107201317a65137fa91803f3c109889bb45cd463381553c2c38a3cf0b" => {
            (Recipe::Sharpen, 2645, 896)
        }
        _ => {
            return Err(unsupported(format!(
                "unproved temporal source {digest}; reference ordinals do not admit live stages"
            )));
        }
    };
    source_requirement(
        input.key.ordinal == ordinal && input.code.len() == bytes && input.wave32 == recipe.main(),
        "Unsupported temporal source metadata",
    )?;
    source_requirement(
        input.compute.as_ref().map(|c| c.workgroup) == Some(recipe.workgroup()),
        "Unsupported temporal workgroup",
    )?;
    let expected_metadata = match recipe {
        Recipe::Resolve => "0fa57a9b3ef4e4fba27a9501f3a4b7031f79bf773b229134dc312277dd247c5b",
        Recipe::Upscale => "029d5e50336193b23be00ee6d2f59ccbd0894b0fa3fcef7cf6be9b0d30bbbb18",
        Recipe::Pack => "3fa943dbf804c97641713e8fd5445541435d6277097caec93c7fdbb11f45a8fd",
        Recipe::Unpack => "cffce30ffbb645bd09ecbb7ce04626e8cc00161a2c6a35608cfd0bc22b398aa1",
        Recipe::Prepare => "c7650920cf8d498d2789aceb115029a5dd7e18b4be4318508657b0b465925702",
        Recipe::Sharpen => "269c5d57e066052e0e965ad369c0e957353bc1b211ccdc19c8d8dba7eb0a5ef4",
    };
    source_requirement(
        metadata_sha256(input) == expected_metadata,
        "Unsupported temporal exact dispatch/user-data metadata",
    )?;
    Ok(recipe)
}

// Only these original scalar edges are CPU-uniform. Optional true retains its lane VCC test.
fn decisions(recipe: Recipe, v: TemporalVariant) -> BTreeMap<u32, bool> {
    let mut d = BTreeMap::new();
    if !recipe.main() {
        return d;
    }
    let (optional, tail, integer, entity, current) = if recipe == Recipe::Resolve {
        (0xda4, 0x1b04, 0x1b2c, [0x1734, 0x1968], [0x1818, 0x1a18])
    } else {
        (0x16f0, 0x359c, 0x35c4, [0x31cc, 0x3400], [0x32b0, 0x34b0])
    };
    if !v.optional_history {
        d.insert(optional, true);
    }
    d.insert(tail, !v.optional_history);
    d.insert(integer, !v.integer_output);
    for pc in entity {
        d.insert(pc, !v.entity_enabled);
    }
    for pc in current {
        d.insert(pc, !v.current_entity_inputs);
    }
    d
}
fn is_branch(i: &crate::decode::Inst) -> bool {
    i.enc == Enc::SOPP && (i.name == "s_branch" || i.name.starts_with("s_cbranch"))
}

/// Compact reachable original instructions and relocate EVERY retained branch, including backedges.
/// Black-X uses one predicated v_mov_b32, preserving the original image result's EXEC write mask.
/// Both the valid black texel and original OOB result have identical raw X=0; address calculations
/// remain stock. No query or integer descriptor survives those substituted image instructions.
fn specialize(
    p: &Program,
    recipe: Recipe,
    v: TemporalVariant,
) -> Result<(Vec<u8>, Vec<PcRelocation>)> {
    let d = decisions(recipe, v);
    let edges: &[(u32, &str, u32)] = match recipe {
        Recipe::Resolve => &[
            (0xda4, "s_cbranch_vccz", 0x1120),
            (0x1b04, "s_cbranch_scc0", 0x1b1c),
            (0x1b2c, "s_cbranch_scc0", 0x1bc0),
            (0x1734, "s_cbranch_scc0", 0x1918),
            (0x1968, "s_cbranch_scc0", 0x1ac8),
            (0x1818, "s_cbranch_scc1", 0x1954),
            (0x1a18, "s_cbranch_scc1", 0x1aec),
        ],
        Recipe::Upscale => &[
            (0x16f0, "s_cbranch_vccz", 0x2cb4),
            (0x359c, "s_cbranch_scc0", 0x35b4),
            (0x35c4, "s_cbranch_scc0", 0x3658),
            (0x31cc, "s_cbranch_scc0", 0x33b0),
            (0x3400, "s_cbranch_scc0", 0x3560),
            (0x32b0, "s_cbranch_scc1", 0x33ec),
            (0x34b0, "s_cbranch_scc1", 0x3584),
        ],
        _ => &[],
    };
    for &(pc, name, target) in edges {
        ensure!(
            p.ins.iter().any(|i| i.pc == pc
                && i.enc == Enc::SOPP
                && i.nw == 1
                && i.name == name
                && i.branch_target() == target),
            "temporal proved original branch bytes mismatch at {pc:x}"
        );
    }
    ensure!(
        !p.ins.iter().any(|i| matches!(
            i.name,
            "s_getpc_b64" | "s_setpc_b64" | "s_swappc_b64" | "s_call_b64"
        )),
        "Unsupported temporal PC-relative source"
    );
    let mut reachable = BTreeSet::new();
    let mut todo = vec![0usize];
    while let Some(ix) = todo.pop() {
        if !reachable.insert(ix) {
            continue;
        }
        let i = p
            .ins
            .get(ix)
            .context("temporal flow falls off instructions")?;
        if is_branch(i) {
            let taken = p
                .index_of(i.branch_target())
                .context("temporal invalid original branch target")?;
            match d.get(&i.pc) {
                Some(true) => todo.push(taken),
                Some(false) => todo.push(ix + 1),
                None => {
                    todo.push(taken);
                    if i.name != "s_branch" {
                        todo.push(ix + 1);
                    }
                }
            }
        } else if !matches!(i.name, "s_endpgm" | "s_trap") {
            todo.push(ix + 1);
        }
    }
    let black_pcs: &[u32] = if v.packed_history_black && recipe.main() {
        if recipe == Recipe::Resolve {
            &[0x1788, 0x19b8]
        } else {
            &[0x3220, 0x3450]
        }
    } else {
        &[]
    };
    let mut replacements: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &ix in &reachable {
        let i = &p.ins[ix];
        let words = if black_pcs.contains(&i.pc) {
            let expected = if matches!(i.pc, 0x1788 | 0x3220) {
                0x0003_0504
            } else {
                0x0001_0909
            };
            ensure!(
                i.name == "image_load" && i.nw == 2 && i.w[0] == 0xf000_0108 && i.w[1] == expected,
                "temporal black-X original load bytes mismatch"
            );
            // MIMG VDATA[15:8], V_MOV_B32 VDST[24:17], inline integer zero source128.
            let dst = (i.w[1] >> 8) & 255;
            vec![0x7e00_0280 | (dst << 17)]
        } else if let Some(taken) = d.get(&i.pc) {
            if *taken {
                vec![0xbf82_0000]
            } else {
                vec![0xbf80_0000]
            }
        } else {
            i.w[..usize::from(i.nw)].to_vec()
        };
        replacements.insert(i.pc, words);
    }
    let mut pcs = BTreeMap::new();
    let mut byte = 0u32;
    for (old, words) in &replacements {
        pcs.insert(*old, byte);
        byte += 4 * words.len() as u32;
    }
    let mut out = Vec::new();
    let mut reloc = Vec::new();
    for &ix in &reachable {
        let i = &p.ins[ix];
        let pc = pcs[&i.pc];
        let mut words = replacements[&i.pc].clone();
        let old_target = is_branch(i).then(|| i.branch_target());
        let new_target = if is_branch(i) && d.get(&i.pc) != Some(&false) {
            let target = *pcs
                .get(&i.branch_target())
                .context("temporal target removed while branch remains")?;
            let delta = (i64::from(target) - i64::from(pc) - 4) / 4;
            ensure!(
                (i16::MIN as i64..=i16::MAX as i64).contains(&delta),
                "temporal branch relocation overflow"
            );
            words[0] = (words[0] & 0xffff_0000) | u32::from(delta as i16 as u16);
            Some(target)
        } else {
            None
        };
        out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        let unchanged_bytes = words.as_slice() == &i.w[..usize::from(i.nw)];
        ensure!(
            is_branch(i) || black_pcs.contains(&i.pc) || unchanged_bytes,
            "temporal unselected numeric instruction changed"
        );
        reloc.push(PcRelocation {
            original_pc: i.pc,
            specialized_pc: pc,
            original_branch_target: old_target,
            specialized_branch_target: new_target,
            black_x_substitution: black_pcs.contains(&i.pc),
            taken_decision: d.get(&i.pc).copied(),
            original_mnemonic: i.name,
            unchanged_bytes,
        });
    }
    let decoded = crate::decode::decode_program_general(&out)?;
    crate::cfg::build(&decoded)?;
    for r in &reloc {
        if let Some(target) = r.specialized_branch_target {
            ensure!(
                decoded.index_of(target).is_some(),
                "temporal relocated target not an instruction"
            );
            ensure!(
                decoded.ins[decoded
                    .index_of(r.specialized_pc)
                    .context("relocated pc missing")?]
                .branch_target()
                    == target,
                "temporal relocation decode mismatch"
            );
        }
    }
    Ok((out, reloc))
}
fn format_options(recipe: Recipe) -> ReflectOptions {
    use StorageImageFormat::*;
    let mut r = ReflectOptions::default();
    let mut uint = |user, byte| {
        r.comp_hints
            .insert(ResourcePath::user(user, byte).key(), Comp::Uint);
    };
    match recipe {
        Recipe::Resolve | Recipe::Upscale => {
            for b in [0x10, 0x30, 0xf0, 0x250] {
                uint(2, b);
            }
            uint(0, 0xc0);
        }
        Recipe::Pack => {
            uint(2, 0x40);
            uint(2, 0x60);
        }
        Recipe::Unpack => {
            uint(2, 0);
            uint(2, 0x20);
        }
        _ => {}
    }
    let formats: &[(u32, StorageImageFormat)] = match recipe {
        Recipe::Resolve | Recipe::Upscale => {
            &[(0x230, R8Unorm), (0x250, R32Uint), (0x1f0, Rg8Unorm)]
        }
        Recipe::Pack => &[(0x40, R16Uint), (0x60, R8Uint)],
        Recipe::Unpack => &[(0x60, Rg8Unorm)],
        Recipe::Prepare => &[(0xc0, R8Unorm)],
        Recipe::Sharpen => &[],
    };
    for &(byte, format) in formats {
        r.storage_formats
            .insert(ResourcePath::user(2, byte).key(), format);
    }
    r
}
fn proof(recipe: Recipe, descriptor: &Descriptor, r: &ReflectOptions) -> Option<FormatProof> {
    let comp = match descriptor.kind {
        DescKind::SampledImage { comp, .. } | DescKind::StorageImage { comp, .. } => comp,
        _ => return None,
    };
    let p = &descriptor.source;
    let role = if recipe.main() {
        match (p.user_sgpr, p.byte) {
            (0, 0xc0) => "common AAB0CCB1 Uint stencil-only selected producer view",
            (2, 0x10) => "BF6DF40 Uint stencil-only view",
            (2, 0x70) => "Float DEPTH-only input176+08 / BF1A428 source-selected owner view",
            (2, 0x30) => "R16_UINT packed history X",
            (2, 0xf0) => "R8_UINT packed history X",
            (2, 0x250) => {
                "R32_UINT packed RGB9E5 bits; same mutable backing as Float sampled alias"
            }
            (2, 0x1b0) => "Float previous primary; integer mode RGB9E5 sampled alias, not Uint",
            (2, 0x150) => "R8_UNORM scene gather; misleading Uint symbol stays Float",
            (2, 0x50) => {
                "Float optional history X; consumer must match actual real R8_UNORM history or reset existing opaque-black default owner lease using fresh raw A64, independently of entity canonicalization"
            }
            (2, 0x1f0) => "RG8_UNORM unconditional last-binder nested output",
            (2, 0x230) => "R8_UNORM optional history output",
            _ => "unchanged source-selected Float image; consumer proves exact effective format",
        }
    } else {
        match (recipe, p.byte) {
            (Recipe::Pack, 0x40) => "R16_UINT packed entity output",
            (Recipe::Pack, 0x60) => "R8_UINT packed entity output",
            (Recipe::Unpack, 0) => "R16_UINT packed entity input",
            (Recipe::Unpack, 0x20) => "R8_UINT packed entity input",
            (Recipe::Unpack, 0x60) => "RG8_UNORM unpacked entity output",
            (Recipe::Prepare, 0xc0) => "R8_UNORM prepared render history output",
            (Recipe::Prepare, 0x20) => {
                "Float DEPTH-only input176+08 / BF1A428 source-selected owner view"
            }
            _ => "unchanged source-selected Float image; consumer proves exact effective format",
        }
    };
    use StorageImageFormat as F;
    use ViewFormatRequirement as V;
    let storage_format = r.storage_formats.get(&p.key()).copied();
    let effective_view = if let Some(format) = storage_format {
        V::Exact(format)
    } else if recipe.main() {
        match (p.user_sgpr, p.byte) {
            (0, 0xc0) | (2, 0x10) => V::StencilAspectUint,
            (2, 0x70) => V::DepthAspectFloat,
            (2, 0x30) => V::Exact(F::R16Uint),
            (2, 0xf0) => V::Exact(F::R8Uint),
            (2, 0x150) | (2, 0x190) => V::Exact(F::R8Unorm),
            // This sampled source can be the existing opaque-black default on reset.
            // Storage230 is still exactly R8_UNORM via storage_formats above. Universal
            // source-selection proof avoids losing raw A64 when entity is disabled.
            (2, 0x50) => V::SourceSelectedFloat,
            (2, 0x90) | (2, 0x170) | (2, 0x1d0) => V::Rgba8Unorm,
            (2, 0xb0) => V::Exact(F::Rg8Unorm),
            (2, 0x270) => V::Rgba16Float,
            (2, 0x210) => V::PrimaryOutputFloat,
            (2, 0x1b0) => V::PrimaryHistoryFloat,
            _ => V::SourceSelectedFloat,
        }
    } else {
        match (recipe, p.user_sgpr, p.byte) {
            (Recipe::Pack, 2, 0) | (Recipe::Unpack, 2, 0x40) => V::Rgba8Unorm,
            (Recipe::Pack, 2, 0x20) => V::Exact(F::Rg8Unorm),
            (Recipe::Unpack, 2, 0) => V::Exact(F::R16Uint),
            (Recipe::Unpack, 2, 0x20) => V::Exact(F::R8Uint),
            (Recipe::Prepare, 2, 0xa0) => V::Rgba8Unorm,
            (Recipe::Prepare, 2, 0x20) => V::DepthAspectFloat,
            _ => V::SourceSelectedFloat,
        }
    };
    Some(FormatProof {
        source: p.clone(),
        comp,
        storage_format,
        emitted_image_format: 0,
        effective_view,
        role,
    })
}

/// Inspect final instructions, not inferred original dmask/write metadata. Queries and descriptor
/// loads are retained even when there is no texel read. No final module is edited after this scan.
fn actual_accesses(
    lowered: &Lowered,
    recipe: Recipe,
    reflection: &ReflectOptions,
) -> Result<(Vec<RequiredBinding>, Vec<FinalAccess>)> {
    use crate::builder::op;
    let words = &lowered.spirv;
    ensure!(words.len() >= 5, "short temporal module");
    let mut instructions = Vec::new();
    let mut at = 5;
    while at < words.len() {
        let n = (words[at] >> 16) as usize;
        ensure!(n > 0 && at + n <= words.len(), "malformed temporal module");
        instructions.push((at, words[at] as u16, &words[at + 1..at + n]));
        at += n;
    }
    let mut sets = BTreeMap::new();
    let mut bindings = BTreeMap::new();
    for &(_, opc, a) in &instructions {
        if opc == op::DECORATE && a.len() >= 3 {
            if a[1] == 34 {
                sets.insert(a[0], a[2]);
            }
            if a[1] == 33 {
                bindings.insert(a[0], a[2]);
            }
        }
    }
    let mut roots = BTreeMap::new();
    for (id, binding) in bindings {
        roots.insert(
            id,
            (*sets.get(&id).context("descriptor missing set")?, binding),
        );
    }
    let mut required: Vec<_> = lowered
        .descriptors
        .iter()
        .map(|d| RequiredBinding {
            descriptor: d.clone(),
            access: AccessSummary::default(),
            format_proof: proof(recipe, d, reflection),
        })
        .collect();
    let types: BTreeMap<u32, (u16, &[u32])> = instructions
        .iter()
        .filter_map(|&(_, opc, a)| {
            if matches!(opc, 21..=32) && !a.is_empty() {
                Some((a[0], (opc, a)))
            } else {
                None
            }
        })
        .collect();
    fn image_type<'a>(
        types: &BTreeMap<u32, (u16, &'a [u32])>,
        mut ty: u32,
    ) -> Result<Option<&'a [u32]>> {
        for _ in 0..8 {
            let Some(&(opc, a)) = types.get(&ty) else {
                return Ok(None);
            };
            match opc {
                25 => {
                    ensure!(a.len() >= 8, "short image type");
                    return Ok(Some(a));
                }
                32 => {
                    ensure!(a.len() >= 3, "short pointer type");
                    ty = a[2];
                }
                27 | 28 | 29 => {
                    ensure!(a.len() >= 2, "short aggregate image type");
                    ty = a[1];
                }
                _ => return Ok(None),
            }
        }
        bail!("cyclic image type")
    }
    for &(_, opc, a) in &instructions {
        if opc == 55 {
            ensure!(
                image_type(&types, a[0])?.is_none(),
                "Unsupported descriptor function parameter in temporal final module"
            );
        }
        if opc != op::VARIABLE || a.len() < 3 {
            continue;
        }
        let Some(&(set, binding)) = roots.get(&a[1]) else {
            continue;
        };
        let b = required
            .iter_mut()
            .find(|r| r.descriptor.set == set && r.descriptor.binding == binding)
            .context("declared descriptor absent from layout")?;
        if let Some(p) = &mut b.format_proof {
            let image =
                image_type(&types, a[0])?.context("image descriptor has no actual OpTypeImage")?;
            let &(numeric_op, numeric) = types
                .get(&image[1])
                .context("missing sampled numeric type")?;
            let comp = match numeric_op {
                22 if numeric.get(1) == Some(&32) => Comp::Float,
                21 if numeric.get(1) == Some(&32) && numeric.get(2) == Some(&0) => Comp::Uint,
                21 if numeric.get(1) == Some(&32) && numeric.get(2) == Some(&1) => Comp::Sint,
                _ => bail!("Unsupported actual temporal sampled type"),
            };
            let expected = reflection
                .comp_hints
                .get(&p.source.key())
                .copied()
                .unwrap_or(Comp::Float);
            ensure!(
                comp == expected && comp == p.comp,
                "temporal actual image numeric type/selected proof mismatch"
            );
            ensure!(
                image[7] == p.storage_format.map(|f| f.spirv_format()).unwrap_or(0),
                "temporal actual image format/selected proof mismatch"
            );
            ensure!(
                image[2] == 1 && image[4] == 0 && image[5] == 0,
                "temporal actual image shape mismatch"
            );
            ensure!(
                image[6]
                    == if matches!(b.descriptor.kind, DescKind::StorageImage { .. }) {
                        2
                    } else {
                        1
                    },
                "temporal actual sampled/storage class mismatch"
            );
            p.comp = comp;
            p.emitted_image_format = image[7];
        }
    }
    let mut accesses = Vec::new();
    let mut provenance = roots.clone();
    for &(offset, opc, a) in &instructions {
        ensure!(opc != 60, "Unsupported temporal final image-texel pointer");
        if matches!(opc, 227..=242) {
            let pointer = if opc == 228 { a.first() } else { a.get(2) };
            ensure!(
                !pointer.is_some_and(|id| provenance.contains_key(id)),
                "Unsupported temporal descriptor atomic; do not omit it from the access manifest"
            );
        }
        let use_id = match opc {
            op::LOAD if a.len() >= 3 => Some(a[2]),
            op::STORE if a.len() >= 2 => Some(a[0]),
            op::IMAGE_WRITE if a.len() >= 3 => Some(a[0]),
            87..=98 | 100..=107 if a.len() >= 3 => Some(a[2]),
            _ => None,
        };
        if matches!(opc, 87..=107) {
            ensure!(
                use_id.and_then(|id| provenance.get(&id)).is_some(),
                "unresolved temporal actual image-operation provenance at word {offset}"
            );
        }
        if let Some((set, binding)) = use_id.and_then(|id| provenance.get(&id)).copied() {
            let b = required
                .iter_mut()
                .find(|r| r.descriptor.set == set && r.descriptor.binding == binding)
                .context("actual descriptor absent from reflected layout")?;
            let image = matches!(
                b.descriptor.kind,
                DescKind::SampledImage { .. }
                    | DescKind::StorageImage { .. }
                    | DescKind::Sampler { .. }
            );
            match opc {
                op::LOAD if image => b.access.descriptor_loads += 1,
                op::LOAD => b.access.buffer_reads += 1,
                op::STORE => b.access.buffer_writes += 1,
                op::IMAGE_WRITE => b.access.writes += 1,
                101..=107 => b.access.queries += 1,
                87..=98 => b.access.texel_reads += 1,
                _ => {}
            }
            accesses.push(FinalAccess {
                word_offset: offset,
                opcode: opc,
                set,
                binding,
            });
        }
        // Propagate descriptor provenance through exactly the forms emitted for these stages.
        if matches!(
            opc,
            op::LOAD | op::ACCESS_CHAIN | 66 | 83 | op::SAMPLED_IMAGE | 100
        ) && a.len() >= 3
        {
            if let Some(root) = provenance.get(&a[2]).copied() {
                provenance.insert(a[1], root);
            }
        }
    }
    let declared: BTreeSet<_> = roots.values().copied().collect();
    let layout: BTreeSet<_> = required
        .iter()
        .map(|r| (r.descriptor.set, r.descriptor.binding))
        .collect();
    ensure!(
        declared == layout,
        "temporal actual declarations/reflection mismatch"
    );
    for b in &required {
        ensure!(
            b.access != AccessSummary::default(),
            "temporal unused reflected descriptor {:?}",
            b.descriptor.source
        );
        if matches!(b.descriptor.kind, DescKind::StorageImage { .. })
            && b.format_proof
                .as_ref()
                .and_then(|p| p.storage_format)
                .is_some()
        {
            ensure!(
                b.access.texel_reads == 0,
                "selected full physical-channel store unexpectedly preserves old texels"
            );
        }
    }
    Ok((required, accesses))
}

/// Adapt only the exact archived sources and their matching mounted metadata/recipe. A later dump
/// is Unsupported until independently proved. This function performs no device/format feature bypass.
pub fn adapt(
    input: &StageInput<'_>,
    mounted: Arc<MountedTemporalLease>,
    a: Option<&[u8; 208]>,
    options: &Options,
    device: &DeviceIdentity,
) -> Result<SelectedTemporalProgram> {
    let recipe = identify(input)?;
    let readiness = mounted.identity();
    ensure!(
        readiness.mount_generation != 0
            && readiness.readiness_publication != 0
            && !readiness.archive.is_empty()
            && !readiness.member.is_empty(),
        "missing immutable mounted temporal readiness"
    );
    ensure!(
        readiness.technique == 0x688111f6 && readiness.relative_recipe == recipe.relative(),
        "Unsupported temporal mounted technique/recipe"
    );
    ensure!(
        match recipe {
            Recipe::Resolve | Recipe::Pack | Recipe::Unpack => readiness.effect == "TAA2",
            Recipe::Upscale => readiness.effect == "TAA2U",
            _ => matches!(readiness.effect.as_str(), "TAA2" | "TAA2U"),
        },
        "Unsupported temporal mounted effect"
    );
    let metadata = metadata_sha256(input);
    ensure!(
        readiness.stage_metadata_sha256 == metadata,
        "temporal mounted stage metadata mismatch"
    );
    ensure!(
        device.epoch != 0
            && device.enabled_features_sha256.len() == 64
            && device
                .enabled_features_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit()),
        "missing owning logical-device identity"
    );
    ensure!(
        a.is_some() == recipe.main(),
        "temporal A must be supplied only for main resolve; siblings consume their actual B/local records"
    );
    let variant = if let Some(a) = a {
        TemporalVariant::from_a(a)?
    } else {
        TemporalVariant::default()
    };
    let original = crate::decode::decode_program_general(input.code)?;
    let (code, relocation) = specialize(&original, recipe, variant)?;
    let reflection = format_options(recipe);
    let old = crate::reflect::reflect(&original, input, &reflection)?.descriptors();
    let mut adapted = input.clone();
    adapted.code = &code;
    let lowered = crate::lower_with_reflection(&adapted, options, &reflection)?;
    ensure!(
        lowered.workgroup == Some(recipe.workgroup()),
        "temporal workgroup changed during lowering"
    );
    ensure!(
        !recipe.main()
            || lowered.required_subgroup_size == Some(32)
            || lowered.wave == crate::WaveModel::Workgroup,
        "temporal Wave32 mask policy not preserved"
    );
    let (required, accesses) = actual_accesses(&lowered, recipe, &reflection)?;
    if recipe.main() {
        let present = |byte| {
            required
                .iter()
                .any(|r| r.descriptor.source == ResourcePath::user(2, byte))
        };
        ensure!(
            present(0x230) == variant.optional_history && present(0x50) == variant.optional_history,
            "temporal optional descriptors not specialized"
        );
        ensure!(
            present(0x250) == variant.integer_output && present(0x210) != variant.integer_output,
            "temporal output descriptors not specialized"
        );
        for byte in [0x10, 0x30, 0xf0, 0x170, 0xb0] {
            let active = match byte {
                0x10 => variant.entity_enabled,
                0x30 | 0xf0 => variant.entity_enabled && !variant.packed_history_black,
                _ => variant.current_entity_inputs,
            };
            ensure!(
                present(byte) == active,
                "temporal entity descriptor {byte:x} not specialized"
            );
        }
        ensure!(
            present(0x1d0) && present(0x1f0),
            "unconditional nested outputs removed"
        );
        ensure!(
            required
                .iter()
                .filter(|r| matches!(r.descriptor.kind, DescKind::StorageImage { .. }))
                .count()
                == 4 + usize::from(variant.optional_history),
            "wrong selected storage count"
        );
    }
    let remap = lowered
        .descriptors
        .iter()
        .map(|native| {
            let origin = old
                .iter()
                .find(|d| {
                    d.source == native.source && d.kind == native.kind && d.detail == native.detail
                })
                .context("temporal binding original join missing")?;
            Ok(BindingRemap {
                source: native.source.clone(),
                original_set: origin.set,
                original_binding: origin.binding,
                native_set: native.set,
                native_binding: native.binding,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let module_bytes: Vec<_> = lowered.spirv.iter().flat_map(|w| w.to_le_bytes()).collect();
    let manifest = sha(format!("{required:?}|{accesses:?}|{remap:?}").as_bytes());
    let cache = sha(format!("{TRANSFORM}|{}|{metadata}|{}|{variant:?}|{readiness:?}|{device:?}|{options:?}|{}|{:?}|{:?}|{manifest}|{}", sha(input.code),sha(&code),input.wave32,lowered.wave,lowered.required_subgroup_size,sha(&module_bytes)).as_bytes());
    let identity = TemporalIdentity {
        source_sha256: sha(input.code),
        metadata_sha256: metadata,
        transform: TRANSFORM,
        transformed_sha256: sha(&code),
        module_sha256: sha(&module_bytes),
        manifest_sha256: manifest,
        cache_sha256: cache,
    };
    Ok(SelectedTemporalProgram {
        lowered,
        identity,
        variant,
        a: a.copied(),
        readiness: mounted,
        device: device.clone(),
        required,
        accesses,
        remap,
        relocation,
        recipe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depth_aspect_float_is_exact_to_prepare_and_main_paths() {
        assert_eq!(TRANSFORM, "taa2-original-cfg-typed-v3");
        for recipe in [
            Recipe::Resolve,
            Recipe::Upscale,
            Recipe::Pack,
            Recipe::Unpack,
            Recipe::Prepare,
            Recipe::Sharpen,
        ] {
            let reflection = format_options(recipe);
            for (user, byte) in [(2, 0x20), (2, 0x70), (0, 0xc0), (2, 0x10), (2, 0xd0)] {
                let path = ResourcePath::user(user, byte);
                let comp = reflection
                    .comp_hints
                    .get(&path.key())
                    .copied()
                    .unwrap_or(Comp::Float);
                let sampled = Descriptor {
                    set: 0,
                    binding: 0,
                    kind: DescKind::SampledImage {
                        dim: crate::ImageDim::D2,
                        arrayed: false,
                        ms: false,
                        comp,
                    },
                    source: path.clone(),
                    writable: false,
                    detail: crate::BindingDetail::Single,
                };
                let p = proof(recipe, &sampled, &reflection).unwrap();
                let depth = (recipe.main() && (user, byte) == (2, 0x70))
                    || (recipe == Recipe::Prepare && (user, byte) == (2, 0x20));
                assert_eq!(
                    p.effective_view == ViewFormatRequirement::DepthAspectFloat,
                    depth,
                    "{recipe:?} {path:?}"
                );
                assert_eq!(p.source, path);
                assert_eq!(p.comp, comp);
                assert_eq!(p.storage_format, None);
                assert_eq!(p.emitted_image_format, 0);
                if depth {
                    assert_eq!(comp, Comp::Float);
                    assert!(p.role.contains("DEPTH-only input176+08 / BF1A428"));
                }
                if recipe.main() && [(0, 0xc0), (2, 0x10)].contains(&(user, byte)) {
                    assert_eq!(p.effective_view, ViewFormatRequirement::StencilAspectUint);
                    assert_eq!(comp, Comp::Uint);
                }
            }
        }
    }
    #[test]
    fn optional_sampled_history_is_source_selected_but_storage_stays_exact_r8() {
        for recipe in [Recipe::Resolve, Recipe::Upscale] {
            let reflection = format_options(recipe);
            let sampled = Descriptor {
                set: 0,
                binding: 0,
                kind: DescKind::SampledImage {
                    dim: crate::ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                },
                source: ResourcePath::user(2, 0x50),
                writable: false,
                detail: crate::BindingDetail::Single,
            };
            let sampled_proof = proof(recipe, &sampled, &reflection).unwrap();
            assert_eq!(sampled_proof.comp, Comp::Float);
            assert_eq!(sampled_proof.storage_format, None);
            assert_eq!(
                sampled_proof.effective_view,
                ViewFormatRequirement::SourceSelectedFloat
            );
            assert!(sampled_proof.role.contains("actual real R8_UNORM history"));
            assert!(
                sampled_proof
                    .role
                    .contains("existing opaque-black default owner lease")
            );
            assert!(sampled_proof.role.contains("fresh raw A64"));
            let storage = Descriptor {
                kind: DescKind::StorageImage {
                    dim: crate::ImageDim::D2,
                    arrayed: false,
                    comp: Comp::Float,
                },
                source: ResourcePath::user(2, 0x230),
                writable: true,
                ..sampled
            };
            let storage_proof = proof(recipe, &storage, &reflection).unwrap();
            assert_eq!(
                storage_proof.storage_format,
                Some(StorageImageFormat::R8Unorm)
            );
            assert_eq!(
                storage_proof.effective_view,
                ViewFormatRequirement::Exact(StorageImageFormat::R8Unorm)
            );
        }
    }
    #[test]
    fn variants_preserve_raw_numeric_and_canonicalize_irrelevant_fields() {
        let mut a = [0; 208];
        a[0x60..0x64].copy_from_slice(&123u32.to_le_bytes());
        a[0x64] = 9;
        let v = TemporalVariant::from_a(&a).unwrap();
        assert!(!v.current_entity_inputs && !v.packed_history_black);
        a[0x48] = 2;
        let v = TemporalVariant::from_a(&a).unwrap();
        assert!(v.entity_enabled && v.packed_history_black && !v.current_entity_inputs);
        assert_eq!(u32::from_le_bytes(a[0x60..0x64].try_into().unwrap()), 123);
        assert_eq!(Recipe::Pack.canonical(v), TemporalVariant::default());
        assert!(TemporalVariant::from_a(&a[..207]).is_err());
    }
    #[test]
    fn source_mismatch_never_admitted_by_ordinal() {
        let i = StageInput::new(
            crate::StageKey {
                family: 5,
                ordinal: 2640,
            },
            Stage::Compute,
            &[0; 7760],
        );
        let err = identify(&i).unwrap_err();
        assert!(err.downcast_ref::<crate::Unsupported>().is_some());
    }
    #[test]
    fn relocation_preserves_forward_and_backward_targets() {
        let words: [u32; 4] = [0xbf84_0001, 0xbf82_fffe, 0xbf80_0000, 0xbf81_0000];
        let bytes: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let p = crate::decode::decode_program_general(&bytes).unwrap();
        let (out, reloc) = specialize(&p, Recipe::Pack, TemporalVariant::default()).unwrap();
        assert_eq!(out, bytes);
        assert!(reloc.iter().any(|r| r.specialized_branch_target == Some(0)));
        assert!(reloc.iter().any(|r| r.specialized_branch_target == Some(8)));
    }
}
