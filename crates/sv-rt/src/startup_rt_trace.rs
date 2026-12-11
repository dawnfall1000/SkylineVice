//! Native Vulkan ray-tracing trace and denoise passes for the SR effects
//! (`sr_tracing` effect 753 / `sr_tracing_bvh8` and `sr_denoising` effect 755 of
//! the mounted full FXDB). See target/handoff-rt-trace.md.
//!
//! Evidence (static, from the local dump; ELF VAs from retail.i64):
//! * Twelve `sr_tracing` compute stages (passes 18..=27, 30, 31) contain RDNA2
//!   `image_bvh_intersect_ray` (MIMG op 0xE6, NSA with 11 address VGPRs, 4 data
//!   VGPRs, a 4-dword SGPR BVH descriptor from the SRT) or `image_bvh64_...`
//!   (0xE7, pass 31). No other SR stage contains one. So the SR effect is
//!   hardware BVH ray tracing, and only those twelve stages walk the AMD node
//!   format.
//! * The console BVH builder is `bvh_build_callbacks` (stages 112..=115, the
//!   triangle / vertex callbacks of the AMD builder). It is dead on PC.
//! * `sr_tracing_bvh8` keeps every non-trace stage and has NO program for the
//!   software-BVH8 raytrace stages on PS5 retail (`pass selects an unavailable
//!   stage`), so only the hardware-BVH selector path can ever run on this dump.
//!
//! Lowering contract: the tracer is replaced at the operation, not translated.
//! The AMD node walk (and any stack in LDS/scratch) is gone; each ray becomes one
//! `rayQueryEXT` against the native TLAS of the RT scene owner. Observable
//! inputs/outputs are kept as a ray record (origin, tmin, direction, tmax) and a
//! hit record (t, barycentrics, instance custom index, primitive, geometry,
//! instance id, kind). The console VBuffer packing is a separate step that
//! belongs to the consumer (`CS_ResolveVBuffer*`); it is NOT recovered here.
//!
//! Wave64 -> 32 lanes: the trace and denoise kernels use no subgroup
//! operations, so one invocation == one ray / one pixel regardless of wave size;
//! the original workgroup dimensions are preserved (8x4x1 unbinned tracer,
//! 32x1x1 ray-binned and shadow tracers, 8x8x1 denoiser). Wave64 shaders that
//! DO use mask operations must go through `tools/ps5-wave-lowering/wave64.glsl`.
#![cfg_attr(not(test), allow(dead_code))]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

// ------------------------------------------------------------------ passes

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SrEffect {
    Tracing,
    Denoising,
}

/// How a pass is lowered on PC.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SrClass {
    /// Contains `image_bvh*_intersect_ray`: replaced by ray queries (native).
    Tracer,
    /// BVH builder / callback stage: never dispatched on PC.
    Builder,
    /// Ray prep, binning, budgeting, resolve, miss, voxel march: compute with no
    /// BVH walk. Lowered by the shader transformer from the original ISA.
    Compute,
    /// `sr_denoising` temporal/spatial/bilateral/upscale compute.
    Denoise,
}

/// Verified identity of one SR compute program. `fnv` is FNV-1a 64 of the
/// mounted code bytes (the payload itself is never shipped).
#[derive(Clone, Copy, Debug)]
pub struct SrPass {
    pub effect: SrEffect,
    pub pass: u32,
    pub stage: u32,
    pub name: &'static str,
    pub workgroup: [u16; 3],
    /// Dispatch modifier: 0x8001 = Wave32, 0x0001 = Wave64.
    pub modifier: u32,
    pub lds_dwords: u32,
    pub srt_dwords: u16,
    pub code_len: u32,
    pub fnv: u64,
    /// Counts of `image_bvh_intersect_ray` / `image_bvh64_intersect_ray`.
    pub bvh: [u8; 2],
    pub class: SrClass,
}

/// `bvh_build_callbacks` stages in builder order. Console-only; never lowered.
/// Their roles document the geometry formats the scene owner must decode from
/// engine data instead: meshlet triangles (CW/CCW) and 24-24-16 / 32-32-32
/// packed vertices.
pub const BUILDER_STAGES: [(u32, &str); 4] = [
    (112, "TriangleShaderCallbackMeshlets_9dcd7ccd"),
    (113, "TriangleShaderCallbackMeshletsCcw_9dcd7ccd"),
    (115, "VertexShaderCallback323232_f09d4c78"),
    (114, "VertexShaderCallback242416_f09d4c78"),
];

pub const SR_EFFECT_TRACING_ORDINAL: usize = 753;
pub const SR_EFFECT_DENOISING_ORDINAL: usize = 755;
pub const SR_TRACING_PASSES: usize = 44;
pub const SR_DENOISING_COMPUTE_PASSES: usize = 27;

/// Engine recorders of the SR passes (retail ELF VAs, static; named in IDA only
/// by the owner of the canonical database). Effect slots: tracing `0B3F4648`,
/// denoising `0B3F4650`, selectors `0B3F4658/59/5A`.
#[cfg(test)]
pub static ENGINE_RECORDERS: std::sync::LazyLock<[(u32, &str); 8]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("RtTraceRecorderWindowsSite1") as u32, "tracing: 3 compute dispatches + scheduled-item dispatch"),
    (sv_core::sym!("RtTraceRecorderWindowsSite2") as u32, "tracing: 1 compute dispatch group"),
    (sv_core::sym!("RtTraceRecorderWindowsSite3") as u32, "tracing: main raytrace recorder (4 scheduled dispatches, called from 06335820)"),
    (sv_core::sym!("RtTraceRecorderWindowsSite4") as u32, "tracing: single dispatch"),
    (sv_core::sym!("RtTraceRecorderWindowsSite5") as u32, "tracing: resolve-side dispatch"),
    (sv_core::sym!("RtTraceRecorderWindowsSite6") as u32, "tracing: resolve / miss group"),
    (sv_core::sym!("RtTraceRecorderWindowsSite7") as u32, "denoising: compute passes (reads effect 0B3F4650 five times)"),
    (sv_core::sym!("RtTraceRecorderWindowsSite8") as u32, "denoising: tiled upscale draw (frame gate 06334519)"),
]);

pub static PASSES: [SrPass; 71] = [
    SrPass { effect: SrEffect::Tracing, pass: 0, stage: 2539, name: "CS_Tiling_Clear_254d52f3_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 8, code_len: 688, fnv: 0x9ba2dcd829027bad, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 1, stage: 2540, name: "CS_Tiling_Generate_Opaque_effbdcf7_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 8, code_len: 3648, fnv: 0x3aae1c9648fca3cb, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 2, stage: 2541, name: "CS_Tiling_Generate_Alpha_effbdcf7_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 4, code_len: 1216, fnv: 0x10c08275407dbe43, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 3, stage: 2542, name: "CS_Tiling_Generate_Water_4a0d4fb3_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 4, code_len: 1200, fnv: 0x4f8dae7978a7ea16, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 4, stage: 2543, name: "CS_RayPrePass_Opaque_3ff00654_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 8912, fnv: 0x9211f154bb2b4ae9, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 5, stage: 2544, name: "CS_RayPrePass_Opaque_SSR_3ff00654_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 256, srt_dwords: 5, code_len: 11776, fnv: 0xafd46d17e9f6f4cf, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 6, stage: 2545, name: "CS_RayPrePass_Alpha_3ff00654_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 4608, fnv: 0x6ff34dc03ca9e48f, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 7, stage: 2546, name: "CS_RayPrePass_Alpha_SSR_3ff00654_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 6352, fnv: 0x26c42eeb76d04dc3, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 8, stage: 2547, name: "CS_RayPrePass_Water_51521104_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 3952, fnv: 0xbc951492ecaa4b90, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 9, stage: 2548, name: "CS_RayPrePass_Water_SSR_51521104_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 6096, fnv: 0x405fcf027c1c105c, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 10, stage: 2549, name: "CS_RayBudgeting_Accumulate_78517f39_Wrapped", workgroup: [64, 1, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 480, fnv: 0xfc02f18d5237155e, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 11, stage: 2550, name: "CS_RayBudgeting_Cull_894c5e38_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 2992, fnv: 0x7e4f48e34e349e11, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 12, stage: 2551, name: "CS_RayBudgeting_Cull_RayBinning_894c5e38_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 3520, fnv: 0x3ee717de051acadd, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 13, stage: 2552, name: "CS_RayBudgeting_Fill_17cadc44_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 1936, fnv: 0x27a2083add29d4a6, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 14, stage: 2553, name: "CS_ClearRayBins_4af82240_Wrapped", workgroup: [64, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 448, fnv: 0xefdb5d8241e497ab, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 15, stage: 2554, name: "CS_GenerateRayBinOffsets_46d392bb_Wrapped", workgroup: [64, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 624, fnv: 0x9a3c6adf10ab54a9, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 16, stage: 2555, name: "CS_ClearRayCounts_205f360b_Wrapped", workgroup: [64, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 384, fnv: 0xd85c831c85159b0e, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 17, stage: 2556, name: "CS_GenerateRayBins_4cf2068a_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 5, code_len: 1984, fnv: 0xd14099a56ece7294, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 18, stage: 2557, name: "CS_RaytraceVBuffer_ShaderBinning_c0599507_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 10, code_len: 27840, fnv: 0x7c26d7bd37dec5cf, bvh: [9, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 19, stage: 2558, name: "CS_RaytraceVBuffer_ShaderBinning_WithFar_c0599507_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 10, code_len: 53408, fnv: 0xfc76490ef323c6c5, bvh: [21, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 20, stage: 2559, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Shared_2c192457_Wrapped", workgroup: [32, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 10, code_len: 24144, fnv: 0x02d0f572a8414fb6, bvh: [9, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 21, stage: 2560, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Shared_WithFar_2c192457_Wrapped", workgroup: [32, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 10, code_len: 45360, fnv: 0x65545e740d673025, bvh: [21, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 22, stage: 2561, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Shared_41b86b9f_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 10, code_len: 27680, fnv: 0x3381e5bf83ecc22c, bvh: [9, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 23, stage: 2562, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Shared_WithFar_41b86b9f_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 10, code_len: 53248, fnv: 0x350292826bd714fc, bvh: [21, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 24, stage: 2563, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_4742c969_Wrapped", workgroup: [32, 1, 1], modifier: 0x1, lds_dwords: 1024, srt_dwords: 10, code_len: 22528, fnv: 0x442bde76f6e6ad65, bvh: [6, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 25, stage: 2564, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_WithFar_4742c969_Wrapped", workgroup: [32, 1, 1], modifier: 0x1, lds_dwords: 1152, srt_dwords: 10, code_len: 41248, fnv: 0x006cca37efa97e90, bvh: [14, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 26, stage: 2565, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_54441879_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 512, srt_dwords: 10, code_len: 24112, fnv: 0x8798ffc3774f48fe, bvh: [6, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 27, stage: 2566, name: "CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_WithFar_54441879_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 512, srt_dwords: 10, code_len: 44560, fnv: 0x352b0a8782673977, bvh: [14, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 28, stage: 2567, name: "CS_RaytraceVBuffer_Voxels_c0599507_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 6480, fnv: 0x5db1fef0953fe608, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 29, stage: 2568, name: "CS_RaytraceVBuffer_Voxels_RayBinning_41b86b9f_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 6304, fnv: 0x91e617aeaf477cde, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 30, stage: 2569, name: "CS_RaytraceShadows_Shared_c5d16e63_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 10, code_len: 7632, fnv: 0x2ed8ee481334dd39, bvh: [9, 0], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 31, stage: 2570, name: "CS_RaytraceShadows_Mixed_b5d0d0a8_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 512, srt_dwords: 10, code_len: 5808, fnv: 0x49221358a12a8a3f, bvh: [0, 3], class: SrClass::Tracer },
    SrPass { effect: SrEffect::Tracing, pass: 32, stage: 2571, name: "CS_DeferredFallbacksAlpha_SkyProbe_399c505b_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 6, code_len: 15600, fnv: 0xe71f24a8103604b2, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 33, stage: 2572, name: "CS_DeferredFallbacksWater_SkyProbe_474d3bc2_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 6, code_len: 1856, fnv: 0x043890967399b9ee, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 34, stage: 2573, name: "CS_ResolveScreenSpace_6273daa2_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 15104, fnv: 0x1274f66bf052faf5, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 35, stage: 2574, name: "CS_ResolveScreenSpace_GBufferSSR_6273daa2_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 49120, fnv: 0xfbe66644f40bb726, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 36, stage: 2575, name: "CS_ResolveVBuffer_6db3d985_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 7, code_len: 13696, fnv: 0xed620f308be6ed85, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 37, stage: 2576, name: "CS_ResolveVBuffer_Voxels_71c73d68_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 7, code_len: 23872, fnv: 0x17c0dc38565b1b2d, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 38, stage: 2577, name: "CS_ResolveGBuffer_Opaque_8b6dd97e_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 6, code_len: 42080, fnv: 0x840d53daa432254c, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 39, stage: 2578, name: "CS_ResolveGBuffer_Alpha_8b6dd97e_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 6, code_len: 42176, fnv: 0x431de1ec24934b0a, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 40, stage: 2579, name: "CS_ResolveGBuffer_Water_8b6dd97e_Wrapped", workgroup: [8, 4, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 6, code_len: 42448, fnv: 0x7cff25f76d5c2b06, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 41, stage: 2580, name: "CS_RayMiss_8c4db492_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 21376, fnv: 0x24c1ee6ac15519ae, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 42, stage: 2581, name: "CS_RayMiss_Volumetrics_82959ac0_Wrapped", workgroup: [32, 1, 1], modifier: 0x8001, lds_dwords: 0, srt_dwords: 9, code_len: 15808, fnv: 0xdc1b35ebdca779b5, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Tracing, pass: 43, stage: 2582, name: "CS_ResolveVolumetrics_40b39bb8_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 128, srt_dwords: 7, code_len: 13216, fnv: 0x96cb003a44ba843c, bvh: [0, 0], class: SrClass::Compute },
    SrPass { effect: SrEffect::Denoising, pass: 0, stage: 2590, name: "CS_VarianceFilter_fb1000ff_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 5, code_len: 2064, fnv: 0x3a811d6c784bbcd0, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 1, stage: 2591, name: "CS_UpscaleOpaque_Standard_7a25b753_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 6704, fnv: 0xcb1361ff4f7993a9, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 2, stage: 2592, name: "CS_UpscaleOpaque_7a25b753_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 16064, fnv: 0x228e7fd7275273c8, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 3, stage: 2593, name: "CS_UpscaleOpaque_FrameStatistics_Standard_7a25b753_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 7104, fnv: 0xafa8cf48a1ae9496, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 4, stage: 2594, name: "CS_UpscaleOpaque_FrameStatistics_7a25b753_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 16448, fnv: 0x897834d73b8f30a7, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 5, stage: 2595, name: "CS_SpatialFilter_Std_f02c9d96_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 5808, fnv: 0x616fecaf04cbbff7, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 6, stage: 2596, name: "CS_SpatialFilter_f02c9d96_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 15152, fnv: 0x33ca801addf2a872, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 7, stage: 2597, name: "CS_UpscaleAlpha_02fea8cd_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 5056, fnv: 0xef18aa451d83d973, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 8, stage: 2598, name: "CS_UpscaleWater_00582def_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 5472, fnv: 0x179ae1811da8d339, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 9, stage: 2599, name: "CS_UpscaleWater_Blur_d7d52d9c_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 7488, fnv: 0xdce6fe655e5c3a8e, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 10, stage: 2600, name: "CS_TemporalResolveOpaque_73d9c2d9_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 512, srt_dwords: 5, code_len: 5824, fnv: 0xb6329e1b1472bc3b, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 11, stage: 2601, name: "CS_TemporalResolveOpaque_FrameStatistics_73d9c2d9_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 512, srt_dwords: 5, code_len: 8512, fnv: 0x37151d558ffc6db7, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 12, stage: 2602, name: "CS_TemporalResolve1_Opaque_c9a9f085_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 256, srt_dwords: 5, code_len: 12032, fnv: 0x53d4e1dc494c7eca, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 13, stage: 2603, name: "CS_TemporalResolve1_Opaque_FrameStatistics_c9a9f085_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 5, code_len: 13264, fnv: 0x6d0b6dc23bb62058, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 14, stage: 2604, name: "CS_TemporalResolve1_Alpha_fb2e6c87_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 5, code_len: 14944, fnv: 0x3724296b926afa7b, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 15, stage: 2605, name: "CS_TemporalResolve1_Water_fb2e6c87_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 256, srt_dwords: 5, code_len: 6656, fnv: 0x54af6aa3583ca9e7, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 16, stage: 2606, name: "CS_TemporalResolve2_Opaque_FrameStatistics_0ff26ba2_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 4, code_len: 12880, fnv: 0x67a2d4c4a6d36aa1, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 17, stage: 2607, name: "CS_TemporalResolve2_Water_0ff26ba2_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 512, srt_dwords: 4, code_len: 15664, fnv: 0xea7e9f124451a4da, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 18, stage: 2608, name: "CS_TemporalResolveOpaque2_73d9c2d9_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 512, srt_dwords: 5, code_len: 6704, fnv: 0xf1d1031a2e1b1eee, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 19, stage: 2609, name: "CS_TemporalResolveAlpha_76c639ee_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 4, code_len: 5488, fnv: 0x86e2b7d7cde2bbc6, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 20, stage: 2610, name: "CS_TemporalResolveAlpha_51fb9172_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 4, code_len: 6512, fnv: 0xf590a3bff20d1d2e, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 21, stage: 2611, name: "CS_TemporalResolveWater_1d08928a_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 4, code_len: 4224, fnv: 0x770c884ffe822ffa, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 22, stage: 2612, name: "CS_TemporalResolveWater_40952309_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 384, srt_dwords: 4, code_len: 5184, fnv: 0x226615e89c3c5760, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 23, stage: 2613, name: "CS_BilateralBlurTilingClear_5340b8b3_Wrapped", workgroup: [1, 1, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 272, fnv: 0xec6f4bd6075e694f, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 24, stage: 2614, name: "CS_BilateralBlur_890a4ee5_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 2480, fnv: 0xb58c2726970d54c7, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 25, stage: 2615, name: "CS_UpdateHistory_890a4ee5_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 848, fnv: 0x3f693b0e8842726f, bvh: [0, 0], class: SrClass::Denoise },
    SrPass { effect: SrEffect::Denoising, pass: 26, stage: 2616, name: "CS_BilateralBlurAndUpdateHistory_890a4ee5_Wrapped", workgroup: [8, 8, 1], modifier: 0x1, lds_dwords: 0, srt_dwords: 4, code_len: 2512, fnv: 0xc1ff24d5f3ba3f1d, bvh: [0, 0], class: SrClass::Denoise },
];

pub fn passes_of(effect: SrEffect) -> impl Iterator<Item = &'static SrPass> {
    PASSES.iter().filter(move |p| p.effect == effect)
}

pub fn tracers() -> impl Iterator<Item = &'static SrPass> {
    PASSES.iter().filter(|p| p.class == SrClass::Tracer)
}

/// Which native trace kernel variant a tracer stage maps onto.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TraceVariant {
    /// 8x4x1 unbinned tracer.
    Grid8x4,
    /// 32x1x1 ray-binned and shadow tracers.
    Line32,
}

pub fn trace_variant(pass: &SrPass) -> Option<TraceVariant> {
    if pass.class != SrClass::Tracer {
        return None;
    }
    match pass.workgroup {
        [8, 4, 1] => Some(TraceVariant::Grid8x4),
        [32, 1, 1] => Some(TraceVariant::Line32),
        _ => None,
    }
}

/// Shadow stages terminate on the first hit.
pub fn is_shadow(pass: &SrPass) -> bool {
    pass.name.starts_with("CS_RaytraceShadows")
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Check a locally mounted catalog against the table: names, ordinals and the
/// code fingerprint of every SR compute stage. The ABI of every lowering below
/// is only valid for exactly these programs.
pub fn verify_catalog(catalog: &sv_effects::startup_effect_db::EffectCatalog) -> Result<()> {
    for (name, effect) in [("sr_tracing", SrEffect::Tracing), ("sr_denoising", SrEffect::Denoising)] {
        let e = catalog.effect(name).with_context(|| format!("effect {name} absent"))?;
        let bytes = catalog.bytes();
        let rows = bytes[e.passes.clone()].chunks_exact(24);
        let mut seen = 0usize;
        for (ordinal, row) in rows.enumerate() {
            if row[5] == 0 {
                continue; // graphics pass of the tiled upscale technique
            }
            let idx = *e.family_indices[5]
                .get(usize::from(row[5]) - 1)
                .context("compute stage selector out of range")? as usize;
            let stage = &catalog.stages[5][idx];
            let want = PASSES
                .iter()
                .find(|p| p.effect == effect && p.pass as usize == ordinal)
                .with_context(|| format!("{name} pass {ordinal} not in the SR table"))?;
            let code = &bytes[stage.program.as_ref().context("stage has no program")?.code.clone()];
            ensure!(want.stage as usize == idx, "{name} pass {ordinal} stage ordinal {idx} != {}", want.stage);
            ensure!(
                code.len() == want.code_len as usize && fnv1a64(code) == want.fnv,
                "{name} pass {ordinal} ({}) bytes differ from the verified dump",
                want.name
            );
            seen += 1;
        }
        let expect = passes_of(effect).count();
        ensure!(seen == expect, "{name}: {seen} compute passes, table has {expect}");
    }
    Ok(())
}

// ------------------------------------------------------------ scene boundary

#[derive(Clone, Copy, Debug)]
pub struct BufRange {
    pub buffer: vk::Buffer,
    pub offset: u64,
    pub range: u64,
}

impl BufRange {
    fn info(self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo { buffer: self.buffer, offset: self.offset, range: self.range }
    }
}

/// What the RT scene owner (startup_rt_scene.rs) lends to a frame's SR passes.
/// The tracer only needs the TLAS; the tables are consumed by hit fetch.
/// `instance_table[instanceCustomIndex]` / `geometry_table[...]` are owned by the
/// scene owner and indexed with the hit record, never decoded here.
#[derive(Clone, Copy, Debug)]
pub struct RtSceneView {
    pub generation: u64,
    pub tlas: vk::AccelerationStructureKHR,
    pub instance_table: BufRange,
    pub geometry_table: BufRange,
    pub instance_count: u32,
}

pub trait RtScene: Send + Sync {
    /// `None` while the scene owner has no built TLAS for the current frame.
    fn view(&self) -> Option<RtSceneView>;
}

impl RtSceneView {
    /// Build the view from the RT scene owner's `TraceScene` fields
    /// (`startup_rt_scene.rs`): `tlas`, `instances` (uvec4 per Vulkan InstanceId:
    /// custom id, material, geometry-table ordinal, flags) and `geometries`.
    pub fn from_parts(
        generation: u64,
        tlas: vk::AccelerationStructureKHR,
        instances: vk::DescriptorBufferInfo,
        geometries: vk::DescriptorBufferInfo,
    ) -> Self {
        let range = |i: vk::DescriptorBufferInfo| BufRange { buffer: i.buffer, offset: i.offset, range: i.range };
        Self {
            generation,
            tlas,
            instance_table: range(instances),
            geometry_table: range(geometries),
            instance_count: (instances.range / 16) as u32,
        }
    }
}

/// A hit with the scene owner's tables applied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResolvedHit {
    pub custom_id: u32,
    pub material: u32,
    pub blas_ordinal: u32,
    /// Source (engine) primitive id after the owner's remap.
    pub source_primitive: u32,
    pub source_geometry: u32,
    pub opaque: bool,
}

/// CPU form of the hit-attribute fetch the SR consumers (`CS_ResolveVBuffer*`)
/// perform against the scene owner's tables, using the layout documented in
/// `startup_rt_scene.rs`: `instances[InstanceId] = [custom id, material,
/// geometry ordinal, flags]`; `geometries[ordinal] = [material, primitives,
/// vertices, segment base]`; segment `geometries[segment base + GeometryIndex] =
/// [remap base, count, opaque, 0]`, remap base `u32::MAX` = identity, else the
/// source pair is `geometries[remap base + prim / 2][(prim % 2)*2 .. +2]`.
pub fn resolve_hit(instances: &[[u32; 4]], geometries: &[[u32; 4]], hit: &Hit) -> Option<ResolvedHit> {
    if hit.kind & 1 == 0 {
        return None;
    }
    let inst = instances.get(hit.instance_id as usize)?;
    let ordinal = inst[2];
    let blas = geometries.get(ordinal as usize)?;
    let segment = geometries.get((blas[3] as usize).checked_add(hit.geometry as usize)?)?;
    if hit.primitive >= segment[1] { return None; }
    let (source_geometry, source_primitive) = if segment[0] == u32::MAX {
        (0, hit.primitive)
    } else {
        let pair = geometries.get((segment[0] as usize).checked_add((hit.primitive / 2) as usize)?)?;
        let lane = (hit.primitive % 2) as usize * 2;
        (pair[lane], pair[lane + 1])
    };
    Some(ResolvedHit { custom_id: inst[0], material: inst[1], blas_ordinal: ordinal,
        source_geometry, source_primitive, opaque: segment[2] != 0 })
}

// ----------------------------------------------------------------- kernels

const TRACE_SPV: &[u8] = include_bytes!("../shaders/rt/sr_trace_rayquery.spv");
const DENOISE_SPV: &[u8] = include_bytes!("../shaders/rt/sr_denoise_bilateral.spv");

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes.chunks_exact(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect()
}

/// Dword counts of the ray and hit records.
pub const RAY_DWORDS: usize = 8;
pub const HIT_DWORDS: usize = 8;
pub const MISS_ID: u32 = u32::MAX;

pub const RAY_FLAG_OPAQUE: u32 = 0x01;
pub const RAY_FLAG_TERMINATE_ON_FIRST_HIT: u32 = 0x04;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ray {
    pub origin: [f32; 3],
    pub tmin: f32,
    pub direction: [f32; 3],
    pub tmax: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit {
    pub t: f32,
    pub u: f32,
    pub v: f32,
    pub instance_custom_index: u32,
    pub primitive: u32,
    pub geometry: u32,
    pub instance_id: u32,
    /// 0 miss; bit 0 = triangle hit, bit 1 = front face (Vulkan convention).
    pub kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TracePush {
    width: u32,
    count: u32,
    flags: u32,
    cull_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DenoiseParams {
    pub width: u32,
    pub height: u32,
    pub radius: i32,
    pub step: i32,
    pub sigma_depth: f32,
    pub normal_power: f32,
    pub sigma_color: f32,
    /// 1.0 keeps only the filtered frame; lower values blend history in.
    pub temporal_alpha: f32,
}

pub struct DenoiseInputs {
    pub color: BufRange,
    pub depth: BufRange,
    pub normal: BufRange,
    pub history: BufRange,
    pub out: BufRange,
}

/// Capabilities the tracer needs from the device the engine already owns.
///
/// Besides these extensions (with `accelerationStructure`, `rayQuery` and
/// `bufferDeviceAddress`), `sr_trace_rayquery.spv` uses `OpExecutionModeId LocalSizeId`, which
/// needs the Vulkan 1.3 `maintenance4` feature (VUID-RuntimeSpirv-LocalSizeId-06434). The
/// renderer device does not enable it yet: enable it there, or recompile the kernel for a
/// target without `LocalSizeId`, before `SrKernels` is created on that device.
pub fn required_device_extensions() -> [&'static std::ffi::CStr; 3] {
    [
        ash::khr::acceleration_structure::NAME,
        ash::khr::ray_query::NAME,
        ash::khr::deferred_host_operations::NAME,
    ]
}

pub struct SrKernels {
    device: Device,
    trace_set: vk::DescriptorSetLayout,
    trace_layout: vk::PipelineLayout,
    trace: [vk::Pipeline; 2],
    denoise_set: vk::DescriptorSetLayout,
    denoise_layout: vk::PipelineLayout,
    denoise: vk::Pipeline,
    pool: vk::DescriptorPool,
}

const MAX_SETS: u32 = 64;

impl SrKernels {
    /// # Safety
    /// `device` must have been created with the extensions of
    /// [`required_device_extensions`] and the accelerationStructure, rayQuery and
    /// bufferDeviceAddress features enabled.
    pub unsafe fn new(device: &Device) -> Result<Self> {
        unsafe {
            let storage = |binding| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            };
            let tlas = vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE);
            let trace_bindings = [tlas, storage(1), storage(2)];
            let trace_set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&trace_bindings),
                None,
            )?;
            let denoise_bindings = [storage(0), storage(1), storage(2), storage(3), storage(4)];
            let denoise_set = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&denoise_bindings),
                None,
            )?;
            let push = |size| {
                [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).size(size)]
            };
            let trace_sets = [trace_set];
            let trace_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&trace_sets)
                    .push_constant_ranges(&push(std::mem::size_of::<TracePush>() as u32)),
                None,
            )?;
            let denoise_sets = [denoise_set];
            let denoise_layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&denoise_sets)
                    .push_constant_ranges(&push(std::mem::size_of::<DenoiseParams>() as u32)),
                None,
            )?;
            let trace_module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&words(TRACE_SPV)),
                None,
            )?;
            let denoise_module = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(&words(DENOISE_SPV)),
                None,
            )?;
            let name = c"main";
            let mut trace = [vk::Pipeline::null(); 2];
            for (slot, local) in [[8u32, 4], [32, 1]].iter().enumerate() {
                let entries = [
                    vk::SpecializationMapEntry { constant_id: 0, offset: 0, size: 4 },
                    vk::SpecializationMapEntry { constant_id: 1, offset: 4, size: 4 },
                ];
                let data: Vec<u8> = local.iter().flat_map(|v| v.to_le_bytes()).collect();
                let spec = vk::SpecializationInfo::default().map_entries(&entries).data(&data);
                let stage = vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::COMPUTE)
                    .module(trace_module)
                    .name(name)
                    .specialization_info(&spec);
                let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(trace_layout);
                trace[slot] = device
                    .create_compute_pipelines(vk::PipelineCache::null(), &[info], None)
                    .map_err(|(_, e)| e)?[0];
            }
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(denoise_module)
                .name(name);
            let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(denoise_layout);
            let denoise = device
                .create_compute_pipelines(vk::PipelineCache::null(), &[info], None)
                .map_err(|(_, e)| e)?[0];
            device.destroy_shader_module(trace_module, None);
            device.destroy_shader_module(denoise_module, None);
            let sizes = [
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
                    .descriptor_count(MAX_SETS),
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::STORAGE_BUFFER)
                    .descriptor_count(MAX_SETS * 5),
            ];
            let pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(MAX_SETS).pool_sizes(&sizes),
                None,
            )?;
            Ok(Self {
                device: device.clone(),
                trace_set,
                trace_layout,
                trace,
                denoise_set,
                denoise_layout,
                denoise,
                pool,
            })
        }
    }

    /// Return every descriptor set. Call only after the GPU work that used them
    /// has retired (timeline value reached).
    ///
    /// # Safety
    /// No command buffer recorded through this object may still be pending.
    pub unsafe fn reset_sets(&self) -> Result<()> {
        unsafe {
            self.device.reset_descriptor_pool(self.pool, vk::DescriptorPoolResetFlags::empty())?;
        }
        Ok(())
    }

    /// Record one trace dispatch. `width` rays per grid row; ray `i` is row-major
    /// `y * width + x`. For `Line32` pass `rows == 1` unless `count` exceeds the
    /// group limit.
    ///
    /// # Safety
    /// `cb` must be recording; the buffers and TLAS stay alive until the GPU is
    /// done; `rays` must be visible to compute (barrier by the caller).
    pub unsafe fn record_trace(
        &self,
        cb: vk::CommandBuffer,
        scene: &RtSceneView,
        variant: TraceVariant,
        rays: BufRange,
        hits: BufRange,
        count: u32,
        width: u32,
        flags: u32,
    ) -> Result<()> {
        ensure!(width != 0 && count != 0, "empty trace dispatch");
        ensure!(rays.range >= u64::from(count) * 32 && hits.range >= u64::from(count) * 32, "ray/hit range too small");
        unsafe {
            let layouts = [self.trace_set];
            let set = self
                .device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts),
                )
                .context("SR trace descriptor pool exhausted")?[0];
            let structures = [scene.tlas];
            let mut accel = vk::WriteDescriptorSetAccelerationStructureKHR::default().acceleration_structures(&structures);
            let rays_info = [rays.info()];
            let hits_info = [hits.info()];
            let mut write_as = vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
                .push_next(&mut accel);
            write_as.descriptor_count = 1;
            let writes = [
                write_as,
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(1)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&rays_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(2)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&hits_info),
            ];
            self.device.update_descriptor_sets(&writes, &[]);
            let (slot, lx, ly) = match variant {
                TraceVariant::Grid8x4 => (0, 8, 4),
                TraceVariant::Line32 => (1, 32, 1),
            };
            let rows = count.div_ceil(width);
            let push = TracePush { width, count, flags, cull_mask: 0xff };
            self.device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, self.trace[slot]);
            self.device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, self.trace_layout, 0, &[set], &[]);
            self.device.cmd_push_constants(
                cb,
                self.trace_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                std::slice::from_raw_parts((&push as *const TracePush).cast::<u8>(), std::mem::size_of::<TracePush>()),
            );
            self.device.cmd_dispatch(cb, width.div_ceil(lx), rows.div_ceil(ly), 1);
        }
        Ok(())
    }

    /// # Safety
    /// As [`Self::record_trace`].
    pub unsafe fn record_denoise(
        &self,
        cb: vk::CommandBuffer,
        inputs: &DenoiseInputs,
        params: &DenoiseParams,
    ) -> Result<()> {
        let n = u64::from(params.width) * u64::from(params.height);
        ensure!(n != 0 && params.radius >= 0 && params.step >= 1, "invalid denoise parameters");
        ensure!(
            inputs.color.range >= n * 16
                && inputs.depth.range >= n * 4
                && inputs.normal.range >= n * 16
                && inputs.history.range >= n * 16
                && inputs.out.range >= n * 16,
            "denoise buffer range too small"
        );
        unsafe {
            let layouts = [self.denoise_set];
            let set = self
                .device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.pool).set_layouts(&layouts),
                )
                .context("SR denoise descriptor pool exhausted")?[0];
            let infos = [
                [inputs.color.info()],
                [inputs.depth.info()],
                [inputs.normal.info()],
                [inputs.history.info()],
                [inputs.out.info()],
            ];
            let writes: Vec<_> = infos
                .iter()
                .enumerate()
                .map(|(i, info)| {
                    vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(i as u32)
                        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        .buffer_info(info)
                })
                .collect();
            self.device.update_descriptor_sets(&writes, &[]);
            self.device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, self.denoise);
            self.device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, self.denoise_layout, 0, &[set], &[]);
            self.device.cmd_push_constants(
                cb,
                self.denoise_layout,
                vk::ShaderStageFlags::COMPUTE,
                0,
                std::slice::from_raw_parts((params as *const DenoiseParams).cast::<u8>(), std::mem::size_of::<DenoiseParams>()),
            );
            self.device.cmd_dispatch(cb, params.width.div_ceil(8), params.height.div_ceil(8), 1);
        }
        Ok(())
    }

    /// Destroy the pipelines. # Safety: no pending work may use them.
    pub unsafe fn destroy(&mut self) {
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            for p in self.trace {
                self.device.destroy_pipeline(p, None);
            }
            self.device.destroy_pipeline(self.denoise, None);
            self.device.destroy_pipeline_layout(self.trace_layout, None);
            self.device.destroy_pipeline_layout(self.denoise_layout, None);
            self.device.destroy_descriptor_set_layout(self.trace_set, None);
            self.device.destroy_descriptor_set_layout(self.denoise_set, None);
        }
    }
}

/// Destination access of [`record_compute_barrier`]: only the reads the destination stages
/// support (VUID-vkCmdPipelineBarrier-dstAccessMask-02816). A stage mask naming neither the
/// compute nor the transfer stage (`ALL_COMMANDS`) keeps both.
pub fn compute_barrier_access(next: vk::PipelineStageFlags) -> vk::AccessFlags {
    let mut access = vk::AccessFlags::empty();
    if next.contains(vk::PipelineStageFlags::COMPUTE_SHADER) {
        access |= vk::AccessFlags::SHADER_READ;
    }
    if next.contains(vk::PipelineStageFlags::TRANSFER) {
        access |= vk::AccessFlags::TRANSFER_READ;
    }
    if access.is_empty() {
        access = vk::AccessFlags::SHADER_READ | vk::AccessFlags::TRANSFER_READ;
    }
    access
}

/// Compute-to-compute / compute-to-transfer barrier for SR stage hand-off.
///
/// # Safety
/// `cb` must be recording.
pub unsafe fn record_compute_barrier(device: &Device, cb: vk::CommandBuffer, next: vk::PipelineStageFlags) {
    unsafe {
        let b = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(compute_barrier_access(next))];
        device.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::COMPUTE_SHADER, next, vk::DependencyFlags::empty(), &b, &[], &[]);
    }
}

/// Publish a tightly packed RGBA32F result into the engine's native target
/// image (R32G32B32A32_SFLOAT only; other target formats go through the shared
/// format table in `vk_formats.rs` and a format-specific kernel).
///
/// # Safety
/// `cb` must be recording; `image` must be in `old_layout`.
pub unsafe fn record_publish_rgba32f(
    device: &Device,
    cb: vk::CommandBuffer,
    src: BufRange,
    image: vk::Image,
    extent: [u32; 2],
    old_layout: vk::ImageLayout,
    final_layout: vk::ImageLayout,
) -> Result<()> {
    ensure!(src.range >= u64::from(extent[0]) * u64::from(extent[1]) * 16, "publish source too small");
    unsafe {
        let sub = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        let to_dst = [vk::ImageMemoryBarrier::default()
            .old_layout(old_layout)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .image(image)
            .subresource_range(sub)];
        device.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &to_dst,
        );
        let region = [vk::BufferImageCopy::default()
            .buffer_offset(src.offset)
            .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
            .image_extent(vk::Extent3D { width: extent[0], height: extent[1], depth: 1 })];
        device.cmd_copy_buffer_to_image(cb, src.buffer, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &region);
        let to_final = [vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(final_layout)
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
            .image(image)
            .subresource_range(sub)];
        device.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &to_final,
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- registry

/// Native SR outputs keyed by (title image, engine object cell, kind). The
/// guest cell stays null/console-prepared; readers of the native target must
/// resolve through this registry.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum OutputKind {
    Hits,
    ShadowHits,
    Denoised,
    History,
}

#[derive(Clone, Copy, Debug)]
pub struct Published {
    pub range: BufRange,
    pub scene_generation: u64,
    /// Timeline value after which the storage may be reused.
    pub retire_after: u64,
}

static OUTPUTS: LazyLock<Mutex<HashMap<(usize, usize, OutputKind), Published>>> = LazyLock::new(Default::default);

pub fn publish(image: usize, object: usize, kind: OutputKind, value: Published) -> Result<()> {
    ensure!(object != 0, "SR output needs an engine object");
    OUTPUTS.lock().map_err(|_| anyhow::anyhow!("SR output registry poisoned"))?.insert((image, object, kind), value);
    Ok(())
}

pub fn lookup(image: usize, object: usize, kind: OutputKind) -> Option<Published> {
    OUTPUTS.lock().ok()?.get(&(image, object, kind)).copied()
}

/// Drop every output whose GPU work has completed (`completed >= retire_after`).
pub fn retire(completed: u64) -> usize {
    let Ok(mut map) = OUTPUTS.lock() else { return 0 };
    let before = map.len();
    map.retain(|_, v| v.retire_after > completed);
    before - map.len()
}

/// Admission gate for the SR frame cut (`06334519` and the six trace
/// recorders): `true` only when a scene view exists, so the engine never takes a
/// console BVH path. Stock replay remains the owner's decision when `false`.
pub fn admit_frame(scene: &dyn RtScene) -> bool {
    scene.view().is_some()
}

static SCENE: Mutex<Option<std::sync::Arc<dyn RtScene>>> = Mutex::new(None);

/// The RT scene owner registers itself once its TLAS builder exists.
pub fn set_scene(scene: Option<std::sync::Arc<dyn RtScene>>) {
    if let Ok(mut slot) = SCENE.lock() {
        *slot = scene;
    }
}

/// Checked ABI for the SR frame cut (`row180_sr_denoise_upscale_frame_gate`
/// at `06334519` and the six tracing recorders listed in `ENGINE_RECORDERS`):
/// 1 = a native TLAS view is available, so the caller may lower the pass
/// natively and must not enter a console BVH path; 0 = not ready, the caller
/// keeps its existing stop/stock decision. Never fabricates a scene.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_rt_trace_admit(image: usize) -> u32 {
    if image == 0 {
        return 0;
    }
    let Ok(slot) = SCENE.lock() else { return 0 };
    u32::from(slot.as_ref().is_some_and(|scene| admit_frame(scene.as_ref())))
}

#[allow(dead_code)]
fn unsupported(what: &str) -> Result<()> {
    bail!("SR native tracer: {what} is not lowered")
}

// ---------------------------------------------------------------- reference

/// CPU references used by the fixtures. They define the observable contract.
pub mod reference {
    use super::{Hit, MISS_ID, Ray};

    pub struct Instance {
        /// Row-major 3x4 object-to-world.
        pub transform: [[f32; 4]; 3],
        pub custom_index: u32,
        /// Indices into the triangle sets.
        pub blas: usize,
    }

    pub struct Blas {
        pub triangles: Vec<[[f32; 3]; 3]>,
    }

    fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    }
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn invert_affine(m: &[[f32; 4]; 3]) -> [[f32; 4]; 3] {
        let a = [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]];
        let c0 = cross(a[1], a[2]);
        let c1 = cross(a[2], a[0]);
        let c2 = cross(a[0], a[1]);
        let det = dot(a[0], c0);
        let inv = [[c0[0] / det, c1[0] / det, c2[0] / det], [c0[1] / det, c1[1] / det, c2[1] / det], [c0[2] / det, c1[2] / det, c2[2] / det]];
        let t = [m[0][3], m[1][3], m[2][3]];
        let mut r = [[0.0; 4]; 3];
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = inv[i][j];
            }
            r[i][3] = -(inv[i][0] * t[0] + inv[i][1] * t[1] + inv[i][2] * t[2]);
        }
        r
    }

    fn xform_point(m: &[[f32; 4]; 3], p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
    }
    fn xform_dir(m: &[[f32; 4]; 3], p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2])
    }

    /// Closest hit of one ray; double-sided; t is parametrised by the world
    /// ray (object-space direction is not normalised, so t is preserved).
    pub fn trace(blas: &[Blas], inst: &[Instance], ray: &Ray, first_hit_only: bool) -> Hit {
        let mut best = Hit { t: ray.tmax, u: 0.0, v: 0.0, instance_custom_index: MISS_ID, primitive: MISS_ID, geometry: MISS_ID, instance_id: MISS_ID, kind: 0 };
        for (instance_index, i) in inst.iter().enumerate() {
            let inv = invert_affine(&i.transform);
            let o = xform_point(&inv, ray.origin);
            let d = xform_dir(&inv, ray.direction);
            for (prim, tri) in blas[i.blas].triangles.iter().enumerate() {
                let e1 = sub(tri[1], tri[0]);
                let e2 = sub(tri[2], tri[0]);
                let p = cross(d, e2);
                let det = dot(e1, p);
                if det == 0.0 {
                    continue;
                }
                let inv_det = 1.0 / det;
                let s = sub(o, tri[0]);
                let u = dot(s, p) * inv_det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = cross(s, e1);
                let v = dot(d, q) * inv_det;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let t = dot(e2, q) * inv_det;
                if t >= ray.tmin && t <= best.t && (best.kind == 0 || t < best.t) {
                    best = Hit {
                        t,
                        u,
                        v,
                        instance_custom_index: i.custom_index,
                        primitive: prim as u32,
                        geometry: 0,
                        instance_id: instance_index as u32,
                        kind: 1,
                    };
                    if first_hit_only {
                        return best;
                    }
                }
            }
        }
        best
    }


    /// RDNA2 triangle-node result (`image_bvh_intersect_ray`, triangle return
    /// mode), the oracle for the hit mapping of the ray-query lowering.
    ///
    /// Semantics (RDNA2 ISA + public structure descriptions; the hardware's
    /// rounding and scale are NOT known): the instruction returns the numerator
    /// and denominator of the hit distance and the numerators of barycentrics I
    /// and J over that same denominator. I and J weigh the input triangle's
    /// SECOND and THIRD vertices, which is exactly Vulkan's
    /// `rayQueryGetIntersectionBarycentricsEXT` (b1, b2). A miss returns
    /// `[+inf, 1, 0, 0]`; the ray extent is not tested for triangles (the
    /// traversal program compares `t`, which the ray query does with
    /// tmin/tmax). The arithmetic is division free and uses separate rounded
    /// operations in a fixed order so that the GPU oracle kernel
    /// (`sr_node_test_oracle.comp`, `precise`) matches bit for bit.
    pub mod rdna2 {
        pub const MISS: [f32; 4] = [f32::INFINITY, 1.0, 0.0, 0.0];

        pub fn triangle(v: [[f32; 3]; 3], o: [f32; 3], d: [f32; 3]) -> [f32; 4] {
            let mut kz = 0usize;
            if d[1].abs() > d[0].abs() {
                kz = 1;
            }
            if d[2].abs() > d[kz].abs() {
                kz = 2;
            }
            let mut kx = if kz + 1 == 3 { 0 } else { kz + 1 };
            let mut ky = if kx + 1 == 3 { 0 } else { kx + 1 };
            if d[kz] < 0.0 {
                std::mem::swap(&mut kx, &mut ky);
            }
            let (dz, sx, sy) = (d[kz], d[kx], d[ky]);
            let t = |p: [f32; 3]| -> [f32; 3] { [p[0] - o[0], p[1] - o[1], p[2] - o[2]] };
            let (a, b, c) = (t(v[0]), t(v[1]), t(v[2]));
            let shear = |p: [f32; 3]| -> (f32, f32) {
                let x1 = p[kx] * dz;
                let x2 = sx * p[kz];
                let y1 = p[ky] * dz;
                let y2 = sy * p[kz];
                (x1 - x2, y1 - y2)
            };
            let ((axp, ayp), (bxp, byp), (cxp, cyp)) = (shear(a), shear(b), shear(c));
            let (u1, u2) = (cxp * byp, cyp * bxp);
            let uu = u1 - u2;
            let (v1, v2) = (axp * cyp, ayp * cxp);
            let vv = v1 - v2;
            let (w1, w2) = (bxp * ayp, byp * axp);
            let ww = w1 - w2;
            let any_neg = uu < 0.0 || vv < 0.0 || ww < 0.0;
            let any_pos = uu > 0.0 || vv > 0.0 || ww > 0.0;
            let uv = uu + vv;
            let det = uv + ww;
            if (any_neg && any_pos) || det == 0.0 {
                return MISS;
            }
            let (t1, t2, t3) = (uu * a[kz], vv * b[kz], ww * c[kz]);
            let t12 = t1 + t2;
            let tnum = t12 + t3;
            // |dz| keeps the denominator's sign equal to the winding sign (the
            // swap of kx/ky above preserves winding); the sign of dz moves into
            // the distance numerator by exact negation.
            let adz = dz.abs();
            let tnum = if dz < 0.0 { -tnum } else { tnum };
            [tnum, det * adz, vv * adz, ww * adz]
        }

        /// (t, I, J) of a hit result, `None` for a miss.
        pub fn map(r: [f32; 4]) -> Option<(f32, f32, f32)> {
            (r[0].is_finite() && r[1] != 0.0).then(|| (r[0] / r[1], r[2] / r[1], r[3] / r[1]))
        }
    }

    /// Object-space ray of an instance (the traversal program transforms the
    /// ray into the bottom level before the node test).
    pub fn object_ray(inst: &Instance, ray: &Ray) -> ([f32; 3], [f32; 3]) {
        let inv = invert_affine(&inst.transform);
        (xform_point(&inv, ray.origin), xform_dir(&inv, ray.direction))
    }

    pub struct DenoiseCase<'a> {
        pub color: &'a [[f32; 4]],
        pub depth: &'a [f32],
        pub normal: &'a [[f32; 4]],
        pub history: &'a [[f32; 4]],
        pub width: usize,
        pub height: usize,
        pub radius: i32,
        pub step: i32,
        pub sigma_depth: f32,
        pub normal_power: f32,
        pub sigma_color: f32,
        pub temporal_alpha: f32,
    }

    pub fn denoise(c: &DenoiseCase<'_>) -> Vec<[f32; 4]> {
        let mut out = vec![[0.0; 4]; c.width * c.height];
        for y in 0..c.height as i32 {
            for x in 0..c.width as i32 {
                let ip = y as usize * c.width + x as usize;
                let c0 = c.color[ip];
                let z0 = c.depth[ip];
                let n0 = c.normal[ip];
                let mut acc = [0.0f32; 4];
                let mut wsum = 0.0f32;
                for dy in -c.radius..=c.radius {
                    for dx in -c.radius..=c.radius {
                        let (qx, qy) = (x + dx * c.step, y + dy * c.step);
                        if qx < 0 || qy < 0 || qx >= c.width as i32 || qy >= c.height as i32 {
                            continue;
                        }
                        let iq = qy as usize * c.width + qx as usize;
                        let dz = (c.depth[iq] - z0) / c.sigma_depth;
                        let dc = [c.color[iq][0] - c0[0], c.color[iq][1] - c0[1], c.color[iq][2] - c0[2]];
                        let nq = c.normal[iq];
                        let nd = (n0[0] * nq[0] + n0[1] * nq[1] + n0[2] * nq[2]).max(0.0);
                        let w = (-0.5 * (dx * dx + dy * dy) as f32).exp()
                            * (-dz * dz).exp()
                            * nd.powf(c.normal_power)
                            * (-(dc[0] * dc[0] + dc[1] * dc[1] + dc[2] * dc[2]) / (c.sigma_color * c.sigma_color)).exp();
                        for k in 0..4 {
                            acc[k] += w * c.color[iq][k];
                        }
                        wsum += w;
                    }
                }
                for k in 0..4 {
                    let f = acc[k] / wsum;
                    out[ip][k] = c.history[ip][k] * (1.0 - c.temporal_alpha) + f * c.temporal_alpha;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_barrier_reads_match_the_destination_stage() {
        use vk::{AccessFlags as A, PipelineStageFlags as S};
        assert_eq!(compute_barrier_access(S::COMPUTE_SHADER), A::SHADER_READ);
        assert_eq!(compute_barrier_access(S::TRANSFER), A::TRANSFER_READ);
        assert_eq!(compute_barrier_access(S::COMPUTE_SHADER | S::TRANSFER), A::SHADER_READ | A::TRANSFER_READ);
        assert_eq!(compute_barrier_access(S::ALL_COMMANDS), A::SHADER_READ | A::TRANSFER_READ);
    }

    #[test]
    fn table_shape() {
        assert_eq!(passes_of(SrEffect::Tracing).count(), SR_TRACING_PASSES);
        assert_eq!(passes_of(SrEffect::Denoising).count(), SR_DENOISING_COMPUTE_PASSES);
        let t: Vec<_> = tracers().map(|p| p.pass).collect();
        assert_eq!(t, [18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 30, 31]);
        assert!(tracers().all(|p| trace_variant(p).is_some()));
        assert_eq!(tracers().filter(|p| is_shadow(p)).count(), 2);
        // Wave32 (0x8001) and Wave64 (0x0001) variants both exist.
        assert!(tracers().any(|p| p.modifier == 0x8001) && tracers().any(|p| p.modifier == 1));
        assert!(passes_of(SrEffect::Denoising).all(|p| p.class == SrClass::Denoise && p.bvh == [0, 0]));
        assert_eq!(BUILDER_STAGES.len(), 4);
    }

    #[test]
    fn resolve_hit_applies_remap() {
        let instances = [[100, 7, 0, 0], [200, 8, 1, 0]];
        // ordinal 0: segment base 2; ordinal 1: segment base 3; segment rows follow.
        let geometries = [[7, 5, 9, 2], [8, 5, 9, 3], [u32::MAX, 5, 1, 0], [4, 6, 0, 0], [30, 31, 32, 33], [40, 41, 42, 43], [50, 51, 52, 53]];
        let hit = |inst, prim| Hit { kind: 1, instance_id: inst, geometry: 0, primitive: prim, ..Hit::default() };
        let a = resolve_hit(&instances, &geometries, &hit(0, 3)).unwrap();
        assert_eq!((a.custom_id, a.material, a.source_primitive, a.opaque), (100, 7, 3, true));
        let b = resolve_hit(&instances, &geometries, &hit(1, 5)).unwrap();
        assert_eq!((b.custom_id, b.source_geometry, b.source_primitive, b.opaque), (200, 52, 53, false));
        assert!(resolve_hit(&instances, &geometries, &hit(2, 0)).is_none());
        assert!(resolve_hit(&instances, &geometries, &Hit::default()).is_none());
    }

    #[test]
    fn spirv_words() {
        for blob in [TRACE_SPV, DENOISE_SPV] {
            let w = words(blob);
            assert_eq!(w[0], 0x0723_0203);
        }
    }
}
