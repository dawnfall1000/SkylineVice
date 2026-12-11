//! S4 section 2.2: engine primitive codes (`ctx+0x1222D` stores) -> Vulkan topology.
//!
//! `0006E830`/`00074A50` branch only on 0x13 (QuadList); every other code reaches
//! `DrawIndexAuto`/`DrawIndex` unchanged, so topology is pass/lane state, never a
//! property of the draw call.

use ash::vk;

/// How a non-indexed draw of `n` engine vertices becomes a Vulkan draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Expansion {
    /// Draw the vertices as they are.
    None,
    /// RectList: 3 source vertices per rect, the native `rect_expand` VS variant
    /// draws 6 vertices per rect over corner map {0,1,2,2,1,3}, `v3 = v1 + v2 - v0`.
    RectList,
    /// QuadList: indexed over the quad index object, `6*n >> 2` indices.
    QuadList,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PrimClass {
    pub code: u8,
    pub topology: vk::PrimitiveTopology,
    pub expansion: Expansion,
}

/// Engine primitive code -> class. Codes 1..3 are the AGC enum [I]; 0x11/0x13 per S4 2.2.
pub(crate) fn prim_class(code: u8) -> Option<PrimClass> {
    let (topology, expansion) = match code {
        1 => (vk::PrimitiveTopology::POINT_LIST, Expansion::None),
        2 => (vk::PrimitiveTopology::LINE_LIST, Expansion::None),
        3 => (vk::PrimitiveTopology::LINE_STRIP, Expansion::None),
        4 => (vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::None),
        5 => (vk::PrimitiveTopology::TRIANGLE_FAN, Expansion::None),
        6 => (vk::PrimitiveTopology::TRIANGLE_STRIP, Expansion::None),
        0x11 => (vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::RectList),
        0x13 => (vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::QuadList),
        _ => return None,
    };
    Some(PrimClass { code, topology, expansion })
}

/// QuadList index count of `6E830`/`74A50`: `6*vertex_count >> 2`.
pub(crate) const fn quad_index_count(vertex_count: u32) -> u32 {
    (6u64 * vertex_count as u64 >> 2) as u32
}

/// RectList: expanded vertex count of `rects*3` source vertices (6 per rect).
pub(crate) const fn rect_expanded_vertices(source_vertices: u32) -> u32 {
    source_vertices / 3 * 6
}

/// Corner map of the `rect_expand` variant (corner 3 = v1 + v2 - v0).
pub(crate) const RECT_CORNERS: [u8; 6] = [0, 1, 2, 2, 1, 3];

/// Primitive code MainView `0369F21F` stores before the weatherparticle indirect draw and `002E2040`
/// stores before `DrawRetailDirectIndexAuto` (`ctx+74285 = 4`).
pub(crate) const PRIM_TRI_LIST: u8 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prim_table_codes() {
        let expect = [
            (1, vk::PrimitiveTopology::POINT_LIST, Expansion::None),
            (2, vk::PrimitiveTopology::LINE_LIST, Expansion::None),
            (3, vk::PrimitiveTopology::LINE_STRIP, Expansion::None),
            (4, vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::None),
            (5, vk::PrimitiveTopology::TRIANGLE_FAN, Expansion::None),
            (6, vk::PrimitiveTopology::TRIANGLE_STRIP, Expansion::None),
            (0x11, vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::RectList),
            (0x13, vk::PrimitiveTopology::TRIANGLE_LIST, Expansion::QuadList),
        ];
        for (code, topology, expansion) in expect {
            let class = prim_class(code).unwrap();
            assert_eq!((class.topology, class.expansion), (topology, expansion), "code {code:#x}");
        }
        for code in [0u8, 7, 8, 0x10, 0x12, 0x14, 0xFF] {
            assert!(prim_class(code).is_none(), "code {code:#x}");
        }
    }

    #[test]
    fn quad_and_rect_counts() {
        assert_eq!(quad_index_count(8), 12);
        assert_eq!(quad_index_count(4), 6);
        assert_eq!(quad_index_count(0), 0);
        assert_eq!(quad_index_count(u32::MAX), (6u64 * u32::MAX as u64 >> 2) as u32);
        assert_eq!(rect_expanded_vertices(3), 6);
        assert_eq!(rect_expanded_vertices(9), 18);
        assert_eq!(RECT_CORNERS, [0, 1, 2, 2, 1, 3]);
    }
}
