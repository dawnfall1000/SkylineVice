//! Preserve meshlet-local vertex and primitive order at decoded asset admission.
use super::{at, half, word, RasterError, Result};

pub(super) struct MeshletPage<'a> {
    pub headers: &'a [u8],
    pub tokens: &'a [u8],
    pub remap: &'a [u8],
}

pub(super) fn split_meshlet_page(page: &[u8]) -> Result<MeshletPage<'_>> {
    let mode = word(page, 0)?;
    if mode & 0xfffe_0000 != 0x8000_0000 {
        return Err(RasterError::Invalid("unsupported shader-mesh header flags"));
    }
    let meshlet_count = (mode & 0x1ffff) as usize;
    let triangle_count = word(page, 4)? as usize;
    let remap_count = word(page, 8)? as usize;
    if meshlet_count == 0 || meshlet_count > 1 << 11 || triangle_count == 0 || remap_count == 0 {
        return Err(RasterError::Invalid("shader-mesh counts"));
    }
    let headers = at(page, 12, meshlet_count * 16)?;
    let tri_offset = 12 + headers.len();
    let tri_bytes = triangle_count
        .checked_mul(4)
        .ok_or(RasterError::Truncated)?;
    let tokens = at(page, tri_offset, tri_bytes)?;
    let remap = at(
        page,
        tri_offset
            .checked_add(tri_bytes)
            .ok_or(RasterError::Truncated)?,
        remap_count.checked_mul(2).ok_or(RasterError::Truncated)?,
    )?;
    Ok(MeshletPage {
        headers,
        tokens,
        remap,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct AssetMeshlet {
    /// Original ordinal of the first triangle in the packed index page.
    pub first_authored_triangle: u32,
    /// Source vertex indices in local vertex-slot order, including unused slots.
    pub vertex_indices: Vec<u32>,
    /// Winding and order preserved, indices are local to this meshlet.
    pub triangles: Vec<[u32; 3]>,
}

/// Decode the known immutable `0x8000_0000` shader-mesh page at asset ingest.
/// The result has no GPU descriptor, pointer, wave, or EXP encoding. Keep
/// selection/visibility out of this decoder: the bank is the authored geometry,
/// not the live dispatch set. Use the paired native vertex stream's count.
///
/// R51-t4: round-trip against the serialized-ordinal decoder on local retail
/// pages; header fields match the shader loads for minimap 0-535 (e.g. vertex
/// base around 0x1b0, triangle base around 0x120) without using shader descriptors.
pub fn decode_meshlet_bank(page: &[u8], vertex_count: usize) -> Result<Vec<AssetMeshlet>> {
    let page = split_meshlet_page(page)?;
    let mut consumed_triangles = 0;
    let count = page.headers.len() / 16;
    let mut out = Vec::with_capacity(count);
    for id in 0..count {
        let a = word(page.headers, id * 16)?;
        let b = word(page.headers, id * 16 + 4)?;
        let nv = (a & 0x7f) as usize + 1;
        let nt = ((a >> 7) & 0x7f) as usize + 1;
        let remap_base = (b & 0xffff | (a & 0x4000) << 2) as usize;
        let tri_base = (b >> 16 | (a & 0x8000) << 1) as usize;
        let remap = at(page.remap, remap_base * 2, nv * 2)?;
        let tokens = at(page.tokens, tri_base * 4, nt * 4)?;
        let mut vertex_indices = Vec::with_capacity(nv);
        for off in (0..remap.len()).step_by(2) {
            let index = u32::from(half(remap, off)?);
            if index as usize >= vertex_count {
                return Err(RasterError::Invalid("meshlet source vertex index"));
            }
            vertex_indices.push(index);
        }
        let mut triangles = Vec::with_capacity(nt);
        for off in (0..tokens.len()).step_by(4) {
            let token = word(tokens, off)?;
            if (token >> 21) as usize != id {
                return Err(RasterError::Invalid("meshlet triangle range owner"));
            }
            let tri = [token & 127, token >> 7 & 127, token >> 14 & 127];
            if tri.iter().any(|&corner| corner as usize >= nv) {
                return Err(RasterError::Invalid("meshlet-local index"));
            }
            triangles.push(tri);
        }
        consumed_triangles += nt;
        out.push(AssetMeshlet {
            first_authored_triangle: tri_base as u32,
            vertex_indices,
            triangles,
        });
    }
    // Owner tags prove ranges of different meshlets cannot overlap. Equal total
    // coverage then also proves no serialized triangle is dropped.
    if consumed_triangles != page.tokens.len() / 4 {
        return Err(RasterError::Invalid("incomplete meshlet triangle ranges"));
    }
    Ok(out)
}
