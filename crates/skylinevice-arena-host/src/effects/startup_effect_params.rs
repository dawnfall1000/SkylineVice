//! CPU effect parameter layout (`effect+0`) for effects served from the mounted FXDB.
//!
//! # Stock contract (ELF proof in `target/handoff-effect-params.md`)
//!
//! `effect+0` of a stock effect object is **not** a vtable and **not** the `+C98`
//! annotation table. It is a 0x70-byte *effect parameter layout* that the FXDB
//! completion code allocates from the engine heap and fills with
//! `0851FE00 BuildEffectParameterLayout(layout, effect)` (stored at `0854936D..08549373`
//! right after `0851E830 DeserializeFxdbEffect` filled `+C38..+CFD`). It is derived only
//! from CPU data of the effect object:
//!
//! * `+C88` primary semantic declaration table (`u16` count, records at `+8`, 24 bytes),
//! * `+C70` pass rows (24 bytes each, followed immediately by the per-pass list region),
//! * `+CFA` pass count and `+CFD` side-record flag byte,
//! * the engine semantic registry (`0299ADE0`), here the native
//!   [`EffectSemantics`](crate::startup_effect_semantics::EffectSemantics).
//!
//! Its sole stock consumer is the parameter-wrapper constructor `03949320`
//! (`InitializeEffectParameterWrapper`): `+0/+1` counts, `+4` entry count, `+6` backing
//! extent, `+0x18` per-group lengths, `+0x20` group declaration pointers, `+0x50` entry
//! table. No console object is referenced: every slot is a plain CPU array.
//!
//! Layout of the object (offsets from the stock builder):
//!
//! | off | size | content |
//! |-----|------|---------|
//! | 0x00 | u8 | count of kind-3 (constant-buffer group) declarations |
//! | 0x01 | u8 | count of kind-0 declarations |
//! | 0x02 | u8 | count of kind-1 declarations |
//! | 0x03 | u8 | count of kind-2 declarations |
//! | 0x04 | u8 | entry count (`+0x50` array length) |
//! | 0x05 | u8 | 1 when any pass carries an id byte other than 0xFF |
//! | 0x06 | u16 | parameter backing extent `sum(group sizes) + 8 * (k0 + k3)` |
//! | 0x08 | ptr | `[k0]` u8 key (0xFF or declaration byte 2) |
//! | 0x10 | ptr | `[k0]` u8 declaration byte 1 `& 0xF` |
//! | 0x18 | ptr | `[k3]` u16 group size |
//! | 0x20 | ptr | `[k3]` pointer to the group's declaration record in `+C88` |
//! | 0x28 | ptr | `[k3]` u16 semantic id |
//! | 0x30 | ptr | `[k0]` u16 semantic id |
//! | 0x38 | ptr | `[k1]` u16 semantic id |
//! | 0x40 | ptr | `[k2]` u32 declaration hash |
//! | 0x48 | ptr | `[k2]` u16 semantic id |
//! | 0x50 | ptr | `[entries]` 16 bytes `{u64 hash/alias, u16 index, u16 record, u8 kind}` |
//! | 0x58 | ptr | `[passes]` u16 start of the pass record in `+0x60` |
//! | 0x60 | ptr | per pass `{id, flag, nA, A.., nD, D..}` |
//! | 0x68 | u16 | pass count |
//! | 0x6A | u16 | length of the `+0x60` array |
//!
//! Not modelled: the builder's tail (`08520B23..08520BCC`) copies a registry default into a
//! guest global word when no pass carries an id; it needs guest writes and is outside the
//! owner (recorded in the handoff).
use super::startup_full_effect_mount::FullEffectCatalog;
use super::startup_row180_effect_hooks::serve_literal;
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_effect_db::Effect;
use crate::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, bail, ensure};
use std::ops::Range;
use std::sync::Arc;

const SHARED_REFERENCE: u32 = 0x8000_0000;
const SEMANTIC_FLAG_KEY: u32 = 0x1c57_54ec;
const MAX_LIST: usize = 256;
const RECORD: usize = 24;

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    let raw = bytes
        .get(at..at + 2)
        .context("parameter layout read out of range")?;
    Ok(u16::from_le_bytes(raw.try_into()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    let raw = bytes
        .get(at..at + 4)
        .context("parameter layout read out of range")?;
    Ok(u32::from_le_bytes(raw.try_into()?))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SharedTable {
    /// `0x80000000`: the catalog-wide shared block.
    Reference,
    Inline(Range<usize>),
    Empty,
}

/// Source ranges of one FXDB effect that the stock deserializer lays into the object.
#[derive(Debug)]
pub(crate) struct Layout {
    /// Data of the array that follows the pass rows (its count word is not copied by
    /// stock, so the lists start exactly at the end of the rows in the stock object).
    pub pass_lists: Range<usize>,
    pub shared: SharedTable,
    /// `+C88` payload.
    pub primary: Range<usize>,
    /// `+CFD`: top byte of the side-record count word.
    pub side_flag: u8,
}

/// Re-walk `effect.body` exactly as `startup_effect_db::effect` and keep the ranges the
/// decoder does not retain.
pub(crate) fn layout(bytes: &[u8], effect: &Effect) -> Result<Layout> {
    let mut at = effect.body.start;
    let mut word = |at: &mut usize| -> Result<usize> {
        let value = u32_at(bytes, *at)? as usize;
        *at += 4;
        Ok(value)
    };
    for _ in 0..6 {
        let count = word(&mut at)?;
        at += count * 4;
    }
    at += 0x50;
    for stride in [0x10usize, 0x18, 0x44, 0x24] {
        let count = word(&mut at)?;
        at += count * stride;
    }
    let techniques = word(&mut at)?;
    ensure!(
        effect.techniques == (at..at + techniques * 4),
        "technique table moved"
    );
    at += techniques * 4;
    let passes = word(&mut at)?;
    ensure!(
        effect.passes == (at..at + passes * RECORD),
        "pass table moved"
    );
    at += passes * RECORD;
    let lists = word(&mut at)?;
    let pass_lists = at..at + lists * 4;
    ensure!(
        pass_lists.end <= bytes.len(),
        "pass lists exceed the member"
    );
    at = pass_lists.end;
    let shared_len = word(&mut at)?;
    let shared = if shared_len as u32 == SHARED_REFERENCE {
        SharedTable::Reference
    } else if shared_len == 0 {
        SharedTable::Empty
    } else {
        let range = at..at + shared_len;
        at = range.end;
        SharedTable::Inline(range)
    };
    let primary_len = word(&mut at)?;
    let primary = at..at + primary_len;
    at = primary.end;
    let parameter_len = word(&mut at)?;
    ensure!(
        effect.parameters == (at..at + parameter_len),
        "parameter table moved"
    );
    at += parameter_len;
    let side = u32_at(bytes, at)?;
    ensure!(
        primary.end <= bytes.len(),
        "primary table exceeds the member"
    );
    Ok(Layout {
        pass_lists,
        shared,
        primary,
        side_flag: (side >> 24) as u8,
    })
}

/// Pass rows followed by the list region: the stock `+C70` image.
pub(crate) fn pass_block(bytes: &[u8], effect: &Effect, layout: &Layout) -> Box<[u8]> {
    let mut block = Vec::with_capacity(effect.passes.len() + layout.pass_lists.len());
    block.extend_from_slice(&bytes[effect.passes.clone()]);
    block.extend_from_slice(&bytes[layout.pass_lists.clone()]);
    block.into_boxed_slice()
}

#[repr(C, align(16))]
struct Header([u8; 0x70]);

/// Owned storage behind one published layout. Title-lifetime, never freed.
pub(crate) struct ParameterLayout {
    header: Box<Header>,
    #[allow(dead_code)] // The header's slots point into these.
    arrays: Vec<Box<[u8]>>,
}

impl ParameterLayout {
    pub(crate) fn address(&self) -> usize {
        self.header.0.as_ptr().addr()
    }

    pub(crate) fn header(&self) -> &[u8; 0x70] {
        &self.header.0
    }
}

struct Record<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Record<'_> {
    fn b(&self, i: usize) -> u8 {
        self.bytes[self.at + i]
    }
    fn w(&self, i: usize) -> u16 {
        u16::from_le_bytes([self.b(i), self.b(i + 1)])
    }
    fn d(&self, i: usize) -> u32 {
        u32::from_le_bytes([self.b(i), self.b(i + 1), self.b(i + 2), self.b(i + 3)])
    }
    fn kind(&self) -> usize {
        usize::from((self.b(0) >> 4) & 3)
    }
    /// The stock include test: an annotation `0x1C5754EC` with flag bits clear and a
    /// non-zero value.
    fn included(&self) -> Result<bool> {
        let count = usize::from(self.b(3));
        if count == 0 {
            return Ok(false);
        }
        let start = self.at + usize::from(self.w(0xe));
        ensure!(
            start + count * 8 <= self.bytes.len(),
            "annotation rows exceed the declaration table"
        );
        for j in 0..count {
            let key = u32_at(self.bytes, start + j * 8)?;
            if key & !3 == SEMANTIC_FLAG_KEY {
                return Ok(key & 3 == 0 && u32_at(self.bytes, start + j * 8 + 4)? != 0);
            }
        }
        Ok(false)
    }
}

fn put16(header: &mut [u8; 0x70], at: usize, value: u16) {
    header[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

/// `0851FE00` over CPU data.
///
/// * `decl`: the `+C88` payload (`u16` count, header 8, records of 24 bytes, annotation and
///   nested rows) - must stay mapped for the title lifetime (record pointers are stored).
/// * `passes`: the `+C70` image (rows followed by the list region).
/// * `after_lists`: the dword that follows the list region in the stock object. The stock
///   deserializer lays the `+C78` pass-handle array directly behind the lists, and the builder
///   reads the dword behind the last pass's fourth list (the count word of a fifth list that
///   compute passes do not carry), so it sees `+C78[0]` there.
/// * `side_flag`: `+CFD`.
/// * `semantic`: engine semantic id for `(class, hash)`, 0 when unregistered
///   (`0299ADE0` returns 0).
pub(crate) fn build(
    decl: &[u8],
    passes: &[u8],
    pass_count: u16,
    side_flag: u8,
    after_lists: u32,
    semantic: &dyn Fn(u8, u32) -> u16,
) -> Result<ParameterLayout> {
    let count = if decl.len() >= 2 {
        usize::from(u16_at(decl, 0)?)
    } else {
        0
    };
    ensure!(
        count == 0 || decl.len() >= 8 + count * RECORD,
        "declaration table truncated"
    );
    let records: Vec<Record<'_>> = (0..count)
        .map(|i| Record {
            bytes: decl,
            at: 8 + i * RECORD,
        })
        .collect();

    // Pass 1 (08 51FE6C..): per-kind hash lists, kind-0 keys, totals.
    let mut lists: [Vec<u32>; 4] = Default::default();
    let mut key0: Vec<u8> = Vec::new();
    let mut total = 0usize;
    let mut group_bytes = 0usize;
    let mut included = Vec::new();
    for (index, record) in records.iter().enumerate() {
        if !record.included()? {
            continue;
        }
        let kind = record.kind();
        let mut addend = 1usize;
        match kind {
            0 => {
                let mut key = 0xffu8;
                if side_flag != 0 && (record.b(5) as i8) <= -65 {
                    key = record.b(2);
                    // 0851FF22: INT 41 when the declaration byte is not below +CFD.
                    ensure!(
                        key < side_flag,
                        "kind-0 key {key:#x} is not below the effect side flag {side_flag:#x}"
                    );
                }
                key0.push(key);
            }
            3 => {
                let size = usize::from(record.w(0xc));
                if size == 0 {
                    continue;
                }
                group_bytes += size;
                addend = usize::from(record.b(4));
            }
            _ => {}
        }
        total += addend;
        lists[kind].push(record.d(0x10));
        ensure!(lists[kind].len() <= MAX_LIST, "declaration list overflow");
        included.push(index);
    }
    let [c0, c1, c2, c3] = [0, 1, 2, 3].map(|k| lists[k].len());
    ensure!(
        total <= 0xff,
        "parameter entry count {total} exceeds a byte"
    );

    // Pass 2 (085200?..): per-pass reference lists.
    let pass_count = usize::from(pass_count);
    ensure!(
        passes.len() >= pass_count * RECORD,
        "pass table shorter than +CFA"
    );
    let mut starts: Vec<u8> = Vec::with_capacity(pass_count * 2);
    let mut out: Vec<u8> = Vec::new();
    let mut any_id = false;
    for p in 0..pass_count {
        let row = Record {
            bytes: passes,
            at: p * RECORD,
        };
        ensure!(out.len() <= 0xffff, "pass list array overflow");
        starts.extend_from_slice(&(out.len() as u16).to_le_bytes());
        let start = out.len();
        out.extend_from_slice(&[0, 0, 0]);
        let list = p * RECORD + usize::from(row.w(0x10));
        let a_count = u32_at(passes, list)? as usize;
        let a_end = list + 4 + a_count * 4;
        ensure!(a_end <= passes.len(), "pass list A exceeds the lists");
        if a_count != 0 && c0 != 0 {
            for k in 0..a_count {
                let value = u32_at(passes, list + 4 + k * 4)?;
                if let Some(j) = (0..c0).find(|&j| key0[j] == 0xff && lists[0][j] == value) {
                    out[start + 2] += 1;
                    out.push(j as u8);
                }
            }
        }
        let b_count = u32_at(passes, a_end)? as usize;
        let c_at = a_end + 4 + b_count * 4;
        let c_count = u32_at(passes, c_at)? as usize;
        let d_at = c_at + 4 + c_count * 4;
        let d_count = u32_at(passes, d_at)? as usize;
        ensure!(
            d_at + 4 + d_count * 4 <= passes.len(),
            "pass list D exceeds the lists"
        );
        let tail = d_at + 4 + d_count * 4;
        ensure!(tail <= passes.len(), "pass lists D/E exceed the lists");
        let d_slot = out.len();
        out.push(0);
        if d_count != 0 && c3 != 0 {
            for k in 0..d_count {
                let value = u32_at(passes, d_at + 4 + k * 4)?;
                if let Some(j) = (0..c3).find(|&j| lists[3][j] == value) {
                    out[d_slot] += 1;
                    out.push(j as u8);
                }
            }
        }
        let e = if tail + 4 <= passes.len() {
            u32_at(passes, tail)?
        } else {
            after_lists
        };
        if side_flag == 0 {
            out[start] = 0xff;
            out[start + 1] = 0;
        } else {
            let id = (u32::from(row.b(5) != 0) << 7) | e;
            out[start] = id as u8;
            out[start + 1] = u8::from(e < 0x100);
            if id as u8 != 0xff {
                any_id = true;
            }
        }
    }
    ensure!(out.len() <= 0xffff, "pass list array overflow");

    // Allocations (0852017C..0852066D).
    let mut a8 = vec![0u8; c0];
    let mut a10 = vec![0u8; c0];
    let mut a18 = vec![0u8; c3 * 2];
    let mut a20 = vec![0u8; c3 * 8];
    let mut a28 = vec![0u8; c3 * 2];
    let mut a30 = vec![0u8; c0 * 2];
    let mut a38 = vec![0u8; c1 * 2];
    let mut a40 = vec![0u8; c2 * 4];
    let mut a48 = vec![0u8; c2 * 2];
    let mut a50 = vec![0u8; total * 16];

    // Pass 3 (08520765..): fill, same inclusion test.
    let (mut n0, mut n1, mut n2, mut group, mut entry) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for &index in &included {
        let record = &records[index];
        let kind = record.kind();
        let put_entry =
            |a50: &mut Vec<u8>, entry: usize, hash: u64, slot: u16, record_index: u16, kind: u8| {
                let at = entry * 16;
                a50[at..at + 8].copy_from_slice(&hash.to_le_bytes());
                a50[at + 8..at + 10].copy_from_slice(&slot.to_le_bytes());
                a50[at + 0xa..at + 0xc].copy_from_slice(&record_index.to_le_bytes());
                a50[at + 0xc] = kind;
            };
        match kind {
            3 => {
                let size = record.w(0xc);
                // Same skip as pass 1: no group, no entries.
                if size == 0 {
                    continue;
                }
                a18[group * 2..group * 2 + 2].copy_from_slice(&size.to_le_bytes());
                let id = semantic(3, record.d(0x10));
                a28[group * 2..group * 2 + 2].copy_from_slice(&id.to_le_bytes());
                a20[group * 8..group * 8 + 8]
                    .copy_from_slice(&(decl.as_ptr().addr() + record.at).to_le_bytes());
                for k in 0..usize::from(record.b(4)) {
                    // Entry `k` is the 24-byte nested record at `record + +6 + 24k`.
                    let nested = record.at + usize::from(record.w(6)) + k * RECORD;
                    ensure!(
                        nested + 0x18 <= decl.len(),
                        "nested declaration exceeds the table"
                    );
                    let hash = u64::from_le_bytes(decl[nested + 0x10..nested + 0x18].try_into()?);
                    // 085208A2..085208B4: ((+6 + 24 * record + 24 k) - 24 * count) / 24 as u16
                    // via the compiler's multiply by the inverse of 3.
                    let relative = (usize::from(record.w(6)) + (record.at - 8) + k * RECORD)
                        .wrapping_sub(count * RECORD) as u32;
                    let id16 = (relative >> 3).wrapping_mul(0xffff_aaab) as u16;
                    put_entry(&mut a50, entry, hash, group as u16, id16, 3);
                    entry += 1;
                }
                group += 1;
            }
            0 => {
                let id = semantic(0, record.d(0x10));
                a30[n0 * 2..n0 * 2 + 2].copy_from_slice(&id.to_le_bytes());
                a8[n0] = key0[n0];
                a10[n0] = record.b(1) & 0xf;
                put_entry(
                    &mut a50,
                    entry,
                    u64::from_le_bytes(decl[record.at + 0x10..record.at + 0x18].try_into()?),
                    n0 as u16,
                    index as u16,
                    0,
                );
                n0 += 1;
                entry += 1;
            }
            1 => {
                let id = semantic(1, record.d(0x10));
                a38[n1 * 2..n1 * 2 + 2].copy_from_slice(&id.to_le_bytes());
                put_entry(
                    &mut a50,
                    entry,
                    u64::from_le_bytes(decl[record.at + 0x10..record.at + 0x18].try_into()?),
                    n1 as u16,
                    index as u16,
                    1,
                );
                n1 += 1;
                entry += 1;
            }
            _ => {
                let hash = record.d(0x10);
                let id = semantic(2, hash);
                a48[n2 * 2..n2 * 2 + 2].copy_from_slice(&id.to_le_bytes());
                a40[n2 * 4..n2 * 4 + 4].copy_from_slice(&hash.to_le_bytes());
                put_entry(
                    &mut a50,
                    entry,
                    u64::from_le_bytes(decl[record.at + 0x10..record.at + 0x18].try_into()?),
                    n2 as u16,
                    index as u16,
                    2,
                );
                n2 += 1;
                entry += 1;
            }
        }
    }
    if (n0, n1, n2, group, entry) != (c0, c1, c2, c3, total) {
        bail!("parameter layout counts disagree between passes");
    }

    let extent = group_bytes + 8 * (c0 + c3);
    ensure!(extent <= 0xffff, "parameter backing extent exceeds 16 bits");
    let mut header = Box::new(Header([0; 0x70]));
    let raw = &mut header.0;
    raw[0] = c3 as u8;
    raw[1] = c0 as u8;
    raw[2] = c1 as u8;
    raw[3] = c2 as u8;
    raw[4] = total as u8;
    raw[5] = u8::from(any_id);
    put16(raw, 6, extent as u16);
    let arrays = vec![
        a8,
        a10,
        a18,
        a20,
        a28,
        a30,
        a38,
        a40,
        a48,
        a50,
        starts,
        out.clone(),
    ];
    let boxed: Vec<Box<[u8]>> = arrays.into_iter().map(Vec::into_boxed_slice).collect();
    // Slot order = header offsets 0x08,0x10,0x18,0x20,0x28,0x30,0x38,0x40,0x48,0x50,0x58,0x60.
    let slots = [
        0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58, 0x60,
    ];
    for (slot, array) in slots.into_iter().zip(&boxed) {
        // The stock allocator returns null for a zero-byte request.
        let pointer = if array.is_empty() {
            0
        } else {
            array.as_ptr().addr()
        };
        raw[slot..slot + 8].copy_from_slice(&pointer.to_le_bytes());
    }
    put16(raw, 0x68, pass_count as u16);
    put16(raw, 0x6a, out.len() as u16);
    Ok(ParameterLayout {
        header,
        arrays: boxed,
    })
}

/// Semantic ids as the stock registry (`0299ADE0`) answers them for an effect parse.
pub(crate) enum SemanticSource {
    Full(Arc<FullEffectCatalog>),
    Init(EffectSemantics),
}

impl SemanticSource {
    /// 0 when the pair is not registered (the stock lookup's miss value).
    pub(crate) fn id(&self, class: u8, hash: u32) -> u16 {
        let semantics = match self {
            Self::Full(full) => full.semantics(),
            Self::Init(init) => init,
        };
        semantics.lookup(class, hash).map_or(0, |id| id.value())
    }
}

/// Take the registry out from under the archive lock; the build below runs without it.
pub(crate) fn semantic_source() -> Result<SemanticSource> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing native archive bank")?;
    if let Some(full) = &archive.composition.full_effects {
        return Ok(SemanticSource::Full(Arc::clone(full)));
    }
    let init = archive
        .composition.effects
        .as_ref()
        .context("missing init FXDB seed owner")?;
    Ok(SemanticSource::Init(init.semantics.clone()))
}

/// Build the layout for a retained effect. A refusal leaves `effect+0` null (the previous
/// behaviour) and is reported; it never blocks the effect from being served.
pub(crate) fn publish(
    name: &str,
    decl: &[u8],
    passes: &[u8],
    pass_count: u16,
    side_flag: u8,
    after_lists: u32,
) -> Option<ParameterLayout> {
    let source = match semantic_source() {
        Ok(source) => source,
        Err(error) => {
            eprintln!("SkylineVice effect params '{name}': no semantic registry: {error:#}");
            return None;
        }
    };
    match build(
        decl,
        passes,
        pass_count,
        side_flag,
        after_lists,
        &|class, hash| source.id(class, hash),
    ) {
        Ok(layout) => Some(layout),
        Err(error) => {
            eprintln!(
                "SkylineVice effect params '{name}': layout refused, effect+0 stays null: {error:#}"
            );
            None
        }
    }
}

/// ELF VAs of the two inline planner probes' merge points (`0637E3B8`, `0637E43F`).
const INLINE_PROBES: [(&str, usize); 2] =
    [("trailmap", 0x0637_E3B8), ("trailmapCompute", 0x0637_E43F)];

/// Miss continuation of the planner's inline registry probes for `trailmap` (0) and
/// `trailmapCompute` (1). Returns the CPU effect object or 0 (stock publishes null).
///
/// # Safety
/// `image` is the PE base the installer passed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_effect_params_inline_lookup(
    image: *mut u8,
    which: usize,
) -> usize {
    let Some(&(name, caller)) = INLINE_PROBES.get(which) else {
        return 0;
    };
    effect_bridge_result("effect inline probe", || {
        serve_literal(image.addr(), name, caller)
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::startup_effect_db::{EffectCatalog, MountedMember, decode_mode_one, name_hash};
    use std::io::{Read, Seek, SeekFrom};

    fn mounted() -> Result<Arc<EffectCatalog>> {
        let path = std::env::var("SKYLINEVICE_SHADERS_RPF")
            .unwrap_or_else(|_| "G:/GTAVIPS5/shaders.rpf".into());
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        Ok(Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?))
    }

    /// Deterministic stand-in registry (zero for some hashes, like unregistered ones).
    fn fake_ids(class: u8, hash: u32) -> u16 {
        if hash % 7 == 0 {
            0
        } else {
            (u16::from(class) << 12) | (hash as u16 & 0xfff)
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn inline_probe_names_match_the_stock_keys() {
        assert_eq!(name_hash(b"trailmap"), 0xa006_2d75);
        assert_eq!(name_hash(b"trailmapCompute"), 0xcf19_31ca);
        assert_eq!(name_hash(b"trailmapRender"), 0x7740_914c);
        // No mounted catalog in this process: the bridge answers 0 and stock stays null.
        unsafe {
            assert_eq!(
                skylinevice_effect_params_inline_lookup(0x4000_0000 as *mut u8, 0),
                0
            );
            assert_eq!(
                skylinevice_effect_params_inline_lookup(0x4000_0000 as *mut u8, 9),
                0
            );
        }
    }

    /// Every effect of the mounted FXDB lays out, the layout walk matches the decoder, and
    /// (with `SKYLINEVICE_PARAMS_DUMP`) the inputs and outputs are written for the
    /// emulator differential against the stock `0851FE00`.
    #[test]
    fn mounted_every_effect_builds() -> Result<()> {
        let catalog = mounted()?;
        let bytes = catalog.bytes();
        let mut dump = String::from("[");
        let (mut ok, mut failed) = (0usize, Vec::new());
        for effect in &catalog.effects {
            let name = String::from_utf8_lossy(&bytes[effect.name.clone()]).into_owned();
            let lay = layout(bytes, effect)?;
            let block = pass_block(bytes, effect, &lay);
            assert_eq!(block.len(), effect.passes.len() + lay.pass_lists.len());
            let passes = (effect.passes.len() / RECORD) as u16;
            let decl = &bytes[lay.primary.clone()];
            match build(decl, &block, passes, lay.side_flag, 0x1234_5678, &fake_ids) {
                Ok(built) => {
                    ok += 1;
                    let h = built.header();
                    let ptr =
                        |slot: usize| usize::from_le_bytes(h[slot..slot + 8].try_into().unwrap());
                    let (k3, k0, k1, k2, total) = (
                        h[0] as usize,
                        h[1] as usize,
                        h[2] as usize,
                        h[3] as usize,
                        h[4] as usize,
                    );
                    let out_len = usize::from(u16::from_le_bytes([h[0x6a], h[0x6b]]));
                    let sizes = [
                        (0x08, k0),
                        (0x10, k0),
                        (0x18, k3 * 2),
                        (0x20, k3 * 8),
                        (0x28, k3 * 2),
                        (0x30, k0 * 2),
                        (0x38, k1 * 2),
                        (0x40, k2 * 4),
                        (0x48, k2 * 2),
                        (0x50, total * 16),
                        (0x58, usize::from(passes) * 2),
                        (0x60, out_len),
                    ];
                    if dump.len() > 1 {
                        dump.push(',');
                    }
                    dump.push_str(&format!(
                        "{{\"name\":\"{name}\",\"decl\":\"{}\",\"block\":\"{}\",\"passes\":{passes},\"cfd\":{},\"head\":\"{}\",\"slots\":{{",
                        hex(decl), hex(&block), lay.side_flag, hex(&h[..8])
                    ));
                    for (i, (slot, len)) in sizes.into_iter().enumerate() {
                        let mut data = if len == 0 {
                            Vec::new()
                        } else {
                            unsafe { std::slice::from_raw_parts(ptr(slot) as *const u8, len) }
                                .to_vec()
                        };
                        if slot == 0x20 {
                            // Pointers into `decl` as record offsets.
                            for chunk in data.chunks_mut(8) {
                                let at = usize::from_le_bytes(chunk.try_into().unwrap())
                                    - decl.as_ptr().addr();
                                chunk.copy_from_slice(&(at as u64).to_le_bytes());
                            }
                        }
                        if i > 0 {
                            dump.push(',');
                        }
                        dump.push_str(&format!("\"{slot}\":\"{}\"", hex(&data)));
                    }
                    dump.push_str("}}");
                }
                Err(error) => failed.push(format!("{name}: {error:#}")),
            }
        }
        dump.push(']');
        eprintln!("parameter layouts: {ok} built, {} refused", failed.len());
        for line in failed.iter().take(40) {
            eprintln!("  refused {line}");
        }
        if let Ok(path) = std::env::var("SKYLINEVICE_PARAMS_DUMP") {
            std::fs::write(path, dump)?;
        }
        assert!(failed.is_empty(), "{} effects refused", failed.len());
        Ok(())
    }

    /// Declaration record: class `kind`, annotation 0x1C5754EC (value 1), hash.
    fn decl_table(rows: &[(u8, u8, u16, u8, u32)]) -> Vec<u8> {
        // (kind, nested count, size, byte5, hash)
        let n = rows.len();
        let mut bytes = vec![0u8; 8 + n * RECORD];
        bytes[0..2].copy_from_slice(&(n as u16).to_le_bytes());
        let mut tail = Vec::new();
        for (i, &(kind, nested, size, b5, hash)) in rows.iter().enumerate() {
            let at = 8 + i * RECORD;
            bytes[at] = kind << 4;
            bytes[at + 3] = 1;
            bytes[at + 4] = nested;
            bytes[at + 5] = b5;
            bytes[at + 0xc..at + 0xe].copy_from_slice(&size.to_le_bytes());
            bytes[at + 0x10..at + 0x14].copy_from_slice(&hash.to_le_bytes());
            // Annotation row appended after the records, offset relative to the record.
            let ann = 8 + n * RECORD + tail.len();
            bytes[at + 0xe..at + 0x10].copy_from_slice(&((ann - at) as u16).to_le_bytes());
            tail.extend_from_slice(&SEMANTIC_FLAG_KEY.to_le_bytes());
            tail.extend_from_slice(&1u32.to_le_bytes());
        }
        bytes.extend_from_slice(&tail);
        bytes
    }

    /// One pass row + lists: A, B, C, D and the trailing E dword (stock memory image).
    fn pass_image(a: &[u32], d: &[u32], e: u32, b5: u8) -> Vec<u8> {
        let mut row = vec![0u8; RECORD];
        row[5] = b5;
        row[0x10..0x12].copy_from_slice(&(RECORD as u16).to_le_bytes());
        let mut image = row;
        let mut push = |list: &[u32]| {
            image.extend_from_slice(&(list.len() as u32).to_le_bytes());
            for v in list {
                image.extend_from_slice(&v.to_le_bytes());
            }
        };
        push(a);
        push(&[]); // B
        push(&[]); // C
        push(d);
        image.extend_from_slice(&e.to_le_bytes());
        image
    }

    fn ids(class: u8, hash: u32) -> u16 {
        (u16::from(class) << 12) | (hash as u16 & 0xfff)
    }

    #[test]
    fn builds_the_stock_object_shape() {
        // k0 hash 0x10 (key 0xff), k1 0x20, k2 0x30, k3 0x40 size 64 with 2 nested entries.
        let mut decl = decl_table(&[
            (0, 0, 0, 0, 0x10),
            (1, 0, 0, 0, 0x20),
            (2, 0, 0, 0, 0x30),
            (3, 2, 64, 0, 0x40),
        ]);
        // Nested records for the kind-3 group, appended after the annotation rows.
        let nested_at = decl.len();
        decl.extend_from_slice(&[0u8; 2 * RECORD]);
        let group_at = 8 + 3 * RECORD;
        let relative = (nested_at - group_at) as u16;
        decl[group_at + 6..group_at + 8].copy_from_slice(&relative.to_le_bytes());
        for k in 0..2 {
            let at = nested_at + k * RECORD + 0x10;
            decl[at..at + 4].copy_from_slice(&(0x100 + k as u32).to_le_bytes());
        }
        let passes = pass_image(&[0x10], &[0x40], 7, 1);
        let layout = build(&decl, &passes, 1, 2, 0, &ids).unwrap();
        let h = layout.header();
        assert_eq!(
            &h[..6],
            &[1, 1, 1, 1, 5, 1],
            "counts k3,k0,k1,k2,total,any-id"
        );
        // extent = 64 + 8 * (k0 + k3)
        assert_eq!(u16::from_le_bytes([h[6], h[7]]), 64 + 16);
        assert_eq!(u16::from_le_bytes([h[0x68], h[0x69]]), 1);
        let ptr = |slot: usize| usize::from_le_bytes(h[slot..slot + 8].try_into().unwrap());
        // Group pointer references the declaration record inside `decl`.
        let group = unsafe { *(ptr(0x20) as *const usize) };
        assert_eq!(group, decl.as_ptr().addr() + group_at);
        // Pass record: id = (b5 != 0) << 7 | E = 0x87, flag E < 0x100, one A match (k0 #0),
        // one D match (group #0).
        let record = ptr(0x60);
        let out = unsafe {
            std::slice::from_raw_parts(
                record as *const u8,
                usize::from(u16::from_le_bytes([h[0x6a], h[0x6b]])),
            )
        };
        assert_eq!(out, &[0x87, 1, 1, 0, 1, 0]);
        // Entries: k0, k1, k2 then the two nested group entries.
        let entries = unsafe { std::slice::from_raw_parts(ptr(0x50) as *const u8, 5 * 16) };
        assert_eq!(&entries[0xc..0xd], &[0]);
        assert_eq!(&entries[16 + 0xc..16 + 0xd], &[1]);
        assert_eq!(&entries[32 + 0xc..32 + 0xd], &[2]);
        assert_eq!(&entries[48 + 0xc..48 + 0xd], &[3]);
        assert_eq!(
            u64::from_le_bytes(entries[48..56].try_into().unwrap()),
            0x100
        );
        assert_eq!(
            u64::from_le_bytes(entries[64..72].try_into().unwrap()),
            0x101
        );
        assert_eq!(
            u16::from_le_bytes(entries[48 + 8..48 + 10].try_into().unwrap()),
            0,
            "group index"
        );
        // Semantic ids come from the registry closure.
        let k0_ids = unsafe { std::slice::from_raw_parts(ptr(0x30) as *const u8, 2) };
        assert_eq!(u16::from_le_bytes([k0_ids[0], k0_ids[1]]), ids(0, 0x10));
    }

    #[test]
    fn side_flag_zero_and_empty_tables() {
        let layout = build(&[], &[], 0, 0, 0, &ids).unwrap();
        assert_eq!(&layout.header()[..6], &[0; 6]);
        assert_eq!(
            u16::from_le_bytes([layout.header()[6], layout.header()[7]]),
            0
        );
        // Without +CFD every pass id is 0xFF and the flag byte 0.
        let decl = decl_table(&[(0, 0, 0, 0, 0x10)]);
        let passes = pass_image(&[0x10], &[], 5, 0);
        let layout = build(&decl, &passes, 1, 0, 0, &ids).unwrap();
        let record = usize::from_le_bytes(layout.header()[0x60..0x68].try_into().unwrap());
        let out = unsafe { std::slice::from_raw_parts(record as *const u8, 5) };
        assert_eq!(out, &[0xff, 0, 1, 0, 0]);
        assert_eq!(layout.header()[5], 0);
    }

    #[test]
    fn stock_assertions_and_bounds_fail_closed() {
        // kind 0, byte5 = 0x80 (<= -65), byte2 >= side flag: INT 41 in stock.
        let mut decl = decl_table(&[(0, 0, 0, 0x80, 0x10)]);
        decl[8 + 2] = 9;
        assert!(build(&decl, &[], 0, 3, 0, &ids).is_err());
        // Truncated pass lists.
        let decl = decl_table(&[(0, 0, 0, 0, 0x10)]);
        let mut passes = pass_image(&[0x10], &[], 5, 0);
        passes.truncate(30);
        assert!(build(&decl, &passes, 1, 1, 0, &ids).is_err());
        // Declarations without the annotation are not part of the layout.
        let mut decl = decl_table(&[(0, 0, 0, 0, 0x10)]);
        decl[8 + 3] = 0;
        let layout = build(&decl, &[], 0, 1, 0, &ids).unwrap();
        assert_eq!(layout.header()[1], 0);
    }
}
