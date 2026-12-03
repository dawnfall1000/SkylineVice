//! Offline PS5 retail drawable/fragment geometry. The object kinds and the
//! packed declaration tag are not the selectors of a live RT working row.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    Drawable,
    Fragment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterError {
    Truncated,
    Invalid(&'static str),
    UnsupportedKinds { vertex: u16, index: u16 },
    UnsupportedPosition(u8),
}

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "retail raster: {self:?}")
    }
}

impl std::error::Error for RasterError {}

type Result<T> = std::result::Result<T, RasterError>;

#[derive(Debug, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    /// Packed-triangle ordinal and corner order, with meshlet remap applied.
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, PartialEq)]
pub struct DrawableGeometry {
    pub lod: u8,
    pub model: u16,
    pub geometry: u16,
    pub mesh: Mesh,
}

fn at(bytes: &[u8], offset: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(offset..offset.checked_add(len).ok_or(RasterError::Truncated)?)
        .ok_or(RasterError::Truncated)
}

fn number<const N: usize>(bytes: &[u8], offset: usize) -> Result<[u8; N]> {
    at(bytes, offset, N)?
        .try_into()
        .map_err(|_| RasterError::Truncated)
}

fn half(bytes: &[u8], offset: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(number(bytes, offset)?))
}

fn word(bytes: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(number(bytes, offset)?))
}

fn float3(bytes: &[u8], offset: usize) -> Result<[f32; 3]> {
    Ok([
        word(bytes, offset)?,
        word(bytes, offset + 4)?,
        word(bytes, offset + 8)?,
    ]
    .map(f32::from_bits))
}

fn pointer(bytes: &[u8], offset: usize, tag: u8) -> Result<Option<usize>> {
    let ptr = u64::from_le_bytes(number(bytes, offset)?);
    if ptr == 0 {
        return Ok(None);
    }
    if ptr >> 28 != u64::from(tag) {
        return Err(RasterError::Invalid("resource pointer segment"));
    }
    Ok(Some((ptr & 0x0fff_ffff) as usize))
}

fn required_ptr(bytes: &[u8], offset: usize, tag: u8) -> Result<usize> {
    pointer(bytes, offset, tag)?.ok_or(RasterError::Invalid("null resource pointer"))
}

fn buffer_page<'a>(meta: &[u8], phys: &'a [u8], descriptor: usize) -> Result<&'a [u8]> {
    let offset = required_ptr(meta, descriptor + 0x18, 6)?;
    let elements = word(meta, descriptor + 8)? as usize;
    let stride = usize::from(half(meta, descriptor + 0xc)? & 0x0fff);
    if stride != 4 {
        return Err(RasterError::Invalid("packed carrier element size"));
    }
    at(
        phys,
        offset,
        elements.checked_mul(stride).ok_or(RasterError::Truncated)?,
    )
}

/// Decode a packed quantized position page. The first declaration entry names
/// position; the next stream start (in byte order, not declaration order)
/// bounds the tightly packed eight-byte records in the witnessed page layout.
/// The result is drawable-local, before a PSR slot transform or skinning.
pub fn decode_quant24_page(page: &[u8]) -> Result<Vec<[f32; 3]>> {
    let decl = at(page, 0, 0x60)?;
    let header = word(decl, 0)?;
    if header as u8 != 0x42 {
        return Err(RasterError::UnsupportedPosition(header as u8));
    }
    let start = ((header >> 8) * 2) as usize;
    if start != 0x80 {
        return Err(RasterError::Invalid("quantized position start"));
    }
    let mut end = None;
    for p in (4..decl.len()).step_by(4) {
        let next = ((word(decl, p)? >> 8) * 2) as usize;
        if next > start {
            end = Some(end.map_or(next, |old: usize| old.min(next)));
        }
    }
    let end = end.ok_or(RasterError::Invalid("quantized position end"))?;
    if (end - start) % 8 != 0 {
        return Err(RasterError::Invalid("quantized position byte length"));
    }
    let bias = float3(page, start - 0x20)?;
    let scale = float3(page, start - 0x10)?;
    if bias.into_iter().chain(scale).any(|x| !x.is_finite()) {
        return Err(RasterError::Invalid("quantized position parameters"));
    }
    let lanes = match word(page, start - 0x14)? {
        0 => [2, 1, 0],
        1 => [1, 2, 0],
        2 => [0, 1, 2],
        _ => return Err(RasterError::Invalid("quantized position swizzle")),
    };
    let mut positions = Vec::with_capacity((end - start) / 8);
    let data = at(page, start, end - start)?;
    for i in (0..data.len()).step_by(8) {
        let lo = word(data, i)?;
        let hi = word(data, i + 4)?;
        let quant = [lo >> 8, (hi & 0xffff) << 8 | (lo & 0xff), hi >> 16];
        let pos = lanes.map(|j| scale[j].mul_add(quant[j] as f32, bias[j]));
        if pos.iter().any(|x| !x.is_finite()) {
            return Err(RasterError::Invalid("non-finite decoded position"));
        }
        positions.push(pos);
    }
    Ok(positions)
}

/// Expand the shader-mesh IB while preserving serialized primitive ordinal and
/// corner order. This does not select baked primitives or infer winding policy.
pub fn decode_meshlet_page(page: &[u8], vertices: usize) -> Result<Vec<[u32; 3]>> {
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
    let mut triangles = Vec::with_capacity(triangle_count);
    for off in (0..tokens.len()).step_by(4) {
        let token = word(tokens, off)?;
        let meshlet = (token >> 21) as usize;
        if meshlet >= meshlet_count {
            return Err(RasterError::Invalid("meshlet ordinal"));
        }
        let a = word(headers, meshlet * 16)?;
        let b = word(headers, meshlet * 16 + 4)?;
        let local_count = ((a & 0x7f) + 1) as usize;
        let base = ((b & 0xffff) | ((a & 0x4000) << 2)) as usize;
        let mut tri = [0; 3];
        for (corner, dst) in tri.iter_mut().enumerate() {
            let local = ((token >> (corner * 7)) & 0x7f) as usize;
            if local >= local_count || base + local >= remap_count {
                return Err(RasterError::Invalid("meshlet-local index"));
            }
            *dst = u32::from(half(remap, (base + local) * 2)?);
            if *dst as usize >= vertices {
                return Err(RasterError::Invalid("vertex index"));
            }
        }
        triangles.push(tri);
    }
    Ok(triangles)
}

/// Decode the known descriptor-kind pair from their already resolved page
/// bases. Those pages are packed carriers, not typed Vulkan buffer views.
pub fn decode_entry(vertex_kind: u16, index_kind: u16, vb: &[u8], ib: &[u8]) -> Result<Mesh> {
    if vertex_kind & !0x8040 != 0x1601 || index_kind & !0x8040 != 0x1380 {
        return Err(RasterError::UnsupportedKinds {
            vertex: vertex_kind,
            index: index_kind,
        });
    }
    let positions = decode_quant24_page(vb)?;
    let triangles = decode_meshlet_page(ib, positions.len())?;
    Ok(Mesh {
        positions,
        triangles,
    })
}

/// Walk authored LOD/model/geometry order in the verified `.zdr` and `.zft`
/// main-drawable layouts. The virtual split must come from the RPF9 TOC.
/// Does not enumerate fragment physics, alternate drawables or dictionaries.
pub fn decode_resource(
    data: &[u8],
    virtual_len: usize,
    kind: ResourceKind,
) -> Result<Vec<DrawableGeometry>> {
    if virtual_len > data.len() {
        return Err(RasterError::Truncated);
    }
    let (meta, phys) = data.split_at(virtual_len);
    let drawable = match kind {
        ResourceKind::Drawable => 0,
        ResourceKind::Fragment => required_ptr(meta, 0x18, 5)?,
    };
    let mut geometries = Vec::new();
    for lod in 0..4 {
        let Some(models) = pointer(meta, drawable + 0x50 + lod * 8, 5)? else {
            continue;
        };
        let model_array = required_ptr(meta, models, 5)?;
        let model_count = half(meta, models + 8)?;
        at(meta, model_array, usize::from(model_count) * 8)?;
        for model in 0..model_count {
            let m = required_ptr(meta, model_array + usize::from(model) * 8, 5)?;
            let geometry_array = required_ptr(meta, m + 8, 5)?;
            let geometry_count = half(meta, m + 0x10)?;
            at(meta, geometry_array, usize::from(geometry_count) * 8)?;
            for geometry in 0..geometry_count {
                let g = required_ptr(meta, geometry_array + usize::from(geometry) * 8, 5)?;
                let vertex = required_ptr(meta, g + 8, 5)?;
                let meshlets = required_ptr(meta, g + 0x40, 5)?;
                let index = required_ptr(meta, meshlets, 5)?;
                let mesh = decode_entry(
                    half(meta, vertex + 0x10)?,
                    half(meta, index + 0x10)?,
                    buffer_page(meta, phys, vertex)?,
                    buffer_page(meta, phys, index)?,
                )?;
                let expected = word(meta, meshlets + 0xa)? & 0x7f_ffff;
                if mesh.triangles.len() != expected as usize {
                    return Err(RasterError::Invalid("meshlet wrapper triangle count"));
                }
                geometries.push(DrawableGeometry {
                    lod: lod as u8,
                    model,
                    geometry,
                    mesh,
                });
            }
        }
    }
    if geometries.is_empty() {
        return Err(RasterError::Invalid("empty drawable"));
    }
    Ok(geometries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_quantization_uses_split_second_lane_and_swizzle() {
        let mut bytes = vec![0; 0x88];
        for (off, value) in [(0, 0x4042), (8, 0x4427), (0x6c, 1)] {
            bytes[off..off + 4].copy_from_slice(&u32::to_le_bytes(value));
        }
        for i in 0..3 {
            bytes[0x70 + 4 * i..0x74 + 4 * i].copy_from_slice(&1.0_f32.to_le_bytes());
        }
        bytes[0x80..].copy_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0]);
        assert_eq!(
            decode_quant24_page(&bytes).unwrap(),
            [[0xbc9a12 as f32, 0xf0de as f32, 0x785634 as f32]]
        );
        assert!(decode_quant24_page(&bytes[..0x87]).is_err());
    }

    #[test]
    fn meshlet_remap_is_not_a_strip_and_checks_domains() {
        let words = [0x80000001_u32, 2, 4, 0x83, 0, 0, 0, 0x8080, 0x182];
        let mut page: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let remap = [4_u16, 1, 3, 0];
        page.extend(remap.into_iter().flat_map(u16::to_le_bytes));
        assert_eq!(
            decode_meshlet_page(&page, 5).unwrap(),
            [[4, 1, 3], [3, 0, 4]]
        );
        assert!(decode_meshlet_page(&page, 4).is_err());
        assert!(decode_meshlet_page(&page[..page.len() - 1], 5).is_err());
        page[31] = 0xff; // first token: non-existent meshlet
        assert!(decode_meshlet_page(&page, 5).is_err());
    }

    #[test]
    #[ignore = "requires local retail packs and decrypted TOC headers; see handoff-raster-formats.md"]
    fn retail_rpf9_raster_vs_bvh_root() {
        use crate::container_rpf9::{ResourceEntry, SingleResourceCodec, Toc};
        use miniz_oxide::inflate::stream::{inflate, InflateState};
        use miniz_oxide::{DataFormat, MZFlush, MZStatus};
        use std::{fs, io, path::PathBuf};

        let packs = PathBuf::from(std::env::var_os("SKYLINE_RASTER_PACK_ROOT").unwrap());
        let tocs = PathBuf::from(std::env::var_os("SKYLINE_RASTER_TOC_DIR").unwrap());
        let open =
            |name| fs::File::open(packs.join(name).join(format!("{name}_concat.rpf"))).unwrap();
        let mut raster = open("shared_minigame000");
        let mut baked = open("shared_minigame000_bvh4");
        let mut core = open("core_restofworld");
        let r = fs::read(tocs.join("child-29.toc")).unwrap();
        let b = fs::read(tocs.join("bvh-child-1.toc")).unwrap();
        let c = fs::read(tocs.join("core-e2.toc")).unwrap();
        let (r, b, c) = (
            Toc::parse(&r).unwrap(),
            Toc::parse(&b).unwrap(),
            Toc::parse(&c).unwrap(),
        );
        let extract = |f: &mut fs::File, entry: ResourceEntry, base: u64, codec| {
            let raw = entry
                .read(f, base, f.metadata().unwrap().len() - base, 4 << 20)
                .unwrap();
            entry
                .unpack_single(&raw, codec, 4 << 20, |src, len| {
                    let mut out = vec![0; len + 1];
                    let mut state = InflateState::new_boxed(DataFormat::Raw);
                    let res = inflate(&mut state, src, &mut out, MZFlush::Finish);
                    if res.status != Ok(MZStatus::StreamEnd) || res.bytes_written != len {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "raw deflate length or end",
                        ));
                    }
                    out.truncate(len);
                    Ok((out, res.bytes_consumed))
                })
                .unwrap()
        };
        let rows = [
            // raster row, BVH row, name hash, packed raster triangles, PSR header T
            (7, 6, 0x05356ac4c67f3d5c, 2, 2),
            (279, 140, 0xd0555d67ab96d648, 10008, 5370),
            (96, 51, 0x4acb2e24dcafb31e, 4588, 1882),
            (165, 80, 0x8120a79454be2347, 19089, 10079),
            (28, 15, 0x1409454883b37ebf, 13291, 6519),
            (250, 124, 0xbbf4cbfc1aaa4c63, 13718, 6359),
            (31, 20, 0x170bfe7e23b91719, 4172, 2066),
            (242, 120, 0xb96d637d28261d0e, 3894, 1754),
            (54, 34, 0x2a854cb2d189813a, 3024, 1147),
            (309, 155, 0xe984b6ea0bbb2f3e, 6296, 2501),
            (151, 76, 0x73c61654a34e17d3, 2472, 1080),
        ];
        let raster_base = 414462928;
        for (rrow, brow, key, expected, expected_t) in rows {
            assert_eq!(r.name(rrow), Some(key));
            assert_eq!(b.name(brow), Some(key));
            let entry = r.resource(rrow).unwrap();
            assert_eq!(entry.extension(), 2);
            let data = extract(&mut raster, entry, raster_base, SingleResourceCodec::Stored);
            let blob = extract(
                &mut baked,
                b.resource(brow).unwrap(),
                0x20000,
                SingleResourceCodec::RawDeflate,
            );
            assert_eq!(&blob[0xd0..0xd8], b"PSR_BVHL");
            let geometries =
                decode_resource(&data, entry.virtual_len() as usize, ResourceKind::Drawable)
                    .unwrap();
            let count: usize = geometries.iter().map(|g| g.mesh.triangles.len()).sum();
            assert_eq!(count, expected, "{key:x}");
            let t = word(&blob, 0x160).unwrap() + word(&blob, 0x164).unwrap();
            assert_eq!(t, expected_t, "{key:x}");
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for g in &geometries {
                for tri in &g.mesh.triangles {
                    assert!(
                        tri.iter().all(|&i| (i as usize) < g.mesh.positions.len()),
                        "{key:x}"
                    );
                }
                for p in &g.mesh.positions {
                    assert!(p.iter().all(|x| x.is_finite()), "{key:x}");
                    for axis in 0..3 {
                        let base = 0x50 + 0x10 * axis;
                        let [x, y, z] = float3(&blob, base).unwrap();
                        let w = f32::from_bits(word(&blob, base + 12).unwrap());
                        let v = x.mul_add(p[0], y.mul_add(p[1], z.mul_add(p[2], w)));
                        min[axis] = min[axis].min(v);
                        max[axis] = max[axis].max(v);
                    }
                }
            }
            let bmin = float3(&blob, 0x168).unwrap();
            let bmax = float3(&blob, 0x174).unwrap();
            let err = min
                .into_iter()
                .chain(max)
                .zip(bmin.into_iter().chain(bmax))
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(err <= 0.003, "{key:x}: raster error {err} vs root");
            if key == 0x05356ac4c67f3d5c {
                assert_eq!(geometries[0].mesh.triangles, [[0, 1, 2], [2, 3, 0]]);
                assert!(err <= f32::EPSILON / 2.0); // one ULP at 0.5
            }
            println!(
                "{key:016x}: {} geometries, raster={count}, T={t}, max AABB error={err:.8}",
                geometries.len()
            );
        }
        for (row, key, kind, expected) in [
            (0, 0x003f17ae61b1bc2d, ResourceKind::Drawable, 4),
            (3, 0x0348da645043083c, ResourceKind::Fragment, 3),
        ] {
            assert_eq!(c.name(row), Some(key));
            let entry = c.resource(row).unwrap();
            let data = extract(&mut core, entry, 0x5b80820, SingleResourceCodec::Stored);
            let geometries = decode_resource(&data, entry.virtual_len() as usize, kind).unwrap();
            assert_eq!(geometries.len(), expected);
            println!("core {key:016x}: {} drawable geometries", geometries.len());
        }
    }
}
