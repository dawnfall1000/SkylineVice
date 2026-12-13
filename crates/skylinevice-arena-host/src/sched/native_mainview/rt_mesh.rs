//! Raster-order reconstruction for the meshlet input of 064060F0.
//! The caller supplies one bank and its matching vertex generation. These
//! triangle ordinals have no established correspondence to baked BVH leaves.
use crate::native_geometry::mesh_draw::{
    MAX_MESHLET_VERTICES, MeshletHeader, MeshletRecord, triangle,
};
use anyhow::{Context, Result, ensure};

pub(crate) fn expand(bytes: &[u8], vertex_count: u32) -> Result<Vec<[u32; 3]>> {
    let header = MeshletHeader::decode(bytes)?;
    let mut out = Vec::new();
    visit(bytes, vertex_count, header, |_, _, _, tri| {
        out.push(tri);
        Ok(())
    })?;
    Ok(out)
}

/// Recover serialized primitive order for live banks with both high bits set.
/// The shader walks records, whereas the serialized ordinal is the token's
/// dword offset. Require both the token's owner and its remapped corners to
/// agree with the record walk before moving any raster triangle into place.
pub(crate) fn serialized_live(
    bytes: &[u8],
    vertex_count: u32,
    raster: &[[u32; 3]],
) -> Result<Vec<[u32; 3]>> {
    let header = MeshletHeader::decode(bytes)?;
    ensure!(bytes[3] >> 6 == 3, "unsupported live RT meshlet flags");
    let remaps = u32::from_le_bytes(
        bytes
            .get(8..12)
            .context("missing RT remap count")?
            .try_into()?,
    );
    ensure!(
        (1..=1 << 11).contains(&header.count) && remaps != 0 && !raster.is_empty(),
        "invalid live RT meshlet counts"
    );
    ensure!(
        header.vertex_index_dwords as usize == raster.len(),
        "RT token count {} differs from raster count {}",
        header.vertex_index_dwords,
        raster.len()
    );
    // Restrict the shader walk to the declared remap span even when the
    // allocation contains additional bytes after the bank.
    let end = header.vertex_index_base() + u64::from(remaps) * 2;
    let bank = bytes
        .get(..usize::try_from(end)?)
        .context("truncated RT remap bank")?;
    let mut out = vec![[0; 3]; raster.len()];
    let mut assigned = vec![false; raster.len()];
    let mut source = raster.iter();
    visit(bank, vertex_count, header, |id, slot, word, tri| {
        ensure!(!assigned[slot], "overlapping RT primitive slot {slot}");
        ensure!(
            word >> 21 == id,
            "RT token {slot} owner {} differs from record {id}",
            word >> 21
        );
        let expected = *source.next().context("missing RT raster triangle")?;
        ensure!(
            tri == expected,
            "RT token {slot} corners {tri:?} differ from raster {expected:?}"
        );
        assigned[slot] = true;
        out[slot] = expected;
        Ok(())
    })?;
    ensure!(
        assigned.iter().all(|&used| used),
        "hole in RT primitive bank"
    );
    Ok(out)
}

fn visit(
    bytes: &[u8],
    vertex_count: u32,
    header: MeshletHeader,
    mut emit: impl FnMut(u32, usize, u32, [u32; 3]) -> Result<()>,
) -> Result<()> {
    let index_base = header.vertex_index_base();
    ensure!(
        index_base <= bytes.len() as u64,
        "RT meshlet table or primitive bank truncated at {:#x}, remap starts at {index_base:#x}",
        bytes.len()
    );
    // The full record array ends at data_base, before index_base. Use the
    // raster shader's record order even when primitive offsets run backwards.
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
            let token = u32::from_le_bytes(word.try_into()?);
            let corners = triangle(token);
            ensure!(
                corners.iter().all(|&index| index < record.vertices),
                "RT meshlet {id} primitive {ordinal} corners {corners:?} outside {} slots",
                record.vertices
            );
            emit(
                id,
                record.primitive_start as usize + ordinal,
                token,
                corners.map(|index| local[index as usize]),
            )?;
        }
    }
    Ok(())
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

    fn live() -> Vec<u8> {
        let mut bytes = bank();
        bytes[..4].copy_from_slice(&0xc002_0002u32.to_le_bytes());
        bytes
    }

    #[test]
    fn live_bank_places_shuffled_ranges_without_changing_corners() -> Result<()> {
        let raster = expand(&bank(), 9)?;
        assert!(serialized_live(&bank(), 9, &raster).is_err());
        for flags in [0xc002_0000u32, 0xc000_0000, 0xe0da_0000] {
            let mut bytes = bank();
            bytes[..4].copy_from_slice(&(flags | 2).to_le_bytes());
            assert_eq!(
                serialized_live(&bytes, 9, &raster)?,
                [[1, 0, 4], [5, 8, 7], [5, 8, 7]]
            );
        }
        Ok(())
    }

    #[test]
    fn live_bank_checks_ownership_coverage_and_raster_independently() -> Result<()> {
        let raster = expand(&live(), 9)?;
        let mut bad = live();
        bad[46] ^= 0x20; // Token zero claims meshlet zero instead of one.
        assert_eq!(expand(&bad, 9)?, raster);
        assert!(serialized_live(&bad, 9, &raster).is_err());
        let mut overlap = live();
        overlap[34] = 1; // Second record now starts at slot one.
        assert!(serialized_live(&overlap, 9, &raster).is_err());
        let mut hole = live();
        hole[12] = 2; // First record covers just slot one.
        let mut short = expand(&hole, 9)?;
        short.push([1, 0, 4]);
        assert!(serialized_live(&hole, 9, &short).is_err());
        let mut reversed = raster;
        reversed[0].swap(1, 2);
        assert!(serialized_live(&live(), 9, &reversed).is_err());
        Ok(())
    }

    #[test]
    fn live_bank_enforces_declared_and_available_remap_ranges() -> Result<()> {
        let mut bytes = live();
        let raster = expand(&bytes, 9)?;
        for n in 0..bytes.len() {
            assert!(
                serialized_live(&bytes[..n], 9, &raster).is_err(),
                "accepted prefix {n}"
            );
        }
        assert!(serialized_live(&bytes, 8, &raster).is_err());
        for count in [5u32, 7, u32::MAX] {
            bytes[8..12].copy_from_slice(&count.to_le_bytes());
            assert!(serialized_live(&bytes, 9, &raster).is_err());
        }
        bytes[8..12].copy_from_slice(&6u32.to_le_bytes());
        bytes[44] = 3;
        assert!(serialized_live(&bytes, 9, &raster).is_err());
        Ok(())
    }
}
