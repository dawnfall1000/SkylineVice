//! Admits the output interface of a mounted retail fast-launch stage to MeshEXT.
//!
//! This is separate from `lower`: the latter must not publish an executable title
//! shader until the engine's selection and material vertex producer are wired.
use super::mesh_output::{MeshOutput, MeshletSpan};
use super::meshlet::{self, MeshletFacts, Topology};
use super::{VGT_SHADER_STAGES_EN, is_ngg};
use crate::api::{StageInput, StageKey};
use crate::decode::Enc;
use anyhow::{Context, Result, bail, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeshParameter {
    /// Original PARAM index. Record order is increasing PARAM index.
    pub parameter: u8,
    pub location: u32,
    pub mask: u8,
}

/// The selected retail shader's output ABI. This neither evaluates the shader
/// body nor proves an arbitrary fragment stage is compatible with it.
#[derive(Debug)]
pub struct TitleMeshOutput {
    key: StageKey,
    facts: MeshletFacts,
    parameters: Vec<MeshParameter>,
}

impl TitleMeshOutput {
    pub fn from_stage(input: &StageInput<'_>) -> Result<Self> {
        ensure!(
            is_ngg(input)
                && !input.wave32
                && input.register(VGT_SHADER_STAGES_EN)
                    == Some(crate::ngg_forms::COMPACTING_CONFIG),
            "{} is not the verified fast-launch NGG configuration",
            input.key
        );
        let program = crate::decode(input.code)?;
        let facts = meshlet::classify(&program)?;
        let cfg = crate::cfg::build(&program)?;
        let mut position = false;
        let mut parameters = Vec::new();
        for block in &cfg.blocks {
            for i in &program.ins[block.first..=block.last] {
                if i.enc != Enc::EXP || i.pc == facts.primitive_export_pc {
                    continue;
                }
                let word = i.w[0];
                let target = (word >> 4) & 63;
                let mask = (word & 15) as u8;
                ensure!(
                    word & 0x1400 == 0,
                    "compressed/valid-mask mesh export at {:#x}",
                    i.pc
                );
                match target {
                    12 => {
                        ensure!(mask == 0xf && !position, "unsupported POS0 at {:#x}", i.pc);
                        position = true;
                    }
                    32..=63 if mask != 0 => {
                        let param = target - 32;
                        let mut words = input.outputs.iter().filter(|w| (*w >> 8) & 255 == param);
                        let word = *words
                            .next()
                            .with_context(|| format!("missing FXDB PARAM{param}"))?;
                        ensure!(
                            words.next().is_none() && word >> 16 == 0,
                            "ambiguous or flagged FXDB PARAM{param} semantic"
                        );
                        let location = crate::io::location(word);
                        ensure!(
                            parameters
                                .iter()
                                .all(|p: &MeshParameter| p.location != location),
                            "duplicate mesh Location {location}"
                        );
                        parameters.push(MeshParameter {
                            parameter: param as u8,
                            location,
                            mask,
                        });
                    }
                    _ => bail!(
                        "unmapped mesh output target {target} mask {mask:#x} at {:#x}",
                        i.pc
                    ),
                }
            }
        }
        ensure!(position, "missing reachable POS0");
        parameters.sort_unstable_by_key(|p| p.parameter);
        Ok(Self {
            key: input.key,
            facts,
            parameters,
        })
    }

    pub fn key(&self) -> StageKey {
        self.key
    }
    pub fn facts(&self) -> MeshletFacts {
        self.facts
    }
    pub fn parameters(&self) -> &[MeshParameter] {
        &self.parameters
    }

    /// Only compile the table-backed output path. `limits` are verified
    /// producer maxima; the host must still validate Vulkan device properties,
    /// actual fragment inputs, primitive identity and dispatch order.
    pub fn table_spirv(&self, max_vertices: u32, max_triangles: u32) -> Result<Vec<u32>> {
        self.table_output(max_vertices, max_triangles)?
            .spirv_with_parameters(
                &self
                    .parameters
                    .iter()
                    .map(|p| (p.location, p.mask))
                    .collect::<Vec<_>>(),
            )
    }

    pub(super) fn table_output(&self, max_vertices: u32, max_triangles: u32) -> Result<MeshOutput> {
        ensure!(
            matches!(self.facts.topology, Topology::TableTriangle { .. }),
            "{} needs the generated PNTri producer",
            self.key
        );
        Ok(MeshOutput {
            max_vertices,
            max_triangles,
            parameter_count: self.parameters.len() as u32,
        })
    }

    /// Offline/CPU-owned adapter for an engine producer that already resolves
    /// model identity, counts, selection, vertex fetch, and live primitive
    /// slots. No shader-side remap, clamping to meshlet zero, culling, guessed
    /// position, or PRIMGEN null triangle is substituted here. For GPU-owned
    /// culling/streams the native GPU producer fills the same buffers directly.
    pub fn pack_table_meshlets(
        &self,
        selection: MeshletSelection<'_>,
        sources: &[TableMeshlet<'_>],
        max_vertices: u32,
        max_triangles: u32,
        mut shade_vertex: impl FnMut(VertexInvocation) -> Result<ShadedVertex>,
    ) -> Result<PackedMeshlets> {
        let output = self.table_output(max_vertices, max_triangles)?;
        let mut buffers = PackedMeshlets::default();
        // Validate even an empty draw's pipeline maxima.
        output.validate_spans(&[], 0, &[])?;
        for slot in 0..selection.len() {
            let id = selection
                .id(slot)
                .context("meshlet selection index overflow")?;
            let source = sources
                .get(id as usize)
                .with_context(|| format!("meshlet {id} is not in the source bank"))?;
            let vertices = source.vertex_indices.len();
            let triangles = source.triangles.len();
            ensure!(
                vertices <= max_vertices as usize && triangles <= max_triangles as usize,
                "meshlet {id} exceeds pipeline maxima"
            );
            ensure!(
                source
                    .triangles
                    .iter()
                    .flatten()
                    .all(|&v| (v as usize) < vertices),
                "meshlet {id} has a primitive with out-of-range vertex"
            );
            let span = MeshletSpan {
                first_vertex: u32::try_from(
                    buffers.vertex_vec4s.len() / (1 + self.parameters.len()),
                )?,
                first_triangle: u32::try_from(buffers.triangles.len())?,
                vertex_count: vertices as u32,
                triangle_count: triangles as u32,
            };
            buffers.spans.try_reserve(1)?;
            buffers.triangles.try_reserve(triangles)?;
            buffers
                .vertex_vec4s
                .try_reserve(vertices * (1 + self.parameters.len()))?;
            for (local_slot, &source_vertex) in source.vertex_indices.iter().enumerate() {
                let shaded = shade_vertex(VertexInvocation {
                    dispatch_slot: slot,
                    meshlet_id: id,
                    local_slot: local_slot as u32,
                    source_vertex,
                })?;
                ensure!(
                    shaded.parameters.len() == self.parameters.len(),
                    "{} material vertex body output count mismatch",
                    self.key
                );
                buffers.vertex_vec4s.push(shaded.position);
                buffers.vertex_vec4s.extend(shaded.parameters);
            }
            buffers
                .triangles
                .extend(source.triangles.iter().map(|&[a, b, c]| [a, b, c, 0]));
            buffers.spans.push(span);
        }
        output.validate_spans(
            &buffers.spans,
            buffers.vertex_vec4s.len(),
            &buffers.triangles,
        )?;
        Ok(buffers)
    }
}

/// Selection *after* the engine resolves any culling/LOD/indirection. Draw
/// order and repeated source IDs are significant; don't sort or deduplicate.
#[derive(Clone, Copy, Debug)]
pub enum MeshletSelection<'a> {
    Contiguous { first: u32, count: u32 },
    Ordered(&'a [u32]),
}

impl MeshletSelection<'_> {
    fn len(self) -> usize {
        match self {
            Self::Contiguous { count, .. } => count as usize,
            Self::Ordered(ids) => ids.len(),
        }
    }

    fn id(self, slot: usize) -> Option<u32> {
        match self {
            Self::Contiguous { first, .. } => first.checked_add(u32::try_from(slot).ok()?),
            Self::Ordered(ids) => ids.get(slot).copied(),
        }
    }
}

#[derive(Debug)]
pub struct TableMeshlet<'a> {
    /// Native geometry indices, in original meshlet-local vertex slot order.
    pub vertex_indices: &'a [u32],
    /// Only live triangles, in original order and winding; indices are into vertex_indices.
    pub triangles: &'a [[u32; 3]],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexInvocation {
    pub dispatch_slot: usize,
    pub meshlet_id: u32,
    pub local_slot: u32,
    pub source_vertex: u32,
}

#[derive(Debug)]
pub struct ShadedVertex {
    pub position: [f32; 4],
    /// Values in TitleMeshOutput::parameters() order. Inactive channels are not exported.
    pub parameters: Vec<[f32; 4]>,
}

#[derive(Debug, Default)]
pub struct PackedMeshlets {
    pub spans: Vec<MeshletSpan>,
    pub vertex_vec4s: Vec<[f32; 4]>,
    pub triangles: Vec<[u32; 4]>,
}
