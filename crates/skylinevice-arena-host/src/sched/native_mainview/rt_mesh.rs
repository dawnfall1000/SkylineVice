//! Raster-order reconstruction for the meshlet input of 064060F0.
//! The caller supplies one bank and its matching vertex generation. These
//! triangle ordinals have no established correspondence to baked BVH leaves.
use crate::native_geometry::mesh_draw::{
    MAX_MESHLET_VERTICES, MeshletHeader, MeshletRecord, triangle,
};
use anyhow::{Result, ensure};

pub(crate) fn expand(bytes: &[u8], vertex_count: u32) -> Result<Vec<[u32; 3]>> {
    let header = MeshletHeader::decode(bytes)?;
    let index_base = header.vertex_index_base();
    ensure!(
        index_base <= bytes.len() as u64,
        "RT meshlet table or primitive bank truncated at {:#x}, remap starts at {index_base:#x}",
        bytes.len()
    );
    // The full record array ends at data_base, before index_base. Use the
    // raster shader's record order even when primitive offsets run backwards.
    let mut out = Vec::new();
    let mut remap = [0u32; MAX_MESHLET_VERTICES as usize];
    for id in 0..header.count {
        let start = header.record_offset(id)? as usize;
        let record = MeshletRecord::decode(
            u32::from_le_bytes(bytes[start..start + 4].try_into()?),
            u32::from_le_bytes(bytes[start + 4..start + 8].try_into()?),
        );
        let (words, indices) = record.extents(&header);
        ensure!(
            words.end <= index_base,
            "RT meshlet {id} primitives overlap vertex remap"
        );
        ensure!(
            indices.end <= bytes.len() as u64,
            "RT meshlet {id} remap ends at {:#x}, bank length {:#x}",
            indices.end,
            bytes.len()
        );
        let local = &mut remap[..record.vertices as usize];
        let vertices = &bytes[indices.start as usize..indices.end as usize];
        for (slot, pair) in local.iter_mut().zip(vertices.chunks_exact(2)) {
            *slot = u32::from(u16::from_le_bytes(pair.try_into()?));
            ensure!(
                *slot < vertex_count,
                "RT meshlet {id} vertex {slot} outside {vertex_count}"
            );
        }
        let primitives = &bytes[words.start as usize..words.end as usize];
        for (ordinal, word) in primitives.chunks_exact(4).enumerate() {
            let corners = triangle(u32::from_le_bytes(word.try_into()?));
            ensure!(
                corners.iter().all(|&index| index < record.vertices),
                "RT meshlet {id} primitive {ordinal} corners {corners:?} outside {} slots",
                record.vertices
            );
            out.push(corners.map(|index| local[index as usize]));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank() -> Vec<u8> {
        let mut bytes = Vec::new();
        let a = 2 | (1 << 14);
        for word in [
            0x8000_0002u32,
            3,
            6,
            // Three vertices, two primitives starting at word one.
            2 | (1 << 7),
            1 << 16,
            0,
            0,
            // Three vertices starting at remap slot three, primitive zero.
            2,
            3,
            0,
            0,
            (1 << 21) | (1 << 7) | (2 << 14),
            a,
            a,
        ] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for index in [8u16, 7, 5, 1, 0, 4] {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn preserves_meshlet_order_winding_and_duplicates() -> Result<()> {
        assert_eq!(expand(&bank(), 9)?, [[5, 8, 7], [5, 8, 7], [1, 0, 4]]);
        Ok(())
    }

    #[test]
    fn rejects_every_truncated_prefix_and_region_overlap() {
        let mut bytes = bank();
        for size in 0..bytes.len() {
            assert!(expand(&bytes[..size], 9).is_err(), "accepted prefix {size}");
        }
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert!(expand(&bytes, 9).is_err());
    }

    #[test]
    fn rejects_invalid_global_and_local_indices_separately() {
        let mut bytes = bank();
        assert!(expand(&bytes, 8).is_err());
        bytes[44] = 3;
        assert!(expand(&bytes, 9).is_err());
    }
}
