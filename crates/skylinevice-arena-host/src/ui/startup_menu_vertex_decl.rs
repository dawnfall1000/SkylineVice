//! Native vertex input of the menu passes, read from the engine vertex
//! declaration the draw context actually binds at `ctx+0x121D0`.
//!
//! r52-u4 static proof (ELF VAs; PE RVA = VA + 0x10000; re-derived from the
//! original bytes by `tools/census/r52_u4/sf_decl.py`, which exits 1 on any
//! mismatch):
//!
//! * `ctx+0x121D0` is **not** a "stride + `[offset, code]` pairs" recipe. On the
//!   Scaleform draw path `01A20E4C..01A20E72` store
//!   `[[[HAL+0x2578]+0x10]+0x10]`: `HAL+0x2578` is the batch's Scaleform
//!   `VertexFormat` (`01A2010A` `[batch+0x30]` -> `01A2396D`), `+0x10` its
//!   system format, created once at `01A23A2F -> 01A24083 -> 01A240A4`
//!   (`0252B410(obj, VS desc)`), whose `+0x10` is the record returned by
//!   `0252B590` (`InternRetailImBufferRecipeWords`, `0252B51E`). The state
//!   flush (`00129BB0` -> `0012A198`) consumes the same record's `+0x120` fetch
//!   cache. The `im` passes bind the same record type.
//! * Record (`0252B590`): vtable `0A295D80` at `+0`, word count `+0x54`, flags
//!   `+0x55` (`(remap << 7) + streams`), word array pointer `+0x118` aimed at the
//!   record's own `+0x20F0` tail (`0252B84E`).
//! * `0252B410` packs one word per VS-descriptor attribute
//!   (`usage | index << 3 | fmt << 7 | offset << 13 | (usage * 4 + index) << 26`),
//!   so the layout is fixed per shader type (09EAAFD0 -> 09EDAFC0 descriptors):
//!   - `0x1005`/`0x100e` (VS desc 09EDD3C8 / 09EE3C48): semantic 24 RGBA8 @0
//!     (`acolor`), 25 RGBA8 @4 (`afactor`), 0 RG32F @8 (`pos`); stride 16.
//!   - `0x40006` (VS desc 09EDC6B8): semantic 24 RGBA8 @0 (`afactor`), 0 RG32F @4;
//!     stride 12.
//!   - SF_TexTG (type 2, 09EDC608) and SF_Solid (type 0x800000, 09EEE988):
//!     semantic 0 RG32F @0; stride 8.
//! * The stride is the batch `VertexFormat.Size` that `01A211D8..01A21205`
//!   publish in the low dword of `ctx+0x123C8`. `MapVertexFormat` (`005157A0`)
//!   lays the factor out as 4 bytes: `0x2211` @+0, batch index @+2 (`0x10421`,
//!   batch format only, `00515DB4`), EAlpha `0x1211` @+3; so VS106's
//!   `factor.z` is the UNORM8 batch index byte.
//!
//! Every pass input is resolved by engine semantic through the shared
//! `sv_shader::fetch::authored_attributes` contract and the shared
//! `vk_formats` table; a remapped record, a missing semantic, a foreign record
//! or a format whose route is not identity stops with the record dump.

use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::fetch::{Fetch, FetchSource, authored_attributes};

const PE_SHIFT: usize = 0x10000;
/// `&unk_A295D80`, stored at `+0` by `0252B801`/`0252BAA1`.
pub(crate) static DECLARATION_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuVertexDeclDeclarationVtable"));
const COUNT: usize = 0x54;
const FLAGS: usize = 0x55;
const WORDS: usize = 0x118;
const WORD_COPY: usize = 0x20F0;
/// Bytes of the record read before the word array.
pub(crate) const HEAD: usize = WORDS + 8;

/// Engine semantics of the menu vertex programs (`0252B410` packing).
pub(crate) const POSITION: u8 = 0;
pub(crate) const COLOR0: u8 = 24;
pub(crate) const COLOR1: u8 = 25;

/// One ordinary per-vertex input on binding 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MenuVertexInput {
    pub location: u32,
    pub format: vk::Format,
    pub offset: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Declaration {
    pub flags: u8,
    pub words: Vec<u32>,
}

/// Pure check of a record image: `head` is `HEAD` bytes at `record`, `words`
/// the `count` words at `[record+0x118]`.
pub(crate) fn declaration_from_parts(
    expected_vtable: usize,
    record: usize,
    head: &[u8],
    words: impl FnOnce(usize, usize) -> Vec<u32>,
) -> Result<Declaration> {
    ensure!(head.len() >= HEAD, "short vertex declaration head");
    let vtable = usize::from_le_bytes(head[..8].try_into()?);
    ensure!(
        vtable == expected_vtable,
        "ctx+121D0 {record:#x} is not an engine vertex declaration (vtable {vtable:#x}, expected {expected_vtable:#x})"
    );
    let count = usize::from(head[COUNT]);
    let flags = head[FLAGS];
    ensure!((1..=52).contains(&count), "vertex declaration {record:#x} has {count} words");
    ensure!(flags & 0x7f != 0, "vertex declaration {record:#x} was never completed (flags {flags:#04x})");
    ensure!(flags & 0x80 == 0, "vertex declaration {record:#x} is remapped (flags {flags:#04x}); not lowered");
    let array = usize::from_le_bytes(head[WORDS..WORDS + 8].try_into()?);
    ensure!(
        array == record + WORD_COPY,
        "vertex declaration {record:#x} word array {array:#x} is not its own +0x20F0 copy"
    );
    Ok(Declaration { flags, words: words(array, count) })
}

/// Read the record bound at `ctx+0x121D0` (or override record `+0x10`).
///
/// # Safety
/// `record` must be a live engine pointer (the draw context's current binding).
pub(crate) unsafe fn read_declaration(image: usize, record: usize) -> Result<Declaration> {
    ensure!(record != 0, "no vertex declaration bound at ctx+121D0");
    // Read only the fields the interner publishes, not padding or cache words.
    let mut head = [0; HEAD];
    let p = record as *const u8;
    unsafe {
        head[..8].copy_from_slice(&p.cast::<usize>().read_unaligned().to_le_bytes());
        head[COUNT] = p.add(COUNT).read();
        head[FLAGS] = p.add(FLAGS).read();
        head[WORDS..WORDS + 8].copy_from_slice(&p.add(WORDS).cast::<usize>().read_unaligned().to_le_bytes());
    }
    declaration_from_parts(image + PE_SHIFT + (*DECLARATION_VTABLE), record, &head, |array, count| {
        (0..count).map(|i| unsafe { (array as *const u32).add(i).read_unaligned() }).collect()
    })
}

/// `(location, engine semantic, components)` the native program reads.
pub(crate) fn fetches(inputs: &[(u32, u8, u8)]) -> Vec<Fetch> {
    inputs
        .iter()
        .map(|&(location, semantic, components)| Fetch {
            location,
            source: FetchSource::EngineSemantic(semantic),
            components,
        })
        .collect()
}

/// Resolve every input on stream 0 with the bound stream stride.
pub(crate) fn vertex_inputs(
    inputs: &[(u32, u8, u8)],
    declaration: &Declaration,
    stride: u32,
) -> Result<Vec<MenuVertexInput>> {
    ensure!(stride != 0 && stride % 4 == 0, "menu vertex stride {stride} is not a dword multiple");
    let resolved = authored_attributes(&fetches(inputs), declaration.flags, &declaration.words, &[stride])
        .with_context(|| format!(
            "menu vertex declaration words {:08x?} (flags {:#04x}, stride {stride}) do not supply {inputs:?}",
            declaration.words, declaration.flags
        ))?;
    resolved
        .into_iter()
        .map(|attribute| {
            ensure!(attribute.binding == 0, "menu vertex input on stream {}", attribute.binding);
            let mapped = crate::vk_formats::engine_format_to_vk(attribute.engine_format, 0)
                .with_context(|| format!("no Vulkan mapping for vertex format {:#x}", attribute.engine_format))?;
            let identity = vk::ComponentSwizzle::IDENTITY;
            ensure!(
                [mapped.swizzle.r, mapped.swizzle.g, mapped.swizzle.b, mapped.swizzle.a] == [identity; 4],
                "vertex format {:#x} needs a component route; a vertex fetch cannot apply it",
                attribute.engine_format
            );
            Ok(MenuVertexInput { location: attribute.location, format: mapped.format, offset: attribute.offset })
        })
        .collect()
}

/// UNORM8x4 factor: the batch-index byte VS106 reads as `factor.z`.
pub(crate) fn unorm8_component(vertex: &[u8], offset: u32, component: usize) -> Option<f32> {
    vertex.get(offset as usize + component).map(|&b| f32::from(b) / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(usage: u32, index: u32, fmt: u32, offset: u32) -> u32 {
        usage | index << 3 | fmt << 7 | offset << 13 | (usage * 4 + index) << 26
    }

    fn head(vtable: usize, record: usize, count: u8, flags: u8) -> Vec<u8> {
        let mut h = vec![0u8; HEAD];
        h[..8].copy_from_slice(&vtable.to_le_bytes());
        h[COUNT] = count;
        h[FLAGS] = flags;
        h[WORDS..WORDS + 8].copy_from_slice(&(record + WORD_COPY).to_le_bytes());
        h
    }

    #[test]
    fn packed_words_match_the_static_derivation() {
        // tools/census/r52_u4/sf_decl.py output
        assert_eq!(word(6, 0, 0x1c, 0), 0x6000_0E06);
        assert_eq!(word(6, 1, 0x1c, 4), 0x6400_8E0E);
        assert_eq!(word(0, 0, 0x10, 8), 0x0001_0800);
        assert_eq!(word(0, 0, 0x10, 4), 0x0000_8800);
        assert_eq!(word(0, 0, 0x10, 0), 0x0000_0800);
    }

    #[test]
    fn vertex_ealpha_layout_resolves_by_semantic() {
        let decl = Declaration { flags: 1, words: vec![0x6000_0E06, 0x6400_8E0E, 0x0001_0800] };
        let got = vertex_inputs(&[(0, POSITION, 2), (1, COLOR0, 4), (2, COLOR1, 4)], &decl, 16).unwrap();
        assert_eq!(got, vec![
            MenuVertexInput { location: 0, format: vk::Format::R32G32_SFLOAT, offset: 8 },
            MenuVertexInput { location: 1, format: vk::Format::R8G8B8A8_UNORM, offset: 0 },
            MenuVertexInput { location: 2, format: vk::Format::R8G8B8A8_UNORM, offset: 4 },
        ]);
        // Dither: the factor is semantic 24 there.
        let decl = Declaration { flags: 1, words: vec![0x6000_0E06, 0x0000_8800] };
        let got = vertex_inputs(&[(0, POSITION, 2), (1, COLOR0, 4)], &decl, 12).unwrap();
        assert_eq!(got[0].offset, 4);
        assert_eq!(got[1].offset, 0);
        // A missing semantic or a short stride stops.
        assert!(vertex_inputs(&[(0, POSITION, 2), (1, COLOR1, 4)], &decl, 12).is_err());
        assert!(vertex_inputs(&[(0, POSITION, 2)], &decl, 8).is_err());
    }

    #[test]
    fn im_position_colour_layout_ignores_unread_uv() {
        let decl = Declaration { flags: 1, words: vec![0x0000_0300, 0x6001_8E06, 0x7002_0807] };
        let got = vertex_inputs(crate::startup_menu_variant_layout::IM_POS_CPV, &decl, 24).unwrap();
        assert_eq!(got, vec![
            MenuVertexInput { location: 0, format: vk::Format::R32G32B32_SFLOAT, offset: 0 },
            MenuVertexInput { location: 1, format: vk::Format::R8G8B8A8_UNORM, offset: 12 },
        ]);
    }

    #[test]
    fn record_header_is_checked() {
        let (vt, rec) = (0x1000, 0x50_0000);
        let words = |_: usize, n: usize| vec![0x0000_0800; n];
        assert!(declaration_from_parts(vt, rec, &head(vt, rec, 1, 1), words).is_ok());
        assert!(declaration_from_parts(vt, rec, &head(vt + 8, rec, 1, 1), words).is_err());
        assert!(declaration_from_parts(vt, rec, &head(vt, rec, 1, 0x81), words).is_err());
        assert!(declaration_from_parts(vt, rec, &head(vt, rec, 0, 1), words).is_err());
        let mut moved = head(vt, rec, 1, 1);
        moved[WORDS..WORDS + 8].copy_from_slice(&0x1234usize.to_le_bytes());
        assert!(declaration_from_parts(vt, rec, &moved, words).is_err());
    }

    #[test]
    fn batch_index_byte_is_factor_z() {
        // factor @4: [0x2211 byte, pad, batch index, EAlpha]
        let vertex = [0u8, 0, 0, 0, 9, 0, 7, 200, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(unorm8_component(&vertex, 4, 2), Some(7.0 / 255.0));
    }
}
