//! Header and entry-point inspection of caller-supplied SPIR-V.
//!
//! This is not a translator or a reflector: it walks the instruction stream
//! once to prove the module is well formed at the word level, that the named
//! entry point exists for the requested stage, and that no capability outside
//! the baseline classic raster scope is declared. It does not prove that the
//! module is *valid* SPIR-V, nor that its capabilities are supported by the
//! device; those are obligations of `RasterPipeline::create`'s caller.

use anyhow::{Result, bail, ensure};
use std::ffi::CStr;

pub const MAGIC: u32 = 0x0723_0203;
/// Highest SPIR-V version a Vulkan 1.3 implementation must accept (1.6).
pub const MAX_VERSION: u32 = 0x0001_0600;
const HEADER_WORDS: usize = 5;

const OP_ENTRY_POINT: u32 = 15;
const OP_CAPABILITY: u32 = 17;

/// Execution models of the baseline raster scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
}

impl Stage {
    pub fn execution_model(self) -> u32 {
        match self {
            Stage::Vertex => 0,
            Stage::Fragment => 4,
        }
    }
}

/// `Capability` enumerant values, from the Khronos SPIR-V grammar
/// (`SPIRV-Headers/include/spirv/unified1/spirv.core.grammar.json`). Only the
/// values this module names are listed; note that 25 is `ImageGatherExtended`
/// (a baseline fragment/vertex capability), not a tessellation one.
pub mod cap {
    pub const GEOMETRY: u32 = 2;
    pub const TESSELLATION: u32 = 3;
    /// Depends on Tessellation.
    pub const TESSELLATION_POINT_SIZE: u32 = 23;
    /// Depends on Geometry.
    pub const GEOMETRY_POINT_SIZE: u32 = 24;
    /// Depends on Shader; in scope (textureGather with offsets). Named so the
    /// tests can prove it is *not* in the refusal table.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const IMAGE_GATHER_EXTENDED: u32 = 25;
    /// Depends on Geometry.
    pub const GEOMETRY_STREAMS: u32 = 54;
    /// Depends on Geometry (viewport arrays; the pipeline has one viewport).
    pub const MULTI_VIEWPORT: u32 = 57;
    pub const RAY_QUERY_PROVISIONAL_KHR: u32 = 4471;
    pub const RAY_QUERY_KHR: u32 = 4472;
    pub const RAY_TRAVERSAL_PRIMITIVE_CULLING_KHR: u32 = 4478;
    pub const RAY_TRACING_KHR: u32 = 4479;
    pub const RAY_TRACING_MULTI_LEVEL_AS_AMDX: u32 = 5191;
    pub const RAY_QUERY_MULTI_LEVEL_AS_AMDX: u32 = 5192;
    /// Depends on Geometry.
    pub const GEOMETRY_SHADER_PASSTHROUGH_NV: u32 = 5251;
    /// Depends on MultiViewport.
    pub const SHADER_VIEWPORT_INDEX_LAYER_EXT: u32 = 5254;
    /// Depends on ShaderViewportIndexLayerEXT.
    pub const SHADER_VIEWPORT_MASK_NV: u32 = 5255;
    /// Depends on ShaderViewportMaskNV.
    pub const SHADER_STEREO_VIEW_NV: u32 = 5259;
    pub const MESH_SHADING_NV: u32 = 5266;
    pub const MESH_SHADING_EXT: u32 = 5283;
    pub const RAY_TRACING_POSITION_FETCH_KHR: u32 = 5336;
    pub const RAY_TRACING_NV: u32 = 5340;
    pub const RAY_TRACING_MOTION_BLUR_NV: u32 = 5341;
    pub const RAY_TRACING_PROVISIONAL_KHR: u32 = 5353;
    pub const RAY_TRACING_OPACITY_MICROMAP_KHR: u32 = 5381;
    pub const SHADER_INVOCATION_REORDER_NV: u32 = 5383;
    pub const SHADER_INVOCATION_REORDER_EXT: u32 = 5388;
    pub const RAY_QUERY_POSITION_FETCH_KHR: u32 = 5391;
    pub const RAY_TRACING_DISPLACEMENT_MICROMAP_NV: u32 = 5409;
    pub const RAY_TRACING_SPHERES_GEOMETRY_NV: u32 = 5418;
    pub const RAY_TRACING_LINEAR_SWEPT_SPHERES_GEOMETRY_NV: u32 = 5419;
    pub const RAY_TRACING_CLUSTER_AS_NV: u32 = 5437;
    pub const RAY_CULL_MASK_KHR: u32 = 6020;
    pub const RAY_TRACING_OPACITY_MICROMAP_EXECUTION_MODE_KHR: u32 = 6032;
}

/// Capabilities that pull a module outside baseline vertex/fragment raster:
/// tessellation, geometry (and everything the grammar makes depend on it,
/// including viewport arrays), mesh/task and ray tracing/query. Refused
/// explicitly. Every other capability is passed through to the driver; the
/// caller guarantees device support (see `RasterPipeline::create`).
pub const OUT_OF_SCOPE_CAPABILITIES: &[(u32, &str)] = &[
    (cap::GEOMETRY, "Geometry"),
    (cap::TESSELLATION, "Tessellation"),
    (cap::TESSELLATION_POINT_SIZE, "TessellationPointSize"),
    (cap::GEOMETRY_POINT_SIZE, "GeometryPointSize"),
    (cap::GEOMETRY_STREAMS, "GeometryStreams"),
    (cap::MULTI_VIEWPORT, "MultiViewport"),
    (cap::RAY_QUERY_PROVISIONAL_KHR, "RayQueryProvisionalKHR"),
    (cap::RAY_QUERY_KHR, "RayQueryKHR"),
    (
        cap::RAY_TRAVERSAL_PRIMITIVE_CULLING_KHR,
        "RayTraversalPrimitiveCullingKHR",
    ),
    (cap::RAY_TRACING_KHR, "RayTracingKHR"),
    (
        cap::RAY_TRACING_MULTI_LEVEL_AS_AMDX,
        "RayTracingMultiLevelAccelerationStructureAMDX",
    ),
    (
        cap::RAY_QUERY_MULTI_LEVEL_AS_AMDX,
        "RayQueryMultiLevelAccelerationStructureAMDX",
    ),
    (
        cap::GEOMETRY_SHADER_PASSTHROUGH_NV,
        "GeometryShaderPassthroughNV",
    ),
    (
        cap::SHADER_VIEWPORT_INDEX_LAYER_EXT,
        "ShaderViewportIndexLayerEXT",
    ),
    (cap::SHADER_VIEWPORT_MASK_NV, "ShaderViewportMaskNV"),
    (cap::SHADER_STEREO_VIEW_NV, "ShaderStereoViewNV"),
    (cap::MESH_SHADING_NV, "MeshShadingNV"),
    (cap::MESH_SHADING_EXT, "MeshShadingEXT"),
    (
        cap::RAY_TRACING_POSITION_FETCH_KHR,
        "RayTracingPositionFetchKHR",
    ),
    (cap::RAY_TRACING_NV, "RayTracingNV"),
    (cap::RAY_TRACING_MOTION_BLUR_NV, "RayTracingMotionBlurNV"),
    (cap::RAY_TRACING_PROVISIONAL_KHR, "RayTracingProvisionalKHR"),
    (
        cap::RAY_TRACING_OPACITY_MICROMAP_KHR,
        "RayTracingOpacityMicromapKHR",
    ),
    (
        cap::SHADER_INVOCATION_REORDER_NV,
        "ShaderInvocationReorderNV",
    ),
    (
        cap::SHADER_INVOCATION_REORDER_EXT,
        "ShaderInvocationReorderEXT",
    ),
    (
        cap::RAY_QUERY_POSITION_FETCH_KHR,
        "RayQueryPositionFetchKHR",
    ),
    (
        cap::RAY_TRACING_DISPLACEMENT_MICROMAP_NV,
        "RayTracingDisplacementMicromapNV",
    ),
    (
        cap::RAY_TRACING_SPHERES_GEOMETRY_NV,
        "RayTracingSpheresGeometryNV",
    ),
    (
        cap::RAY_TRACING_LINEAR_SWEPT_SPHERES_GEOMETRY_NV,
        "RayTracingLinearSweptSpheresGeometryNV",
    ),
    (
        cap::RAY_TRACING_CLUSTER_AS_NV,
        "RayTracingClusterAccelerationStructureNV",
    ),
    (cap::RAY_CULL_MASK_KHR, "RayCullMaskKHR"),
    (
        cap::RAY_TRACING_OPACITY_MICROMAP_EXECUTION_MODE_KHR,
        "RayTracingOpacityMicromapExecutionModeKHR",
    ),
];

fn model_name(model: u32) -> &'static str {
    match model {
        0 => "Vertex",
        1 => "TessellationControl",
        2 => "TessellationEvaluation",
        3 => "Geometry",
        4 => "Fragment",
        5 => "GLCompute",
        6 => "Kernel",
        5267 => "TaskNV",
        5268 => "MeshNV",
        5364 => "TaskEXT",
        5365 => "MeshEXT",
        5313 => "RayGenerationKHR",
        5314 => "IntersectionKHR",
        5315 => "AnyHitKHR",
        5316 => "ClosestHitKHR",
        5317 => "MissKHR",
        5318 => "CallableKHR",
        _ => "unknown",
    }
}

/// What the inspection established about one module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    pub version: u32,
}

/// Decode a nul-terminated literal string starting at `words[0]`.
fn literal_string(words: &[u32]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for word in words {
        for byte in word.to_le_bytes() {
            if byte == 0 {
                return Some(out);
            }
            out.push(byte);
        }
    }
    None
}

/// Inspect `code` as a SPIR-V module whose `entry` must be a `stage` entry point.
pub fn inspect(code: &[u32], stage: Stage, entry: &CStr) -> Result<ModuleInfo> {
    ensure!(
        code.len() > HEADER_WORDS,
        "SPIR-V module of {} words has no instructions",
        code.len()
    );
    ensure!(
        code[0] == MAGIC,
        "SPIR-V magic {:#010x} (byte-swapped or not SPIR-V)",
        code[0]
    );
    let version = code[1];
    ensure!(
        version & 0xFF00_00FF == 0 && (0x0001_0000..=MAX_VERSION).contains(&version),
        "unsupported SPIR-V version {version:#010x} (1.0..=1.6)"
    );
    ensure!(code[3] != 0, "SPIR-V id bound is zero");
    ensure!(
        code[4] == 0,
        "SPIR-V schema word {:#x} is not zero",
        code[4]
    );

    let want = entry.to_bytes();
    let mut found = false;
    let mut other_models = Vec::new();
    let mut at = HEADER_WORDS;
    while at < code.len() {
        let word = code[at];
        let count = (word >> 16) as usize;
        let opcode = word & 0xFFFF;
        ensure!(
            count != 0,
            "SPIR-V instruction at word {at} has a zero word count"
        );
        ensure!(
            at + count <= code.len(),
            "SPIR-V instruction at word {at} runs past the module end"
        );
        let ops = &code[at + 1..at + count];
        match opcode {
            OP_CAPABILITY => {
                ensure!(ops.len() == 1, "malformed OpCapability at word {at}");
                if let Some((_, name)) =
                    OUT_OF_SCOPE_CAPABILITIES.iter().find(|(c, _)| *c == ops[0])
                {
                    bail!("SPIR-V capability {name} is outside the baseline raster scope");
                }
            }
            OP_ENTRY_POINT => {
                ensure!(ops.len() >= 3, "malformed OpEntryPoint at word {at}");
                let name = literal_string(&ops[2..]).ok_or_else(|| {
                    anyhow::anyhow!("unterminated OpEntryPoint name at word {at}")
                })?;
                if name == want {
                    if ops[0] == stage.execution_model() {
                        found = true;
                    } else {
                        other_models.push(model_name(ops[0]));
                    }
                }
            }
            _ => {}
        }
        at += count;
    }
    if !found {
        if other_models.is_empty() {
            bail!("SPIR-V has no entry point {entry:?}");
        }
        bail!(
            "SPIR-V entry point {entry:?} is {}, not {stage:?}",
            other_models.join("/")
        );
    }
    Ok(ModuleInfo { version })
}
