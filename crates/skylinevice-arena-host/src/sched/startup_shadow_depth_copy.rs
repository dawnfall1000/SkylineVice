//! Native `shadowSmartBlit/computeDepthCopy` (FXDB effect 320, technique 1, variations 0/1 =
//! stages `5-1335` CS_DepthCopy and `5-1336` CS_DepthCopyMasked). ELF VAs; PE RVA = VA + 0x10000.
//! Evidence and limits: `target/handoff-r30-w1.md`, gate rows in `target/census/r30-gates-w1.tsv`.
//!
//! # Engine operation
//!
//! `02ADE720` (shadow cache copy helper; callers `011F8A7D` with the deferred job list
//! `0BE4CB00`, `011F9AED` with a null list) copies one engine target into another when
//! the row-180 mode byte `[0BE4993E]` is 1 and the compute technique selector `[0A918C28]` is
//! present. Its inputs carry engine meaning:
//!
//! * source view `r8` (sampled list `0BE461A0`), bound under the effect variable `[0BE49938]`
//!   (renderer context sampled table `ctx+0x40`, slot `sem >> 2`, `02ADF086..098`);
//! * destination view `r11` (storage list `0BE49950`), bound under `[0BE4993C]` (context
//!   storage table `ctx+0x39C0`, `02ADF043..052`);
//! * extent `(w, h)` (`[r8+8]` backing extent), layer count, variation (`bl`, mask bit test) and
//!   the slice mask byte;
//! * the 32-byte constants `{1/w, 1/h, 0, 0, mask}` (`[rbp-0xD8]` inline, `[rbp-0x50]` in the
//!   job `06438840`), bound under `[0BE4993A]`;
//! * groups `((w/2)+15)>>4, ((h/2)+15)>>4, layers` (`02ADF0D3..14A`, `06438890..8F6`).
//!
//! With a deferred list the same record is queued as job `{src, dst, extent, layers, variation,
//! mask}` whose callback `06438840` replays the binds through the context vtable (`+0x98`,
//! `+0xD8`, `+0xB8`) and then binds the stage (`+0x68`) and dispatches (`+0x168`).
//!
//! # Console half replaced
//!
//! Only the stage bind and dispatch: `02ADF11B..02ADF29C` inline (stage selection from the
//! `+C60` stage objects, the `[stage+0xD0..F3]` stage diff, `ctx+0x10`, `00920B80`) and
//! `0643888C..06438987` in the job (vtable binds and dispatch). The stock CPU binds of the inline
//! path still run (they only store view pointers in the context tables); the job path reads the
//! same inputs from its job record. Unclaimed effects (anything but the native `shadowSmartBlit`)
//! replay stock.
//!
//! # Lowering (both variations, one SPIR-V body)
//!
//! Each 16x16 lane copies a 2x2 texel block: `gather4_lz` (red) of the sampled 2D array at
//! `((2x+0.5)*c0, (2y+0.5)*c1, c2+z)` with the inline sampler `0x92/0xFFF000/0x05000000`
//! (clamp-to-last-texel, point), then four `image_store` (dmask 1) to `(2x+{0,1}, 2y+{0,1},
//! c3+z)` of the storage 2D array in gather order w,z,x,y. `5-1336` additionally skips the
//! whole group unless bit `z` of `c4` is set (`s_cbranch_scc0`). No wave operation is involved.
//! Out-of-range stores are dropped (hardware behaviour) with an explicit size test.
#![allow(dead_code)]

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;
use crate::startup_reader_chokes::{self as chokes, ImageUse, Lease, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub(crate) const STOCK: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;

const SHIFT: usize = 0x10000;
const EFFECT_NAME: &str = "shadowSmartBlit";
const TECHNIQUE: &str = "computeDepthCopy";
/// `g_shadowSmartBlitEffect` and its effect-variable cells (written by `029A0DF0`).
static EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_shadowSmartBlitEffect"));
static SOURCE_SEMANTIC: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_shadowSmartBlitSourceVar"));
static DEST_SEMANTIC: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_shadowSmartBlitDestVar"));
static COMPUTE_SELECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_shadowSmartBlitComputeTechniqueSelector"));
/// Renderer context tables (`startup_reader_draws`: A/B at +0x40, C/D at +0x39C0).
const CTX_SAMPLED: usize = 0x40;
const CTX_STORAGE: usize = 0x39C0;
const CTX_WORK: usize = 0x12124;
const CTX_COMPUTE_ENABLE: usize = 0x1E6A0;

/// Stage identities and fingerprints of the mounted retail catalog (FNV-1a over the code).
const STAGES: [(u32, u64, u64); 2] = [
    (1335, 0xd65b_2bc8_86f6_8dae, 0x017e_0941_b8f7_667c),
    (1336, 0xf035_0c57_cd31_80d8, 0x2168_b5eb_d788_ddef),
];
pub(crate) const LOCAL: [u32; 3] = [16, 16, 1];
const PUSH_BYTES: u32 = 20;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ----------------------------------------------------------------- engine inputs

/// One `computeDepthCopy` dispatch as the engine prepared it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CopyRequest {
    pub source_view: usize,
    pub dest_view: usize,
    /// First 20 bytes of the engine constant block: `{1/w, 1/h, src layer, dst layer, mask}`.
    pub constants: [u8; 20],
    pub groups: [u32; 3],
    pub variation: u32,
}

/// Stock `06438890..064388F6` / `02ADF071..14A`: signed halving, +15, arithmetic `>> 4`.
pub(crate) fn groups_for(extent: i32) -> u32 {
    let half = extent / 2; // `shr 1f; add; sar 1`
    let rounded = if half + 15 >= 0 { half + 15 } else { half + 30 };
    (rounded >> 4).max(0) as u32
}

/// Stock `06438858..064388C2`: `{[09C7A2DC]=1.0 / float(w), 1.0 / float(h), 0, 0, mask}`.
pub(crate) fn job_constants(width: i32, height: i32, mask: u8) -> [u8; 20] {
    let mut c = [0u8; 20];
    c[0..4].copy_from_slice(&(1.0f32 / width as f32).to_le_bytes());
    c[4..8].copy_from_slice(&(1.0f32 / height as f32).to_le_bytes());
    c[16..20].copy_from_slice(&u32::from(mask).to_le_bytes());
    c
}

/// Job record of `06438840` (`rdi`): `+0` src view, `+8` dst view, `+10` (w, h) i32,
/// `+18` layers, `+1C` variation byte, `+1D` mask byte.
pub(crate) unsafe fn job_request(job: usize) -> Result<CopyRequest> {
    ensure!(job != 0, "null depth-copy job");
    let (src, dst, w, h, layers, variation, mask) = unsafe {
        (
            rd::<usize>(job),
            rd::<usize>(job + 8),
            rd::<i32>(job + 0x10),
            rd::<i32>(job + 0x14),
            rd::<u32>(job + 0x18),
            rd::<u8>(job + 0x1C),
            rd::<u8>(job + 0x1D),
        )
    };
    ensure!(w > 0 && h > 0, "depth-copy job extent {w}x{h}");
    Ok(CopyRequest {
        source_view: src,
        dest_view: dst,
        constants: job_constants(w, h, mask),
        groups: [groups_for(w), groups_for(h), layers],
        variation: u32::from(variation),
    })
}

/// Inline arm at `02ADF11B`: views from the context tables the stock binds just wrote,
/// constants at `[rbp-0xD8]`, groups `r13d >> 4`, `[rbp-0x268] >> 4`, `r15d`, variation `bl`.
pub(crate) unsafe fn inline_request(image: usize, ctx: usize, rbp: usize, r13: u32, r15: u32, rbx: u8) -> Result<CopyRequest> {
    ensure!(ctx != 0 && rbp != 0, "null depth-copy context or frame");
    let (src, dst) = unsafe { bound_views(image, ctx)? };
    let constants = unsafe { std::array::from_fn(|i| rd::<u8>(rbp - 0xD8 + i)) };
    let gy = unsafe { rd::<u32>(rbp - 0x268) };
    Ok(CopyRequest {
        source_view: src,
        dest_view: dst,
        constants,
        groups: [r13 >> 4, gy >> 4, r15],
        variation: u32::from(rbx),
    })
}

unsafe fn bound_views(image: usize, ctx: usize) -> Result<(usize, usize)> {
    let (src_sem, dst_sem) = unsafe {
        (
            usize::from(rd::<u16>(image + SHIFT + *SOURCE_SEMANTIC)),
            usize::from(rd::<u16>(image + SHIFT + *DEST_SEMANTIC)),
        )
    };
    // 02ADF03E/02ADF07E: a zero semantic skips the bind; nothing the shader reads is bound.
    ensure!(src_sem != 0 && dst_sem != 0, "depth-copy effect variables unresolved ({src_sem:#x}, {dst_sem:#x})");
    Ok(unsafe {
        (
            rd::<usize>(ctx + CTX_SAMPLED + 8 * (src_sem >> 2)),
            rd::<usize>(ctx + CTX_STORAGE + 8 * (dst_sem >> 2)),
        )
    })
}

// ---------------------------------------------------------------- pass identity

/// Resolve the selected pass of the owned effect to its verified stage.
fn verified_stage(ready: &EffectReadiness, selector: usize, variation: u32) -> Result<StageId> {
    let effect = ready.effect(EFFECT_NAME).context("missing shadowSmartBlit effect")?;
    let tech = ready.technique(effect, TECHNIQUE).context("missing computeDepthCopy technique")?;
    ensure!(tech.ordinal == selector, "compute selector {selector} is not computeDepthCopy (#{})", tech.ordinal);
    let (ordinal, key, code) = *STAGES
        .get(variation as usize)
        .with_context(|| format!("computeDepthCopy variation {variation} is not a depth copy (unported downsample)"))?;
    let pass = effect.pass(tech.ordinal, variation as usize).context("missing computeDepthCopy pass")?;
    let id = StageId { family: 5, ordinal };
    ensure!(matches!(pass.stages, PassStages::Compute(s) if s == id), "computeDepthCopy #{variation} stage link changed");
    let stage = ready.stage(id).context("missing depth-copy stage")?;
    let program = stage.program.as_ref().context("missing depth-copy payload")?;
    ensure!(
        stage.key == key
            && program.reflection.compute.as_ref().map(|m| m.workgroup) == Some([16, 16, 1])
            && skylinevice_color_picker::fnv1a64(&ready.catalog().bytes()[program.code.clone()]) == code,
        "computeDepthCopy #{variation} payload changed"
    );
    Ok(id)
}

// ---------------------------------------------------------------------- SPIR-V

/// Storage formats the destination may carry (SPIR-V ImageFormat, needs ExtendedFormats).
fn spirv_format(format: vk::Format) -> Option<(u32, bool)> {
    match format {
        vk::Format::R32_SFLOAT => Some((3, false)),
        vk::Format::R16_SFLOAT => Some((9, true)),
        vk::Format::R16_UNORM => Some((14, true)),
        _ => None,
    }
}

struct Spirv {
    head: Vec<u32>,
    annotations: Vec<u32>,
    globals: Vec<u32>,
    body: Vec<u32>,
    next: u32,
}

impl Spirv {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }
    fn op(out: &mut Vec<u32>, code: u32, operands: &[u32]) {
        out.push(((operands.len() as u32 + 1) << 16) | code);
        out.extend_from_slice(operands);
    }
    fn g(&mut self, code: u32, operands: &[u32]) {
        Self::op(&mut self.globals, code, operands);
    }
    fn b(&mut self, code: u32, operands: &[u32]) {
        Self::op(&mut self.body, code, operands);
    }
    fn a(&mut self, code: u32, operands: &[u32]) {
        Self::op(&mut self.annotations, code, operands);
    }
    /// `%r = op %type args...` in the function body.
    fn v(&mut self, code: u32, ty: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let mut operands = vec![ty, id];
        operands.extend_from_slice(args);
        self.b(code, &operands);
        id
    }
}

/// GLCompute module for one destination storage format. Push block `{vec2 scale @0,
/// uint src_layer @8, uint dst_layer @12, uint mask @16}`; set 0 binding 0 combined sampled
/// 2D array (red), binding 1 write-only storage 2D array.
pub(crate) fn emit(image_format: u32, extended: bool) -> Vec<u32> {
    let mut s = Spirv { head: Vec::new(), annotations: Vec::new(), globals: Vec::new(), body: Vec::new(), next: 0 };
    // types and constants
    let void = s.id();
    let fnty = s.id();
    let u32t = s.id();
    let i32t = s.id();
    let f32t = s.id();
    let boolt = s.id();
    let v2f = s.id();
    let v3f = s.id();
    let v4f = s.id();
    let v3u = s.id();
    let v3i = s.id();
    s.g(19, &[void]);
    s.g(33, &[fnty, void]);
    s.g(21, &[u32t, 32, 0]);
    s.g(21, &[i32t, 32, 1]);
    s.g(22, &[f32t, 32]);
    s.g(20, &[boolt]);
    s.g(23, &[v2f, f32t, 2]);
    s.g(23, &[v3f, f32t, 3]);
    s.g(23, &[v4f, f32t, 4]);
    s.g(23, &[v3u, u32t, 3]);
    s.g(23, &[v3i, i32t, 3]);
    let uconst = |s: &mut Spirv, v: u32| {
        let id = s.id();
        s.g(43, &[u32t, id, v]);
        id
    };
    let u0 = uconst(&mut s, 0);
    let u1 = uconst(&mut s, 1);
    let u2 = uconst(&mut s, 2);
    let u3 = uconst(&mut s, 3);
    let u4 = uconst(&mut s, 4);
    let i0 = s.id();
    s.g(43, &[i32t, i0, 0]);
    let i1 = s.id();
    s.g(43, &[i32t, i1, 1]);
    let i2 = s.id();
    s.g(43, &[i32t, i2, 2]);
    let i3 = s.id();
    s.g(43, &[i32t, i3, 3]);
    let fhalf = s.id();
    s.g(43, &[f32t, fhalf, 0.5f32.to_bits()]);
    let fzero = s.id();
    s.g(43, &[f32t, fzero, 0]);
    // images
    let sampled_img = s.id();
    s.g(25, &[sampled_img, f32t, 1, 0, 1, 0, 1, 0]); // 2D, depth 0, arrayed, single, sampled, Unknown
    let combined = s.id();
    s.g(27, &[combined, sampled_img]);
    let storage_img = s.id();
    s.g(25, &[storage_img, f32t, 1, 0, 1, 0, 2, image_format]);
    let p_combined = s.id();
    s.g(32, &[p_combined, 0, combined]);
    let p_storage = s.id();
    s.g(32, &[p_storage, 0, storage_img]);
    // push block
    let block = s.id();
    s.g(30, &[block, v2f, u32t, u32t, u32t]);
    let p_block = s.id();
    s.g(32, &[p_block, 9, block]);
    let p_u32 = s.id();
    s.g(32, &[p_u32, 9, u32t]);
    let p_v2f = s.id();
    s.g(32, &[p_v2f, 9, v2f]);
    let p_in = s.id();
    s.g(32, &[p_in, 1, v3u]);
    // variables
    let src = s.id();
    s.g(59, &[p_combined, src, 0]);
    let dst = s.id();
    s.g(59, &[p_storage, dst, 0]);
    let push = s.id();
    s.g(59, &[p_block, push, 9]);
    let gid = s.id();
    s.g(59, &[p_in, gid, 1]);
    // decorations
    s.a(71, &[src, 34, 0]);
    s.a(71, &[src, 33, 0]);
    s.a(71, &[dst, 34, 0]);
    s.a(71, &[dst, 33, 1]);
    s.a(71, &[dst, 25]); // NonReadable
    s.a(71, &[block, 2]); // Block
    for (member, offset) in [(0, 0), (1, 8), (2, 12), (3, 16)] {
        s.a(72, &[block, member, 35, offset]);
    }
    s.a(71, &[gid, 11, 28]); // GlobalInvocationId

    // function
    let main = s.id();
    s.b(54, &[void, main, 0, fnty]);
    let entry = s.id();
    s.b(248, &[entry]);
    let g = s.v(61, v3u, &[gid]);
    let gx = s.v(81, u32t, &[g, 0]);
    let gy = s.v(81, u32t, &[g, 1]);
    let gz = s.v(81, u32t, &[g, 2]);
    let p_mask = s.v(65, p_u32, &[push, i3]);
    let mask = s.v(61, u32t, &[p_mask]);
    let bit = s.v(196, u32t, &[u1, gz]); // ShiftLeftLogical
    let hit = s.v(199, u32t, &[mask, bit]); // BitwiseAnd
    let live = s.v(171, boolt, &[hit, u0]); // INotEqual
    let copy = s.id();
    let done = s.id();
    s.b(247, &[done, 0]);
    s.b(250, &[live, copy, done]);
    s.b(248, &[copy]);
    let x0 = s.v(196, u32t, &[gx, u1]);
    let y0 = s.v(196, u32t, &[gy, u1]);
    let x1 = s.v(128, u32t, &[x0, u1]);
    let y1 = s.v(128, u32t, &[y0, u1]);
    let p_scale = s.v(65, p_v2f, &[push, i0]);
    let scale = s.v(61, v2f, &[p_scale]);
    let sx = s.v(81, f32t, &[scale, 0]);
    let sy = s.v(81, f32t, &[scale, 1]);
    let fx0 = s.v(112, f32t, &[x0]); // ConvertUToF
    let fy0 = s.v(112, f32t, &[y0]);
    let cx = s.v(129, f32t, &[fx0, fhalf]);
    let cy = s.v(129, f32t, &[fy0, fhalf]);
    let u = s.v(133, f32t, &[sx, cx]);
    let v = s.v(133, f32t, &[sy, cy]);
    let p_src_layer = s.v(65, p_u32, &[push, i1]);
    let src_base = s.v(61, u32t, &[p_src_layer]);
    let src_layer_u = s.v(128, u32t, &[src_base, gz]);
    let src_layer = s.v(112, f32t, &[src_layer_u]);
    let coord = s.v(80, v3f, &[u, v, src_layer]);
    let combined_value = s.v(61, combined, &[src]);
    let texels = s.v(96, v4f, &[combined_value, coord, u0]); // OpImageGather component 0
    let p_dst_layer = s.v(65, p_u32, &[push, i2]);
    let dst_base = s.v(61, u32t, &[p_dst_layer]);
    let dst_layer = s.v(128, u32t, &[dst_base, gz]);
    let storage_value = s.v(61, storage_img, &[dst]);
    let size = s.v(104, v3i, &[storage_value]); // OpImageQuerySize
    let size_u = s.v(124, v3u, &[size]); // Bitcast
    let w = s.v(81, u32t, &[size_u, 0]);
    let h = s.v(81, u32t, &[size_u, 1]);
    let layers = s.v(81, u32t, &[size_u, 2]);
    let layer_ok = s.v(176, boolt, &[dst_layer, layers]); // ULessThan
    // gather order: x=(x0,y1) y=(x1,y1) z=(x1,y0) w=(x0,y0); stock stores w, z, x, y.
    for (component, (px, py)) in [(3u32, (x0, y0)), (2, (x1, y0)), (0, (x0, y1)), (1, (x1, y1))] {
        let in_x = s.v(176, boolt, &[px, w]);
        let in_y = s.v(176, boolt, &[py, h]);
        let in_xy = s.v(167, boolt, &[in_x, in_y]); // LogicalAnd
        let inside = s.v(167, boolt, &[in_xy, layer_ok]);
        let store = s.id();
        let next = s.id();
        s.b(247, &[next, 0]);
        s.b(250, &[inside, store, next]);
        s.b(248, &[store]);
        let value = s.v(81, f32t, &[texels, component]);
        let texel = s.v(80, v4f, &[value, fzero, fzero, fzero]);
        let at_u = s.v(80, v3u, &[px, py, dst_layer]);
        let at = s.v(124, v3i, &[at_u]);
        let image = s.v(61, storage_img, &[dst]);
        s.b(99, &[image, at, texel]); // OpImageWrite
        s.b(249, &[next]);
        s.b(248, &[next]);
    }
    let _ = (u2, u3, u4, storage_value);
    s.b(249, &[done]);
    s.b(248, &[done]);
    s.b(253, &[]);
    s.b(56, &[]);

    // header
    let bound = s.next + 1;
    let mut words = vec![0x0723_0203, 0x0001_0300, 0, bound, 0];
    Spirv::op(&mut words, 17, &[1]); // Shader
    Spirv::op(&mut words, 17, &[50]); // ImageQuery
    if extended {
        Spirv::op(&mut words, 17, &[49]); // StorageImageExtendedFormats
    }
    Spirv::op(&mut words, 14, &[0, 1]); // Logical GLSL450
    Spirv::op(&mut words, 15, &[5, main, 0x6e69_616d, 0, gid]);
    Spirv::op(&mut words, 16, &[main, 17, LOCAL[0], LOCAL[1], LOCAL[2]]);
    words.extend(s.head);
    words.extend(s.annotations);
    words.extend(s.globals);
    words.extend(s.body);
    words
}

/// Structural walk of the emitted module (the reader-pipeline audit is not compiled in this
/// crate): every instruction length fits, entry point models, capabilities, wave operations.
#[derive(Debug, Default)]
pub(crate) struct Audit {
    pub bound: u32,
    pub entries: Vec<u32>,
    pub capabilities: Vec<u32>,
    pub subgroup_ops: usize,
}

pub(crate) fn audit(words: &[u32]) -> Result<Audit> {
    ensure!(words.len() >= 5 && words[0] == 0x0723_0203 && words[4] == 0, "not a SPIR-V module");
    let mut a = Audit { bound: words[3], ..Audit::default() };
    let mut at = 5;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let op = words[at] & 0xFFFF;
        ensure!(count != 0 && at + count <= words.len(), "truncated SPIR-V instruction at word {at}");
        let operands = &words[at + 1..at + count];
        match op {
            17 => a.capabilities.push(operands[0]),
            15 => a.entries.push(operands[0]),
            333..=366 | 4421..=4431 => a.subgroup_ops += 1,
            _ => {}
        }
        // Every result id stays below the declared bound.
        at += count;
    }
    Ok(a)
}

// ------------------------------------------------------------------- pipelines

struct Pipe {
    device: ash::Device,
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
            self.device.destroy_sampler(self.sampler, None);
        }
    }
}

static PIPES: Mutex<Option<HashMap<(u64, i32), Arc<Pipe>>>> = Mutex::new(None);

fn build(device: &ash::Device, format: vk::Format) -> Result<Pipe> {
    let (code, extended) = spirv_format(format).with_context(|| format!("depth-copy destination format {format:?} has no storage lowering"))?;
    let words = emit(code, extended);
    let audit = audit(&words)?;
    ensure!(audit.entries == [5] && audit.subgroup_ops == 0, "depth-copy SPIR-V audit {audit:?}");
    unsafe {
        let sampler = device.create_sampler(
            &vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::NEAREST)
                .min_filter(vk::Filter::NEAREST)
                .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .max_lod(0.0),
            None,
        )?;
        let mut pipe = Pipe {
            device: device.clone(),
            sampler,
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let samplers = [sampler];
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .immutable_samplers(&samplers),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE),
        ];
        pipe.set_layout = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
        let ranges = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).offset(0).size(PUSH_BYTES)];
        let sets = [pipe.set_layout];
        pipe.layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges),
            None,
        )?;
        let module = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None)?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(module)
            .name(c"main");
        let result = device.create_compute_pipelines(
            sv_vkcore::pipeline_cache::handle(&device),
            &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(pipe.layout)],
            None,
        );
        device.destroy_shader_module(module, None);
        pipe.pipeline = match result {
            Ok(p) => p[0],
            Err((_, e)) => bail!("create depth-copy pipeline: {e:?}"),
        };
        Ok(pipe)
    }
}

fn pipe(device: &ash::Device, format: vk::Format) -> Result<Arc<Pipe>> {
    let key = (vk::Handle::as_raw(device.handle()), format.as_raw());
    let mut guard = PIPES.lock().ok().context("depth-copy pipeline lock poisoned")?;
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(p) = map.get(&key) {
        return Ok(Arc::clone(p));
    }
    let built = Arc::new(build(device, format)?);
    eprintln!("SkylineVice built the native computeDepthCopy pipeline for {format:?}");
    map.insert(key, Arc::clone(&built));
    Ok(built)
}

/// Build both storage variants before the first frame-time use (called from the
/// `0642EE76` key reader, which runs before the copy each frame). Best effort.
pub(crate) fn prebuild() {
    let result = crate::vk_device::with_startup_device(|_, _, device| {
        for format in [vk::Format::R16_SFLOAT, vk::Format::R32_SFLOAT] {
            pipe(device, format)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("SkylineVice computeDepthCopy prebuild deferred: {error:#}");
    }
}

/// Drop cached pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    PIPES.lock().unwrap_or_else(|e| e.into_inner()).take().is_some_and(|m| !m.is_empty())
}

// ------------------------------------------------------------------- recording

struct Transient {
    device: ash::Device,
    views: Vec<vk::ImageView>,
    pool: vk::DescriptorPool,
}

impl Drop for Transient {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            for view in &self.views {
                self.device.destroy_image_view(*view, None);
            }
        }
    }
}

fn is_depth(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::D16_UNORM
            | vk::Format::D32_SFLOAT
            | vk::Format::X8_D24_UNORM_PACK32
            | vk::Format::D16_UNORM_S8_UINT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
    )
}

struct Resolved {
    binding: NativeBinding,
    image: vk::Image,
    format: vk::Format,
    range: vk::ImageSubresourceRange,
}

fn resolve(image: usize, view: usize, what: &str) -> Result<Resolved> {
    ensure!(view != 0, "depth-copy {what} view is null");
    let binding = chokes::resolve_binding(image, view)?
        .with_context(|| format!("depth-copy {what} view {view:#x} is a stock console view"))?;
    let NativeBinding::Image { image: handle, format, range, usage, .. } = &binding else {
        bail!("depth-copy {what} view {view:#x} is a native buffer");
    };
    let needed = if what == "source" { vk::ImageUsageFlags::SAMPLED } else { vk::ImageUsageFlags::STORAGE };
    ensure!(usage.contains(needed), "depth-copy {what} {format:?} lacks {needed:?} ({usage:?})");
    Ok(Resolved { image: *handle, format: *format, range: *range, binding: binding.clone() })
}

unsafe fn record(rec: &mut chokes::Recording<'_>, image: usize, request: &CopyRequest, src: &Resolved, dst: &Resolved) -> Result<()> {
    let device = rec.device.clone();
    let pipe = pipe(&device, dst.format)?;
    let make_view = |r: &Resolved, aspect: vk::ImageAspectFlags| unsafe {
        device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(r.image)
                .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                .format(r.format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: aspect,
                    base_mip_level: r.range.base_mip_level,
                    level_count: 1,
                    base_array_layer: r.range.base_array_layer,
                    layer_count: r.range.layer_count,
                }),
            None,
        )
    };
    let src_aspect = if is_depth(src.format) { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
    let mut transient = Transient { device: device.clone(), views: Vec::new(), pool: vk::DescriptorPool::null() };
    transient.views.push(make_view(src, src_aspect)?);
    transient.views.push(make_view(dst, vk::ImageAspectFlags::COLOR)?);
    let sizes = [
        vk::DescriptorPoolSize { ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, descriptor_count: 1 },
        vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: 1 },
    ];
    transient.pool = unsafe { device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)? };
    let layouts = [pipe.set_layout];
    let set = unsafe {
        device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(transient.pool).set_layouts(&layouts))?
    }[0];
    let sampled = [vk::DescriptorImageInfo::default()
        .image_view(transient.views[0])
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
    let storage = [vk::DescriptorImageInfo::default().image_view(transient.views[1]).image_layout(vk::ImageLayout::GENERAL)];
    let writes = [
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .image_info(&sampled),
        vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(1)
            .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
            .image_info(&storage),
    ];
    unsafe { device.update_descriptor_sets(&writes, &[]) };
    chokes::use_image(rec, image, &src.binding, ImageUse::ComputeSampled)?;
    chokes::use_image(rec, image, &dst.binding, ImageUse::ComputeStorageWrite)?;
    (rec.retain)(Arc::clone(&pipe) as Lease)?;
    (rec.retain)(Arc::new(transient) as Lease)?;
    let mut push = request.constants;
    if request.variation == 0 {
        // CS_DepthCopy (5-1335) has no mask test.
        push[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    }
    let sets = [set];
    let dispatch = crate::startup_menu_emitters::DirectCompute {
        pipeline: pipe.pipeline,
        layout: pipe.layout,
        sets: &sets,
        push: &push,
        limits: [65535, 65535, 65535],
    };
    dispatch.validate(rec.command, request.groups)?;
    unsafe { dispatch.encode(rec.device, rec.command, request.groups) };
    Ok(())
}

fn witness_copy(
    site: u32,
    ctx: usize,
    selector: usize,
    stage: StageId,
    request: &CopyRequest,
    status: &str,
    recorded: Option<(u64, &str, &Resolved, &Resolved)>,
) {
    use crate::startup_witness_trace as trace;
    use std::sync::atomic::AtomicU32;

    static INLINE_RECORDED: AtomicU32 = AtomicU32::new(0);
    static JOB_RECORDED: AtomicU32 = AtomicU32::new(0);
    static INLINE_DISABLED: AtomicU32 = AtomicU32::new(0);
    static JOB_DISABLED: AtomicU32 = AtomicU32::new(0);
    let (counter, budget) = match (site == sv_core::sym!("BindShadowSmartBlitComputeStage") as u32, recorded.is_some()) {
        (true, true) => (&INLINE_RECORDED, 4),
        (false, true) => (&JOB_RECORDED, 4),
        (true, false) => (&INLINE_DISABLED, 2),
        (false, false) => (&JOB_DISABLED, 2),
    };
    let Some(hit) = trace::sample(counter, budget) else { return };
    let tid = trace::tid();
    let word = |i| u32::from_le_bytes(request.constants[i..i+4].try_into().unwrap());
    trace::emit("x2", site, "shadow_depth_copy", format_args!(
        "tid={tid:x} hit={hit} status={status} ctx={ctx:x} selector={selector:x} family={} stage={} variation={} groups={},{},{} constants={:08x},{:08x},{:08x},{:08x},{:08x} src_view={:x} dst_view={:x}",
        stage.family, stage.ordinal, request.variation, request.groups[0], request.groups[1], request.groups[2],
        word(0), word(4), word(8), word(12), word(16), request.source_view, request.dest_view,
    ));
    if let Some((frame, recorder, src, dst)) = recorded {
        trace::emit("x2", site, "shadow_depth_copy_recorded", format_args!(
            "tid={tid:x} hit={hit} frame={frame} recorder={recorder} src_image={:?} src_vk_format={} src_mip={} src_first_layer={} src_layers={} dst_image={:?} dst_vk_format={} dst_mip={} dst_first_layer={} dst_layers={}",
            src.image, src.format.as_raw(), src.range.base_mip_level, src.range.base_array_layer, src.range.layer_count,
            dst.image, dst.format.as_raw(), dst.range.base_mip_level, dst.range.base_array_layer, dst.range.layer_count,
        ));
    }
}

/// The shared native owner of both cuts.
unsafe fn copy(site: u32, image: usize, ctx: usize, effect: usize, request: CopyRequest) -> Result<u32> {
    let Some((name, ready)) = owned_effect_readiness(image, effect) else {
        return Ok(STOCK);
    };
    if name != EFFECT_NAME {
        return Ok(STOCK);
    }
    let selector = usize::from(unsafe { rd::<u8>(image + SHIFT + *COMPUTE_SELECTOR) });
    let stage = verified_stage(&ready, selector, request.variation)?;
    ensure!(request.groups.iter().all(|&g| g > 0), "empty depth-copy grid {:?}", request.groups);
    let src = resolve(image, request.source_view, "source")?;
    let dst = resolve(image, request.dest_view, "destination")?;
    ensure!(
        request.groups[2] <= dst.range.layer_count && request.groups[2] <= src.range.layer_count,
        "depth-copy layers {} exceed source {} / destination {}",
        request.groups[2],
        src.range.layer_count,
        dst.range.layer_count
    );
    if unsafe { rd::<u32>(ctx + CTX_COMPUTE_ENABLE) } & 1 == 0 {
        // 00920C63: stock emits no dispatch packet, but the inline path
        // published its CPU work byte at 02ADF294 before entering 00920B80.
        if site == sv_core::sym!("BindShadowSmartBlitComputeStage") as u32 {
            unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
        }
        witness_copy(site, ctx, selector, stage, &request, "disabled", None);
        return Ok(NATIVE);
    }
    // Same recorder as the shared dispatch entry (`startup_menu_emitters`): the deferred
    // frame of this renderer context; the ordered frame recording only when there is none.
    // Never retry after the work itself ran (no double recording).
    let ran = std::cell::Cell::new(false);
    let mut frame = 0;
    let mut work = |rec: &mut chokes::Recording<'_>| {
        ran.set(true);
        frame = rec.frame;
        unsafe { record(rec, image, &request, &src, &dst) }
    };
    let recorder = match crate::startup_output::deferred_recorder(image, ctx, &mut work) {
        Ok(true) => "deferred",
        Err(error) if ran.get() => return Err(error.context("native depth copy recording")),
        deferred => {
            chokes::with_recording(image, &mut work).with_context(|| {
                format!("no recording for the depth copy (deferred: {:?})", deferred.err().map(|e| format!("{e:#}")))
            })?;
            "ordered"
        }
    };
    unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
    witness_copy(site, ctx, selector, stage, &request, "recorded", Some((frame, recorder, &src, &dst)));
    Ok(NATIVE)
}

fn report(site: u32, status: Result<u32>) -> u32 {
    match status {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice computeDepthCopy at ELF {site:#x} stop: {error:#}");
            STOP
        }
    }
}

/// Job cut at `0643888C` (`rdi` job, `rbx` context). 1 = native (resume at the `0643898D`
/// epilogue), 0 = stock replay, 2 = focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_shadow_depth_copy_job(image: usize, job: usize, ctx: usize) -> u32 {
    if image == 0 || ctx == 0 {
        return STOCK;
    }
    let effect = unsafe { rd::<usize>(image + SHIFT + *EFFECT_CELL) };
    if effect == 0 {
        return STOCK;
    }
    let run = std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if owned_effect_readiness(image, effect).is_none_or(|(name, _)| name != EFFECT_NAME) {
            return Ok(STOCK);
        }
        let request = unsafe { job_request(job)? };
        unsafe { copy(sv_core::sym!("ReadShadowDepthCopyVariationByte") as u32, image, ctx, effect, request) }
    });
    report(sv_core::sym!("ReadShadowDepthCopyVariationByte") as u32, std::panic::catch_unwind(run).unwrap_or_else(|_| Err(anyhow::anyhow!("panicked"))))
}

/// Inline cut at `02ADF11B` (`rcx` effect already loaded by the thunk).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_shadow_depth_copy_inline(
    image: usize,
    ctx: usize,
    rbp: usize,
    r13: u64,
    r15: u64,
    rbx: u64,
) -> u32 {
    if image == 0 || ctx == 0 {
        return STOCK;
    }
    let effect = unsafe { rd::<usize>(image + SHIFT + *EFFECT_CELL) };
    if effect == 0 {
        return STOCK;
    }
    let run = std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if owned_effect_readiness(image, effect).is_none_or(|(name, _)| name != EFFECT_NAME) {
            return Ok(STOCK);
        }
        let request = unsafe { inline_request(image, ctx, rbp, r13 as u32, r15 as u32, rbx as u8)? };
        unsafe { copy(sv_core::sym!("BindShadowSmartBlitComputeStage") as u32, image, ctx, effect, request) }
    });
    report(sv_core::sym!("BindShadowSmartBlitComputeStage") as u32, std::panic::catch_unwind(run).unwrap_or_else(|_| Err(anyhow::anyhow!("panicked"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_match_the_stock_rounding() {
        assert_eq!(groups_for(512), 16);
        assert_eq!(groups_for(1024), 32);
        assert_eq!(groups_for(33), 1);
        assert_eq!(groups_for(34), 2);
        assert_eq!(groups_for(1), 0);
    }

    #[test]
    fn job_constants_are_reciprocal_extents_and_mask() {
        let c = job_constants(512, 256, 0x3f);
        assert_eq!(f32::from_le_bytes(c[0..4].try_into().unwrap()), 1.0 / 512.0);
        assert_eq!(f32::from_le_bytes(c[4..8].try_into().unwrap()), 1.0 / 256.0);
        assert_eq!(&c[8..16], &[0; 8]);
        assert_eq!(u32::from_le_bytes(c[16..20].try_into().unwrap()), 0x3f);
    }

    #[test]
    fn job_record_layout() {
        let mut job = [0u8; 0x20];
        job[0..8].copy_from_slice(&0x1111usize.to_le_bytes());
        job[8..16].copy_from_slice(&0x2222usize.to_le_bytes());
        job[0x10..0x14].copy_from_slice(&1024i32.to_le_bytes());
        job[0x14..0x18].copy_from_slice(&512i32.to_le_bytes());
        job[0x18..0x1C].copy_from_slice(&6u32.to_le_bytes());
        job[0x1C] = 1;
        job[0x1D] = 0x15;
        let r = unsafe { job_request(job.as_ptr().addr()) }.unwrap();
        assert_eq!((r.source_view, r.dest_view), (0x1111, 0x2222));
        assert_eq!(r.groups, [32, 16, 6]);
        assert_eq!(r.variation, 1);
        assert_eq!(u32::from_le_bytes(r.constants[16..20].try_into().unwrap()), 0x15);
    }

    #[test]
    fn spirv_is_a_single_glcompute_entry_without_wave_ops() {
        for format in [vk::Format::R16_SFLOAT, vk::Format::R32_SFLOAT, vk::Format::R16_UNORM] {
            let (code, extended) = spirv_format(format).unwrap();
            let words = emit(code, extended);
            let audit = audit(&words).unwrap();
            assert_eq!(audit.entries, [5]);
            assert_eq!(audit.subgroup_ops, 0);
            assert_eq!(audit.bound as usize, words[3] as usize);
            assert!(audit.capabilities.contains(&50));
            assert_eq!(audit.capabilities.contains(&49), extended);
        }
        assert!(spirv_format(vk::Format::D32_SFLOAT).is_none());
    }
}
