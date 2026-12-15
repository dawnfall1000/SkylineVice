//! Embedded retail vertex fetches lowered at the engine vertex declaration.
//!
//! The stock interner copies authored declarations to `recipe+0x118` (ELF
//! 0252B939..94A). The stage materializer decodes the FXDB extension's 1-based
//! attribute remap to stage+0xd8 (08505D70..5FF5). On a cache miss the draw
//! flush joins those two by the authored semantic (0012B247..261), lowers
//! engine format and routing (0012B28B..361), and publishes the per-shader
//! table at ctx+0x49078. The separate stream table comes from the stream's
//! engine base + bound offset and stride (0012A330..3A6). Neither console table
//! is a native renderer input.
//!
//! The audited shaders use bits 0..4 of a table word for the V# index, bits
//! 5..6 for lane routing, 7..13 for the format override, 14..25 for byte offset
//! and bit 26 to select vertex or instance ID. Mapping each proven fetch to a
//! native attribute avoids encoding any of these fields as a GPU descriptor.
use crate::api::{Stage, StageInput, fnv1a64};
use crate::decode::{Enc, Inst, Program};
use crate::regs;
use anyhow::{Context, Result, ensure};

mod stream;

/// The audited contracts record an engine semantic directly. Generic
/// embedded fetches instead use the FXDB attribute-table index; the mounted
/// stage's extension must resolve it before any pipeline is bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchSource {
    EngineSemantic(u8),
    TableSlot(u8),
}

/// One native float32 Vulkan vertex input. The shader declaration does not
/// select storage format: the engine recipe does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub location: u32,
    pub source: FetchSource,
    pub components: u8,
}

impl Fetch {
    fn engine_semantic(self) -> Result<u8> {
        match self.source {
            FetchSource::EngineSemantic(semantic) => Ok(semantic),
            FetchSource::TableSlot(slot) => anyhow::bail!(
                "Location {} needs the mounted FXDB remap for attribute slot {slot}",
                self.location
            ),
        }
    }
}

/// One element of an authored, non-remapped engine declaration (no V#).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclarationElement {
    pub semantic: u8,
    pub engine_format: u8,
    pub offset: u32,
    pub stream: u8,
}

impl DeclarationElement {
    /// Interned recipe's `+0x118` word in the ordinary (non-remapped) arm.
    /// The caller verifies `recipe[0x55] & 0x80 == 0`. Reserved/offset aliases
    /// (`0x6000`, interner 0252B91C) are not part of this contract.
    pub fn from_engine_word(word: u32) -> Result<Self> {
        let semantic = (word >> 26) as u8;
        // The interner has other semantic encodings; the ordinary draw arm
        // indexes directly by bits 26..31. Reject reserved layout aliases.
        ensure!(
            semantic < 52 && word & 0x6000 == 0 && ((word >> 7) & 63) != 0,
            "unsupported retail vertex declaration word {word:#010x}"
        );
        let stream = ((word >> 20) & 15) as u8;
        let offset = (word >> 13) & 0x7f;
        Ok(Self {
            semantic,
            engine_format: ((word >> 7) & 63) as u8,
            offset,
            stream,
        })
    }
}

/// Result for the pipeline builder; the format is an engine selector for the
/// shared `vk_formats::engine_format_to_vk`, not an AGC enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Attribute {
    pub location: u32,
    pub binding: u8,
    pub engine_format: u8,
    pub offset: u32,
}

/// Resolve ordinary per-vertex inputs by semantic, not offset order. Strides
/// are the bound stream strides, not guessed from the end of the last field.
/// The recorder still validates live vertex/index windows and Vulkan format
/// features, includes formats/offsets/strides in the pipeline key, and retains
/// the streams through GPU consumption. No instance divisor, remap or
/// offset/format inheritance is admitted by this API.
pub fn attributes(
    fetches: &[Fetch],
    elements: &[DeclarationElement],
    strides: &[u32],
) -> Result<Vec<Attribute>> {
    fetches.iter().map(|fetch| {
        let semantic = fetch.engine_semantic()?;
        let mut matches = elements.iter().filter(|e| e.semantic == semantic);
        let elem = matches.next().with_context(|| format!("missing vertex semantic {semantic} for Location {}", fetch.location))?;
        ensure!(matches.next().is_none(), "duplicate vertex semantic {semantic}");
        // Widths from RetailEngineSelectorStrideBits (09E8DC40; E13.tsv).
        // The shared VkFormat must deliver float32 inputs in channel order:
        // no integer-typed inputs, sRGB conversion, or image-view swizzles.
        // Packed formats align to the whole word; the recorder must still
        // check live VK_FORMAT_FEATURE_VERTEX_BUFFER_BIT support.
        let (bytes, align) = match elem.engine_format {
            0x02 => (16, 4), // 32_32_32_32 FLOAT
            0x06 => (12, 4), // 32_32_32 FLOAT
            0x0a | 0x0b | 0x0d => (8, 2), // 16_16_16_16 FLOAT/UNORM/SNORM
            0x10 => (8, 4), // 32_32 FLOAT
            0x16 | 0x18 | 0x1a => (4, 4), // 10:10:10:2 SNORM/UNORM or 11:11:10 UFLOAT
            0x1c | 0x1f => (4, 1), // 8_8_8_8 UNORM/SNORM
            0x22 | 0x23 | 0x25 => (4, 2), // 16_16 FLOAT/UNORM/SNORM
            0x28 | 0x29 => (4, 4), // 32 FLOAT
            0x31 | 0x33 => (2, 1), // 8_8 UNORM/SNORM
            0x36 | 0x37 | 0x38 | 0x3a => (2, 2), // 16 FLOAT/UNORM/SNORM
            0x3d | 0x3f => (1, 1), // 8 UNORM/SNORM
            code => anyhow::bail!("vertex semantic {semantic}: unproved format selector {code:#x}"),
        };
        let stride = *strides.get(usize::from(elem.stream)).with_context(|| format!("vertex semantic {semantic} has no bound stream {}", elem.stream))?;
        ensure!(elem.offset % align == 0 && stride % align == 0 && elem.offset.checked_add(bytes).is_some_and(|end| end <= stride),
            "vertex semantic {semantic}: offset {}, element bytes {bytes}, alignment {align}, stride {stride}", elem.offset);
        Ok(Attribute { location: fetch.location, binding: elem.stream, engine_format: elem.engine_format, offset: elem.offset })
    }).collect()
}

/// Resolve the ordinary recipe as one transaction. Use words from the authored
/// layout/registry, not the compact Scaleform copy recipe or GPU fetch table.
/// `flags` is the interned recipe's byte +0x55; native producers that already
/// publish typed layout elements can use [`attributes`] instead.
pub fn authored_attributes(
    fetches: &[Fetch],
    flags: u8,
    words: &[u32],
    strides: &[u32],
) -> Result<Vec<Attribute>> {
    ensure!(
        flags & 0x80 == 0,
        "remapped retail vertex declaration is not admitted"
    );
    ensure!(
        (1..=52).contains(&words.len()),
        "invalid authored vertex declaration length {}",
        words.len()
    );
    let semantics = fetches
        .iter()
        .map(|f| f.engine_semantic())
        .collect::<Result<Vec<_>>>()?;
    let mut elements = Vec::new();
    for &word in words {
        // Ignore attributes the pass does not read. The stock remap has 0xff
        // for those semantics, so their stream/format is not consumed here.
        if semantics.contains(&((word >> 26) as u8)) {
            elements.push(DeclarationElement::from_engine_word(word)?);
        }
    }
    attributes(fetches, &elements, strides)
}

/// Resolve shader-side FXDB slots to authored engine semantics. Never infer
/// them from SGA Location, slot order, or a pipeline's stream/byte offsets.
pub fn resolve_slots(fetches: &[Fetch], extension: &[u8]) -> Result<Vec<Fetch>> {
    fetches
        .iter()
        .map(|f| {
            let FetchSource::TableSlot(slot) = f.source else {
                return Ok(*f);
            };
            let mut matches = (0..52).filter(|&s| extension_slot(extension, s) == Some(slot));
            let semantic = matches.next().with_context(|| {
                format!("FXDB remap has no engine semantic for attribute slot {slot}")
            })?;
            ensure!(
                matches.next().is_none(),
                "FXDB remap is ambiguous for attribute slot {slot}"
            );
            Ok(Fetch {
                source: FetchSource::EngineSemantic(semantic),
                ..*f
            })
        })
        .collect()
}

/// Decode the actual table used by the stock stage materializer, independent
/// of SGPRs or VkFormat. Each stage's audited pairing below was checked against
/// this table in `shaders.rpf`; callers with mounted data can repeat the check.
pub fn extension_slot(extension: &[u8], semantic: u8) -> Option<u8> {
    if semantic >= 52 {
        return None;
    }
    let field = |at| {
        Some(usize::from(u16::from_le_bytes(
            extension.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let offset = 9 + 24 * (field(0)? + field(2)?) + 8 * field(4)?;
    let slot = extension
        .get(offset + usize::from(semantic))?
        .checked_sub(1)?;
    (slot < 32).then_some(slot) // reject both missing/special and out-of-table slots
}

// The fingerprint ends at the audited `s_endpgm`, not at the start of the
// linker data guessed by an instruction sweep. PCs are shader-relative.
struct Case {
    ordinal: u32,
    end_pc: u32,
    hash: u64,
    inputs: &'static [u32],
    roots: [u16; 2], // FXDB direct vertex-buffer table and attribute table
    // (fetch PC, engine semantic, SGA Location, table slot, read components)
    loads: &'static [(u32, u8, u32, u8, u8)],
}

const CASES: &[Case] = &[
    Case {
        ordinal: 48,
        end_pc: 0x1ec,
        hash: 0x97b6bc30c65de78c,
        inputs: &[0x40900, 0x20d01],
        roots: [4, 6],
        loads: &[(0xe8, 0, 0, 1, 2), (0x16c, 24, 1, 0, 4)],
    },
    Case {
        ordinal: 54,
        end_pc: 0x224,
        hash: 0xe67891f872d1332e,
        inputs: &[0x40900, 0x40d01, 0x21102],
        roots: [4, 6],
        loads: &[
            (0xf0, 0, 0, 2, 2),
            // VS54: 0x4c loads slots 0/1 into s14/s15. Descriptor 0x114 uses s15
            // for the 0x194 fetch, while 0x11c uses s14 for 0x1e4.
            (0x194, 25, 2, 1, 4),
            (0x1e4, 24, 1, 0, 4),
        ],
    },
    Case {
        ordinal: 106,
        end_pc: 0x2a4,
        hash: 0x69e9068bcc9d53b0,
        inputs: &[0x40900, 0x40d01, 0x21102],
        roots: [4, 6],
        loads: &[
            (0xf4, 25, 2, 1, 4),
            (0x174, 0, 0, 2, 2),
            (0x1f0, 24, 1, 0, 4),
        ],
    },
    Case {
        ordinal: 2596,
        end_pc: 0x208,
        hash: 0xfb27fdda802c35fb,
        inputs: &[0x30900, 0x20c01, 0x40e02],
        roots: [0, 2],
        loads: &[
            (0x160, 0, 0, 0, 3),
            (0x174, 24, 2, 2, 1),
            (0x1d8, 28, 1, 1, 2),
        ],
    },
    Case {
        ordinal: 7018,
        end_pc: 0x180,
        hash: 0xe1a68cd6c9c5d312,
        inputs: &[0x30900],
        roots: [4, 6],
        loads: &[(0xec, 0, 0, 0, 3)],
    },
    // deferred_tiled VS161 `vs_portal_volume_d6ad0ea3_Wrapped` (stage key
    // d143205742476d5d, FXDB bank 0x40000). Same embedded-fetch shape as 7018:
    // s4 <- table word at s[14], V# <- s[12], one buffer_load_format_xyz at
    // 0xe4. The mounted extension (86 bytes) maps semantic 0 to slot 0 and
    // leaves every other semantic unmapped.
    Case {
        ordinal: 161,
        end_pc: 0x1b4,
        hash: 0x44b16428d3f1ad2d,
        inputs: &[0x30900],
        roots: [4, 6],
        loads: &[(0xe4, 0, 0, 0, 3)],
    },
];

fn find(input: &StageInput<'_>) -> Option<&'static Case> {
    if input.key.family != 0 || input.stage != Stage::Vertex {
        return None;
    }
    CASES.iter().find(|c| {
        c.ordinal == input.key.ordinal
            && input
                .code
                .get(..c.end_pc as usize + 4)
                .is_some_and(|code| fnv1a64(code) == c.hash)
    })
}

/// Contract for the selected stage. Generic fetches obtained without the
/// mounted FXDB extension keep slot identities; callers must resolve them
/// before passing them to [`attributes`] or [`authored_attributes`].
pub fn contract(input: &StageInput<'_>, extension: Option<&[u8]>) -> Result<Vec<Fetch>> {
    let Some(c) = find(input) else {
        // Mounted stage construction calls this for *all* stage types. Do
        // not let an unrelated decode failure change that adapter's behavior.
        if input.stage != Stage::Vertex || !crate::ngg::is_ngg(input) {
            return Ok(vec![]);
        }
        let Ok(prog) = crate::decode::decode_program_general(input.code) else {
            return Ok(vec![]);
        };
        let (_, fetches) = stream::prepare(input, prog)?;
        return match extension {
            Some(ext) => resolve_slots(&fetches, ext),
            None => Ok(fetches),
        };
    };
    ensure!(
        input
            .code
            .get(..c.end_pc as usize + 4)
            .is_some_and(|code| fnv1a64(code) == c.hash)
            && input.inputs == c.inputs
            && [input.direct_user_dwords[8], input.direct_user_dwords[10]] == c.roots.map(Some),
        "{}: embedded vertex-fetch shader fingerprint, semantics, or table roots changed",
        input.key
    );
    let mut fetches = Vec::new();
    for &(_, semantic, location, slot, components) in c.loads {
        ensure!(
            extension.is_none_or(|ext| extension_slot(ext, semantic) == Some(slot)),
            "{}: FXDB remap for vertex semantic {semantic} is not attribute slot {slot}",
            input.key
        );
        fetches.push(Fetch {
            location,
            source: FetchSource::EngineSemantic(semantic),
            components,
        });
    }
    fetches.sort_by_key(|f| f.location);
    Ok(fetches)
}

const SCALAR: &[&str] = &[
    "s_lshl_b32",
    "s_lshl4_add_u32",
    "s_bfe_u32",
    "s_bfe_u64",
    "s_and_b32",
    "s_or_b32",
    "s_cmp_eq_u32",
    "s_cselect_b64",
    "s_cselect_b32",
    "s_mov_b32",
];
const ONE: &str = "native_vertex_fetch_b32";
const TWO: &str = "native_vertex_fetch_b64";

pub(crate) fn is_component(i: &Inst) -> bool {
    matches!(i.name, ONE | TWO)
}

/// IO pseudo-instructions use the VOP1 def/use shape: 1/2 written VGPRs,
/// inline source (no register read), and EXEC. Each original two-dword load
/// occupies at most two of these slots, so all source PCs stay unchanged.
fn component(pc: u32, dst: u32, fetch: Fetch, first: u32) -> Inst {
    let words = (u32::from(fetch.components) - first).min(2);
    Inst {
        pc: pc + first * 2,
        enc: Enc::VOP1,
        op: 1,
        nw: if fetch.components <= 2 { 2 } else { 1 },
        name: if words == 2 { TWO } else { ONE },
        w: [
            0x7e00_0280 | ((dst + first) << 17),
            fetch.location,
            u32::from(fetch.components),
            first,
            words,
        ],
    }
}

fn nop(i: &Inst) -> Inst {
    Inst {
        pc: i.pc,
        enc: Enc::SOPP,
        op: 0,
        nw: i.nw,
        name: "s_nop",
        w: [0xbf80_0000, 0, 0, 0, 0],
    }
}

pub(crate) fn prepare(input: &StageInput<'_>, mut prog: Program) -> Result<(Program, Vec<Fetch>)> {
    let Some(c) = find(input) else {
        return if input.stage == Stage::Vertex && crate::ngg::is_ngg(input) {
            stream::prepare(input, prog)
        } else {
            Ok((prog, vec![]))
        };
    };
    let fetches = contract(input, None)?;
    let (_, prologue) = crate::ngg::prologue(&prog).context("unproved NGG fetch prologue")?;
    let end = prog.index_of(c.end_pc).context("missing audited endpgm")?;
    let first_load = c.loads[0].0;
    let last_load = c.loads.last().context("empty fetch recipe")?.0;
    ensure!(
        prog.ins[end].name == "s_endpgm",
        "unexpected fetch-stage terminator"
    );
    let attr_base = u32::from(c.roots[1]) + crate::ngg::USER_SGPR_BASE;
    let vbase = u32::from(c.roots[0]) + crate::ngg::USER_SGPR_BASE;
    let mut ixs = Vec::with_capacity(c.loads.len());
    for &(pc, semantic, location, _, components) in c.loads {
        let ix = prog
            .index_of(pc)
            .with_context(|| format!("missing fetch instruction {pc:#x}"))?;
        let i = prog.ins[ix];
        ensure!(
            i.enc == Enc::MUBUF
                && i.w[0] == 0xe000_2000 | ((u32::from(components) - 1) << 18)
                && i.w[1] & 0x00e0_0000 == 0
                && i.nw == 2,
            "unproved formatted read at {pc:#x}"
        );
        let dst = (i.w[1] >> 8) & 0xff;
        let fetch = Fetch {
            location,
            source: FetchSource::EngineSemantic(semantic),
            components,
        };
        prog.ins[ix] = component(pc, dst, fetch, 0);
        ixs.push((ix, (components > 2).then(|| component(pc, dst, fetch, 2))));
    }
    // Walk the straight-line body backwards. Removing a SGPR write must not
    // remove a value (including SCC or either VCC word) read anywhere in the
    // native body. Only allow the audited recipe arithmetic, masked index
    // selection, and loads from the two direct tables to be dropped. In
    // particular keep SRT/CB loads and all flat batch-row reads.
    let (mut s, mut v, mut scc) = (0u128, [0u128; 2], false);
    let (mut descriptors, mut attrs) = (0, 0);
    for idx in (prologue + 1..=end).rev() {
        let i = &prog.ins[idx];
        ensure!(
            !i.name.starts_with("s_cbranch")
                && !matches!(i.name, "s_branch" | "s_setpc_b64" | "s_swappc_b64"),
            "branch in audited vertex-fetch body at {:#x}",
            i.pc
        );
        let mut a = regs::access(i)
            .with_context(|| format!("vertex-fetch liveness: {} at {:#x}", i.name, i.pc))?;
        if let Some(extra) = ixs
            .iter()
            .find(|(ix, _)| *ix == idx)
            .and_then(|(_, extra)| extra.as_ref())
        {
            let extra = regs::access(extra).context("unmodeled second fetch write")?;
            a.vwrite[0] |= extra.vwrite[0];
            a.vwrite[1] |= extra.vwrite[1];
        }
        // s_lshl4_add changes SCC; older register liveness missed that form.
        let writes_scc = a.scc_write || i.name == "s_lshl4_add_u32";
        let smem_base = (i.w[0] & 0x3f) * 2;
        let attr_load = i.pc < last_load
            && smem_base == attr_base
            && matches!(i.name, "s_load_dword" | "s_load_dwordx2")
            && i.w[1] >> 25 == 125;
        let desc_load = i.pc < last_load
            && smem_base == vbase
            && i.name == "s_load_dwordx4"
            && i.w[1] >> 25 != 125;
        let index_select = i.name == "v_cndmask_b32"
            && i.enc == Enc::VOP3
            && i.vop3_src_raw(0) == 264
            && i.vop3_src_raw(1) == 261;
        let dead = a.swrite & s == 0
            && a.vwrite[0] & v[0] == 0
            && a.vwrite[1] & v[1] == 0
            && !(writes_scc && scc);
        if dead
            && (attr_load
                || desc_load
                || (i.pc < last_load && (index_select || SCALAR.contains(&i.name))))
        {
            descriptors += usize::from(desc_load);
            attrs += usize::from(attr_load);
            prog.ins[idx] = Inst {
                pc: i.pc,
                enc: Enc::SOPP,
                op: 0,
                nw: i.nw,
                name: "s_nop",
                w: [0xbf80_0000, 0, 0, 0, 0],
            };
        } else {
            ensure!(
                !(attr_load || desc_load),
                "live console vertex-fetch table result at {:#x}",
                i.pc
            );
            s = (s & !a.swrite) | a.sread;
            v = [
                (v[0] & !a.vwrite[0]) | a.vread[0],
                (v[1] & !a.vwrite[1]) | a.vread[1],
            ];
            scc = (scc && !writes_scc) || a.scc_read;
        }
    }
    ensure!(
        descriptors == c.loads.len() && attrs != 0 && first_load > prog.ins[prologue].pc,
        "{}: did not prove every vertex descriptor dead after replacing its load ({descriptors} / {})",
        input.key,
        c.loads.len()
    );
    // Also protect against an ignored fetch field becoming live via a stray
    // indirect entry. These audited stages have none; insertion is in reverse
    // order to preserve pending instruction indices.
    for (ix, extra) in ixs.into_iter().rev() {
        if let Some(extra) = extra {
            prog.ins.insert(ix + 1, extra);
        }
    }
    Ok((prog, fetches))
}

/// Reflect descriptors for owner preflight after the same vertex fetch
/// preparation used by lowering. Proven vertex inputs no longer consume V#s.
pub fn reflect_prepared(
    input: &StageInput<'_>,
    hints: &crate::reflect::ReflectOptions,
) -> Result<crate::reflect::Reflection> {
    let decoded = crate::decode::decode_program_general(input.code)?;
    let (prepared, _) = prepare(input, decoded).context("vertex fetch prepare")?;
    Ok(crate::reflect::reflect(&prepared, input, hints)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_fetch_refuses_unproved_selectors() {
        let fetches = [Fetch {
            location: 0,
            source: FetchSource::EngineSemantic(0),
            components: 4,
        }];
        for selector in [0x17, 0x14, 0x15, 0x19, 0x1d, 0x1e] {
            // Missing mapping, size mismatch, B/R swizzle, integer and sRGB inputs.
            let error = authored_attributes(&fetches, 0, &[selector << 7], &[8]).unwrap_err();
            assert_eq!(error.to_string(), format!("vertex semantic 0: unproved format selector {selector:#x}"));
        }
    }

    #[test]
    fn slot_is_resolved_by_the_mounted_extension_not_location() {
        let fetches = [Fetch {
            location: 2,
            source: FetchSource::TableSlot(2),
            components: 4,
        }];
        let mut extension = [0; 61];
        extension[9 + 24] = 3;
        let words = [(24 << 26) | (1 << 20) | (0x1c << 7)];
        assert!(authored_attributes(&fetches, 0, &words, &[0, 4]).is_err());
        let resolved = resolve_slots(&fetches, &extension).unwrap();
        assert_eq!(resolved[0].source, FetchSource::EngineSemantic(24));
        let attrs = authored_attributes(&resolved, 0, &words, &[0, 4]).unwrap();
        assert_eq!(
            attrs[0],
            Attribute {
                location: 2,
                binding: 1,
                engine_format: 0x1c,
                offset: 0
            }
        );
        assert!(authored_attributes(&resolved, 0x80, &words, &[0, 4]).is_err());
        extension[9 + 25] = 3;
        assert!(resolve_slots(&fetches, &extension).is_err());
    }

    /// VS161 `vs_portal_volume_d6ad0ea3_Wrapped` code up to and including its
    /// `s_endpgm` (0x1b4) plus the following dword; `fnv1a64` of this is the
    /// case hash. Extracted from the FXDB bank at 0x40000 of `shaders.rpf`.
    const VS161_CODE: [u8; 440] = [
        0x03, 0x00, 0xa0, 0xbf, 0x03, 0xff, 0xeb, 0x93, 0x08, 0x00, 0x08, 0x00, 0x03, 0xff, 0x00, 0x87,
        0xff, 0x00, 0x00, 0x00, 0x6b, 0x8c, 0x6a, 0x8f, 0x00, 0x6a, 0x7c, 0x88, 0x00, 0x00, 0x80, 0xbf,
        0x09, 0x00, 0x90, 0xbf, 0xc0, 0x6b, 0xea, 0x81, 0xc1, 0x6a, 0xfe, 0x90, 0x41, 0x09, 0x00, 0xf8,
        0x00, 0x00, 0x00, 0x00, 0xc0, 0x00, 0xea, 0x81, 0x0f, 0xff, 0x8c, 0xbf, 0xc1, 0x6a, 0xfe, 0x90,
        0x07, 0x01, 0x00, 0xf4, 0x00, 0x00, 0x00, 0xfa, 0xff, 0x03, 0x80, 0xbe, 0x04, 0x02, 0x2c, 0x02,
        0xff, 0x03, 0x81, 0xbe, 0xac, 0x03, 0xac, 0x0f, 0x05, 0x09, 0x04, 0xf4, 0x20, 0x00, 0x00, 0xfa,
        0x7f, 0xc0, 0x8c, 0xbf, 0x04, 0x84, 0x6b, 0x8f, 0x04, 0xff, 0xea, 0x93, 0x1a, 0x00, 0x01, 0x00,
        0x6b, 0xff, 0x6b, 0x87, 0xf0, 0x01, 0x00, 0x00, 0x80, 0x6a, 0x06, 0xbf, 0x06, 0x08, 0x08, 0xf4,
        0x00, 0x00, 0x00, 0xd6, 0x7e, 0x80, 0x82, 0x85, 0x04, 0xff, 0x85, 0x93, 0x07, 0x00, 0x07, 0x00,
        0x04, 0xff, 0xea, 0x93, 0x05, 0x00, 0x02, 0x00, 0x05, 0x8c, 0x06, 0x8f, 0x6a, 0xff, 0xeb, 0x98,
        0x00, 0x00, 0x0c, 0x00, 0x7f, 0xc0, 0x8c, 0xbf, 0x23, 0xff, 0x6a, 0x87, 0x00, 0x00, 0xf8, 0xff,
        0x00, 0x6b, 0x80, 0x94, 0x6a, 0x06, 0x6a, 0x88, 0x00, 0x00, 0x01, 0xd5, 0x08, 0x0b, 0x0a, 0x00,
        0x6a, 0x00, 0x6a, 0x88, 0x04, 0xff, 0xeb, 0x93, 0x0e, 0x00, 0x0c, 0x00, 0x05, 0x80, 0x06, 0xbf,
        0x12, 0x0b, 0x10, 0xf4, 0x00, 0x00, 0x00, 0xfa, 0x23, 0x6a, 0x23, 0x85, 0x12, 0x04, 0x10, 0xf4,
        0x40, 0x00, 0x00, 0xfa, 0x00, 0x20, 0x08, 0xe0, 0x00, 0x00, 0x08, 0x6b, 0x12, 0x0a, 0x08, 0xf4,
        0xa0, 0x00, 0x00, 0xfa, 0x12, 0x02, 0x0c, 0xf4, 0x80, 0x00, 0x00, 0xfa, 0x70, 0x00, 0x8c, 0xbf,
        0x04, 0x00, 0x41, 0xd5, 0x00, 0x5d, 0xe8, 0x00, 0x05, 0x00, 0x41, 0xd5, 0x00, 0x5b, 0xe4, 0x00,
        0x00, 0x00, 0x41, 0xd5, 0x2c, 0x00, 0xe2, 0x00, 0x03, 0x00, 0x41, 0xd5, 0x32, 0x02, 0x12, 0x04,
        0x31, 0x02, 0x0a, 0x3e, 0x30, 0x02, 0x00, 0x3e, 0x36, 0x04, 0x06, 0x3e, 0x01, 0x00, 0x41, 0xd5,
        0x35, 0x04, 0x16, 0x04, 0x34, 0x04, 0x00, 0x3e, 0x02, 0x00, 0x41, 0xd5, 0x1b, 0x06, 0x7e, 0x00,
        0x06, 0x00, 0x41, 0xd5, 0x1a, 0x06, 0x7a, 0x00, 0x07, 0x00, 0x41, 0xd5, 0x19, 0x06, 0x76, 0x00,
        0x08, 0x00, 0x41, 0xd5, 0x18, 0x06, 0x72, 0x00, 0x28, 0x06, 0x08, 0x10, 0x17, 0x02, 0x04, 0x3e,
        0x16, 0x02, 0x0c, 0x3e, 0x15, 0x02, 0x0e, 0x3e, 0x14, 0x02, 0x10, 0x3e, 0x2a, 0x06, 0x0a, 0x10,
        0x13, 0x00, 0x04, 0x3e, 0x12, 0x00, 0x0c, 0x3e, 0x11, 0x00, 0x0e, 0x3e, 0x10, 0x00, 0x10, 0x3e,
        0x29, 0x06, 0x12, 0x10, 0x03, 0x00, 0x41, 0xd5, 0x0c, 0x02, 0x12, 0x04, 0x04, 0x00, 0x41, 0xd5,
        0x0e, 0x02, 0x16, 0x04, 0xcf, 0x08, 0x00, 0xf8, 0x08, 0x07, 0x06, 0x02, 0x0d, 0x02, 0x12, 0x3e,
        0x08, 0x00, 0x06, 0x3e, 0x0a, 0x00, 0x08, 0x3e, 0x09, 0x00, 0x12, 0x3e, 0x0f, 0x02, 0x00, 0xf8,
        0x03, 0x09, 0x04, 0x02, 0x00, 0x00, 0x81, 0xbf,
    ];
    /// The same stage's mounted FXDB extension (86 bytes, after the sgaProg).
    const VS161_EXTENSION: [u8; 86] = [
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x56, 0x00, 0x30, 0x04, 0xfd, 0x00, 0x00, 0x41, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xe0, 0x01, 0x00, 0x00, 0x91, 0x73, 0x48, 0x07, 0x91, 0x73, 0x48, 0x07,
        0x00, 0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0x00,
    ];

    fn vs161_input() -> StageInput<'static> {
        let mut input = StageInput::new(
            crate::StageKey { family: 0, ordinal: 161 },
            Stage::Vertex,
            &VS161_CODE,
        );
        input.user_sgprs = 8;
        input.direct_user_dwords[8] = Some(4);
        input.direct_user_dwords[10] = Some(6);
        input.srt_dwords = 4;
        input.inputs = vec![0x30900];
        input.outputs = vec![0];
        input.shader_registers = vec![
            (0xc8, 0),
            (0xc9, 0),
            (0x80, 0x0a00_02e0),
            (0x8a, 0x622c_01c2),
            (0x8b, 0x0003_0010),
            (0x207, 0),
            (0x2d5, 0x0200_2000),
        ];
        input
    }

    #[test]
    fn portal_volume_vs161_is_an_audited_fetch() {
        assert_eq!(fnv1a64(&VS161_CODE), 0x44b1_6428_d3f1_ad2d);
        let input = vs161_input();
        let expected = Fetch {
            location: 0,
            source: FetchSource::EngineSemantic(0),
            components: 3,
        };
        // The mounted FXDB remap resolves semantic 0 to attribute slot 0.
        assert_eq!(extension_slot(&VS161_EXTENSION, 0), Some(0));
        assert_eq!(extension_slot(&VS161_EXTENSION, 1), None);
        assert_eq!(contract(&input, Some(&VS161_EXTENSION)).unwrap(), vec![expected]);
        // Changed semantics or roots invalidate the contract.
        let mut changed = vs161_input();
        changed.inputs = vec![0x30900, 0x20d01];
        assert!(contract(&changed, None).is_err());
        let mut rooted = vs161_input();
        rooted.direct_user_dwords[10] = Some(4);
        assert!(contract(&rooted, None).is_err());

        let prog = crate::decode::decode_program_general(&VS161_CODE).unwrap();
        let (prepared, fetches) = prepare(&input, prog).unwrap();
        assert_eq!(fetches, vec![expected]);
        let load = prepared.index_of(0xe4).unwrap();
        assert!(is_component(&prepared.ins[load]));
    }

    #[test]
    fn portal_vs161_preflight_reflects_after_fetch_preparation() {
        let input = vs161_input();
        let hints = crate::reflect::ReflectOptions::default();
        let raw = crate::decode::decode_program_general(input.code).unwrap();
        let error = crate::reflect::reflect(&raw, &input, &hints).unwrap_err();
        assert!(
            matches!(
                error,
                crate::reflect::ReflectError::Unsupported { pc: 0xe4, ref what }
                    if what.contains("reformats V# from load at 0x7c")
            ),
            "{error}"
        );
        let reflected = reflect_prepared(&input, &hints).unwrap();
        assert!(!reflected.sites.contains_key(&0xe4));
    }
}
