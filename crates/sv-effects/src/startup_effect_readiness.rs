//! CPU-visible readiness for a mounted mode-zero effect catalog.

use crate::startup_effect_db::{DecodeError, Effect, EffectCatalog, Program, Stage};
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

const FAMILY_COUNT: usize = 6;
const COMPUTE_FAMILY: usize = 5;
const PASS_SIZE: usize = 24;
const SHARED_REFERENCE: u32 = 0x8000_0000;

pub type ReadinessError = DecodeError;

/// An identity scoped to the EffectReadiness that owns the mounted catalog.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct StageId {
    pub family: u8,
    pub ordinal: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SemanticWord(pub u32);

impl SemanticWord {
    pub fn semantic(self) -> u8 {
        self.0 as u8
    }

    pub fn hardware_mapping(self) -> u8 {
        (self.0 >> 8) as u8
    }
}

pub struct Reflection {
    pub inputs: Vec<SemanticWord>,
    pub outputs: Vec<SemanticWord>,
    /// Direct AGC resource-type indices, in shader user-data dwords.
    pub direct_user_dwords: [Option<u16>; 11],
    pub user_data_dwords: Range<u16>,
    pub srt_dwords: u16,
    pub compute: Option<ComputeMetadata>,
    pub embedded_constant_buffer_dqw: u32,
    /// Original register pairs and special fields, still in source order.
    pub context_registers: Range<usize>,
    pub shader_registers: Range<usize>,
    pub specials: Range<usize>,
    /// r47-n4: shader target 15 (PS5 Pro "Trinity") header; false for the base-console target 14.
    pub trinity: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct ComputeMetadata {
    pub workgroup: [u16; 3],
    pub dispatch_modifier: u32,
    pub scratch_dwords_per_thread: u16,
    pub lds_dwords: u32,
    pub workgroup_id: [bool; 3],
    pub workgroup_size_input: bool,
    pub workitem_id_components: u8,
}

pub struct StageReadiness {
    pub id: StageId,
    pub name: Range<usize>,
    pub flags: u8,
    pub key: u64,
    pub wrapper: Range<usize>,
    pub metadata: Range<usize>,
    pub extension: Range<usize>,
    /// An intentional retail skip retains identity and source but has no program.
    pub program: Option<StageProgram>,
    /// Retail materializes this stage, but its family/binary type or reflection is not
    /// lowered natively (r45-l1: voxelization VS type 4 + GS family 2 type 6, compute
    /// type 8, unsupported direct resources). `program` is `None`; every pass that selects
    /// it is [`PassStages::Unlowered`], so no native pass can reach it.
    pub unlowered: Option<UnloweredStage>,
}

/// Why a retail-materialized stage has no native program.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnloweredStage {
    pub binary_type: u8,
    /// Absolute catalog offset and reason of the reflection refusal.
    pub offset: usize,
    pub reason: &'static str,
}

pub struct StageProgram {
    pub binary_type: u8,
    pub header: Range<usize>,
    pub code: Range<usize>,
    pub reflection: Reflection,
}

#[derive(Debug, Eq, PartialEq)]
pub enum SideSource {
    Inline(Range<usize>),
    Shared { key: u32, bytes: Range<usize> },
}

/// An interface link before backend-specific interpolation and shader ABI lowering.
#[derive(Debug, Eq, PartialEq)]
pub struct Interpolant {
    pub fragment_input: SemanticWord,
    /// Missing output selects the input semantic's declared default path.
    pub vertex_output: Option<SemanticWord>,
}

pub enum PassStages {
    Graphics {
        vertex: StageId,
        fragment: Option<StageId>,
        interpolants: Vec<Interpolant>,
    },
    Compute(StageId),
    /// The pass row is retained (ordinal, record, technique coverage) but selects a stage
    /// that has no native program, or a stage linkage the native path does not lower
    /// (middle graphics families, no vertex producer). Native owners publish no pass
    /// handle for it; a consumer that selects it must refuse with this reason.
    Unlowered(&'static str),
}

pub struct PassReadiness {
    pub ordinal: usize,
    pub stages: PassStages,
    pub record: Range<usize>,
    /// Indices into the owning effect's side records, in retail consumer order.
    pub side_indices: [Option<u8>; 4],
}

pub struct TechniqueReadiness {
    pub ordinal: usize,
    pub word: u32,
    pub name: Range<usize>,
    pub passes: Range<usize>,
}

pub struct EffectReadinessEntry {
    pub ordinal: usize,
    pub name: Range<usize>,
    /// Local selector zero is null. Nonzero selectors index these arrays minus one.
    pub local_stages: [Vec<StageId>; FAMILY_COUNT],
    pub side_records: Vec<SideSource>,
    pub techniques: Vec<TechniqueReadiness>,
    pub passes: Vec<PassReadiness>,
}

impl EffectReadinessEntry {
    pub fn pass(&self, technique_ordinal: usize, variation: usize) -> Option<&PassReadiness> {
        let passes = &self.techniques.get(technique_ordinal)?.passes;
        if variation >= passes.len() {
            return None;
        }
        self.passes.get(passes.start + variation)
    }
}

/// Owns the catalog and its validated CPU links. Consumers must separately lower
/// the retained pass state, side payloads and ISA before recording Vulkan work.
pub struct EffectReadiness {
    catalog: Arc<EffectCatalog>,
    stages: [Vec<Option<StageReadiness>>; FAMILY_COUNT],
    effects: Vec<EffectReadinessEntry>,
}

impl EffectReadiness {
    pub fn build(
        catalog: Arc<EffectCatalog>,
        extended_stages: bool,
    ) -> Result<Self, ReadinessError> {
        let mut stages = std::array::from_fn(|_| Vec::new());
        for (family, (input, output)) in catalog.stages.iter().zip(&mut stages).enumerate() {
            for (ordinal, stage) in input.iter().enumerate() {
                let id = StageId {
                    family: family as u8,
                    ordinal: ordinal as u32,
                };
                output.push(Some(decode_stage(
                    catalog.bytes(),
                    id,
                    stage,
                    extended_stages,
                )?));
            }
        }
        let effects = catalog
            .effects
            .iter()
            .enumerate()
            .map(|(ordinal, effect)| decode_effect(&catalog, effect, ordinal, &stages))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            catalog,
            stages,
            effects,
        })
    }

    /// Validate one consumer's complete effect and all of its locally listed
    /// stages. Other full-member effects remain available through their raw
    /// catalog until a consumer asks for their readiness.
    pub fn build_for_effect(
        catalog: Arc<EffectCatalog>,
        extended_stages: bool,
        name: &str,
    ) -> Result<Self, ReadinessError> {
        let effect = catalog
            .effect(name)
            .ok_or_else(|| invalid(0, "effect is absent from the mounted member"))?;
        let ordinal = catalog
            .effects
            .iter()
            .position(|candidate| std::ptr::eq(candidate, effect))
            .ok_or_else(|| invalid(effect.name.start, "effect ordinal is outside its catalog"))?;
        let mut stages = std::array::from_fn(|_| Vec::new());
        for (family, (input, output)) in catalog.stages.iter().zip(&mut stages).enumerate() {
            let selected: BTreeSet<_> = effect.family_indices[family].iter().copied().collect();
            for (ordinal, stage) in input.iter().enumerate() {
                let id = StageId {
                    family: family as u8,
                    ordinal: ordinal as u32,
                };
                let entry = selected
                    .contains(&id.ordinal)
                    .then(|| decode_stage(catalog.bytes(), id, stage, extended_stages))
                    .transpose()?;
                output.push(entry);
            }
        }
        let effect = decode_effect(&catalog, effect, ordinal, &stages)?;
        Ok(Self {
            catalog,
            stages,
            effects: vec![effect],
        })
    }

    pub fn catalog(&self) -> &EffectCatalog {
        &self.catalog
    }

    pub fn stage(&self, id: StageId) -> Option<&StageReadiness> {
        self.stages
            .get(usize::from(id.family))?
            .get(id.ordinal as usize)
            .and_then(Option::as_ref)
    }

    pub fn effects(&self) -> &[EffectReadinessEntry] {
        &self.effects
    }

    pub fn effect(&self, name: &str) -> Option<&EffectReadinessEntry> {
        let source = self.catalog.effect(name)?;
        self.effects
            .iter()
            .find(|effect| effect.name == source.name)
    }

    pub fn technique<'a>(
        &self,
        effect: &'a EffectReadinessEntry,
        name: &str,
    ) -> Option<&'a TechniqueReadiness> {
        let source = self.effect_from_ordinal(effect.ordinal)?;
        if !std::ptr::eq(source, effect) {
            return None;
        }
        effect.techniques.iter().find(|technique| {
            self.catalog.bytes()[technique.name.clone()]
                .iter()
                .copied()
                .map(fold_name)
                .eq(name.bytes().map(fold_name))
        })
    }

    fn effect_from_ordinal(&self, ordinal: usize) -> Option<&EffectReadinessEntry> {
        self.effects
            .binary_search_by_key(&ordinal, |effect| effect.ordinal)
            .ok()
            .map(|index| &self.effects[index])
    }
}

fn fold_name(byte: u8) -> u8 {
    if byte == b'\\' {
        b'/'
    } else {
        byte.to_ascii_lowercase()
    }
}

fn invalid(offset: usize, reason: &'static str) -> ReadinessError {
    ReadinessError { offset, reason }
}

fn le16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn le32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

struct Header<'a> {
    bytes: &'a [u8],
    start: usize,
}

impl Header<'_> {
    fn table(&self, field: usize, len: usize) -> Result<Range<usize>, ReadinessError> {
        let relative = i64::from_le_bytes(self.bytes[field..field + 8].try_into().unwrap());
        if relative == 0 && len == 0 {
            return Ok(0..0);
        }
        let start = i64::try_from(field)
            .unwrap()
            .checked_add(relative)
            .and_then(|position| usize::try_from(position).ok());
        if let Some(start) = start.filter(|&start| relative != 0 && start >= 0x60)
            && let Some(end) = start
                .checked_add(len)
                .filter(|&end| end <= self.bytes.len())
        {
            return Ok(start..end);
        }
        Err(invalid(
            self.start + field,
            "reflection pointer or extent is outside the shader header",
        ))
    }

    fn source(&self, range: Range<usize>) -> Range<usize> {
        self.start + range.start..self.start + range.end
    }

    fn semantics(&self, pointer: usize, count: usize) -> Result<Vec<SemanticWord>, ReadinessError> {
        if count > 32 {
            return Err(invalid(self.start + pointer, "too many stage IO semantics"));
        }
        let range = self.table(pointer, count * 4)?;
        let (rows, _) = self.bytes[range].as_chunks::<4>();
        Ok(rows
            .iter()
            .map(|&row| SemanticWord(u32::from_le_bytes(row)))
            .collect())
    }
}

fn decode_stage(
    bytes: &[u8],
    id: StageId,
    stage: &Stage,
    extended: bool,
) -> Result<StageReadiness, ReadinessError> {
    let materializes = stage.flags & 0x7f <= 0x42 && (stage.flags & 0x80 == 0 || extended);
    if materializes != stage.program.is_some() {
        return Err(invalid(
            stage.wrapper.start,
            "stage materialization disagrees with catalog gate",
        ));
    }
    let (program, unlowered) = match stage.program.as_ref() {
        None => (None, None),
        Some(program) => match decode_program(bytes, id, program) {
            Ok(program) => (Some(program), None),
            // A reflection refusal is per stage: the effect's other stages and passes
            // stay native and only the passes selecting this stage are unlowered.
            Err(error) => (
                None,
                Some(UnloweredStage {
                    binary_type: program.binary_type,
                    offset: error.offset,
                    reason: error.reason,
                }),
            ),
        },
    };
    let mut readiness = StageReadiness::from_stage(id, stage, program);
    readiness.unlowered = unlowered;
    Ok(readiness)
}

impl StageReadiness {
    fn from_stage(id: StageId, stage: &Stage, program: Option<StageProgram>) -> Self {
        Self {
            id,
            name: stage.name.clone(),
            flags: stage.flags,
            key: stage.key,
            wrapper: stage.wrapper.clone(),
            metadata: stage.metadata.clone(),
            extension: stage.extension.clone(),
            program,
            unlowered: None,
        }
    }
}

fn decode_program(
    bytes: &[u8],
    id: StageId,
    program: &Program,
) -> Result<StageProgram, ReadinessError> {
    let start = program.header.start;
    let h = &bytes[program.header.clone()];
    Ok(StageProgram {
        binary_type: program.binary_type,
        header: program.header.clone(),
        code: program.code.clone(),
        reflection: reflect_program_header(h, start, id, program.binary_type, false)?,
    })
}

/// Reflect an extracted sgaProg header, using the same validation as mounted readiness.
/// Returned byte ranges are relative to the header slice.
pub fn reflect_stage_header(
    id: StageId,
    header: &[u8],
) -> Result<(u8, Reflection), ReadinessError> {
    let binary_type = *header
        .get(0x5a)
        .ok_or_else(|| invalid(0, "short shader header"))?;
    Ok((
        binary_type,
        reflect_program_header(header, 0, id, binary_type, false)?,
    ))
}

/// Same validation as [`reflect_stage_header`], additionally admitting shader target 15 (PS5 Pro "Trinity", the
/// quality-floor tier). Only the target number is relaxed: the embedded code pointer must still be empty and every
/// table/user-data/register layout check is unchanged, so a Trinity header with any other layout difference
/// is still refused with its exact field. The mounted-readiness path (`decode_program`) keeps admitting target 14
/// only until the host wires Trinity stage selection.
pub fn reflect_stage_header_admitting_trinity(
    id: StageId,
    header: &[u8],
) -> Result<(u8, Reflection), ReadinessError> {
    let binary_type = *header
        .get(0x5a)
        .ok_or_else(|| invalid(0, "short shader header"))?;
    Ok((
        binary_type,
        reflect_program_header(header, 0, id, binary_type, true)?,
    ))
}

fn reflect_program_header(
    h: &[u8],
    start: usize,
    id: StageId,
    binary_type: u8,
    admit_trinity: bool,
) -> Result<Reflection, ReadinessError> {
    if h.len() < 0x60 {
        return Err(invalid(start, "short shader header"));
    }
    let header = Header { bytes: h, start };
    let program_register = match (id.family, binary_type) {
        (0, 2) => 0xc8,
        (1, 1) => 0x08,
        (5, 0) => 0x20c,
        _ => {
            return Err(invalid(
                start + 0x5a,
                "unsupported materialized stage family or binary type",
            ));
        }
    };
    let target = le32(h, 0x4c);
    if !(target == 14 || (admit_trinity && target == 15)) || h[0x10..0x18] != [0; 8] {
        return Err(invalid(
            start + 0x10,
            "unsupported shader target or embedded code pointer",
        ));
    }
    let user = header.table(0x08, 0x38)?.start;
    let context = header.table(0x18, usize::from(h[0x5b]) * 8)?;
    let shader = header.table(0x20, usize::from(h[0x5c]) * 8)?;
    let special_size = usize::from(le16(h, 0x58));
    if special_size != 0x30 {
        return Err(invalid(
            start + 0x58,
            "unsupported shader special register layout",
        ));
    }
    let specials = header.table(0x28, special_size)?;
    let user_start = le16(h, specials.start + 0x14);
    let user_end = le16(h, specials.start + 0x16);
    if user_start > user_end || user_end > 16 {
        return Err(invalid(
            start + specials.start + 0x14,
            "invalid shader user-data register range",
        ));
    }
    let inputs = header.semantics(0x30, le32(h, 0x50) as usize)?;
    let outputs = header.semantics(0x38, usize::from(le16(h, 0x56)))?;
    let direct_count = usize::from(le16(h, user + 0x2c));
    if direct_count != 11 || le16(h, user + 0x28) != 0 {
        return Err(invalid(
            start + user + 0x28,
            "unsupported direct table or extended user data",
        ));
    }
    for bank in 0..4 {
        let count = usize::from(le16(h, user + 0x2e + bank * 2));
        header.table(user + 8 + bank * 8, count * 2)?;
        if count != 0 {
            return Err(invalid(
                start + user + 0x2e + bank * 2,
                "unsupported sharp resource table",
            ));
        }
    }
    let direct = header.table(user, direct_count * 2)?;
    let mut direct_user_dwords = [None; 11];
    for (resource, slot) in direct_user_dwords.iter_mut().enumerate() {
        let offset = direct.start + resource * 2;
        let word = le16(h, offset);
        if word == u16::MAX {
            continue;
        }
        if !matches!((id.family, resource), (_, 1) | (0, 8 | 10)) {
            return Err(invalid(
                start + offset,
                "unsupported direct shader resource kind",
            ));
        }
        if word < user_start || u32::from(word) + 2 > u32::from(user_end) {
            return Err(invalid(
                start + offset,
                "direct shader resource exceeds user-data registers",
            ));
        }
        *slot = Some(word);
    }
    let srt_dwords = le16(h, user + 0x2a);
    if (srt_dwords != 0) != direct_user_dwords[1].is_some() {
        return Err(invalid(
            start + user + 0x2a,
            "SRT size and direct binding disagree",
        ));
    }

    let (shader_rows, _) = h[shader.clone()].as_chunks::<8>();
    // The pinned creator finds the first program-low entry and requires its adjacent high word.
    // Other registers may have duplicate offsets. Retain their original ordering.
    let mut program_rows = shader_rows
        .iter()
        .skip_while(|&row| le32(row, 0) != program_register);
    if program_rows.next().is_none()
        || program_rows
            .next()
            .is_none_or(|row| le32(row, 0) != program_register + 1)
    {
        return Err(invalid(
            start + shader.start,
            "missing adjacent shader program register pair",
        ));
    }
    let compute = if id.family == COMPUTE_FAMILY as u8 {
        let reg = |register| {
            let mut matching = shader_rows.iter().filter(|&row| le32(row, 0) == register);
            let first = matching
                .next()
                .ok_or_else(|| invalid(start + shader.start, "missing compute register"))?;
            if matching.next().is_some() {
                return Err(invalid(start + shader.start, "ambiguous compute register"));
            }
            Ok(le32(first, 4))
        };
        let workgroup = [reg(0x207)? as u16, reg(0x208)? as u16, reg(0x209)? as u16];
        let rsrc2 = reg(0x213)?;
        let scratch_dwords_per_thread = if rsrc2 & 1 != 0 { le16(h, 0x54) } else { 0 };
        if workgroup.contains(&0) || (rsrc2 & 1 != 0 && scratch_dwords_per_thread == 0) {
            return Err(invalid(
                start + shader.start,
                "invalid compute workgroup or scratch size",
            ));
        }
        Some(ComputeMetadata {
            workgroup,
            dispatch_modifier: le32(h, specials.start + 0x10),
            scratch_dwords_per_thread,
            lds_dwords: ((rsrc2 >> 15) & 0x1ff) * 128,
            workgroup_id: [7, 8, 9].map(|bit| (rsrc2 >> bit) & 1 != 0),
            workgroup_size_input: rsrc2 & (1 << 10) != 0,
            workitem_id_components: ((rsrc2 >> 11) & 3) as u8 + 1,
        })
    } else {
        None
    };
    Ok(Reflection {
        trinity: target == 15,
        inputs,
        outputs,
        direct_user_dwords,
        user_data_dwords: user_start..user_end,
        srt_dwords,
        compute,
        embedded_constant_buffer_dqw: le32(h, 0x48),
        context_registers: header.source(context),
        shader_registers: header.source(shader),
        specials: header.source(specials),
    })
}

fn effect_side_records(
    catalog: &EffectCatalog,
    effect: &Effect,
) -> Result<Vec<SideSource>, ReadinessError> {
    // The decoder has bounded these effect-tail records. Walk only the portion
    // between the validated pass span and the validated technique-name blob.
    let bytes = catalog.bytes();
    let mut cursor = effect.passes.end;
    let end = effect.technique_names.start;
    let mut take = |len: usize| {
        let start = cursor;
        cursor = cursor
            .checked_add(len)
            .filter(|&next| next <= end)
            .ok_or_else(|| invalid(start, "truncated effect side-record framing"))?;
        Ok::<_, ReadinessError>(start..cursor)
    };
    let count = le32(bytes, take(4)?.start) as usize;
    take(
        count
            .checked_mul(4)
            .ok_or_else(|| invalid(effect.passes.end, "invalid effect array length"))?,
    )?;
    for index in 0..3 {
        let len = le32(bytes, take(4)?.start);
        if index != 0 || len != SHARED_REFERENCE {
            take(len as usize)?;
        }
    }
    let count = (le32(bytes, take(4)?.start) & 0x00ff_ffff) as usize;
    let mut records = Vec::new();
    for _ in 0..count {
        let len = le32(bytes, take(4)?.start);
        let source = if len == SHARED_REFERENCE {
            let offset = take(4)?.start;
            let key = le32(bytes, offset);
            let range = catalog
                .side_records
                .get(&key)
                .ok_or_else(|| invalid(offset, "unresolved shared effect side record"))?;
            SideSource::Shared {
                key,
                bytes: range.clone(),
            }
        } else {
            SideSource::Inline(take(len as usize)?)
        };
        if let SideSource::Inline(range) = &source
            && (range.len() < 0x18 || bytes[range.start + 0x10..range.start + 0x18] != [0; 8])
        {
            return Err(invalid(
                range.start,
                "unsupported inline side-record link or extent",
            ));
        }
        records.push(source);
    }
    let technique_names_len = take(4)?;
    if technique_names_len.end != end
        || le32(bytes, technique_names_len.start) as usize != effect.technique_names.len()
    {
        return Err(invalid(
            technique_names_len.start,
            "effect side records do not reach the technique-name table",
        ));
    }
    Ok(records)
}

/// Original ELF 0851F632..0851F644 computes in DL, then uses signed JG.
/// This is deliberately not a two-ASCII-digit test. Until native name rewriting
/// is owned, reject exactly the stock rewrite branch, including non-digit suffixes.
fn requires_technique_name_rewrite(name: &[u8]) -> bool {
    let n = name.len();
    n >= 6
        && &name[n - 5..n - 2] == b"_sm"
        && (name[n - 2]
            .wrapping_mul(10)
            .wrapping_add(name[n - 1])
            .wrapping_sub(16) as i8)
            <= 66
}

#[cfg(test)]
mod technique_name_rewrite_tests {
    use super::requires_technique_name_rewrite as rewrites;

    #[test]
    fn original_signed_byte_branch_is_not_digit_validation() {
        for name in [
            b"draw_sm00".as_slice(),
            b"draw_sm66",
            b"draw_smab",
            b"draw_smal",
            b"draw_smzz",
        ] {
            assert!(rewrites(name), "{:?}", name);
        }
        for name in [
            b"draw_sm67".as_slice(),
            b"draw_sm99",
            b"draw_SM00",
            b"_sm00",
            b"draw",
        ] {
            assert!(!rewrites(name), "{:?}", name);
        }
        // Wrapping DL >=128 is a negative signed byte and must take the rewrite.
        assert!(rewrites(b"draw_sm0/"));
    }

    #[test]
    fn suffix_all_byte_pairs_match_original_dl_and_signed_compare() {
        let mut name = *b"x_sm00";
        for a in 0u16..=255 {
            for b in 0u16..=255 {
                name[4] = a as u8;
                name[5] = b as u8;
                let low_byte = ((10 * a + b).wrapping_sub(16) & 255) as u8;
                let expected = low_byte <= 66 || low_byte >= 128;
                assert_eq!(rewrites(&name), expected, "suffix {a:02x}/{b:02x}");
            }
        }
    }
}

fn decode_effect(
    catalog: &EffectCatalog,
    effect: &Effect,
    ordinal: usize,
    stages: &[Vec<Option<StageReadiness>>; FAMILY_COUNT],
) -> Result<EffectReadinessEntry, ReadinessError> {
    let bytes = catalog.bytes();
    let local_stages: [Vec<_>; FAMILY_COUNT] = std::array::from_fn(|family| {
        effect.family_indices[family]
            .iter()
            .map(|&ordinal| StageId {
                family: family as u8,
                ordinal,
            })
            .collect()
    });
    let side_records = effect_side_records(catalog, effect)?;
    let mut passes = Vec::new();
    let (pass_rows, _) = bytes[effect.passes.clone()].as_chunks::<PASS_SIZE>();
    for (ordinal, row) in pass_rows.iter().enumerate() {
        let start = effect.passes.start + ordinal * PASS_SIZE;
        // Structural: a nonzero selector must name a stage of this effect. A listed stage
        // without a native program (retail skip or unlowered) makes the pass unlowered.
        let resolve = |family: usize| -> Result<Option<&StageReadiness>, ReadinessError> {
            if row[family] == 0 {
                return Ok(None);
            }
            local_stages[family]
                .get(usize::from(row[family]) - 1)
                .and_then(|id| stages[family].get(id.ordinal as usize))
                .and_then(Option::as_ref)
                .map(Some)
                .ok_or_else(|| invalid(start + family, "pass selects a stage outside its effect"))
        };
        let mut unlowered = None;
        for family in 0..FAMILY_COUNT {
            if let Some(stage) = resolve(family)?
                && stage.program.is_none()
            {
                unlowered.get_or_insert(match stage.unlowered {
                    Some(stage) => stage.reason,
                    None => "pass selects a stage retail does not materialize",
                });
            }
        }
        if unlowered.is_none() && row[COMPUTE_FAMILY] == 0 {
            if row[2..5] != [0; 3] {
                unlowered = Some("unsupported middle-family graphics linkage");
            } else if row[0] == 0 {
                unlowered = Some("graphics pass has no vertex producer");
            }
        }
        if let Some(reason) = unlowered {
            passes.push(PassReadiness {
                ordinal,
                stages: PassStages::Unlowered(reason),
                record: start..start + PASS_SIZE,
                side_indices: [None; 4],
            });
            continue;
        }
        let (pass_stages, selectors, side_offset) = if let Some(compute) = resolve(COMPUTE_FAMILY)?
        {
            let offset = compute.metadata.start + 0x58;
            (
                PassStages::Compute(compute.id),
                &bytes[offset..offset + 4],
                offset,
            )
        } else {
            if row[2..5] != [0; 3] {
                return Err(invalid(
                    start + 2,
                    "unsupported middle-family graphics linkage",
                ));
            }
            let vertex = resolve(0)?
                .ok_or_else(|| invalid(start, "graphics pass has no vertex producer"))?;
            let fragment = resolve(1)?;
            let outputs = &vertex.program.as_ref().unwrap().reflection.outputs;
            let interpolants = fragment
                .map(|stage| {
                    stage
                        .program
                        .as_ref()
                        .unwrap()
                        .reflection
                        .inputs
                        .iter()
                        .map(|&input| Interpolant {
                            fragment_input: input,
                            vertex_output: outputs
                                .iter()
                                .copied()
                                .find(|output| output.semantic() == input.semantic()),
                        })
                        .collect()
                })
                .unwrap_or_default();
            (
                PassStages::Graphics {
                    vertex: vertex.id,
                    fragment: fragment.map(|stage| stage.id),
                    interpolants,
                },
                &row[18..22],
                start + 18,
            )
        };
        let mut side_indices = [None; 4];
        for (index, &selector) in selectors.iter().enumerate() {
            if selector != u8::MAX {
                if usize::from(selector) >= side_records.len() {
                    return Err(invalid(
                        side_offset + index,
                        "pass side-record index is out of range",
                    ));
                }
                side_indices[index] = Some(selector);
            }
        }
        passes.push(PassReadiness {
            ordinal,
            stages: pass_stages,
            record: start..start + PASS_SIZE,
            side_indices,
        });
    }

    let mut techniques = Vec::new();
    let mut names = BTreeSet::new();
    let mut next_pass = 0;
    let (technique_rows, _) = bytes[effect.techniques.clone()].as_chunks::<4>();
    for (ordinal, &row) in technique_rows.iter().enumerate() {
        let offset = effect.techniques.start + ordinal * 4;
        let word = u32::from_le_bytes(row);
        let name_start = effect.technique_names.start + (word & 0x7fff) as usize;
        let name = bytes
            .get(name_start..effect.technique_names.end)
            .and_then(|suffix| suffix.split(|&byte| byte == 0).next())
            .filter(|name| !name.is_empty() && name.is_ascii() && name[0] != b'"')
            .ok_or_else(|| invalid(offset, "invalid technique name"))?;
        if requires_technique_name_rewrite(name) {
            return Err(invalid(
                offset,
                "unsupported shader-model technique name rewrite",
            ));
        }
        if !names.insert(name.iter().copied().map(fold_name).collect::<Vec<_>>()) {
            return Err(invalid(offset, "duplicate technique name"));
        }
        let first = ((word >> 15) & 0x1ff) as usize;
        let count = (word >> 24) as usize;
        if count == 0 || first + count > passes.len() {
            return Err(invalid(
                offset,
                "technique variation range exceeds its pass table",
            ));
        }
        if first != next_pass {
            return Err(invalid(offset, "noncontiguous technique variation ranges"));
        }
        next_pass = first + count;
        techniques.push(TechniqueReadiness {
            ordinal,
            word,
            name: name_start..name_start + name.len(),
            passes: first..next_pass,
        });
    }
    if next_pass != passes.len() {
        return Err(invalid(
            effect.techniques.end,
            "technique ranges do not cover the pass table",
        ));
    }
    Ok(EffectReadinessEntry {
        ordinal,
        name: effect.name.clone(),
        local_stages,
        side_records,
        techniques,
        passes,
    })
}
