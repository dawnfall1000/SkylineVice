//! S4 MP-1 (mode-0 bodies) and MD-2's mode-0 arm: the per-geometry-item draw decision.
//!
//! `002E2040 DrawGeometryItemVisibilityIndirect(mesh_group a1, geometry a2)`, item =
//! `*(a1+8) + 8*a2`. With the visibility mode pinned to 0 (see `vis_mode`) the item
//! chooses, from the ELF (`002E2040` pseudo-C 2746..3068 and 4296..4344):
//!
//! * meshlet geometry, renderer meshlet tier `ctx+75219 >= 0xC` -> the meshlet tier path
//!   (`sub_309760` + indirect loop `2E0580` over `RetailMeshletTessellationIndirect4Root`);
//! * meshlet geometry, tier below 0xC, **linked pass** (`ctx+0x121D8`, pseudo-C
//!   `*(_OWORD*)(v138 + 32) == 0` with `v138 = *(ctx+74200)`) without a mesh stage ->
//!   `DrawMeshletFallbackTier_300380`;
//! * otherwise `DrawRetailDirectIndexAuto(ctx, ((item[+8] & 0x7FFF) + 31) >> 5)` with
//!   primitive 4;
//! * non-meshlet geometry -> `RendererDrawIndexed(ctx, index_object[+8], 0, 0)`.
//!
//! `002FE400` mode 0: `EmitRetailInstancedIndexedDraw(ctx, [hdr+8], instances, 0, 0)`.

use super::draw_ops::{GeomOp, IndexSource};
use super::prim_table::Expansion;

/// Inputs of the mode-0 decision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ItemInputs {
    /// The geometry is a meshlet geometry (stock branch before 2746).
    pub meshlet: bool,
    /// Native equivalent of `ctx+75219` (renderer meshlet tier byte).
    pub meshlet_tier: u8,
    /// The 16 bytes at `linked_pass + 32` are all zero.
    pub pass_has_no_mesh_stage: bool,
    /// Item header dword at `+8` (`& 0x7FFF` = meshlet count).
    pub header_word8: u32,
    /// Bound index object `+8` (index count) for non-meshlet geometry.
    pub index_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ItemDraw {
    /// Tier >= 0xC: the meshlet tier path (MP-3 + DW-3); unowned until Q4/Q6/Q8 close.
    MeshletTier,
    /// `DrawMeshletFallbackTier_300380(item, 0)`.
    MeshletFallback,
    /// `DrawRetailDirectIndexAuto` with prim 4.
    Op(GeomOp),
}

pub(crate) const MESHLET_TIER_INDIRECT: u8 = 0xC;

/// `ctx+75219` (`ctx+0x125D3`, byte): the meshlet tier both drivers read before choosing the path,
/// `002E2040` (pseudo-C l.2746 `>= 0xC`, l.4326 `< 0xC`) and `002FBA00 DispatchMeshletGroupDrawByTier`
/// (l.44 `>= 0xC`). Stock pass code writes it (0, 8 and computed values; e.g. `002FC2C0` l.651, `002D7A50`
/// l.2154, `00316600` l.130); in the native lift it is not console state but [`NATIVE_MESHLET_TIER`].
pub(crate) const CTX_MESHLET_TIER: usize = 75219;

/// Option T: the native renderer's meshlet tier. Below [`MESHLET_TIER_INDIRECT`], so meshlet geometry takes
/// the direct arm (`DrawRetailDirectIndexAuto`, one mesh workgroup per meshlet, no GPU culling list) and the
/// tier >= 0xC path (`000115B0` + `002E0580 DrawMeshletIndirectLoop`, MP-3 culling producers) is never
/// selected. Same rasterized result (the culled list only drops meshlets), more mesh groups.
pub(crate) const NATIVE_MESHLET_TIER: u8 = 0;
const _: () = assert!(NATIVE_MESHLET_TIER < MESHLET_TIER_INDIRECT);

impl ItemInputs {
    /// The native lift's mode-0 inputs: the tier is the native renderer constant, not a title cell.
    pub(crate) fn native(meshlet: bool, pass_has_no_mesh_stage: bool, header_word8: u32, index_count: u32) -> Self {
        ItemInputs { meshlet, meshlet_tier: NATIVE_MESHLET_TIER, pass_has_no_mesh_stage, header_word8, index_count }
    }
}

/// `(n + 31) >> 5` over `header[+8] & 0x7FFF`.
pub(crate) const fn meshlet_groups(header_word8: u32) -> u32 {
    ((header_word8 & 0x7FFF) + 31) >> 5
}

/// The mode-0 decision for one item. Geometry ordinal (TLS `fs:-0x12C0`) is not an input.
pub(crate) fn mode0_item(inputs: ItemInputs) -> ItemDraw {
    if !inputs.meshlet {
        return ItemDraw::Op(GeomOp::DrawIndexed {
            index_count: inputs.index_count,
            instance_count: 1,
            first_index: 0,
            vertex_offset: 0,
            index: IndexSource::Bound,
        });
    }
    if inputs.meshlet_tier >= MESHLET_TIER_INDIRECT {
        return ItemDraw::MeshletTier;
    }
    if inputs.pass_has_no_mesh_stage {
        return ItemDraw::MeshletFallback;
    }
    ItemDraw::Op(GeomOp::DirectIndexAuto { count: meshlet_groups(inputs.header_word8) })
}

/// `002FE400` mode-0 arm (`002FF58D`).
pub(crate) fn md2_mode0(header_word8: u32, instances: u32) -> GeomOp {
    GeomOp::DrawIndexed { index_count: header_word8, instance_count: instances, first_index: 0, vertex_offset: 0, index: IndexSource::Bound }
}

/// Ops a mode-0 item may produce: never a dispatch or an indirect draw.
pub(crate) fn is_mode0_op(op: &GeomOp) -> bool {
    matches!(op, GeomOp::DrawIndexed { .. } | GeomOp::DirectIndexAuto { .. } | GeomOp::Draw { expansion: Expansion::None, .. })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshlet_group_count() {
        assert_eq!([0, 1, 32, 33].map(meshlet_groups), [0, 1, 1, 2]);
        assert_eq!(meshlet_groups(0x8000 | 33), 2, "bit 15 is not part of the count");
        assert_eq!(meshlet_groups(0xFFFF_7FFF), (0x7FFF + 31) >> 5);
    }

    #[test]
    fn tier_selection_truth_table() {
        let base = ItemInputs { meshlet: true, meshlet_tier: 0, pass_has_no_mesh_stage: false, header_word8: 64, index_count: 99 };
        assert_eq!(mode0_item(base), ItemDraw::Op(GeomOp::DirectIndexAuto { count: 2 }));
        assert_eq!(mode0_item(ItemInputs { pass_has_no_mesh_stage: true, ..base }), ItemDraw::MeshletFallback);
        for tier in [0xC, 0xD, 0xFF] {
            assert_eq!(mode0_item(ItemInputs { meshlet_tier: tier, ..base }), ItemDraw::MeshletTier);
            assert_eq!(mode0_item(ItemInputs { meshlet_tier: tier, pass_has_no_mesh_stage: true, ..base }), ItemDraw::MeshletTier);
        }
        assert_eq!(mode0_item(ItemInputs { meshlet_tier: 0xB, ..base }), ItemDraw::Op(GeomOp::DirectIndexAuto { count: 2 }));
        let plain = mode0_item(ItemInputs { meshlet: false, meshlet_tier: 0xF, ..base });
        assert_eq!(plain, ItemDraw::Op(GeomOp::DrawIndexed { index_count: 99, instance_count: 1, first_index: 0, vertex_offset: 0, index: IndexSource::Bound }));
    }

    #[test]
    fn native_tier_pin_takes_the_direct_meshlet_path() {
        assert!(NATIVE_MESHLET_TIER < MESHLET_TIER_INDIRECT);
        assert_eq!(CTX_MESHLET_TIER, 0x125D3);
        for word in [1u32, 32, 33, 0x7FFF] {
            let item = mode0_item(ItemInputs::native(true, false, word, 0));
            assert_eq!(item, ItemDraw::Op(GeomOp::DirectIndexAuto { count: meshlet_groups(word) }), "{word}");
            assert_ne!(item, ItemDraw::MeshletTier);
        }
        assert_eq!(mode0_item(ItemInputs::native(true, true, 64, 0)), ItemDraw::MeshletFallback, "pass without a mesh stage");
        assert!(matches!(mode0_item(ItemInputs::native(false, false, 0, 36)), ItemDraw::Op(GeomOp::DrawIndexed { index_count: 36, .. })));
    }

    #[test]
    fn mode0_emits_no_compute_or_indirect() {
        for meshlet in [false, true] {
            for tier in [0, 0xC] {
                for none in [false, true] {
                    for word in [0, 1, 33, 0x7FFF] {
                        if let ItemDraw::Op(op) = mode0_item(ItemInputs { meshlet, meshlet_tier: tier, pass_has_no_mesh_stage: none, header_word8: word, index_count: 3 }) {
                            assert!(is_mode0_op(&op), "{op:?}");
                        }
                    }
                }
            }
        }
        assert!(is_mode0_op(&md2_mode0(36, 4)));
        assert_eq!(md2_mode0(36, 4), GeomOp::DrawIndexed { index_count: 36, instance_count: 4, first_index: 0, vertex_offset: 0, index: IndexSource::Bound });
    }
}
