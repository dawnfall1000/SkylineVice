//! Native BLAS input for the two retained billboard shells (r32-y3).
//!
//! ELF VAs; PE RVA = VA + 0x10000. The stock ray-scene producer at
//! `06401496` reads the BB32 shell's two CPU-side geometry records
//! (`[shell+8]` vertex record, `[shell+0x10]` index record) and publishes them
//! as console acceleration-structure geometry descriptors at `064019E5`
//! (vertex address `[rcx+0x18]`, vertex count, byte offset `[layout]`, 3-float
//! position format with stride taken from the record at `0640164F` / the layout
//! byte `+0xD0` at `06401786`, index address `[rdx+0x18]`, index format 0x39
//! when `[rdx+0xC] & 0xFFF == 2` else 0x2A, index count `[rdx+8]`).
//!
//! This module is the engine-meaning half: it decodes the immutable authored
//! vertex and index bytes (retained by G2 at the 02C1CA30 / 02C1CDB0 builders)
//! into canonical positions and triangles, the exact shape the native RT scene
//! registry (`sv_rt::startup_rt_scene::Geometry`) consumes. No guest descriptor
//! or console address is read. Pure CPU code: no Vulkan, no guest memory.
//!
//! Inferences (not observed): that the packed/split position stream is stream
//! selector 0 and DXGI-numbered (the engine bit-width table at `09E8DC40` is
//! DXGI order: code 6 = R32G32B32_FLOAT, 2 = R32G32B32A32_FLOAT, 10 =
//! R16G16B16A16_FLOAT); that the packed regime stores 3 floats at the stream
//! start (it is what stock hands to the BLAS as the fixed 3-float format).

use anyhow::{Result, bail, ensure};

/// DXGI format codes the engine's vertex-format table uses for billboard
/// position streams that the decoder can read without loss.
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

/// Where the position stream lives inside the retained vertex bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PositionStream {
    /// 0 for the packed regime (stock hands the BLAS a fixed 3-float format),
    /// else the DXGI code from the split layout slot 0.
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
        .ok_or_else(|| anyhow::anyhow!("billboard position outside the retained vertex bytes"))?;
    Ok(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    let raw = bytes
        .get(at..at + 2)
        .ok_or_else(|| anyhow::anyhow!("billboard position outside the retained vertex bytes"))?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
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
        other => bail!(
            "billboard position stream has unsupported DXGI format {other:#x}; \
             witness the layout slot-0 byte at [layout+0x104]"
        ),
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

/// Decode 16-bit index triples (`[rdx+0xC] & 0xFFF == 2` at 06401711; the G2
/// index builders 02C1CCD8 / 02C1CFC2 only ever publish 16-bit indices).
pub(crate) fn decode_triangles(index: &[u8], count: usize, vertices: usize) -> Result<Vec<[u32; 3]>> {
    ensure!(count != 0 && count % 3 == 0, "billboard index count {count} is not whole triangles");
    ensure!(index.len() >= count * 2, "billboard index bytes are shorter than the stock count");
    let mut out = Vec::with_capacity(count / 3);
    for tri in 0..count / 3 {
        let mut t = [0u32; 3];
        for (k, slot) in t.iter_mut().enumerate() {
            *slot = u32::from(u16_at(index, (tri * 3 + k) * 2)?);
            ensure!(
                (*slot as usize) < vertices,
                "billboard triangle {tri} indexes vertex {slot} outside {vertices}"
            );
        }
        out.push(t);
    }
    Ok(out)
}

/// Build the BLAS input for one billboard cell (`logical` 32 for BB32, 4 for BB4).
pub(crate) fn build(
    generation: u64,
    vertex: &[u8],
    index: &[u8],
    stream: PositionStream,
    logical: usize,
    index_count: usize,
) -> Result<BillboardBlasInput> {
    let positions = decode_positions(vertex, stream, logical)?;
    let triangles = decode_triangles(index, index_count, logical)?;
    Ok(BillboardBlasInput { generation, positions, triangles })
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
    fn bb4_quad_decodes_two_triangles() {
        let (v, i) = quad_bytes();
        let s = PositionStream { format: FORMAT_R32G32B32A32_FLOAT, offset: 0, stride: 16 };
        let g = build(3, &v, &i, s, 4, 6).unwrap();
        assert_eq!(g.positions[2], [1.0, 1.0, 0.0]);
        assert_eq!(g.triangles, vec![[0, 1, 2], [0, 2, 3]]);
    }

    #[test]
    fn prefix_offset_and_refusals() {
        let (mut v, i) = quad_bytes();
        let mut shifted = vec![0xAA; 8];
        shifted.append(&mut v);
        let s = PositionStream { format: 0, offset: 8, stride: 16 };
        assert!(build(1, &shifted, &i, s, 4, 6).is_ok());
        assert!(build(1, &shifted, &i, PositionStream { format: 9, ..s }, 4, 6).is_err());
        assert!(build(1, &shifted, &i, s, 4, 5).is_err());
        let mut bad = i.clone();
        bad[4] = 9;
        assert!(build(1, &shifted, &bad, s, 4, 6).is_err());
        assert!(build(1, &shifted[..20], &i, s, 4, 6).is_err());
    }

    #[test]
    fn half_decodes() {
        assert_eq!(half(0x3c00), 1.0);
        assert_eq!(half(0xc000), -2.0);
        assert_eq!(half(0), 0.0);
    }
}
