//! MV-14 row 234. MainView calls 063D4AF0 once per tile. The two
//! configurations in each group share one 16-byte indirect argument record.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Draw {
    pub(super) tile: u32,
    pub(super) group: u32,
    pub(super) variant: u32,
    /// Index into the recipe bank at 0B9AAED8.
    pub(super) recipe: u32,
    pub(super) scalar: [u32; 2],
    /// Byte offset in the indirect buffer at 0BF6DFB0.
    pub(super) offset: u32,
    /// Original ELF call to 0006B7D0.
    pub(super) site: u32,
}

const SITES: [[u32; 2]; 4] = [
    [0x063D_4BA9, 0x063D_4D2A],
    [0x063D_5122, 0x063D_52AB],
    [0x063D_5443, 0x063D_55CC],
    [0x063D_4E09, 0x063D_4F91],
];

pub(super) fn plan(x: f32, y: f32) -> impl Iterator<Item = Draw> + Clone {
    // 063D4B08..3F compares against D79AE88 and D79AE8C with vucomiss/ja.
    // An unordered comparison falls through to the next instruction.
    let first = if 0.999 > x || y > 0.001 { 3u32 } else { 0 };
    // 036B664D..67C6 schedules tile 29 immediately after tile 12.
    (0..13).chain([29]).chain(13..29).flat_map(move |tile| {
        [first, 1, 2].into_iter().flat_map(move |group| {
            let record = 30 * group + tile;
            (0..2).map(move |variant| Draw {
                tile,
                group,
                variant,
                recipe: (2 * group + variant) * 30 + tile,
                scalar: [record, variant + 1],
                offset: 16 * record,
                site: SITES[group as usize][variant as usize],
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_order_and_shared_indirect_records() {
        let draws: Vec<_> = plan(1.0, 0.0).collect();
        assert_eq!(draws.len(), 180);
        let tiles: Vec<_> = draws.chunks_exact(6).map(|d| d[0].tile).collect();
        assert_eq!(
            tiles,
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 29, 13, 14, 15, 16, 17, 18, 19, 20, 21,
                22, 23, 24, 25, 26, 27, 28,
            ]
        );
        for pair in draws.chunks_exact(2) {
            let (a, b) = (pair[0], pair[1]);
            assert_eq!((a.tile, a.group), (b.tile, b.group));
            assert_eq!((a.variant, b.variant), (0, 1));
            assert_eq!(a.offset, b.offset);
            assert_eq!(a.offset, a.scalar[0] * 16);
            assert_eq!(b.scalar, [a.scalar[0], 2]);
            assert_eq!(a.scalar[1], 1);
            assert_eq!(b.recipe, a.recipe + 30);
        }
    }

    #[test]
    fn ordered_above_selects_group_three_only_for_the_first_pair() {
        let below = f32::from_bits(0.999f32.to_bits() - 1);
        let above = f32::from_bits(0.001f32.to_bits() + 1);
        for (x, y, first) in [
            (0.999, 0.001, 0),
            (below, 0.001, 3),
            (0.999, above, 3),
            (f32::NAN, f32::NAN, 0),
            (f32::NAN, above, 3),
            (below, f32::NAN, 3),
        ] {
            let groups: Vec<_> = plan(x, y).take(6).map(|d| d.group).collect();
            assert_eq!(groups, [first, first, 1, 1, 2, 2]);
        }
    }

    #[test]
    fn tile_29_pairs_the_original_sites_with_their_recipe_and_argument_indices() {
        for (x, initial) in [
            (1.0, [(0x063D_4BA9, 29, 29), (0x063D_4D2A, 59, 29)]),
            (0.0, [(0x063D_4E09, 209, 119), (0x063D_4F91, 239, 119)]),
        ] {
            let actual: Vec<_> = plan(x, 0.0)
                .filter(|d| d.tile == 29)
                .map(|d| (d.site, d.recipe, d.offset))
                .collect();
            let expected = [
                initial[0],
                initial[1],
                (0x063D_5122, 89, 59),
                (0x063D_52AB, 119, 59),
                (0x063D_5443, 149, 89),
                (0x063D_55CC, 179, 89),
            ];
            assert_eq!(
                actual,
                expected.map(|(site, recipe, i)| (site, recipe, i * 16))
            );
        }
    }
}
