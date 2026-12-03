//! Offline PSR_BVHL base populate decoder (retail shaders 501–505).
//! This decodes the SDK's baked geometry-local IDs, not an engine geometry lease.
//! Keep reference multiplicity and bit 1; neither is an instruction to reorder a BLAS.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    UnsupportedLayout,
    Range,
    Counts,
    Geometry,
    Attributes,
    LeafSlot,
    UnreferencedLeaf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimitiveRef {
    pub leaf: u32,
    pub slot: u8,
    pub geometry: u32,
    /// The zero-based local ID used by shader 504 to fetch the index triple.
    pub primitive_id: u32,
    pub attributes: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winding {
    AsStored,
    SwapFirstAndLast,
}

impl PrimitiveRef {
    /// Shader 503 moves bit 0 to output bit 30; the base opacity override writes that bit.
    pub fn opaque(self) -> bool {
        self.attributes & 1 != 0
    }

    /// Per-reference bit mapped to output bit 31. Aliases of the same slot may disagree.
    /// Do not use this flag to flip the geometry's index triple.
    pub fn bit31(self) -> bool {
        self.attributes & 2 != 0
    }

    /// Resolve a source triangle only against an already identified geometry lease.
    /// `winding` is the geometry's verified callback choice, independent of `attributes`.
    pub fn index_triple(
        self,
        geometry: u32,
        triples: &[[u32; 3]],
        winding: Winding,
    ) -> Option<[u32; 3]> {
        if self.geometry != geometry {
            return None;
        }
        let mut triple = *triples.get(self.primitive_id as usize)?;
        if winding == Winding::SwapFirstAndLast {
            triple.swap(0, 2);
        }
        Some(triple)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeafGroup {
    pub geometry: u32,
    pub primitive_ids: [Option<u32>; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimitiveList {
    /// Serial reference order, not raster order. `None` represents the all-ones locator.
    pub references: Vec<Option<PrimitiveRef>>,
    /// Leaf-group order. Every present slot is referenced; aliases remain in `references`.
    pub groups: Vec<LeafGroup>,
}

fn u32le(bytes: &[u8], at: usize) -> Result<u32, DecodeError> {
    let word = bytes.get(at..at + 4).ok_or(DecodeError::Range)?;
    Ok(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

/// The physical segment must start at `PSR_BVHL`, not at the resource virtual header.
/// Only the sampled base populate layout without optional geometry tables is admitted.
pub fn decode(physical: &[u8]) -> Result<PrimitiveList, DecodeError> {
    use DecodeError::*;
    if physical.get(..8) != Some(b"PSR_BVHL") || u32le(physical, 0x18)? & 0x2004_00ff != 0x2000_0068
    {
        return Err(UnsupportedLayout);
    }
    let field = |at| u32le(physical, at).map(|w| w as usize);
    let end = field(0x28)?;
    let capacity = field(0x10)?;
    let leaves = field(0x68)?;
    let geoms = field(0x6c)?;
    let leaf_base = field(0x7c)?;
    let reference_base = field(0x8c)?.checked_mul(8).ok_or(Range)?;
    let units = leaf_base.checked_add(leaves).ok_or(Counts)?;
    if units != field(0x58)?
        || units.checked_mul(64) != Some(reference_base)
        || field(0x60)?.checked_mul(8) != Some(end)
        || field(0x64)? != 0
        || field(0x2c)? != 0
        || field(0x14)? != 0
        || leaf_base < 4
        || geoms == 0
    {
        return Err(Counts);
    }
    if end > capacity || capacity > physical.len() || reference_base > end {
        return Err(Range);
    }
    let mut groups = Vec::with_capacity(leaves);
    let mut geom = 0u32;
    let mut anchor = 0u32;
    // 502: inclusive scan of geometry deltas within Wave64, then inclusive sum of
    // selected pivot values within each run of that geometry. IDs in slots are one-based.
    for i in 0..leaves {
        let at = (leaf_base + i) * 64;
        let descriptor = u32le(physical, at)?;
        let advance = descriptor >> 2;
        if i % 64 == 0 {
            geom = 0;
            anchor = 0;
        }
        if advance != 0 {
            geom = geom.checked_add(advance).ok_or(Geometry)?;
            anchor = 0;
        }
        if geom as usize >= geoms {
            return Err(Geometry);
        }
        let pivot = (descriptor & 3) as usize;
        anchor = anchor
            .checked_add(u32le(physical, at + 4 + 4 * pivot)?)
            .ok_or(LeafSlot)?;
        let mut primitive_ids = [None; 4];
        for (slot, out) in primitive_ids.iter_mut().enumerate() {
            let raw = u32le(physical, at + 4 + 4 * slot)?;
            let one_based = if slot == pivot {
                anchor
            } else if raw != 0 {
                anchor.checked_add(raw).ok_or(LeafSlot)?
            } else {
                0
            };
            if one_based > (1 << 30) {
                return Err(LeafSlot);
            }
            *out = one_based.checked_sub(1);
        }
        groups.push(LeafGroup {
            geometry: geom,
            primitive_ids,
        });
    }
    let mut references = Vec::with_capacity((end - reference_base) / 8);
    let mut visited = vec![0u8; leaves];
    let mut locator = 0;
    // 503: each 256-thread group starts with an absolute locator; the rest zigzag
    // signed deltas and scan across its four waves. The arithmetic is u32 modular.
    for (i, off) in (reference_base..end).step_by(8).enumerate() {
        let token = u32le(physical, off)?;
        let attributes = u32le(physical, off + 4)?;
        if attributes > 3 {
            return Err(Attributes);
        }
        locator = if i % 256 == 0 {
            token
        } else {
            locator.wrapping_add((token >> 1) ^ 0u32.wrapping_sub(token & 1))
        };
        if locator == u32::MAX {
            references.push(None);
            continue;
        }
        let leaf = locator >> 2;
        let slot = (locator & 3) as u8;
        let group = groups.get(leaf as usize).ok_or(LeafSlot)?;
        let primitive_id = group.primitive_ids[slot as usize].ok_or(LeafSlot)?;
        visited[leaf as usize] |= 1 << slot;
        references.push(Some(PrimitiveRef {
            leaf,
            slot,
            geometry: group.geometry,
            primitive_id,
            attributes: attributes as u8,
        }));
    }
    for (group, mask) in groups.iter().zip(visited) {
        for (slot, id) in group.primitive_ids.iter().enumerate() {
            if id.is_some() && mask & (1 << slot) == 0 {
                return Err(UnreferencedLeaf);
            }
        }
    }
    Ok(PrimitiveList { references, groups })
}

pub struct BvhnSection {
    pub tag: &'static str,
    pub stride: u32,
    pub count: u32,
    pub bytes: Vec<u8>,
}

impl PrimitiveList {
    /// Decoded BVHN v1 sections (status 2), no console nodes or geometry bytes.
    /// PRIM = `(geometry, primitive_id, group, slot | attributes<<8)`, all u32.
    /// An absent PRIM entry is all ones. PGRP = `(geometry, id0, id1, id2, id3)`,
    /// with all-ones IDs for absent slots. PRIM row ordinal is the serialized ref ordinal.
    pub fn bvhn_sections(&self) -> [BvhnSection; 2] {
        let prim = self
            .references
            .iter()
            .flat_map(|r| {
                r.map_or([u32::MAX; 4], |r| {
                    [
                        r.geometry,
                        r.primitive_id,
                        r.leaf,
                        u32::from(r.slot) | (u32::from(r.attributes) << 8),
                    ]
                })
                .into_iter()
                .flat_map(u32::to_le_bytes)
            })
            .collect();
        let groups = self
            .groups
            .iter()
            .flat_map(|g| {
                std::iter::once(g.geometry)
                    .chain(g.primitive_ids.map(|x| x.unwrap_or(u32::MAX)))
                    .flat_map(u32::to_le_bytes)
            })
            .collect();
        [
            BvhnSection {
                tag: "PRIM",
                stride: 16,
                count: self.references.len() as u32,
                bytes: prim,
            },
            BvhnSection {
                tag: "PGRP",
                stride: 20,
                count: self.groups.len() as u32,
                bytes: groups,
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let start = 6 * 64;
        let end = start + 259 * 8;
        let mut d = vec![0; end];
        d[..8].copy_from_slice(b"PSR_BVHL");
        let mut put = |at: usize, x: u32| d[at..at + 4].copy_from_slice(&x.to_le_bytes());
        for (at, x) in [
            (0x10, end as u32),
            (0x18, 0x22022068),
            (0x28, end as u32),
            (0x58, 6),
            (0x60, (end / 8) as u32),
            (0x68, 2),
            (0x6c, 2),
            (0x7c, 4),
            (0x8c, (start / 8) as u32),
            // leaf 0: geometry 0, pivot slot 1, ids [1,0,None,None].
            (4 * 64, 1),
            (4 * 64 + 4, 1),
            (4 * 64 + 8, 1),
            // leaf 1: geometry 1; anchor resets, only slot 0 live.
            (5 * 64, 4),
            (5 * 64 + 4, 1),
        ] {
            put(at, x);
        }
        for i in 0..259 {
            let (x, y) = match i {
                0 => (1, 1),
                1 => (1, 3),
                2 => (8, 0),
                3 => (7, 2),
                256 => (4, 0),
                257 => (9, 0),
                258 => (2, 1),
                _ => (0, 1),
            };
            put(start + i * 8, x);
            put(start + i * 8 + 4, y);
        }
        d
    }

    #[test]
    fn preserves_material_flags_aliases_groups_and_wave_boundary() {
        let list = decode(&fixture()).unwrap();
        let at = |i: usize| list.references[i].unwrap();
        assert_eq!(
            (at(0).primitive_id, at(1).primitive_id, at(2).primitive_id),
            (0, 1, 0)
        );
        assert_eq!(
            (at(0).geometry, at(2).geometry, at(256).geometry),
            (0, 1, 1)
        );
        assert_eq!(list.references[257], None);
        assert_eq!(at(258).slot, 0);
        assert!(at(0).opaque() && !at(2).opaque() && at(1).bit31());
        let triples = [[0, 1, 2], [2, 3, 0]];
        assert_eq!(
            at(1).index_triple(0, &triples, Winding::AsStored),
            Some([2, 3, 0])
        );
        assert_eq!(
            at(1).index_triple(0, &triples, Winding::SwapFirstAndLast),
            Some([0, 3, 2])
        );
        assert_eq!(at(1).index_triple(1, &triples, Winding::AsStored), None);
        assert_eq!(
            at(1).index_triple(0, &triples[..1], Winding::AsStored),
            None
        );
        let [p, g] = list.bvhn_sections();
        assert_eq!(
            (p.tag, p.count, p.stride, p.bytes.len()),
            ("PRIM", 259, 16, 4144)
        );
        assert_eq!(p.bytes[257 * 16..258 * 16], [255; 16]);
        assert_eq!(
            (g.tag, g.count, g.stride, g.bytes.len()),
            ("PGRP", 2, 20, 40)
        );
        assert_eq!(
            (0..5)
                .map(|i| u32le(&g.bytes, i * 4).unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 0, u32::MAX, u32::MAX]
        );
    }

    #[test]
    fn rejects_bad_bounds_flags_and_leaf_targets() {
        let mut d = fixture();
        assert_eq!(decode(&d[..d.len() - 1]), Err(DecodeError::Range));
        d[6 * 64 + 4] = 4;
        assert_eq!(decode(&d), Err(DecodeError::Attributes));
        d[6 * 64 + 4] = 0;
        d[6 * 64] = 7;
        assert_eq!(decode(&d), Err(DecodeError::LeafSlot));
        d[0x1a] |= 4;
        assert_eq!(decode(&d), Err(DecodeError::UnsupportedLayout));
    }
}
