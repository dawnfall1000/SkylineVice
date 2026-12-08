//! Native BLAS input for the BB32 billboard shell (r32-y3, phase-2 form r218).
//!
//! ELF VAs; PE RVA = VA + 0x10000. The stock ray-scene producer at
//! `06401496` reads the BB32 shell's two engine geometry records
//! (`[shell+8]` vertex record, `[shell+0x10]` index record) and publishes them
//! as two console acceleration-structure geometry descriptors (identity and
//! transformed, same records) for `064019E5 call 01366FC0`
//! BuildRetailBlasConfigurationAndCompaction:
//!
//! * vertex address `[vrec+0x18]` (06401706 / 064017B4), layout `[vrec+0x40]`
//!   (064014A7), byte offset `[layout]`, vertex count `[layout+0x138] >> 10`;
//! * stride `[vrec+0xC] & 0xFFF` (06401643, packed layout, `[layout+0x138]`
//!   bit 0 clear) or the layout byte `[layout+0xD0]` (064016A6, split), raised
//!   to 12 when below 13 (064016C3 `cmp 0xd; cmovb 0xc`);
//! * fixed 3-float position format (code 6 at 064016DD);
//! * index address `[irec+0x18]`, index count `[irec+8]`, index format 0x39
//!   (16-bit) when `[irec+0xC] & 0xFFF == 2` else 0x2A (32-bit) (06401711).
//!
//! Phase 2 made these records the real engine records (stock builds them
//! through the shared CPU-initialised owner), so this module decodes from the
//! records themselves: CPU data at `record+0x18`, element count at `+8`,
//! element stride at `+0xC & 0xFFF` (the vertex record's count*stride bounds
//! every position read). The result is the shape the native RT scene registry
//! (`sv_rt::startup_rt_scene::Geometry`) consumes. No console descriptor or
//! GPU address is produced. Pure CPU code: no Vulkan.

use anyhow::{Context, Result, bail, ensure};

/// DXGI format codes the engine's vertex-format table uses for position
/// streams that the decoder can read without loss. Stock hands the BLAS the
/// fixed 3-float format (0 here).
pub(crate) const FORMAT_R32G32B32A32_FLOAT: u8 = 2;
pub(crate) const FORMAT_R32G32B32_FLOAT: u8 = 6;
pub(crate) const FORMAT_R16G16B16A16_FLOAT: u8 = 10;

/// Canonical BLAS input: identical to the field subset of `sv_rt::Geometry`
/// that the engine producer supplies (`positions`, `triangles`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BillboardBlasInput {
    pub generation: u64,
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Where the position stream lives inside the vertex record bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PositionStream {
    /// 0 = the fixed 3-float format stock hands the BLAS, else a DXGI code.
    pub format: u8,
    pub offset: usize,
    pub stride: usize,
}

fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0f32 } else { 1.0 };
    let exp = (bits >> 10) & 0x1f;
    let frac = f32::from(bits & 0x3ff);
    match exp {
        0 => sign * frac * f32::powi(2.0, -24),
        0x1f => sign * f32::NAN,
        _ => sign * (1.0 + frac / 1024.0) * f32::powi(2.0, i32::from(exp) - 15),
    }
}

fn f32_at(bytes: &[u8], at: usize) -> Result<f32> {
    let raw = bytes
        .get(at..at + 4)
        .ok_or_else(|| anyhow::anyhow!("billboard position outside the vertex record bytes"))?;
    Ok(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    let raw = bytes
        .get(at..at + 2)
        .ok_or_else(|| anyhow::anyhow!("billboard element outside the record bytes"))?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    let raw = bytes
        .get(at..at + 4)
        .ok_or_else(|| anyhow::anyhow!("billboard index outside the index record bytes"))?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

/// Decode `logical` positions. Every component must be finite: the RT registry
/// treats non-finite input as a deformed-geometry fault, so the engine data is
/// refused here with the vertex index rather than corrupting a BLAS.
pub(crate) fn decode_positions(
    vertex: &[u8],
    stream: PositionStream,
    logical: usize,
) -> Result<Vec<[f32; 3]>> {
    let (width, read): (usize, fn(&[u8], usize) -> Result<[f32; 3]>) = match stream.format {
        0 | FORMAT_R32G32B32_FLOAT | FORMAT_R32G32B32A32_FLOAT => (12, |b, at| {
            Ok([f32_at(b, at)?, f32_at(b, at + 4)?, f32_at(b, at + 8)?])
        }),
        FORMAT_R16G16B16A16_FLOAT => (8, |b, at| {
            Ok([
                half(u16_at(b, at)?),
                half(u16_at(b, at + 2)?),
                half(u16_at(b, at + 4)?),
            ])
        }),
        other => bail!("billboard position stream has unsupported DXGI format {other:#x}"),
    };
    ensure!(stream.stride >= width, "billboard vertex stride is below the position width");
    let mut out = Vec::with_capacity(logical);
    for i in 0..logical {
        let p = read(vertex, stream.offset + i * stream.stride)?;
        ensure!(p.iter().all(|c| c.is_finite()), "billboard vertex {i} is not finite");
        out.push(p);
    }
    Ok(out)
}

/// Decode index triples, 16-bit (`[irec+0xC] & 0xFFF == 2`, format 0x39) or
/// 32-bit (format 0x2A), as stock selects at 06401711.
pub(crate) fn decode_triangles(
    index: &[u8],
    width: usize,
    count: usize,
    vertices: usize,
) -> Result<Vec<[u32; 3]>> {
    ensure!(width == 2 || width == 4, "billboard index width {width} is not 16/32-bit");
    ensure!(count != 0 && count % 3 == 0, "billboard index count {count} is not whole triangles");
    ensure!(index.len() >= count * width, "billboard index bytes are shorter than the stock count");
    let mut out = Vec::with_capacity(count / 3);
    for tri in 0..count / 3 {
        let mut t = [0u32; 3];
        for (k, slot) in t.iter_mut().enumerate() {
            let at = (tri * 3 + k) * width;
            *slot = if width == 2 { u32::from(u16_at(index, at)?) } else { u32_at(index, at)? };
            ensure!(
                (*slot as usize) < vertices,
                "billboard triangle {tri} indexes vertex {slot} outside {vertices}"
            );
        }
        out.push(t);
    }
    Ok(out)
}

/// Build the BLAS input from already-bounded byte views.
pub(crate) fn build(
    generation: u64,
    vertex: &[u8],
    index: &[u8],
    stream: PositionStream,
    logical: usize,
    index_width: usize,
    index_count: usize,
) -> Result<BillboardBlasInput> {
    let positions = decode_positions(vertex, stream, logical)?;
    let triangles = decode_triangles(index, index_width, index_count, logical)?;
    Ok(BillboardBlasInput { generation, positions, triangles })
}

fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// One engine geometry record: CPU data at +0x18, count at +8, stride at
/// +0xC & 0xFFF.
struct Record {
    data: usize,
    count: usize,
    stride: usize,
}

fn record(address: usize, role: &str) -> Result<Record> {
    ensure!(address != 0, "BB32 shell has no {role} record");
    let data = read::<usize>(address + 0x18);
    ensure!(data != 0, "BB32 {role} record {address:#x} has no CPU data at +0x18");
    Ok(Record {
        data,
        count: read::<u32>(address + 8) as usize,
        stride: usize::from(read::<u16>(address + 0xC) & 0xFFF),
    })
}

/// Decode the BB32 shell exactly as stock reads it at 06401496..06401811.
///
/// # Safety (by contract)
/// `shell` is the live engine shell RDX holds at 06401496; its records and
/// their CPU data are mapped for the duration of the call.
pub(crate) fn decode_shell(shell: usize, generation: u64) -> Result<BillboardBlasInput> {
    ensure!(shell != 0, "no BB32 shell");
    let vrec = read::<usize>(shell + 8);
    let irec = read::<usize>(shell + 0x10);
    let vertex = record(vrec, "vertex")?;
    let index = record(irec, "index")?;
    let layout = read::<usize>(vrec + 0x40);
    ensure!(layout != 0, "BB32 vertex record {vrec:#x} has no layout at +0x40");
    let flags = read::<u32>(layout + 0x138);
    let offset = read::<u32>(layout) as usize;
    let logical = (flags >> 10) as usize;
    let raw_stride = if flags & 1 == 0 {
        vertex.stride
    } else {
        usize::from(read::<u8>(layout + 0xD0))
    };
    let stride = if raw_stride < 13 { 12 } else { raw_stride };
    ensure!(logical != 0, "BB32 layout {layout:#x} has no vertices");
    let vbytes_len = vertex
        .count
        .checked_mul(vertex.stride)
        .context("BB32 vertex record size overflow")?;
    let index_width = if index.stride == 2 { 2 } else { 4 };
    let ibytes_len = index
        .count
        .checked_mul(index_width)
        .context("BB32 index record size overflow")?;
    let vbytes = unsafe { std::slice::from_raw_parts(vertex.data as *const u8, vbytes_len) };
    let ibytes = unsafe { std::slice::from_raw_parts(index.data as *const u8, ibytes_len) };
    build(
        generation,
        vbytes,
        ibytes,
        PositionStream { format: 0, offset, stride },
        logical,
        index_width,
        index.count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad_bytes() -> (Vec<u8>, Vec<u8>) {
        let mut v = Vec::new();
        for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            for c in [x, y, 0.0f32, 7.0f32] {
                v.extend_from_slice(&c.to_le_bytes());
            }
        }
        let mut i = Vec::new();
        for k in [0u16, 1, 2, 0, 2, 3] {
            i.extend_from_slice(&k.to_le_bytes());
        }
        (v, i)
    }

    #[test]
    fn quad_decodes_two_triangles() {
        let (v, i) = quad_bytes();
        let s = PositionStream { format: FORMAT_R32G32B32A32_FLOAT, offset: 0, stride: 16 };
        let g = build(3, &v, &i, s, 4, 2, 6).unwrap();
        assert_eq!(g.positions[2], [1.0, 1.0, 0.0]);
        assert_eq!(g.triangles, vec![[0, 1, 2], [0, 2, 3]]);
    }

    #[test]
    fn prefix_offset_and_refusals() {
        let (mut v, i) = quad_bytes();
        let mut shifted = vec![0xAA; 8];
        shifted.append(&mut v);
        let s = PositionStream { format: 0, offset: 8, stride: 16 };
        assert!(build(1, &shifted, &i, s, 4, 2, 6).is_ok());
        assert!(build(1, &shifted, &i, PositionStream { format: 9, ..s }, 4, 2, 6).is_err());
        assert!(build(1, &shifted, &i, s, 4, 2, 5).is_err());
        assert!(build(1, &shifted, &i, s, 4, 3, 6).is_err());
        let mut bad = i.clone();
        bad[4] = 9;
        assert!(build(1, &shifted, &bad, s, 4, 2, 6).is_err());
        assert!(build(1, &shifted[..20], &i, s, 4, 2, 6).is_err());
    }

    #[test]
    fn half_decodes() {
        assert_eq!(half(0x3c00), 1.0);
        assert_eq!(half(0xc000), -2.0);
        assert_eq!(half(0), 0.0);
    }

    /// Engine-record-shaped memory: shell +8/+0x10 records with CPU data at
    /// +0x18, count at +8, stride at +0xC, layout at vertex record +0x40.
    struct Shell {
        shell: Vec<usize>,
        _vrec: Vec<u8>,
        _irec: Vec<u8>,
        _layout: Vec<u8>,
        _vdata: Vec<u8>,
        _idata: Vec<u8>,
    }

    fn put<T: Copy>(buf: &mut [u8], at: usize, value: T) {
        unsafe { (buf.as_mut_ptr().add(at) as *mut T).write_unaligned(value) }
    }

    fn shell(
        vdata: Vec<u8>,
        vcount: u32,
        vstride: u16,
        idata: Vec<u8>,
        icount: u32,
        istride: u16,
        prefix: u32,
        flags: u32,
        split_stride: u8,
    ) -> Shell {
        let mut layout = vec![0u8; 0x140];
        put(&mut layout, 0, prefix);
        put(&mut layout, 0xD0, split_stride);
        put(&mut layout, 0x138, flags);
        let mut vrec = vec![0u8; 0x48];
        put(&mut vrec, 8, vcount);
        put(&mut vrec, 0xC, vstride | 0x7000);
        put(&mut vrec, 0x18, vdata.as_ptr() as usize);
        put(&mut vrec, 0x40, layout.as_ptr() as usize);
        let mut irec = vec![0u8; 0x48];
        put(&mut irec, 8, icount);
        put(&mut irec, 0xC, istride);
        put(&mut irec, 0x18, idata.as_ptr() as usize);
        let shell = vec![0, vrec.as_ptr() as usize, irec.as_ptr() as usize, 0];
        Shell { shell, _vrec: vrec, _irec: irec, _layout: layout, _vdata: vdata, _idata: idata }
    }

    #[test]
    fn engine_records_decode_like_stock() {
        let (v, i) = quad_bytes();
        // Packed: record stride 16 (high flag bits masked by 0xFFF), 4
        // vertices from [layout+0x138] >> 10, 16-bit indices.
        let s = shell(v.clone(), 4, 16, i.clone(), 6, 2, 0, 4 << 10, 0);
        let g = decode_shell(s.shell.as_ptr() as usize, 7).unwrap();
        assert_eq!(g.generation, 7);
        assert_eq!(g.positions, vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]]);
        assert_eq!(g.triangles, vec![[0, 1, 2], [0, 2, 3]]);

        // Dword-presented packed record (stride field 4): stock raises the
        // stride to 12; the layout prefix is the byte offset.
        let mut tight = vec![0u8; 4];
        for (x, y) in [(0.0f32, 0.0f32), (2.0, 0.0), (2.0, 2.0)] {
            for c in [x, y, 1.0f32] {
                tight.extend_from_slice(&c.to_le_bytes());
            }
        }
        let mut i32s = Vec::new();
        for k in [0u32, 1, 2] {
            i32s.extend_from_slice(&k.to_le_bytes());
        }
        let words = (tight.len() / 4) as u32;
        let s = shell(tight, words, 4, i32s, 3, 4, 4, 3 << 10, 0);
        let g = decode_shell(s.shell.as_ptr() as usize, 1).unwrap();
        assert_eq!(g.positions[2], [2.0, 2.0, 1.0]);
        assert_eq!(g.triangles, vec![[0, 1, 2]]);

        // Split layout: the stride comes from [layout+0xD0].
        let s = shell(v.clone(), 16, 4, i.clone(), 6, 2, 0, (4 << 10) | 1, 16);
        assert_eq!(decode_shell(s.shell.as_ptr() as usize, 2).unwrap().positions[1], [1.0, -1.0, 0.0]);
    }

    #[test]
    fn engine_record_refusals() {
        let (v, i) = quad_bytes();
        assert!(decode_shell(0, 0).is_err());
        // Vertex record shorter than the layout's vertex count.
        let s = shell(v.clone(), 2, 16, i.clone(), 6, 2, 0, 4 << 10, 0);
        assert!(decode_shell(s.shell.as_ptr() as usize, 0).is_err());
        // Missing index record.
        let mut s = shell(v.clone(), 4, 16, i.clone(), 6, 2, 0, 4 << 10, 0);
        s.shell[2] = 0;
        assert!(decode_shell(s.shell.as_ptr() as usize, 0).is_err());
        // Index outside the vertex count.
        let s = shell(v, 4, 16, i, 6, 2, 0, 3 << 10, 0);
        assert!(decode_shell(s.shell.as_ptr() as usize, 0).is_err());
    }
}
