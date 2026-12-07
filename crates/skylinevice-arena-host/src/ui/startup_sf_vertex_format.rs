//! Scaleform vertex formats of the three menu variant passes (`0x1005`
//! SF_VertexEAlpha, `0x100e` SF_BatchVertexCxformEAlpha, `0x40006`
//! SF_TexTGCxformEAlphaDither), recovered statically from the PS5 retail ELF
//! (r52-u1, Capstone + unicorn over `_decomp/ps5-retail/eboot.elf`; no title edge
//! observed). The compact CPU format model is a test oracle only: the live
//! draw binds the separate authored declaration read by `startup_menu_vertex_decl`.
//!
//! Engine evidence (ELF VAs):
//! * **HAL MapVertexFormat** `005157A0` (element build `00515B1D..00515C42`). For each attribute of the
//!   vertex shader descriptor (`desc+0x20` count byte, 32-byte records from
//!   `desc+0x30`, attribute code at record `+0`):
//!   - `(attr & 0xFF0F) == 0x1204` (afactor, Color index 1, 4 comps) emits two
//!     dest elements `{off, 0x2211}` (T0Weight8) and `{off+3, 0x1211}`
//!     (FactorAlpha8), remembers `off+2` as the batch instance byte, `off += 4`
//!     (`00515B33..00515B68`).
//!   - any other attribute copies the first source element whose usage/index
//!     byte matches (`(src ^ attr) & 0xFF00 == 0`, `00515BA0`) at the running
//!     offset; `(code & 0xFFF) == 0x251` (ColorARGB8 as one U32) becomes
//!     `(code & ~0xFFF) | 0x214` (four U8, `00515BDF..00515BF6`); the offset
//!     advances by `comps * TYPE_SIZE[type-1]` aligned up to 4 and the stride
//!     alignment is the max type size, at least 4 (`00515C02..00515C3E`,
//!     table `09EC3F50` = `[1,1,2,2,4,4]`).
//!   - The batch format (second `00516180` call) inserts `{off+2, 0x10421}`
//!     (Instance) before the FactorAlpha8 element, or appends it at the aligned
//!     end when the shader has no factor (`00515DB4`, `0051605E`).
//!   - `00516180` interns `{stride = align(size, max_align), elements}`.
//! * **Shader descriptors**: selector -> index `01A27FA0` (jump table), index ->
//!   dword `09EAAFD0 + 8*i` -> descriptor pointer `09EDAFC0 + 8*d` (relocated):
//!   `0x1005` -> `09EDD3C8` attrs `[0x204, 0x1204, 0x104]`; `0x100e` -> `09EE3C48`
//!   same attrs (header flag dword `+8 = 8`, the batch shader);
//!   `0x40006` -> `09EDC6B8` attrs `[0x1204, 0x104]`.
//! * **CPU converter table** `0ABD5960` (`{src, dst, mask, fn}`): `0x132->0x133`,
//!   `0x132->0x162` (`0222A970`, sign-extend S16x2 to F32x2), `0x251<->0x214`
//!   (`0222A9B0`, R/B swap of one U32), `0x400->0x10421` (`0222A6C0`).
//!   Static Scaleform source formats at `0ABD5A30/5A50/5A70`, e.g.
//!   `VertexXY16iCF32 = [0,0x132][4,0x251][8,0x1211][9,0x2211]`.
//! * **Normalization**: VS106 (`scaleform_shaders_base2` stage 106, batch) loads
//!   `s_mov_b32 s16, 0x447F028F` (1020.04 = 4 * 255.01) at `+0x64` and computes
//!   the row index as `factor.z * 1020.04 + bias`, i.e. the instance byte is read
//!   as UNORM8 (index in `[0,1]`, 4 rows per instance). Type nibble 1 (U8) is
//!   therefore fetched UNORM; the colour element `0x214` has the same type.
//!   INFERENCE (not from the engine element-word builder `0x00129BB0+0x1680`, whose
//!   per-code GPU format table was not decoded): colour uses the same UNORM8x4
//!   fetch. Witness: the first live variant draw's element words at
//!   `[recipe+0x118]` bits 7..13.
//!
//! Byte `+1` of the factor group is never written by the converter; the
//! lowered shaders must not read factor.y (`startup_ui_menu_lower` reads x/z/w).

use anyhow::{Result, ensure};
#[cfg(test)]
use anyhow::bail;
use ash::vk;

/// Scaleform element codes used by the variant passes.
#[cfg(test)]
pub(crate) const COLOR_RGBA8: u32 = 0x214;
#[cfg(test)]
pub(crate) const COLOR_ARGB8: u32 = 0x251;
#[cfg(test)]
pub(crate) const T0_WEIGHT8: u32 = 0x2211;
#[cfg(test)]
pub(crate) const FACTOR_ALPHA8: u32 = 0x1211;
#[cfg(test)]
pub(crate) const INSTANCE8: u32 = 0x10421;
/// `09EC3F50`: byte size per type nibble 1..=6 (U8, U8N, S16, U16, U32, F32).
#[cfg(test)]
const TYPE_SIZE: [u32; 6] = [1, 1, 2, 2, 4, 4];

/// Vertex shader attribute codes from the retail shader descriptors, and
/// whether the pass draws with the batch (instance) format.
#[cfg(test)]
pub(crate) fn shader_attributes(selector: u32) -> Option<(&'static [u32], bool)> {
    match selector {
        0x1005 => Some((&[0x204, 0x1204, 0x104], false)),
        0x100e => Some((&[0x204, 0x1204, 0x104], true)),
        0x40006 => Some((&[0x1204, 0x104], false)),
        _ => None,
    }
}

#[cfg(test)]
fn type_size(code: u32) -> Option<u32> {
    let t = (code >> 4) & 0xF;
    (1..=6).contains(&t).then(|| TYPE_SIZE[t as usize - 1])
}

/// Port of the element construction in `005157A0`: dest rows `[offset, code]`
/// and stride for `attrs` over `source` (a Scaleform element list).
#[cfg(test)]
pub(crate) fn map_vertex_format(attrs: &[u32], source: &[[u32; 2]], batch: bool) -> Result<(Vec<[u32; 2]>, u32)> {
    let mut offset = 0u32;
    let mut align = 4u32;
    let mut rows: Vec<[u32; 2]> = Vec::new();
    let mut factor: Option<(usize, u32)> = None;
    for &attr in attrs {
        if attr & 0xFF0F == 0x1204 {
            rows.push([offset, T0_WEIGHT8]);
            factor = Some((rows.len(), offset + 2));
            rows.push([offset + 3, FACTOR_ALPHA8]);
            offset += 4;
            continue;
        }
        let Some(&[_, mut code]) = source.iter().take_while(|e| e[1] != 0).find(|e| (e[1] ^ attr) & 0xFF00 == 0) else {
            // 00515C66: the engine returns null formats; the title draws nothing.
            bail!("no source element for shader attribute {attr:#x}");
        };
        if code & 0xFFF == COLOR_ARGB8 {
            code = (code & !0xFFF) | COLOR_RGBA8;
        }
        let size = type_size(code).ok_or_else(|| anyhow::anyhow!("element {code:#x} has no type size"))?;
        align = align.max(size);
        rows.push([offset, code]);
        offset = (offset + (code & 0xF) * size + 3) & !3;
    }
    if batch {
        match factor {
            Some((index, at)) => rows.insert(index, [at, INSTANCE8]),
            None => {
                rows.push([offset, INSTANCE8]);
                offset = (offset & !3) + 4;
            }
        }
    }
    let stride = (offset + align - 1) & align.wrapping_neg();
    Ok((rows, stride))
}

/// Vulkan fetch of one non-factor element code.
#[cfg(test)]
fn element_fetch(code: u32) -> Option<vk::Format> {
    Some(match code & 0xFFF {
        // Type 1 (U8) x4: UNORM (VS106 scale constant, see module docs).
        0x214 => vk::Format::R8G8B8A8_UNORM,
        // Type 2 (U8N) x4.
        0x224 => vk::Format::R8G8B8A8_UNORM,
        0x132 => vk::Format::R16G16_SSCALED,
        0x162 => vk::Format::R32G32_SFLOAT,
        _ => return None,
    })
}

/// Shader locations 1 and 2 (`UNDEFINED` when unused) for a variant draw whose
/// live recipe is `rows`/`stride`. The recipe must be exactly what the engine
/// builds for the selector's shader from that recipe's own position/colour
/// elements; anything else is a typed refusal naming the difference.
/// Location order follows the descriptor attribute order (colour, factor; or
/// factor alone), which is also increasing offset.
#[cfg(test)]
pub(crate) fn variant_attributes(selector: u32, stride: u32, rows: &[[u32; 2]]) -> Result<[(vk::Format, u32); 2]> {
    let (attrs, batch) = shader_attributes(selector)
        .ok_or_else(|| anyhow::anyhow!("selector {selector:#x} is not a menu variant"))?;
    let live: Vec<[u32; 2]> = rows.iter().copied().take_while(|r| r[1] != 0).collect();
    let (mut expected, expected_stride) = map_vertex_format(attrs, &live, batch)?;
    let mut sorted = live.clone();
    sorted.sort_unstable();
    expected.sort_unstable();
    ensure!(
        sorted == expected && stride == expected_stride,
        "menu variant {selector:#x}: live recipe (stride {stride}, rows {live:02x?}) is not the 005157A0 {} format (stride {expected_stride}, rows {expected:02x?})",
        if batch { "batch" } else { "single" }
    );
    let mut out = [(vk::Format::UNDEFINED, 0); 2];
    let mut slot = 0;
    for &attr in attrs {
        if attr & 0xFF00 == 0x100 {
            continue; // position: key_from_spec
        }
        let entry = if attr & 0xFF0F == 0x1204 {
            let &[base, _] = live.iter().find(|r| r[1] == T0_WEIGHT8).expect("checked above");
            (vk::Format::R8G8B8A8_UNORM, base)
        } else {
            let &[offset, code] = live.iter().find(|r| (r[1] ^ attr) & 0xFF00 == 0).expect("checked above");
            match element_fetch(code) {
                Some(format) => (format, offset),
                None => bail!("menu variant {selector:#x}: no native fetch for element {code:#x} at {offset}"),
            }
        };
        out[slot] = entry;
        slot += 1;
    }
    Ok(out)
}

/// Batch row index component (factor.z) of one vertex: the Instance8 byte at
/// factor base + 2 fetched UNORM8.
pub(crate) fn factor_z(vertex: &[u8], factor: (vk::Format, u32)) -> Result<f32> {
    ensure!(factor.0 == vk::Format::R8G8B8A8_UNORM, "batch factor is not UNORM8x4: {:?}", factor.0);
    crate::startup_ui_menu_graphics::vertex_decl::unorm8_component(vertex, factor.1, 2)
        .ok_or_else(|| anyhow::anyhow!("batch factor byte outside the vertex"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XY16I_CF32: [[u32; 2]; 5] = [[0, 0x132], [4, 0x251], [8, 0x1211], [9, 0x2211], [0, 0]];

    #[test]
    fn vertex_ealpha_from_xy16i_cf32() {
        let (rows, stride) = map_vertex_format(&[0x204, 0x1204, 0x104], &XY16I_CF32, false).unwrap();
        assert_eq!(rows, vec![[0, 0x214], [4, 0x2211], [7, 0x1211], [8, 0x132]]);
        assert_eq!(stride, 12);
        let attrs = variant_attributes(0x1005, 12, &rows).unwrap();
        assert_eq!(attrs, [(vk::Format::R8G8B8A8_UNORM, 0), (vk::Format::R8G8B8A8_UNORM, 4)]);
    }

    #[test]
    fn batch_inserts_instance_at_factor_z() {
        let (rows, stride) = map_vertex_format(&[0x204, 0x1204, 0x104], &XY16I_CF32, true).unwrap();
        assert_eq!(rows, vec![[0, 0x214], [4, 0x2211], [6, 0x10421], [7, 0x1211], [8, 0x132]]);
        assert_eq!(stride, 12);
        assert!(variant_attributes(0x100e, 12, &rows).is_ok());
        assert!(variant_attributes(0x1005, 12, &rows).is_err());
        let mut vertex = [0u8; 12];
        vertex[6] = 3;
        let z = factor_z(&vertex, (vk::Format::R8G8B8A8_UNORM, 4)).unwrap();
        assert_eq!((z * 1020.04f32) as i32, 12);
    }

    #[test]
    fn dither_factor_only_with_float_position() {
        let source = [[0, 0x162], [8, 0x1211], [0, 0]];
        let (rows, stride) = map_vertex_format(&[0x1204, 0x104], &source, false).unwrap();
        assert_eq!(rows, vec![[0, 0x2211], [3, 0x1211], [4, 0x162]]);
        assert_eq!(stride, 12);
        let attrs = variant_attributes(0x40006, 12, &rows).unwrap();
        assert_eq!(attrs, [(vk::Format::R8G8B8A8_UNORM, 0), (vk::Format::UNDEFINED, 0)]);
    }

    #[test]
    fn missing_source_element_is_refused() {
        assert!(map_vertex_format(&[0x204, 0x1204, 0x104], &[[0, 0x132], [0, 0]], false).is_err());
    }
}
