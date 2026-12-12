use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

const DIRECTORY: &str = "platform:/shaders/v2/fxdb/";
const FAMILY_COUNT: usize = 6;
const SHARED_REFERENCE: u32 = 0x8000_0000;

/// Evidence supplied by the caller that opened the title's mode-zero member.
pub struct MountedMember<'a> {
    pub expected_path: &'a str,
    pub opened_path: &'a str,
    pub logical_len: usize,
    pub extended_stages: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError {
    pub offset: usize,
    pub reason: &'static str,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "FXDB at {:#x}: {}", self.offset, self.reason)
    }
}

impl std::error::Error for DecodeError {}

pub struct Program {
    pub binary_type: u8,
    pub header: Range<usize>,
    pub code: Range<usize>,
}

pub struct Stage {
    pub name: Range<usize>,
    pub flags: u8,
    pub key: u64,
    pub wrapper: Range<usize>,
    pub metadata: Range<usize>,
    pub extension: Range<usize>,
    /// An intentional retail skip retains the ordinal and raw wrapper.
    pub program: Option<Program>,
}

pub struct Effect {
    pub name: Range<usize>,
    pub body: Range<usize>,
    pub family_indices: [Vec<u32>; FAMILY_COUNT],
    sampler_rows: Range<usize>,
    pub techniques: Range<usize>,
    pub passes: Range<usize>,
    pub technique_names: Range<usize>,
    /// Third sized table, retained by the retail effect at +0xC98.
    pub parameters: Range<usize>,
    /// Registration order is primary, then the optional inline secondary table.
    pub semantic_declarations: [Vec<SemanticDeclaration>; 2],
    /// Constant-buffer record items in the order `DeserializeFxdbEffect`
    /// (0851E830) consumes them (item index = position).
    pub cbuffer_items: Vec<CbufferItem>,
}

/// One effect constant-buffer record item (0851F0A1: `len == 0x80000000` is a
/// reference by key; anything else is an inline record of `len` bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CbufferItem {
    /// Registry lookup only (0851F0B1..0851F24B); never writes the registry.
    Reference { key: u32 },
    /// Inline record bytes (without the u32 length prefix).
    Inline(Range<usize>),
}

pub struct SemanticDeclaration {
    pub class: u8,
    pub hash: u32,
    pub alternate_hash: u32,
    pub record: Range<usize>,
    pub table_end: usize,
}

pub struct EffectCatalog {
    bytes: MemberBytes,
    effect_indices: BTreeMap<u32, usize>,
    pub effects: Vec<Effect>,
    pub logical_path: Box<str>,
    pub header_words: [u32; 2],
    pub stages: [Vec<Stage>; FAMILY_COUNT],
    pub shared_block: Range<usize>,
    pub side_records: BTreeMap<u32, Range<usize>>,
    /// SGD side records in file order, duplicates retained, as the stock loop
    /// 08548EC8..08548FB4 consumes them: (key at +0x10, bytes without the u32 size).
    pub side_record_order: Vec<(u32, Range<usize>)>,
    pub declarations: Vec<SemanticDeclaration>,
    pub parsed_len: usize,
}

enum MemberBytes {
    Shared(Arc<[u8]>),
    Owned(Vec<u8>),
}

impl AsRef<[u8]> for MemberBytes {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Shared(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

impl EffectCatalog {
    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_ref()
    }

    /// Raw keys consumed by the sampler interner at 0851EE40, in effect
    /// and row order. Keep duplicates and the original serialized IDs.
    pub fn sampler_keys(&self) -> impl Iterator<Item = &[u8; 36]> + '_ {
        let bytes = self.bytes();
        self.effects.iter().flat_map(move |effect| {
            bytes[effect.sampler_rows.clone()].as_chunks::<36>().0.iter()
        })
    }

    pub fn effect(&self, name: &str) -> Option<&Effect> {
        if !name.is_ascii() || name.starts_with('"') || name.bytes().any(|byte| byte == 0) {
            return None;
        }
        let effect = &self.effects[*self.effect_indices.get(&name_hash(name.as_bytes()))?];
        self.bytes()[effect.name.clone()]
            .iter()
            .copied()
            .map(fold_name_byte)
            .eq(name.bytes().map(fold_name_byte))
            .then_some(effect)
    }

    pub fn effect_by_hash(&self, key: u32) -> Option<(usize, &Effect)> {
        let ordinal = *self.effect_indices.get(&key)?;
        Some((ordinal, &self.effects[ordinal]))
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn error(&self, reason: &'static str) -> DecodeError {
        DecodeError {
            offset: self.at,
            reason,
        }
    }

    fn take(&mut self, len: usize) -> Result<Range<usize>, DecodeError> {
        let end = self
            .at
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| self.error("truncated record"))?;
        let range = self.at..end;
        self.at = end;
        Ok(range)
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        let range = self.take(1)?;
        Ok(self.bytes[range.start])
    }

    fn word(&mut self) -> Result<u32, DecodeError> {
        let range = self.take(4)?;
        Ok(u32_at(self.bytes, range.start))
    }

    fn sized(&mut self) -> Result<Range<usize>, DecodeError> {
        let len = self.word()? as usize;
        self.take(len)
    }

    fn count(&mut self, stride: usize) -> Result<usize, DecodeError> {
        let count = self.word()? as usize;
        if count > (self.bytes.len() - self.at) / stride {
            return Err(self.error("record count exceeds remaining stream"));
        }
        Ok(count)
    }

    fn array(&mut self, stride: usize) -> Result<Range<usize>, DecodeError> {
        let count = self.count(stride)?;
        self.take(count * stride)
    }

    fn name(&mut self) -> Result<Range<usize>, DecodeError> {
        let len = self.byte()? as usize;
        let range = self.take(len)?;
        let Some((&0, text)) = self.bytes[range.clone()].split_last() else {
            return Err(self.error("record name lacks its terminator"));
        };
        if text.is_empty() || !text.is_ascii() || text[0] == b'"' || text.contains(&0) {
            return Err(self.error("unsupported record name"));
        }
        Ok(range.start..range.end - 1)
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn fold_name_byte(byte: u8) -> u8 {
    match byte {
        b'\\' => b'/',
        byte => byte.to_ascii_lowercase(),
    }
}

pub fn name_hash(name: &[u8]) -> u32 {
    let mut hash = 0u32;
    for &byte in name {
        hash = hash
            .wrapping_add(fold_name_byte(byte).into())
            .wrapping_mul(1025);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_mul(9);
    (hash ^ (hash >> 11)).wrapping_mul(32769)
}

fn program(
    reader: &Reader<'_>,
    wrapper: &Range<usize>,
    family: usize,
) -> Result<Program, DecodeError> {
    let bytes = &reader.bytes[wrapper.clone()];
    let error = |reason| DecodeError {
        offset: wrapper.start,
        reason,
    };
    if bytes.len() < 16 || &bytes[..8] != b"sgaProg\0" {
        return Err(error("required stage has an unsupported wrapper"));
    }
    let header_len = u32_at(bytes, 8) as usize;
    let code_len = u32_at(bytes, 12) as usize;
    if header_len < 0x60
        || code_len == 0
        || !code_len.is_multiple_of(4)
        || header_len.checked_add(code_len) != Some(bytes.len() - 16)
    {
        return Err(error("invalid required stage header or code extent"));
    }
    let header = &bytes[16..16 + header_len];
    if &header[..8] != b"1234\x18\0\0\0"
        || u32_at(header, 0x40) as usize != header_len
        || u32_at(header, 0x44) as usize != code_len
    {
        return Err(error("invalid required stage binary header"));
    }
    let binary_type = header[0x5a];
    if !matches!(
        (family, binary_type),
        (0, 2 | 4) | (1, 1) | (2, 6) | (5, 0 | 8)
    ) {
        return Err(error("unsupported binary type for required stage family"));
    }
    let header_start = wrapper.start + 16;
    let code_start = header_start + header_len;
    Ok(Program {
        binary_type,
        header: header_start..code_start,
        code: code_start..wrapper.end,
    })
}

fn stage(reader: &mut Reader<'_>, family: usize, extended: bool) -> Result<Stage, DecodeError> {
    let name = reader.name()?;
    let flags = reader.byte()?;
    let wrapper = reader.sized()?;
    let key = reader.take(8)?;
    let key = u64::from_le_bytes(reader.bytes[key].try_into().unwrap());
    let metadata = reader.take(0x90)?;
    let extension = reader.sized()?;
    let required = flags & 0x7f <= 0x42 && (flags & 0x80 == 0 || extended);
    let program = required
        .then(|| program(reader, &wrapper, family))
        .transpose()?;
    Ok(Stage {
        name,
        flags,
        key,
        wrapper,
        metadata,
        extension,
        program,
    })
}

fn effect(
    reader: &mut Reader<'_>,
    stages: &[Vec<Stage>; FAMILY_COUNT],
    shared: &Range<usize>,
    side_records: &BTreeMap<u32, Range<usize>>,
) -> Result<Effect, DecodeError> {
    let name = reader.name()?;
    reader.word()?; // Size of the retail effect object's trailing allocation.
    let start = reader.at;
    let mut family_indices = std::array::from_fn(|_| Vec::new());
    for (indices, family) in family_indices.iter_mut().zip(stages) {
        let count = reader.count(4)?;
        indices
            .try_reserve_exact(count)
            .map_err(|_| reader.error("cannot allocate effect index"))?;
        for _ in 0..count {
            let index = reader.word()?;
            if index as usize >= family.len() {
                return Err(reader.error("effect stage ordinal is out of range"));
            }
            indices.push(index);
        }
    }
    reader.take(0x50)?;
    for stride in [0x10, 0x18, 0x44] {
        reader.array(stride)?;
    }
    // 0851EDD4..0851EE50 consumes the fourth counted array as 36-byte keys.
    let sampler_rows = reader.array(0x24)?;
    let techniques = reader.array(4)?;
    let passes = reader.array(24)?;
    reader.array(4)?;

    let shared_len = reader.word()?;
    let local_shared = if shared_len == SHARED_REFERENCE {
        if shared.is_empty() {
            return Err(reader.error("effect references a missing shared block"));
        }
        Vec::new()
    } else {
        let table = reader.take(shared_len as usize)?;
        semantic_declarations(reader.bytes, &table)?
    };
    let primary = reader.sized()?;
    let primary = semantic_declarations(reader.bytes, &primary)?;
    let parameters = reader.sized()?;

    let count = (reader.word()? & 0x00ff_ffff) as usize;
    if count > (reader.bytes.len() - reader.at) / 4 {
        return Err(reader.error("effect side-record count exceeds remaining stream"));
    }
    let mut cbuffer_items = Vec::new();
    cbuffer_items
        .try_reserve_exact(count)
        .map_err(|_| reader.error("cannot allocate effect side-record items"))?;
    for _ in 0..count {
        let len = reader.word()?;
        if len == SHARED_REFERENCE {
            let key = reader.word()?;
            if !side_records.contains_key(&key) {
                return Err(reader.error("effect references an unresolved side record"));
            }
            cbuffer_items.push(CbufferItem::Reference { key });
        } else {
            cbuffer_items.push(CbufferItem::Inline(reader.take(len as usize)?));
        }
    }
    let technique_names = reader.sized()?;
    let (technique_rows, _) = reader.bytes[techniques.clone()].as_chunks::<4>();
    let names = &reader.bytes[technique_names.clone()];
    for entry in technique_rows {
        let word = u32_at(entry, 0);
        let name_offset = (word & 0x7fff) as usize;
        if !names
            .get(name_offset..)
            .is_some_and(|suffix| suffix.contains(&0))
        {
            return Err(reader.error("effect technique name is out of range"));
        }
        let first = ((word >> 15) & 0x1ff) as usize;
        let variants = (word >> 24) as usize;
        if variants == 0 || first + variants > passes.len() / 24 {
            return Err(reader.error("effect technique pass range is out of bounds"));
        }
    }
    let (pass_rows, _) = reader.bytes[passes.clone()].as_chunks::<24>();
    for pass in pass_rows {
        let families = if pass[5] != 0 { 5..6 } else { 0..5 };
        for family in families {
            if usize::from(pass[family]) > family_indices[family].len() {
                return Err(reader.error("pass stage selector is out of range"));
            }
        }
    }
    Ok(Effect {
        name,
        body: start..reader.at,
        family_indices,
        sampler_rows,
        techniques,
        passes,
        technique_names,
        parameters,
        semantic_declarations: [primary, local_shared],
        cbuffer_items,
    })
}

pub(super) fn semantic_declarations(
    bytes: &[u8],
    shared: &Range<usize>,
) -> Result<Vec<SemanticDeclaration>, DecodeError> {
    if shared.is_empty() {
        return Ok(Vec::new());
    }
    let mut reader = Reader {
        bytes: &bytes[..shared.end],
        at: shared.start,
    };
    reader.take(8)?;
    let count = u16::from_le_bytes(bytes[shared.start..shared.start + 2].try_into().unwrap());
    let records = reader.take(24 * usize::from(count))?;
    let mut declarations = Vec::new();
    declarations
        .try_reserve_exact(count.into())
        .map_err(|_| reader.error("cannot allocate semantic declarations"))?;
    for start in records.step_by(24) {
        declarations.push(SemanticDeclaration {
            class: (bytes[start] >> 4) & 3,
            hash: u32_at(bytes, start + 0x10),
            alternate_hash: u32_at(bytes, start + 0x14),
            record: start..start + 24,
            table_end: shared.end,
        });
    }
    Ok(declarations)
}

/// Decode the loader-consumed records. The returned catalog does not publish renderer readiness
/// or assign semantic IDs, which depend on the existing renderer registry.
pub fn decode_mode_zero(
    member: MountedMember<'_>,
    bytes: Arc<[u8]>,
) -> Result<EffectCatalog, DecodeError> {
    let catalog = decode_member(member, MemberBytes::Shared(bytes), true, None)?;
    let Some(im) = catalog.effect("im") else {
        return Err(DecodeError {
            offset: catalog.parsed_len,
            reason: "startup effect im is missing",
        });
    };
    for (family, indices) in im.family_indices.iter().enumerate() {
        if (matches!(family, 0 | 1 | 5) && indices.is_empty())
            || indices
                .iter()
                .any(|&index| catalog.stages[family][index as usize].program.is_none())
        {
            return Err(DecodeError {
                offset: im.body.start,
                reason: "im has an unavailable required stage",
            });
        }
    }
    Ok(catalog)
}

pub fn decode_mode_one(
    member: MountedMember<'_>,
    bytes: Vec<u8>,
) -> Result<EffectCatalog, DecodeError> {
    let bytes_len = bytes.len();
    let tid = std::thread::current().id();
    eprintln!(
        "SkylineVice FXDB timing parse_start tid={tid:?} bytes={bytes_len:#x} extended={}",
        member.extended_stages,
    );
    let started = Instant::now();
    let result = decode_member(member, MemberBytes::Owned(bytes), false, Some(started));
    let at = match &result {
        Ok(catalog) => catalog.parsed_len,
        Err(error) => error.offset,
    };
    eprintln!(
        "SkylineVice FXDB timing parse_end tid={tid:?} bytes={bytes_len:#x} at={at:#x} elapsed_us={} ok={}",
        started.elapsed().as_micros(),
        result.is_ok(),
    );
    result
}

fn decode_member(
    member: MountedMember<'_>,
    storage: MemberBytes,
    init: bool,
    trace_start: Option<Instant>,
) -> Result<EffectCatalog, DecodeError> {
    let checkpoint = |phase: &str, at: usize, records: usize| {
        if let Some(started) = trace_start {
            eprintln!(
                "SkylineVice FXDB timing parse_phase tid={:?} phase={phase} at={at:#x} records={records} elapsed_us={}",
                std::thread::current().id(),
                started.elapsed().as_micros(),
            );
        }
    };
    let bytes = storage.as_ref();
    let mut reader = Reader { bytes, at: 0 };
    let valid_path = member
        .expected_path
        .strip_prefix(DIRECTORY)
        .is_some_and(|name| {
            let suffix = if init { "_init.fxdb" } else { ".fxdb" };
            name.strip_suffix(suffix).is_some_and(|stem| {
                if !init && stem.ends_with("_init") {
                    return false;
                }
                stem == "sga_ps5"
                    || stem.strip_prefix("sga_ps5_").is_some_and(|variant| {
                        !variant.is_empty()
                            && !variant
                                .bytes()
                                .any(|byte| matches!(byte, 0 | b'/' | b'\\' | b':'))
                    })
            })
        });
    if !valid_path
        || member.expected_path != member.opened_path
        || member.logical_len != bytes.len()
    {
        return Err(reader.error("input does not match the mounted startup member"));
    }
    let magic = reader.take(4)?;
    if &bytes[magic] != b"SGD5" {
        return Err(reader.error("expected SGD5"));
    }
    let header_words = [reader.word()?, reader.word()?];
    let count = reader.count(24)?;
    let mut side_records = BTreeMap::<u32, Range<usize>>::new();
    let mut side_record_order = Vec::new();
    side_record_order
        .try_reserve_exact(count)
        .map_err(|_| reader.error("cannot allocate side-record order"))?;
    for _ in 0..count {
        let record = reader.sized()?;
        if record.len() < 20 {
            return Err(reader.error("side record lacks its lookup key"));
        }
        let key = u32_at(bytes, record.start + 0x10);
        side_record_order.push((key, record.clone()));
        if let Some(previous) = side_records.get(&key) {
            if bytes[previous.clone()] != bytes[record] {
                return Err(reader.error("conflicting duplicate side record"));
            }
        } else {
            side_records.insert(key, record);
        }
    }
    let shared_block = reader.sized()?;
    let declarations = semantic_declarations(bytes, &shared_block)?;
    checkpoint("shared_done", reader.at, side_records.len());
    let mut stages = std::array::from_fn(|_| Vec::new());
    for (family, list) in stages.iter_mut().enumerate() {
        let count = reader.count(0xa2)?;
        list.try_reserve_exact(count)
            .map_err(|_| reader.error("cannot allocate stage catalog"))?;
        for _ in 0..count {
            list.push(stage(&mut reader, family, member.extended_stages)?);
        }
    }
    checkpoint("stages_done", reader.at, stages.iter().map(Vec::len).sum());
    let count = reader.count(6)?;
    checkpoint("effects_start", reader.at, count);
    let mut effect_indices = BTreeMap::new();
    let mut effects = Vec::new();
    effects
        .try_reserve_exact(count)
        .map_err(|_| reader.error("cannot allocate effect catalog"))?;
    for _ in 0..count {
        let effect = effect(&mut reader, &stages, &shared_block, &side_records)?;
        let key = name_hash(&bytes[effect.name.clone()]);
        if key == 0 || effect_indices.insert(key, effects.len()).is_some() {
            return Err(reader.error("duplicate or reserved effect lookup key"));
        }
        effects.push(effect);
    }
    let parsed_len = reader.at;
    Ok(EffectCatalog {
        bytes: storage,
        effect_indices,
        effects,
        logical_path: member.opened_path.into(),
        header_words,
        stages,
        shared_block,
        side_records,
        side_record_order,
        declarations,
        parsed_len,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_init.fxdb";

    fn word(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend(value.to_le_bytes());
    }

    fn fixture() -> (Vec<u8>, usize, usize, usize) {
        let mut bytes = b"SGD5".to_vec();
        bytes.extend([0; 16]); // Header words, side-record count, shared-block length.
        let mut vertex_flags = 0;
        let mut vertex_wrapper = 0;
        for (family, binary_type) in [Some(2), Some(1), None, None, None, Some(0)]
            .into_iter()
            .enumerate()
        {
            let Some(binary_type) = binary_type else {
                word(&mut bytes, 0);
                continue;
            };
            word(&mut bytes, 1);
            bytes.extend(b"\x02s\0");
            if family == 0 {
                vertex_flags = bytes.len();
            }
            bytes.push(0x32);
            word(&mut bytes, 0x74);
            if family == 0 {
                vertex_wrapper = bytes.len();
            }
            bytes.extend(b"sgaProg\0");
            word(&mut bytes, 0x60);
            word(&mut bytes, 4);
            let mut header = [0; 0x60];
            header[..8].copy_from_slice(b"1234\x18\0\0\0");
            header[0x40] = 0x60;
            header[0x44] = 4;
            header[0x5a] = binary_type;
            bytes.extend(header);
            word(&mut bytes, 0x1234);
            bytes.extend([0; 8 + 0x90 + 4]);
        }
        word(&mut bytes, 1);
        bytes.extend(b"\x03im\0");
        word(&mut bytes, 0x50); // Allocation budget is separate from the serialization.
        word(&mut bytes, 1);
        let vertex_index = bytes.len();
        word(&mut bytes, 0);
        for count in [1, 0, 0, 0, 1] {
            word(&mut bytes, count);
            if count > 0 {
                word(&mut bytes, 0);
            }
        }
        bytes.extend([0; 0x50 + 4 * 12]);
        (bytes, vertex_flags, vertex_wrapper, vertex_index)
    }

    fn decode(bytes: &[u8]) -> Result<EffectCatalog, DecodeError> {
        decode_mode_zero(
            MountedMember {
                expected_path: PATH,
                opened_path: PATH,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            Arc::from(bytes),
        )
    }

    #[test]
    #[ignore = "requires the locally mounted retail shaders.rpf and about 1 GiB RAM"]
    fn full_fxdb_parse_under_cpu_load() {
        use std::hint::black_box;
        use std::io::{Read, Seek};
        use std::sync::Barrier;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;

        // The row-92 IOCP receipt and the ambient-compute fixture identify this raw member.
        const OFFSET: u64 = 0x40000;
        const SIZE: usize = 0x0E90_0DBF;
        const MEMBER: &str = "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb";
        const PARSERS: usize = 4;
        const PER_PARSER: usize = 5;
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else { return };
        file.seek(std::io::SeekFrom::Start(OFFSET)).unwrap();
        let mut bytes = vec![0; SIZE];
        file.read_exact(&mut bytes).unwrap();
        let mut buffers: Vec<_> = (0..PARSERS - 1).map(|_| bytes.clone()).collect();
        buffers.push(bytes);
        let load = std::env::var("SKYLINEVICE_FXDB_LOAD_THREADS").map_or_else(
            |_| thread::available_parallelism().unwrap().get().min(64),
            |value| value.parse::<usize>().unwrap(),
        );
        assert!(load <= 64);
        let ready = Barrier::new(load + PARSERS + 1);
        let stop = AtomicBool::new(false);
        let timings = thread::scope(|scope| {
            for i in 0..load {
                let (ready, stop) = (&ready, &stop);
                scope.spawn(move || {
                    ready.wait();
                    let mut x = i as u64 + 1;
                    while !stop.load(Ordering::Relaxed) {
                        for _ in 0..4096 {
                            x = black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
                        }
                    }
                });
            }
            let parsers: Vec<_> = buffers
                .into_iter()
                .map(|mut bytes| {
                    let ready = &ready;
                    scope.spawn(move || {
                        ready.wait();
                        std::array::from_fn::<_, PER_PARSER, _>(|_| {
                            let started = Instant::now();
                            let catalog = decode_mode_one(
                                MountedMember {
                                    expected_path: MEMBER,
                                    opened_path: MEMBER,
                                    logical_len: SIZE,
                                    extended_stages: false,
                                },
                                std::mem::take(&mut bytes),
                            )
                            .unwrap();
                            let elapsed = started.elapsed();
                            assert_eq!(catalog.effects.len(), 912);
                            assert_eq!(catalog.bytes()[catalog.parsed_len..], [1, 0, 0, 0, 0]);
                            assert!(catalog.effect("ambient_map").is_some());
                            let MemberBytes::Owned(allocation) = catalog.bytes else {
                                panic!("mode one did not retain the owned allocation");
                            };
                            bytes = allocation;
                            elapsed
                        })
                    })
                })
                .collect();
            ready.wait();
            // Stop the load threads before propagating a parser panic.
            let results: Vec<_> = parsers.into_iter().map(|p| p.join()).collect();
            stop.store(true, Ordering::Relaxed);
            results
        });
        let mut timings: Vec<_> = timings.into_iter().flat_map(|x| x.unwrap()).collect();
        assert_eq!(timings.len(), 20);
        timings.sort_unstable();
        eprintln!(
            "FXDB fixture: parses={} parsers={PARSERS} load_threads={load} bytes={SIZE:#x} min_us={} max_us={}",
            timings.len(),
            timings[0].as_micros(),
            timings.last().unwrap().as_micros(),
        );
    }

    #[test]
    fn owns_stage_spans_and_effect_lookup() {
        let (bytes, _, wrapper, _) = fixture();
        let catalog = decode(&bytes).unwrap();
        assert_eq!(catalog.parsed_len, bytes.len());
        assert_eq!(name_hash(b"im"), 0x42a4_8ed5);
        assert_eq!(catalog.effect("IM").unwrap().family_indices[5], [0]);
        let program = catalog.stages[0][0].program.as_ref().unwrap();
        assert_eq!(program.header.start, wrapper + 16);
        assert_eq!(
            catalog.bytes()[program.code.clone()],
            0x1234u32.to_le_bytes()
        );
    }

    #[test]
    fn sampler_keys_preserve_effect_order_duplicates_and_raw_bytes() {
        let (mut bytes, ..) = fixture();
        let empty = decode(&bytes).unwrap();
        assert_eq!(empty.sampler_keys().count(), 0);
        let start = empty.effects[0].name.start - 1;
        let arrays = bytes.len() - 12 * 4;
        let mut second = bytes[start..].to_vec();
        second[1..3].copy_from_slice(b"ui");
        let a = std::array::from_fn::<_, 36, _>(|i| i as u8);
        let b = [0xff; 36];
        let mut tables = Vec::new();
        for stride in [16, 24, 68] {
            word(&mut tables, 1);
            tables.extend(vec![0x55; stride]);
        }
        word(&mut tables, 2);
        tables.extend(a);
        tables.extend(a);
        bytes.splice(arrays..arrays + 16, tables);
        let second_count = arrays - start + 12;
        second[second_count..second_count + 4].copy_from_slice(&1u32.to_le_bytes());
        second.splice(second_count + 4..second_count + 4, b);
        bytes[start - 4..start].copy_from_slice(&2u32.to_le_bytes());
        bytes.extend(second);
        let catalog = decode(&bytes).unwrap();
        assert_eq!(catalog.sampler_keys().copied().collect::<Vec<_>>(), [a, a, b]);
        assert_eq!(catalog.parsed_len, bytes.len());

        let last = catalog.effects[1].sampler_rows.clone();
        let err = decode(&bytes[..last.end - 1]).err().unwrap();
        assert_eq!(err.offset, last.start);
        assert_eq!(err.reason, "record count exceeds remaining stream");
    }

    #[test]
    fn rejects_every_truncation_of_the_consumed_fixture() {
        let (bytes, ..) = fixture();
        for end in 0..bytes.len() {
            assert!(
                decode(&bytes[..end]).is_err(),
                "accepted prefix ending at {end:#x}"
            );
        }
    }

    #[test]
    fn rejects_invalid_or_unavailable_required_stage() {
        let (mut bytes, flags, wrapper, index) = fixture();
        bytes[wrapper] ^= 1;
        assert_eq!(
            decode(&bytes).err().unwrap().reason,
            "required stage has an unsupported wrapper"
        );
        bytes[wrapper] ^= 1;
        bytes[flags] = 0xb2;
        assert_eq!(
            decode(&bytes).err().unwrap().reason,
            "im has an unavailable required stage"
        );
        bytes[flags] = 0x32;
        bytes[index] = 1;
        assert_eq!(
            decode(&bytes).err().unwrap().reason,
            "effect stage ordinal is out of range"
        );
    }

    #[test]
    fn rejects_a_different_opened_member_even_with_valid_bytes() {
        let (bytes, ..) = fixture();
        let member = MountedMember {
            expected_path: PATH,
            opened_path: "platform:/shaders/v2/fxdb/sga_ps5.fxdb",
            logical_len: bytes.len(),
            extended_stages: false,
        };
        assert_eq!(
            decode_mode_zero(member, bytes.into()).err().unwrap().reason,
            "input does not match the mounted startup member"
        );
    }
}
