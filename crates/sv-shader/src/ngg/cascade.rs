//! Unskinned position-only cascadeshadows material body (FXDB 0-28 and 0-31).
use super::title_mesh::{
    MeshletSelection, PackedMeshlets, ShadedVertex, TableMeshlet, TitleMeshOutput,
};
use crate::api::StageInput;
use crate::builder::{Builder, deco, op, sc};
use anyhow::{Context, Result, ensure};

#[derive(Debug)]
pub struct CascadeMeshStage(TitleMeshOutput);

/// Binding 3, std430 vec4 columns: object-to-world X/Y/Z/T followed by
/// world-to-shadow-clip X/Y/Z/T. Use the actual selected pass's transforms;
/// combining the matrices would change the intermediate FP32 rounding.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct CascadeTransform {
    pub object_to_world: [[f32; 4]; 4],
    pub world_to_clip: [[f32; 4]; 4],
}

impl CascadeMeshStage {
    /// Match the exact local FXDB bodies. 0-31 shifts source binding slots but
    /// runs the same material arithmetic. Other Cascade bodies are not inferred
    /// from effect name, slot layout or position-only output.
    pub fn from_stage(input: &StageInput<'_>) -> Result<Self> {
        let fnv = crate::harness::sga::fnv64(input.code);
        ensure!(
            input.key.family == 0
                && input.code.len() == 1648
                && matches!(
                    (input.key.ordinal, fnv),
                    (28, 0x16c5_bc7b_a06f_2bdf) | (31, 0x2877_fbf7_02db_4b80)
                ),
            "not a verified unskinned cascade mesh stage"
        );
        let plan = TitleMeshOutput::from_stage(input)?;
        ensure!(plan.parameters().is_empty(), "cascade output ABI changed");
        Ok(Self(plan))
    }

    /// MeshEXT backend with the material transform fused into the vertex write.
    /// Binding 1 changes from shaded clip positions to native drawable-local XYZ
    /// in vec4 records; W is ignored. The active topology and bindings 0 and 2
    /// are unchanged. This does not select geometry, depth, or fragment state.
    pub fn spirv(&self, max_vertices: u32, max_triangles: u32) -> Result<Vec<u32>> {
        self.0
            .table_output(max_vertices, max_triangles)?
            .cascade_spirv()
    }

    /// Offline/CPU-owned asset path. The registered draw owner must supply the
    /// selected source positions, not parameters from another LOD or generation.
    pub fn pack_local_positions(
        &self,
        selection: MeshletSelection<'_>,
        sources: &[TableMeshlet<'_>],
        positions: &[[f32; 3]],
        max_vertices: u32,
        max_triangles: u32,
    ) -> Result<PackedMeshlets> {
        self.0
            .pack_table_meshlets(selection, sources, max_vertices, max_triangles, |v| {
                let &[x, y, z] = positions
                    .get(v.source_vertex as usize)
                    .context("cascade source position outside vertex stream")?;
                Ok(ShadedVertex {
                    position: [x, y, z, 1.],
                    parameters: Vec::new(),
                })
            })
    }
}

pub(super) fn load_columns(b: &mut Builder, binding: u32) -> [u32; 8] {
    let zero = b.ku(0);
    std::array::from_fn(|i| {
        let column = b.ku(i as u32);
        let ptr = b.ptr_to(sc::STORAGE_BUFFER, b.t_v4f, binding, &[zero, column]);
        b.load(b.t_v4f, ptr)
    })
}

pub(super) fn transform(b: &mut Builder, columns: [u32; 8], local: u32) -> u32 {
    let mul = |b: &mut Builder, column, scalar| {
        let splat = b.emit(op::COMPOSITE_CONSTRUCT, b.t_v4f, &[scalar; 4]);
        let r = b.emit(op::F_MUL, b.t_v4f, &[column, splat]);
        b.decorate(r, deco::NO_CONTRACTION, &[]);
        r
    };
    let add = |b: &mut Builder, a, c| {
        let r = b.emit(op::F_ADD, b.t_v4f, &[a, c]);
        b.decorate(r, deco::NO_CONTRACTION, &[]);
        r
    };
    let xyz = |b: &mut Builder, p| -> [u32; 3] {
        std::array::from_fn(|c| b.emit(op::COMPOSITE_EXTRACT, b.t_f32, &[p, c as u32]))
    };
    let [mut x, mut y, mut z] = xyz(b, local);
    let mut position = local;
    for i in [0, 4] {
        // 0-28 and 0-31 at 0x394..0x41c: Z*T adds first, then Y, then X.
        // `v_mad_f32`/`v_mac_f32`, unlike `v_fma_f32`, are non-fused.
        let z_term = mul(b, columns[i + 2], z);
        let zy = add(b, z_term, columns[i + 3]);
        let y_term = mul(b, columns[i + 1], y);
        let zyx = add(b, y_term, zy);
        let x_term = mul(b, columns[i], x);
        position = add(b, x_term, zyx);
        if i == 0 {
            [x, y, z] = xyz(b, position);
        }
    }
    position
}
