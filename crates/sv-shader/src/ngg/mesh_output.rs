//! Native triangle-mesh output for a producer that already owns topology and shaded vertices.
//!
//! One workgroup reads one meshlet and emits the same vertex slots and ordered triangle triples.
//! There is no console descriptor, hardware wave ID, or packed EXP word in this interface.
//! This is an output backend, not a lowering of the title's vertex body or meshlet selection.
use crate::builder::{Builder, builtin, deco, op, put, sc};
use anyhow::{Result, ensure};

// SPV_EXT_mesh_shader (SPIR-V 1.4 minimum).
const MESH_EXT: u32 = 5365;
const MESH_SHADING_EXT: u32 = 5283;
const OUTPUT_TRIANGLES_EXT: u32 = 5298;
const OUTPUT_PRIMITIVES_EXT: u32 = 5270;
const PRIMITIVE_TRIANGLE_INDICES_EXT: u32 = 5296;
const SET_MESH_OUTPUTS_EXT: u16 = 5295;
const LANES: u32 = 32;

/// Binding 0, std430 array of uvec4. Offsets are in records, not bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeshletSpan {
    pub first_vertex: u32,
    pub first_triangle: u32,
    pub vertex_count: u32,
    pub triangle_count: u32,
}

/// Specialization of the native output stage. Workgroup size is 32 × 1 × 1, independent of subgroup
/// size. The pipeline owner must check these maxima, workgroup limits and output footprint against
/// `VkPhysicalDeviceMeshShaderPropertiesEXT` and enable `meshShader`. Points, lines, clip/cull distances,
/// layer, viewport and explicit primitive IDs are not part of this backend's contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MeshOutput {
    pub max_vertices: u32,
    pub max_triangles: u32,
    /// Number of vec4 user parameters, in location order beginning at 0. No implicit remapping.
    pub parameter_count: u32,
}

impl MeshOutput {
    pub const WORKGROUP: [u32; 3] = [LANES, 1, 1];

    fn check(self) -> Result<()> {
        // Bounded by the observed retail packed meshlet counts and FXDB parameter limits. The producer
        // must split other workloads rather than truncate the spans or index stream.
        ensure!(
            (1..=128).contains(&self.max_vertices),
            "invalid mesh output vertex limit"
        );
        ensure!(
            (1..=128).contains(&self.max_triangles),
            "invalid mesh output triangle limit"
        );
        ensure!(
            self.parameter_count <= 32,
            "invalid mesh output parameter count"
        );
        Ok(())
    }

    /// Check the CPU-owned path. For a GPU-owned path the producer must establish the same invariants
    /// and synchronize shader writes before mesh shader reads. `vertices` counts vec4 records: position
    /// followed by `parameter_count` vec4s per vertex. `triangles` is std430 uvec4 (fourth word reserved).
    pub fn validate_spans(
        self,
        spans: &[MeshletSpan],
        vertices: usize,
        triangles: &[[u32; 4]],
    ) -> Result<()> {
        self.check()?;
        let stride = 1 + self.parameter_count as usize;
        ensure!(
            vertices.is_multiple_of(stride),
            "partial mesh vertex record"
        );
        for (i, &m) in spans.iter().enumerate() {
            ensure!(
                m.vertex_count <= self.max_vertices && m.triangle_count <= self.max_triangles,
                "meshlet {i} exceeds the pipeline output limits"
            );
            // Checked in u32 before widening: these are also the arithmetic widths in the shader.
            let end_v = m
                .first_vertex
                .checked_add(m.vertex_count)
                .and_then(|end| end.checked_mul(stride as u32))
                .filter(|&end| end as usize <= vertices);
            ensure!(
                end_v.is_some(),
                "meshlet {i} vertex range exceeds the vertex data"
            );
            let end_t = m
                .first_triangle
                .checked_add(m.triangle_count)
                .filter(|&end| end as usize <= triangles.len());
            let Some(end_t) = end_t else {
                anyhow::bail!("meshlet {i} triangle range exceeds the triangle data")
            };
            for (p, t) in triangles[m.first_triangle as usize..end_t as usize]
                .iter()
                .enumerate()
            {
                ensure!(
                    t[..3].iter().all(|&index| index < m.vertex_count),
                    "meshlet {i} triangle {p} has a vertex outside its local range"
                );
            }
        }
        Ok(())
    }

    /// Emit a MeshEXT shader, using set 0 bindings 0..2 in the order documented in `validate_spans`.
    /// Dispatch exactly `(spans.len(), 1, 1)`. It preserves vertex and primitive slot order, winding and
    /// degenerates. The producer must supply the actual live triangle list (no console null triangles).
    pub fn spirv(self) -> Result<Vec<u32>> {
        self.check()?;
        let parameters: Vec<_> = (0..self.parameter_count)
            .map(|location| (location, 0xf))
            .collect();
        self.spirv_with_parameters(&parameters)
    }

    /// Same storage ABI, with explicit (Vulkan Location, live component mask) in record order.
    /// A sparse FXDB interface must not be remapped to consecutive fragment input locations.
    pub(super) fn spirv_with_parameters(self, parameter_slots: &[(u32, u8)]) -> Result<Vec<u32>> {
        self.emit(parameter_slots, false)
    }

    pub(super) fn cascade_spirv(self) -> Result<Vec<u32>> {
        self.emit(&[], true)
    }

    fn emit(self, parameter_slots: &[(u32, u8)], cascade_transform: bool) -> Result<Vec<u32>> {
        self.check()?;
        ensure!(
            parameter_slots.len() == self.parameter_count as usize,
            "mesh parameter count mismatch"
        );
        for (i, &(location, mask)) in parameter_slots.iter().enumerate() {
            ensure!(mask != 0 && mask <= 0xf, "invalid mesh parameter mask");
            ensure!(
                parameter_slots[..i]
                    .iter()
                    .all(|&(other, _)| other != location),
                "duplicate mesh parameter location {location}"
            );
        }
        let mut b = Builder::new();
        b.capability(MESH_SHADING_EXT);
        b.extension("SPV_EXT_mesh_shader");
        let main = b.id();
        let ty = b.ty_cached("mesh_fn_void", |b, id| {
            put(&mut b.types, op::TYPE_FUNCTION, &[id, b.t_void])
        });
        for mode in [
            vec![17, LANES, 1, 1],
            vec![26, self.max_vertices],
            vec![OUTPUT_PRIMITIVES_EXT, self.max_triangles],
            vec![OUTPUT_TRIANGLES_EXT],
        ] {
            let mut args = vec![main];
            args.extend(mode);
            put(&mut b.exec_modes, op::EXEC_MODE, &args);
        }

        let (u, u3, u4, f4) = (b.t_u32, b.t_v3u, b.t_v4u, b.t_v4f);
        let span_data = storage(&mut b, u4, 0);
        let vertex_data = storage(&mut b, f4, 1);
        let triangle_data = storage(&mut b, u4, 2);
        let transform_data = cascade_transform.then(|| storage(&mut b, f4, 3));
        let wg_input = b.global_var(sc::INPUT, u3);
        let lane_input = b.global_var(sc::INPUT, u);
        b.decorate(wg_input, deco::BUILTIN, &[builtin::WORKGROUP_ID]);
        b.decorate(
            lane_input,
            deco::BUILTIN,
            &[builtin::LOCAL_INVOCATION_INDEX],
        );
        let per_vertex = b.struct_ty(&[f4]);
        b.decorate(per_vertex, deco::BLOCK, &[]);
        b.member_decorate(per_vertex, 0, deco::BUILTIN, &[builtin::POSITION]);
        let arr = b.array(per_vertex, self.max_vertices, None);
        let position = b.global_var(sc::OUTPUT, arr);
        let arr = b.array(u3, self.max_triangles, None);
        let indices = b.global_var(sc::OUTPUT, arr);
        b.decorate(indices, deco::BUILTIN, &[PRIMITIVE_TRIANGLE_INDICES_EXT]);
        let arr = b.array(f4, self.max_vertices, None);
        let parameters: Vec<_> = parameter_slots
            .iter()
            .map(|&(location, mask)| {
                let var = b.global_var(sc::OUTPUT, arr);
                b.decorate(var, deco::LOCATION, &[location]);
                (var, mask)
            })
            .collect();

        let entry = b.id();
        b.label(entry);
        let wg = b.load(u3, wg_input);
        let x = b.emit(op::COMPOSITE_EXTRACT, u, &[wg, 0]);
        let lane = b.load(u, lane_input);
        let transform_columns =
            transform_data.map(|binding| super::cascade::load_columns(&mut b, binding));
        let zero = b.ku(0);
        let ptr = b.ptr_to(sc::STORAGE_BUFFER, u4, span_data, &[zero, x]);
        let span = b.load(u4, ptr);
        let [first_vertex, first_triangle, vertices, triangles] =
            std::array::from_fn(|i| b.emit(op::COMPOSITE_EXTRACT, u, &[span, i as u32]));
        // Every invocation executes this once before writing any Output. All lanes see the same span.
        b.emit_void(SET_MESH_OUTPUTS_EXT, &[vertices, triangles]);
        for base in (0..self.max_vertices).step_by(LANES as usize) {
            let local = lane_slot(&mut b, lane, base);
            let live = b.ucmp(op::U_LESS_THAN, local, vertices);
            b.guarded(live, |b| -> Result<()> {
                let global = b.bin(op::I_ADD, first_vertex, local);
                let stride = b.ku(1 + self.parameter_count);
                let begin = b.bin(op::I_MUL, global, stride);
                let ptr = b.ptr_to(sc::STORAGE_BUFFER, f4, vertex_data, &[zero, begin]);
                let v = b.load(f4, ptr);
                let v =
                    transform_columns.map_or(v, |columns| super::cascade::transform(b, columns, v));
                let out = b.ptr_to(sc::OUTPUT, f4, position, &[local, zero]);
                b.store(out, v);
                for (ordinal, &(parameter, mask)) in parameters.iter().enumerate() {
                    let offset = b.ku(1 + ordinal as u32);
                    let at = b.bin(op::I_ADD, begin, offset);
                    let ptr = b.ptr_to(sc::STORAGE_BUFFER, f4, vertex_data, &[zero, at]);
                    let value = b.load(f4, ptr);
                    if mask == 0xf {
                        let out = b.ptr_to(sc::OUTPUT, f4, parameter, &[local]);
                        b.store(out, value);
                    } else {
                        for c in (0..4).filter(|c| mask & (1 << c) != 0) {
                            let v = b.emit(op::COMPOSITE_EXTRACT, b.t_f32, &[value, c]);
                            let component = b.ku(c);
                            let out = b.ptr_to(sc::OUTPUT, b.t_f32, parameter, &[local, component]);
                            b.store(out, v);
                        }
                    }
                }
                Ok(())
            })?;
        }
        for base in (0..self.max_triangles).step_by(LANES as usize) {
            let local = lane_slot(&mut b, lane, base);
            let live = b.ucmp(op::U_LESS_THAN, local, triangles);
            b.guarded(live, |b| -> Result<()> {
                let global = b.bin(op::I_ADD, first_triangle, local);
                let ptr = b.ptr_to(sc::STORAGE_BUFFER, u4, triangle_data, &[zero, global]);
                let t = b.load(u4, ptr);
                let ordered = b.emit(op::VECTOR_SHUFFLE, u3, &[t, t, 0, 1, 2]);
                let out = b.ptr_to(sc::OUTPUT, u3, indices, &[local]);
                b.store(out, ordered);
                Ok(())
            })?;
        }
        b.ret();
        Ok(assemble_mesh(b, main, ty))
    }
}

fn lane_slot(b: &mut Builder, lane: u32, base: u32) -> u32 {
    let base = b.ku(base);
    b.bin(op::I_ADD, lane, base)
}

fn storage(b: &mut Builder, vec4: u32, binding: u32) -> u32 {
    let a = b.runtime_array(vec4, 16);
    let s = b.struct_ty(&[a]);
    b.decorate(s, deco::BLOCK, &[]);
    b.member_decorate(s, 0, deco::OFFSET, &[0]);
    b.member_decorate(s, 0, deco::NON_WRITABLE, &[]);
    let v = b.global_var(sc::STORAGE_BUFFER, s);
    b.decorate(v, deco::DESCRIPTOR_SET, &[0]);
    b.decorate(v, deco::BINDING, &[binding]);
    b.interface.push(v); // SPIR-V 1.4 requires all referenced module-scope variables.
    v
}

fn assemble_mesh(b: Builder, main: u32, ty: u32) -> Vec<u32> {
    let generic = b.assemble(MESH_EXT, main, ty);
    let mut mesh = generic[..5].to_vec();
    mesh[1] = 0x0001_0400;
    // The existing builder defaults to shader float controls for ALU translation. This backend
    // only copies position/parameter bits and must not require those device features.
    let mut i = 5;
    while i < generic.len() {
        let end = i + (generic[i] >> 16) as usize;
        let words = &generic[i..end];
        let drop = match words[0] as u16 {
            op::CAPABILITY => matches!(words[1], 4465 | 4466),
            op::EXTENSION => words[1..] == crate::builder::str_words("SPV_KHR_float_controls"),
            op::EXEC_MODE => matches!(words[2], 4460 | 4461),
            _ => false,
        };
        if !drop {
            mesh.extend_from_slice(words);
        }
        i = end;
    }
    mesh
}
