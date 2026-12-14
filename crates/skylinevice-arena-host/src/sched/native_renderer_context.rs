//! Native `SwitchRetailLegacyCommandRange` 011F5120, `ResetCameraAndDefaultConstantBinding`
//! 011E0630 and `UpdateCameraConstantBinding` 0196D630 (r415).
//!
//! Three renderer-context functions that stock-run render-job bodies (colour picker 01317B80,
//! `SwitchRangeAndResetRetailCameraBindings` 011F50E0, ...) and the MainView rows reach. On PC
//! the renderer context `[fs:0]-0x28` is null in every mode (design `renderer-context.md`), so
//! the stock bodies fault (r414b: 011F5142 `mov eax,[rdi+8]`, rdi = 0). One shared function per
//! entry serves the entry cuts (`attach_ps5_renderer_context_cuts.py`) and the MainView owner.
//!
//! # `SwitchRetailLegacyCommandRange(ctx rdi, range esi)` 011F5120
//!
//! Every store of the stock body goes through `r14 = ctx` (old-mode test `[ctx+8]`, deferred
//! records sort/drain `ctx+0x12610..`, DCB nop/rewind/jump/condexec, `ctx+0x1E690` count, the
//! state-id and dirty-mask reset block, `[ctx+8] = range`, mirror `[[ctx+0x12108]+8] = range`).
//! No title global and no TLS cell is written; it has no weak hook. Native action: inside a
//! native render job, `JobCtx::select_range(range)` through [`sv_frame::frame_graph::DeferredJobOp`];
//! outside a job (stock-run job bodies, callbacks) the regular frame owners keep no command-range
//! state (all segments are the one primary recording), so nothing is recorded (logged once).
//! The stock return value is the stack-guard word; no caller reads it.
//!
//! # `ResetCameraAndDefaultConstantBinding()` 011E0630 (no arguments; weak hooks `call 0`)
//!
//! | stock effect | native action |
//! |---|---|
//! | context state ids `ctx+0x12228/0x121C0/0x12210/0x1221E/0x12218/0x1221C` and their dirty bits `ctx+0x123B0/0x123B2` | context: skipped; natively every slot is re-applied (frame dirty on the job's bind tables) |
//! | `f = RetailFrameBitZeroConstantSource[(tid + sel) * 0x80]` (`tid` = byte `[fs:0]-0x144`, `sel` = byte `[fs:0]-0x3F8`); `f == 1.0` skips to the camera tail | as stock |
//! | `sel` even: 5 times: `ctx+0x20 \|= 1<<40`, `[[fs:0]-0x3F0]+0x20 \|= 1<<40`, all `RetailFrameDirtyPhaseMasks` words `\|=` dword `[09C7C770]` (dwords 0..12), `\|= 1` (dwords 12..15), `FBZ[k*0x80] = 1.0` | masks and floats as stock; both context dirty bits: skipped (the `-0x3F0` cell is logged once if set) |
//! | `sel` odd: the two context dirty bits; `sel == 1`: `masks.byte[4*(tid+1) + {0,0x14,0x28}] \|= 1`, else all masks as above; `FBZ[(tid+sel)*0x80] = 1.0` | masks and float as stock |
//! | camera tail: `C = [fs:0]-0x20`; null returns; `C+0x6C8 = 0`; qword `C+0x6C0 = 0`; for `i < CameraConstantReflectedVectorCount`: `C+0x640+16i = 0`, `C+0x6C4 \|= 1<<i` | as stock |
//! | `CameraConstantSemanticId != 0`: bind the static zero record `CameraTrailingConstantRecord` into the context's K slot unless bound, release the old record | K zero record published on the job's ring (inside a native job), else none |
//!
//! # `UpdateCameraConstantBinding(C rdi)` 0196D630
//!
//! | stock effect | native action |
//! |---|---|
//! | `mask = C+0x6C8 == 0`: bind the zero record into the context K slot (when `CameraConstantSemanticId != 0`), segment refcount drop / rollover on the context | K zero publish (inside a native job) |
//! | `need = mask & (C+0x6C4 \| ~C+0x6C0)`; `need != 0` and `N = CameraConstantReflectedVectorCount != 0`: K vectors (`camera::k_block`), `PublishTransientShaderConstantRecord` + slot replace on the context | K publish (inside a native job) |
//! | `C+0x6C0 = C+0x6C8; C+0x6C4 = 0` (LABEL_8, every path) | as stock (`camera::write_k_mirror`) |
//!
//! Outside a native job there are no bind tables to publish into: only the CPU stores happen
//! (logged once). T and P are not touched by either camera function (they belong to the camera
//! activation 011E6BB0).

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, ensure};
use sv_frame::frame_graph::{DeferredJobOp, JobServices, RangeId, defer_to_running_job, job_running_on_thread};

use crate::native_mainview::camera::{self, CameraIds, CameraSnapshot, KBlock};
use crate::native_mainview::services::{ArenaBindTables, ArenaConstantRing};

pub const PE_BIAS: usize = 0x10000;

/// `RetailFrameBitZeroConstantSource` (011E07A4): float per `(tid + sel)`, stride 0x80.
const FRAME_BIT_ZERO_VA: usize = 0x0C03_21B0;
const FRAME_BIT_ZERO_STRIDE: usize = 0x80;
/// `RetailFrameDirtyPhaseMasks` (011E0A29): 15 dwords (`C036A00..C036A3C`), three rows of five.
const DIRTY_MASKS_VA: usize = 0x0C03_6A00;
/// `dword_9C7C770` broadcast into the mask words (011E0A8B; retail value 1).
const MASK_CONSTANT_VA: usize = 0x09C7_C770;
/// Weak hook cells the stock body tests before each `call 0` (011E0645.., 011E07D0).
const WEAK_CELLS_VA: [usize; 6] = [0x0A3E_9CC0, 0x0A3E_9CC8, 0x0A3E_9CD0, 0x0A3E_9CD8, 0x0A3E_9D68, 0x0A3E_9DA8];
/// `dword_9C7E004`: sector cell size the world setter 011DE310 broadcasts (retail 32.0).
const CELL_SIZE_VA: usize = 0x09C7_E004;
/// `CameraProjectionOriginScaleVector` 09AABB80: binary32 (32,32,0,0) of the origin fma.
const ORIGIN_SCALE_VA: usize = 0x09AA_BB80;
/// Weak hook cell 011DE310 tests before its head `call 0` (`qword_A3E9CC8`).
const WORLD_WEAK_CELL_VA: usize = 0x0A3E_9CC8;

// TLS (`[fs:0] - N`).
const TLS_THREAD_INDEX: usize = 0x144;
const TLS_FRAME_SELECT: usize = 0x3F8;
const TLS_SECOND_CONTEXT: usize = 0x3F0;
const TLS_ACTIVE_CAMERA: usize = 0x20;

/// Addresses of every title cell the camera functions touch (image + VA + bias, or synthetic).
#[derive(Clone, Copy, Debug)]
pub struct CameraCells {
    pub frame_bit_zero: usize,
    pub dirty_masks: usize,
    pub mask_constant: usize,
    pub vector_count: usize,
    pub semantic_id: usize,
    pub weak: [usize; 6],
    /// `dword_9C7E004` (f32 cell size of 011DE310).
    pub cell_size: usize,
    /// `CameraProjectionOriginScaleVector` (4 x f32).
    pub origin_scale: usize,
    /// `qword_A3E9CC8` (011DE310 head weak hook).
    pub world_weak: usize,
}

impl CameraCells {
    pub fn from_image(image: usize) -> Self {
        let at = |va: usize| image + va + PE_BIAS;
        Self {
            frame_bit_zero: at(FRAME_BIT_ZERO_VA),
            dirty_masks: at(DIRTY_MASKS_VA),
            mask_constant: at(MASK_CONSTANT_VA),
            vector_count: at(camera::VECTOR_COUNT_VA as usize),
            semantic_id: at(sv_core::sym!("CameraConstantSemanticId")),
            weak: WEAK_CELLS_VA.map(at),
            cell_size: at(CELL_SIZE_VA),
            origin_scale: at(ORIGIN_SCALE_VA),
            world_weak: at(WORLD_WEAK_CELL_VA),
        }
    }
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

fn note(key: &str, line: impl FnOnce() -> String) {
    crate::native_mainview::job::log_once(format!("renderer-context:{key}"), line);
}

fn weak_hooks(cells: &CameraCells, function: &'static str) {
    for cell in cells.weak {
        // SAFETY: title data cell.
        if unsafe { rd::<usize>(cell) } != 0 {
            note(function, || format!("{function}: a weak hook cell is set (stock `call 0`); not called natively"));
            return;
        }
    }
}

// ------------------------------------------------------------------ SwitchRetailLegacyCommandRange

/// What the native `SwitchRetailLegacyCommandRange` did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeSwitch {
    /// Queued as `JobCtx::select_range(range)` of the native job running on this thread.
    JobSelect(RangeId),
    /// No native job on this thread: the regular frame owners keep no range state.
    NoRecorder,
    /// The range does not fit the native range id.
    OutOfRange(u32),
}

/// Native `SwitchRetailLegacyCommandRange(ctx, range)`; the context argument is not used.
pub fn switch_retail_legacy_command_range(range: u32) -> RangeSwitch {
    let Ok(id) = RangeId::try_from(range) else {
        note("range-out-of-range", || format!("SwitchRetailLegacyCommandRange: range {range:#x} is not a native range id; ignored"));
        return RangeSwitch::OutOfRange(range);
    };
    match defer_to_running_job(DeferredJobOp::SelectRange(id)) {
        Ok(()) => RangeSwitch::JobSelect(id),
        Err(_) => {
            note("range-outside-job", || {
                "SwitchRetailLegacyCommandRange outside a native render job (stock-run job body or callback): \
                 the frame recording keeps no command-range state; no-op"
                    .into()
            });
            RangeSwitch::NoRecorder
        }
    }
}

// ------------------------------------------------------------------ ResetCameraAndDefaultConstantBinding

/// Result of the CPU half of `ResetCameraAndDefaultConstantBinding`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ResetOutcome {
    /// `[fs:0]-0x20` at the camera tail (0 = no camera; nothing after it ran).
    pub camera: usize,
    /// The stock function binds the zero K record (camera set and semantic id non-zero).
    pub bind_zero_k: bool,
}

/// ORs the whole `RetailFrameDirtyPhaseMasks` table (011E0B32..011E0B5F / 011E0D07..011E0D48).
unsafe fn or_all_masks(cells: &CameraCells) {
    unsafe {
        let constant: u32 = rd(cells.mask_constant);
        for word in 0..12 {
            let at = cells.dirty_masks + 4 * word;
            wr::<u32>(at, rd::<u32>(at) | constant);
        }
        let q = cells.dirty_masks + 0x30;
        wr::<u64>(q, rd::<u64>(q) | 0x1_0000_0001);
        let b = cells.dirty_masks + 0x38;
        wr::<u8>(b, rd::<u8>(b) | 1);
    }
}

/// CPU half of `ResetCameraAndDefaultConstantBinding` 011E0630: every title-visible store.
///
/// # Safety
/// `tls` is this thread's guest TLS base; `cells` address mapped title memory; the TLS active
/// camera, when set, is a live title camera object.
pub unsafe fn reset_camera_and_default_constant_binding(cells: &CameraCells, tls: usize) -> ResetOutcome {
    unsafe {
        weak_hooks(cells, "ResetCameraAndDefaultConstantBinding");
        note("reset-context-state", || {
            "ResetCameraAndDefaultConstantBinding: context state ids and dirty bits (ctx+0x121C0.., ctx+0x20 bit 40) \
             live in the null context; natively the job's bind tables are marked frame-dirty"
                .into()
        });
        set_frame_context_float(cells, tls, 0, 1.0, "ResetCameraAndDefaultConstantBinding");
        // LABEL_32 camera tail (011E07D0).
        let camera: usize = rd(tls - TLS_ACTIVE_CAMERA);
        if camera == 0 {
            return ResetOutcome::default();
        }
        wr::<u32>(camera + camera::MASK_ENABLED, 0);
        wr::<u64>(camera + camera::MASK_LAST, 0);
        let vectors: u32 = rd(cells.vector_count);
        for i in 0..vectors {
            wr::<[u8; 16]>(camera + camera::PLANES + 16 * i as usize, [0; 16]);
            let dirty = camera + camera::MASK_DIRTY;
            wr::<u32>(dirty, rd::<u32>(dirty) | 1u32.wrapping_shl(i));
        }
        ResetOutcome { camera, bind_zero_k: rd::<u16>(cells.semantic_id) != 0 }
    }
}

/// Shared CPU half of the per-context frame float setters on `RetailFrameBitZeroConstantSource`
/// (0C0321B0, stride 0x80, row `tid + sel`): the 011E0630 reset (offset 0, value 1.0), and (r436)
/// `011FF620` (offset 0) and `0260E610` (offset 0xC), which `011EE4D0` calls with `[09C7A2DC]`.
/// Their bodies are the same: `F[(tid+sel)*0x80 + off] == value` (ordered) returns; else `sel`
/// even: five rows `k`: OR every `RetailFrameDirtyPhaseMasks` word, `F[k*0x80 + off] = value`;
/// `sel` odd: `sel == 1` ORs bit 0 of the thread row of the three mask rows, other odd ORs every
/// word, then `F[(tid+sel)*0x80 + off] = value`. The context dirty bits (`ctx+0x20`,
/// `[[fs:0]-0x3F0]+0x20`, null-checked by stock) are the renderer's. Returns whether it stored.
///
/// # Safety
/// `tls` is this thread's guest TLS base; `cells` address mapped title memory.
pub unsafe fn set_frame_context_float(cells: &CameraCells, tls: usize, offset: usize, value: f32, function: &'static str) -> bool {
    unsafe {
        let tid = u32::from(rd::<u8>(tls - TLS_THREAD_INDEX));
        let sel = u32::from(rd::<u8>(tls - TLS_FRAME_SELECT));
        let current = cells.frame_bit_zero + FRAME_BIT_ZERO_STRIDE * (tid + sel) as usize + offset;
        // `vucomiss f, value; jne/jp`: only an ordered equal skips.
        if rd::<f32>(current) == value {
            return false;
        }
        if rd::<usize>(tls - TLS_SECOND_CONTEXT) != 0 {
            note("second-context", || {
                format!("{function}: [fs:0]-0x3F0 context is set; its dirty bit 40 is not written natively")
            });
        }
        if sel & 1 == 0 {
            for k in 0..5 {
                or_all_masks(cells);
                wr::<f32>(cells.frame_bit_zero + FRAME_BIT_ZERO_STRIDE * k + offset, value);
            }
        } else {
            if sel == 1 {
                let row = cells.dirty_masks + 4 * (tid + 1) as usize;
                for mask in [0, 0x14, 0x28] {
                    wr::<u8>(row + mask, rd::<u8>(row + mask) | 1);
                }
            } else {
                or_all_masks(cells);
            }
            wr::<f32>(current, value);
        }
        true
    }
}

/// Offset of the u32 that `SetFrameContextModelIndex` 002C7580 writes in each 0x80-byte row
/// (dword 23 of `RetailFrameBitZeroConstantSource`).
pub const MODEL_INDEX_OFFSET: usize = 0x5C;

/// CPU half of the u32 frame-context setter `SetFrameContextModelIndex(u32 a1)` 002C7580, the
/// model pre-call of the draw walkers (000AA63F in 0009B250, 002DF133 in 002DD270, 002E4CE7,
/// 00308CF9) when `model+0x31 & 0x80 && [0E381C58] != 0`. ELF 002C7580..002C7B71, decoded:
///
/// - no equality early-return on any path (unlike the float setters);
/// - `sel == 0` (002C75B6 `cmp byte [fs:-0x3F8], 0; je 002C76EE`): five rows `k`
///   (r15 = 0x5C..0x2DC step 0x80): the two context dirty bits, every
///   `RetailFrameDirtyPhaseMasks` word (the `sel == 1` test inside the loop cannot hold),
///   `F[k*0x80 + off] = a1`;
/// - `sel != 0`: the two context dirty bits; `sel == 1` (002C762F) ORs bit 0 of the thread row
///   `tid + sel` of the three mask rows (002C7670..80); any other non-zero `sel`, even or odd,
///   ORs every word (002C79AF); then `F[(tid+sel)*0x80 + off] = a1` (002C76CD).
///
/// The context dirty bits (`[fs:-0x28]+0x20`, `[[fs:0]-0x3F0]+0x20`, null-checked by stock)
/// are the renderer's, as in [`set_frame_context_float`].
///
/// # Safety
/// `tls` is this thread's guest TLS base; `cells` address mapped title memory.
pub unsafe fn set_frame_context_u32(cells: &CameraCells, tls: usize, offset: usize, value: u32, function: &'static str) {
    unsafe {
        weak_hooks(cells, function);
        let tid = u32::from(rd::<u8>(tls - TLS_THREAD_INDEX));
        let sel = u32::from(rd::<u8>(tls - TLS_FRAME_SELECT));
        if rd::<usize>(tls - TLS_SECOND_CONTEXT) != 0 {
            note("second-context", || {
                format!("{function}: [fs:0]-0x3F0 context is set; its dirty bit 40 is not written natively")
            });
        }
        if sel == 0 {
            for k in 0..5 {
                or_all_masks(cells);
                wr::<u32>(cells.frame_bit_zero + FRAME_BIT_ZERO_STRIDE * k + offset, value);
            }
            return;
        }
        if sel == 1 {
            let row = cells.dirty_masks + 4 * (tid + sel) as usize;
            for mask in [0, 0x14, 0x28] {
                wr::<u8>(row + mask, rd::<u8>(row + mask) | 1);
            }
        } else {
            or_all_masks(cells);
        }
        wr::<u32>(cells.frame_bit_zero + FRAME_BIT_ZERO_STRIDE * (tid + sel) as usize + offset, value);
    }
}

/// `SetFrameContextModelIndex(index)` 002C7580: [`set_frame_context_u32`] at +0x5C.
///
/// # Safety
/// As [`set_frame_context_u32`].
pub unsafe fn set_frame_context_model_index(cells: &CameraCells, tls: usize, index: u32) {
    unsafe { set_frame_context_u32(cells, tls, MODEL_INDEX_OFFSET, index, "SetFrameContextModelIndex 002C7580") }
}

// ------------------------------------------------------------------ UpdateCameraConstantBinding

/// CPU half of `UpdateCameraConstantBinding(C)` 0196D630: the K decision and the LABEL_8 mirror
/// (`C+0x6C0 = C+0x6C8; C+0x6C4 = 0`), which every stock path writes, also when the K vectors
/// cannot be computed (the error is returned after the mirror).
///
/// # Safety
/// `camera` is a live title camera object; `cells` address mapped title memory.
pub unsafe fn update_camera_constant_binding(cells: &CameraCells, camera: usize) -> Result<KBlock> {
    ensure!(camera != 0, "UpdateCameraConstantBinding with a null camera");
    unsafe {
        let snapshot = CameraSnapshot::read(camera as *const u8);
        let semantic: u16 = rd(cells.semantic_id);
        let vectors: u32 = rd(cells.vector_count);
        let block = if semantic == 0 {
            // Neither the zero-record bind nor the publish runs without the semantic id.
            Ok(KBlock::Unchanged)
        } else if snapshot.mask_enabled() != 0 && vectors == 0 {
            // `need != 0` with no vectors: memset of 0 bytes, then LABEL_8 (0196D7xx).
            Ok(KBlock::Unchanged)
        } else {
            camera::k_block(&snapshot, vectors)
        };
        camera::write_k_mirror(camera as *mut u8, &snapshot);
        block
    }
}

// ------------------------------------------------------------------ camera world-matrix setter 011DE310

/// `C+0x715`: cleared on every 011DE310 exit ("T/P/K derived from a caller matrix"); MV-15 row
/// 258 tests it before restoring the viewport camera constants.
pub const WORLD_FROM_VIEWPORT: usize = 0x715;

/// The camera ranges `sub_11DE310` rewrites, taken before its first store (contract M 6.1). The
/// restore (MV-15 row 258, M 6.3) writes them back verbatim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedCameraWorld {
    pub camera: usize,
    pub c00: [u8; 0x40],
    pub c100: [u8; 0x40],
    pub c240: [u8; 0x40],
    pub c340: [u8; 0x40],
    /// `+0x470` and `+0x480`.
    pub c470: [u8; 0x20],
    pub c510: [u8; 0x40],
    /// `+0x715` at entry (the restore leaves 0, as the stock Activate does).
    pub b715: u8,
}

unsafe fn lanes(addr: usize) -> [f32; 4] {
    unsafe { rd::<[u32; 4]>(addr) }.map(f32::from_bits)
}

unsafe fn put_lanes(addr: usize, v: [f32; 4]) {
    unsafe { wr::<[u32; 4]>(addr, v.map(f32::to_bits)) }
}

/// One lane of `vrcpps` on this CPU: the stock instruction runs on the host under the executing
/// base, so the host approximation is the stock value.
#[allow(unused_unsafe)]
fn rcpps(v: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ps, _mm_set1_ps};
        // SAFETY: SSE is baseline on x86_64.
        unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(v))) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1.0 / v
    }
}

/// One lane of `vcvttps2dq`: NaN and out-of-range give the integer indefinite `0x80000000`.
fn cvttps2dq(v: f32) -> i32 {
    if v.is_nan() || v >= 2_147_483_648.0 || v < -2_147_483_648.0 { i32::MIN } else { v as i32 }
}

/// One lane of `vpackssdw` (signed saturation).
fn packssdw(v: i32) -> i16 {
    v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

/// CPU half of `sub_11DE310(C, M)` (011DE310..011DE919): every title-visible store, in stock
/// order, bit-exact (fused chains as the `vfmadd*ps` sequence, `vrcpps` + one Newton step for
/// `1/S`, `vroundps 3`, `cvttps2dq` + `packssdw`, word-wise `vpsubw`, origin shuffle 09AAAED0).
/// `S` = f32 `[09C7E004]` and the origin scale `[09AABB80]` are read live. Unconditional: the
/// TLS active-camera test only gates the publication ([`camera_world_publication`]).
///
/// | C offset | value |
/// |---|---|
/// | `+0x00,+0x10,+0x20` | `r0,r1,r2` with w = 0 |
/// | `+0x30` | `P = (r3.x, r3.y, r3.z, 1.0)` |
/// | `+0x510..+0x540` | `r_i.y*V1 (+ V3*0 | + V3) + r_i.x*V0 + r_i.z*V2`, `V = C+0x5C0..0x5FF` |
/// | `+0x470` | `(P.x - S*q.x, P.y - S*q.y, r3.z, cx \| cy<<16)`, `q = trunc(P * 1/S)` |
/// | `+0x240..+0x26F` | `C+0x00..0x2F` |
/// | `+0x270` | `(d.x*32 + fx-ox, d.y*32 + fy-oy, d.x*0 + z-oz, 1.0)`, `d = cells - o.cells` (i16) |
/// | `+0x100..+0x13F` | `C+0x00..0x3F` |
/// | `+0x480` | `C+0x470` |
/// | `+0x340..+0x37F` | `C+0x240..0x27F` |
/// | `+0x715` | 0 |
///
/// # Safety
/// `camera` is a live title camera object (at least `0x718` bytes); `cells` address mapped title
/// memory.
pub unsafe fn set_camera_world_matrix(cells: &CameraCells, camera: usize, m: &[[f32; 4]; 4]) -> SavedCameraWorld {
    unsafe {
        let c = camera;
        let saved = SavedCameraWorld {
            camera,
            c00: rd(c),
            c100: rd(c + 0x100),
            c240: rd(c + 0x240),
            c340: rd(c + 0x340),
            c470: rd(c + 0x470),
            c510: rd(c + 0x510),
            b715: rd(c + WORLD_FROM_VIEWPORT),
        };
        let [r0, r1, r2, r3] = *m;
        // vblendps xmm9=0, imm 7: w forced to 0; vinsertps 0x30 of 1.0 into r3.
        for (i, r) in [r0, r1, r2].iter().enumerate() {
            put_lanes(c + 0x10 * i, [r[0], r[1], r[2], 0.0]);
        }
        let p = [r3[0], r3[1], r3[2], 1.0];
        put_lanes(c + 0x30, p);
        // Clip rows: t = r.y*V1; t = V3*0 + t; t = V0*r.x + t; t = V2*r.z + t (row 3: r.y*V1 + V3).
        let v: [[f32; 4]; 4] = std::array::from_fn(|k| lanes(c + 0x5C0 + 0x10 * k));
        let row = |r: &[f32; 4]| -> [f32; 4] {
            std::array::from_fn(|l| {
                let t = r[1] * v[1][l];
                let t = v[3][l].mul_add(0.0, t);
                let t = v[0][l].mul_add(r[0], t);
                v[2][l].mul_add(r[2], t)
            })
        };
        let row3: [f32; 4] = std::array::from_fn(|l| {
            let t = r3[1].mul_add(v[1][l], v[3][l]);
            let t = v[0][l].mul_add(r3[0], t);
            v[2][l].mul_add(r3[2], t)
        });
        put_lanes(c + 0x510, row(&r0));
        put_lanes(c + 0x520, row(&r1));
        put_lanes(c + 0x530, row(&r2));
        put_lanes(c + 0x540, row3);
        // Sector cell and in-cell offset.
        let s = f32::from_bits(rd::<u32>(cells.cell_size));
        let approx = rcpps(s);
        let e = (-approx).mul_add(s, 1.0); // vfnmadd231ps: 1 - rcp*S
        let inv = e.mul_add(approx, approx); // vfmadd132ps: e*rcp + rcp
        let q: [f32; 4] = std::array::from_fn(|l| (p[l] * inv).trunc());
        let frac: [f32; 4] = std::array::from_fn(|l| (-q[l]).mul_add(s, p[l])); // vfnmadd213ps
        let (cx, cy) = (packssdw(cvttps2dq(q[0])), packssdw(cvttps2dq(q[1])));
        let packed = u32::from(cx as u16) | (u32::from(cy as u16) << 16);
        // vblendps xmm4(raw r3), frac, 3; lane 3 then replaced by the packed cells.
        let w470 = [frac[0].to_bits(), frac[1].to_bits(), r3[2].to_bits(), packed];
        wr::<[u32; 4]>(c + 0x470, w470);
        wr::<[u8; 0x40]>(c + 0x240, rd(c));
        // Camera-origin-relative translation.
        let o: [u32; 4] = rd(c + 0x400);
        let of = o.map(f32::from_bits);
        let (ocx, ocy) = (o[3] as u16 as i16, (o[3] >> 16) as u16 as i16);
        let (dx, dy) = (f32::from(cx.wrapping_sub(ocx)), f32::from(cy.wrapping_sub(ocy)));
        let scale = lanes(cells.origin_scale);
        // pshufb 09AAAED0 picks halfwords 12,14,12,14 into dwords 0..3 (vpsrad 16 sign-extends).
        let trel = [
            dx.mul_add(scale[0], frac[0] - of[0]),
            dy.mul_add(scale[1], frac[1] - of[1]),
            dx.mul_add(scale[2], r3[2] - of[2]),
            1.0,
        ];
        put_lanes(c + 0x270, trel);
        wr::<[u8; 0x40]>(c + 0x100, rd(c));
        wr::<[u32; 4]>(c + 0x480, w470);
        wr::<[u8; 0x40]>(c + 0x340, rd(c + 0x240));
        if rd::<usize>(cells.world_weak) != 0 {
            note("world-weak", || "011DE310: weak hook qword_A3E9CC8 is set (stock `call 0`); not called natively".into());
        }
        wr::<u8>(c + WORLD_FROM_VIEWPORT, 0);
        saved
    }
}

/// CPU half of the restore after a world-matrix record (MV-15 row 258, contract M 6.3): the
/// ranges [`set_camera_world_matrix`] rewrote, verbatim, then `+0x715 = 0`.
///
/// # Safety
/// `saved.camera` is still the live title camera object it was taken from.
pub unsafe fn restore_camera_world(saved: &SavedCameraWorld) {
    unsafe {
        let c = saved.camera;
        wr(c, saved.c00);
        wr(c + 0x510, saved.c510);
        wr(c + 0x470, saved.c470);
        wr(c + 0x240, saved.c240);
        wr(c + 0x100, saved.c100);
        wr(c + 0x340, saved.c340);
        wr::<u8>(c + WORLD_FROM_VIEWPORT, 0);
    }
}

/// What the world setter (and its restore) publishes for the TLS active camera (M section 3):
/// T and the unchanged P through `publish_tp` (its change filter republishes P only when its
/// slot was rebound), and the `UpdateCameraConstantBinding` K tail when
/// `C+0x6C4 != 0 || C+0x6C0 != C+0x6C8`. Both are `None` when `[fs:0]-0x20 != C`.
///
/// # Safety
/// `tls` is this thread's guest TLS base; `camera` a live title camera object.
pub unsafe fn camera_world_publication(cells: &CameraCells, tls: usize, camera: usize) -> CameraPublication {
    let mut publication = CameraPublication { frame_dirty: false, tp: None, k: None };
    unsafe {
        if camera == 0 || rd::<usize>(tls - TLS_ACTIVE_CAMERA) != camera {
            return publication;
        }
        let snapshot = CameraSnapshot::read(camera as *const u8);
        publication.tp = Some(Box::new(camera::transform_and_projection(&snapshot)));
        if snapshot.mask_dirty() != 0 || snapshot.mask_last() != snapshot.mask_enabled() {
            match update_camera_constant_binding(cells, camera) {
                Ok(KBlock::Unchanged) => {}
                Ok(block) => publication.k = Some(block),
                Err(error) => note("world-k-error", || format!("011DE310 K tail: K vectors not computed ({error:#}); mirror written")),
            }
        }
    }
    publication
}

/// `sub_11DE310(C, M)` from a cut or stock-run body: the CPU stores, then the T/P/K publication
/// queued on the native job running on this thread (CPU only outside a job).
///
/// # Safety
/// As [`set_camera_world_matrix`] and [`camera_world_publication`].
#[allow(dead_code)] // Consumed by the MV-15 draw wiring (O3) and the 011DE310 caller cuts.
pub unsafe fn set_camera_world(image: usize, tls: usize, camera: usize, m: &[[f32; 4]; 4]) -> SavedCameraWorld {
    let cells = CameraCells::from_image(image);
    let saved = unsafe { set_camera_world_matrix(&cells, camera, m) };
    let publication = unsafe { camera_world_publication(&cells, tls, camera) };
    publish_from_cut(image, publication, "CameraWorldSetter 011DE310");
    saved
}

/// Restore counterpart of [`set_camera_world`]: CPU stores, then the same publication tail.
///
/// # Safety
/// As [`restore_camera_world`]; `tls` is this thread's guest TLS base.
#[allow(dead_code)] // Consumed by the MV-15 draw wiring (O3).
pub unsafe fn restore_camera_world_published(image: usize, tls: usize, saved: &SavedCameraWorld) {
    let cells = CameraCells::from_image(image);
    unsafe { restore_camera_world(saved) };
    let publication = unsafe { camera_world_publication(&cells, tls, saved.camera) };
    publish_from_cut(image, publication, "CameraWorldRestore row 258");
}

// ------------------------------------------------------------------ publication

static CAMERA_IDS: std::sync::OnceLock<CameraIds> = std::sync::OnceLock::new();

/// FXDB camera semantic ids, resolved once (shared with the MainView owner).
pub fn camera_ids() -> Result<CameraIds> {
    if let Some(ids) = CAMERA_IDS.get() {
        return Ok(*ids);
    }
    let ids = crate::native_mainview::job::resolve_camera_ids()?;
    Ok(*CAMERA_IDS.get_or_init(|| ids))
}

/// What a camera function publishes on the job's S3 services.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraPublication {
    /// Stock state-id / dirty-bit reset of the context (011E0630): the binder re-applies all.
    pub frame_dirty: bool,
    /// T and P of the TLS active camera (011DE310 / its restore): through `publish_tp`, whose
    /// change filter publishes T and re-publishes the unchanged P only if its slot was rebound.
    /// Never a temporal (camera activation) source event.
    pub tp: Option<Box<([u8; camera::T_BYTES], [u8; camera::P_BYTES])>>,
    pub k: Option<KBlock>,
}

impl CameraPublication {
    fn is_empty(&self) -> bool {
        !self.frame_dirty && self.tp.is_none() && self.k.is_none()
    }
}

/// Publishes `publication` on the job's services (the MainView owner, and deferred ops of the
/// entry cuts). `recording` = frame-generation key of the job's recording. Stock order: T/P,
/// then the K tail.
pub fn publish_on_services(binds: &mut ArenaBindTables, ring: &mut ArenaConstantRing, ids: CameraIds, publication: &CameraPublication) -> Result<()> {
    if publication.frame_dirty {
        binds.tables.mark_frame_dirty();
    }
    if let Some(tp) = &publication.tp {
        let (t, p) = &**tp;
        binds.camera.publish_tp(&mut binds.tables, &mut ring.ring, ids, t, p)?;
    }
    if let Some(block) = &publication.k {
        binds.camera.publish_k(&mut binds.tables, &mut ring.ring, ids.k, block)?;
    }
    Ok(())
}

fn deferred_publish(image: usize, publication: CameraPublication) -> impl for<'s> FnOnce(&mut JobServices<'s>) -> Result<()> {
    move |services| {
        let JobServices { binds, constants, .. } = services;
        let (Some(binds), Some(ring)) = (
            binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>()),
            constants.as_deref_mut().and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>()),
        ) else {
            note("deferred-no-services", || "camera publication inside a native job without S3 services: CPU stores only".into());
            return Ok(());
        };
        // SAFETY: the dispatcher's mapped title image.
        let recording = unsafe { crate::startup_output::begin_job_frame_recording(image as *mut u8) }?;
        let Some(recording) = recording else {
            note("deferred-no-recording", || "camera publication inside a native job without a frame recording: CPU stores only".into());
            return Ok(());
        };
        let key = recording.key();
        ring.enter_frame(key);
        binds.camera.begin_frame(((key.slot() as u64) << 56) | key.generation());
        publish_on_services(binds, ring, camera_ids()?, &publication)?;
        ring.flush()
    }
}

/// Hands `publication` to the native job running on this thread; CPU-only outside a job.
fn publish_from_cut(image: usize, publication: CameraPublication, function: &'static str) {
    if publication.is_empty() {
        return;
    }
    if !job_running_on_thread() {
        note(&format!("{function}-outside-job"), || {
            format!("{function} outside a native render job: no job bind tables / constant ring; CPU stores only")
        });
        return;
    }
    let op = DeferredJobOp::Services(Box::new(deferred_publish(image, publication)));
    if defer_to_running_job(op).is_err() {
        note(&format!("{function}-defer"), || format!("{function}: the native job ended before the publication was queued"));
    }
}

// ------------------------------------------------------------------ entry cuts

static NO_TLS_LOGGED: AtomicBool = AtomicBool::new(false);

fn guest_tls(image: usize, function: &str) -> Option<usize> {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    if tls == 0 && !NO_TLS_LOGGED.swap(true, Ordering::AcqRel) {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice renderer context: {function} without guest TLS; nothing done"));
    }
    (tls != 0).then_some(tls)
}

/// Entry cut at 011F5120 (`attach_ps5_renderer_context_cuts.py`): `rdi` = context (null on PC),
/// `esi` = range, `rdx` = image (thunk). Returns to the caller; no caller reads `rax`.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread with the stock arguments.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_switch_retail_legacy_command_range(context: usize, range: u32, _image: usize) -> u64 {
    if context != 0 {
        note("range-live-context", || format!("SwitchRetailLegacyCommandRange called with a non-null context {context:#x}; not used"));
    }
    let _ = switch_retail_legacy_command_range(range);
    0
}

/// Entry cut at 011E0630: `rdi` = image (thunk). Returns to the caller (`rax` is unused).
///
/// # Safety
/// As [`skylinevice_switch_retail_legacy_command_range`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reset_camera_and_default_constant_binding(image: usize) -> u64 {
    let Some(tls) = guest_tls(image, "ResetCameraAndDefaultConstantBinding") else { return 0 };
    let cells = CameraCells::from_image(image);
    let outcome = unsafe { reset_camera_and_default_constant_binding(&cells, tls) };
    let publication = CameraPublication { frame_dirty: true, tp: None, k: outcome.bind_zero_k.then_some(KBlock::Zero) };
    publish_from_cut(image, publication, "ResetCameraAndDefaultConstantBinding");
    0
}

/// Entry cut at 0196D630: `rdi` = camera, `rsi` = image (thunk). Returns to the caller.
///
/// # Safety
/// As [`skylinevice_switch_retail_legacy_command_range`]; `camera` is the caller's camera object.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_update_camera_constant_binding(camera: usize, image: usize) -> u64 {
    if camera == 0 {
        note("update-null-camera", || "UpdateCameraConstantBinding with a null camera (stock would fault); nothing done".into());
        return 0;
    }
    let cells = CameraCells::from_image(image);
    match unsafe { update_camera_constant_binding(&cells, camera) } {
        Ok(KBlock::Unchanged) => {}
        Ok(block) => publish_from_cut(image, CameraPublication { frame_dirty: false, tp: None, k: Some(block) }, "UpdateCameraConstantBinding"),
        Err(error) => note("update-k-error", || format!("UpdateCameraConstantBinding: K vectors not computed ({error:#}); mirror written")),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const TLS_AT: usize = 0x1000;
    const FBZ: usize = 0x1100;
    const MASKS: usize = 0x1400;
    const CONSTANT: usize = 0x1440;
    const COUNT: usize = 0x1444;
    const SEMANTIC: usize = 0x1448;
    const WEAK: usize = 0x1450;
    const CELL: usize = 0x1480;
    const SCALE: usize = 0x1490;
    const WORLD_WEAK: usize = 0x14A0;
    const CAMERA: usize = 0x1800;
    const BLOCK: usize = 0x2000;

    struct Rig {
        mem: Vec<u64>,
        cells: CameraCells,
        tls: usize,
    }

    impl Rig {
        fn new(tid: u8, sel: u8) -> Self {
            let mem = vec![0u64; BLOCK / 8];
            let base = mem.as_ptr() as usize;
            let mut rig = Self {
                cells: CameraCells {
                    frame_bit_zero: base + FBZ,
                    dirty_masks: base + MASKS,
                    mask_constant: base + CONSTANT,
                    vector_count: base + COUNT,
                    semantic_id: base + SEMANTIC,
                    weak: std::array::from_fn(|i| base + WEAK + 8 * i),
                    cell_size: base + CELL,
                    origin_scale: base + SCALE,
                    world_weak: base + WORLD_WEAK,
                },
                tls: base + TLS_AT,
                mem,
            };
            rig.put(TLS_AT - TLS_THREAD_INDEX, tid);
            rig.put(TLS_AT - TLS_FRAME_SELECT, sel);
            rig.put(CONSTANT, 1u32);
            rig.put(COUNT, 1u32);
            rig.put(SEMANTIC, 0x46Du16);
            rig
        }
        fn base(&self) -> usize {
            self.mem.as_ptr() as usize
        }
        fn put<T: Copy>(&mut self, off: usize, v: T) {
            unsafe { wr(self.base() + off, v) }
        }
        fn get<T: Copy>(&self, off: usize) -> T {
            unsafe { rd(self.base() + off) }
        }
        fn masks(&self) -> [u32; 15] {
            std::array::from_fn(|i| self.get(MASKS + 4 * i))
        }
        fn fbz(&self, index: usize) -> f32 {
            self.get(FBZ + 0x80 * index)
        }
        fn set_camera(&mut self) {
            let camera = self.base() + CAMERA;
            self.put(TLS_AT - TLS_ACTIVE_CAMERA, camera);
        }
        fn reset(&self) -> ResetOutcome {
            unsafe { reset_camera_and_default_constant_binding(&self.cells, self.tls) }
        }
    }

    #[test]
    fn even_selector_ors_every_mask_and_sets_five_floats() {
        let mut rig = Rig::new(2, 0);
        rig.put(MASKS + 4 * 3, 0x10u32);
        rig.put(MASKS + 4 * 13, 0x8000_0000u32);
        let outcome = rig.reset();
        assert_eq!(outcome, ResetOutcome::default(), "no camera: the tail returns");
        let masks = rig.masks();
        assert_eq!(masks[3], 0x11);
        assert_eq!(masks[13], 0x8000_0001);
        assert!(masks.iter().all(|m| m & 1 == 1), "{masks:x?}");
        for k in 0..5 {
            assert_eq!(rig.fbz(k), 1.0);
        }
        assert_eq!(rig.fbz(5), 0.0);
    }

    #[test]
    fn mask_constant_is_read_from_the_title() {
        let mut rig = Rig::new(0, 2);
        rig.put(CONSTANT, 0x30u32);
        rig.reset();
        let masks = rig.masks();
        assert!(masks[..12].iter().all(|&m| m == 0x30), "{masks:x?}");
        assert_eq!(masks[12..], [1, 1, 1]);
        // Odd branch not taken (sel 2 is even): five floats.
        assert_eq!(rig.fbz(4), 1.0);
    }

    #[test]
    fn selector_one_marks_only_the_thread_row() {
        let rig = Rig::new(2, 1);
        rig.reset();
        let masks = rig.masks();
        let mut want = [0u32; 15];
        for row in [0, 5, 10] {
            want[row + 3] = 1;
        }
        assert_eq!(masks, want);
        assert_eq!(rig.fbz(3), 1.0);
        assert_eq!(rig.fbz(0), 0.0);
    }

    #[test]
    fn odd_selector_other_than_one_ors_all_and_sets_one_float() {
        let rig = Rig::new(1, 3);
        rig.reset();
        assert!(rig.masks().iter().all(|m| *m == 1));
        assert_eq!(rig.fbz(4), 1.0);
        assert_eq!(rig.fbz(0), 0.0);
    }

    #[test]
    fn float_already_one_skips_to_the_camera_tail() {
        let mut rig = Rig::new(1, 1);
        rig.put(FBZ + 0x80 * 2, 1.0f32);
        rig.set_camera();
        rig.put(CAMERA + camera::MASK_ENABLED, 5u32);
        let outcome = rig.reset();
        assert_eq!(rig.masks(), [0; 15]);
        assert_eq!(outcome.camera, rig.base() + CAMERA);
        assert!(outcome.bind_zero_k);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_ENABLED), 0);
    }

    #[test]
    fn frame_float_setter_at_offset_c_matches_the_reset_rows() {
        // 0260E610 (offset 0xC), even selector: every mask, five rows at +0xC; row +0 untouched.
        let rig = Rig::new(2, 0);
        assert!(unsafe { set_frame_context_float(&rig.cells, rig.tls, 0xC, 0.5, "0260E610") });
        assert!(rig.masks().iter().all(|m| m & 1 == 1));
        for k in 0..5 {
            assert_eq!(rig.get::<f32>(FBZ + 0x80 * k + 0xC), 0.5);
            assert_eq!(rig.fbz(k), 0.0);
        }
        // Selector one: the thread row only; the same value again is an ordered equal (no store).
        let rig = Rig::new(2, 1);
        assert!(unsafe { set_frame_context_float(&rig.cells, rig.tls, 0xC, 0.5, "0260E610") });
        let masks = rig.masks();
        assert!(!unsafe { set_frame_context_float(&rig.cells, rig.tls, 0xC, 0.5, "0260E610") });
        assert_eq!(rig.masks(), masks);
        assert_eq!(rig.get::<f32>(FBZ + 0x80 * 3 + 0xC), 0.5);
    }

    #[test]
    fn nan_float_is_unordered_and_does_not_skip() {
        let mut rig = Rig::new(0, 1);
        rig.put(FBZ + 0x80, f32::NAN);
        rig.reset();
        assert_eq!(rig.fbz(1), 1.0);
    }

    fn model_index(rig: &Rig, row: usize) -> u32 {
        rig.get(FBZ + 0x80 * row + MODEL_INDEX_OFFSET)
    }

    #[test]
    fn model_index_selector_zero_stores_five_rows_and_every_mask() {
        let mut rig = Rig::new(3, 0);
        rig.put(MASKS + 4 * 2, 0x40u32);
        unsafe { set_frame_context_model_index(&rig.cells, rig.tls, 7) };
        let masks = rig.masks();
        assert_eq!(masks[2], 0x41);
        assert!(masks.iter().all(|m| m & 1 == 1), "{masks:x?}");
        for k in 0..5 {
            assert_eq!(model_index(&rig, k), 7, "row {k} +0x5C");
            assert_eq!(rig.fbz(k), 0.0, "row {k} +0 untouched");
        }
        assert_eq!(model_index(&rig, 5), 0);
        // No equality early-return: the same value stores and ORs again.
        rig.put(MASKS + 4 * 2, 0u32);
        unsafe { set_frame_context_model_index(&rig.cells, rig.tls, 7) };
        assert_eq!(rig.get::<u32>(MASKS + 4 * 2), 1);
    }

    #[test]
    fn model_index_selector_one_marks_the_thread_row_and_stores_once() {
        let rig = Rig::new(2, 1);
        unsafe { set_frame_context_model_index(&rig.cells, rig.tls, 0x1234) };
        let mut want = [0u32; 15];
        for row in [0, 5, 10] {
            want[row + 3] = 1;
        }
        assert_eq!(rig.masks(), want);
        assert_eq!(model_index(&rig, 3), 0x1234);
        for k in [0, 1, 2, 4] {
            assert_eq!(model_index(&rig, k), 0);
        }
        // Same value again still writes (no skip): masks unchanged because already set.
        unsafe { set_frame_context_model_index(&rig.cells, rig.tls, 0x1234) };
        assert_eq!(rig.masks(), want);
    }

    #[test]
    fn model_index_other_nonzero_selectors_or_all_and_store_one_row() {
        // 002C79AF: every non-zero selector other than one, even included, ORs all words.
        for sel in [2u8, 3] {
            let rig = Rig::new(1, sel);
            unsafe { set_frame_context_model_index(&rig.cells, rig.tls, 9) };
            let masks = rig.masks();
            assert!(masks.iter().all(|m| *m == 1), "sel={sel} {masks:x?}");
            let row = 1 + usize::from(sel);
            for k in 0..5 {
                assert_eq!(model_index(&rig, k), if k == row { 9 } else { 0 }, "sel={sel} row {k}");
            }
        }
    }

    #[test]
    fn camera_tail_zeroes_planes_and_marks_them_dirty() {
        let mut rig = Rig::new(0, 1);
        rig.set_camera();
        rig.put(COUNT, 3u32);
        for i in 0..4 {
            rig.put(CAMERA + camera::PLANES + 16 * i, [0xABu8; 16]);
        }
        rig.put(CAMERA + camera::MASK_LAST, 7u32);
        rig.put(CAMERA + camera::MASK_DIRTY, 0x100u32);
        rig.put(CAMERA + camera::MASK_ENABLED, 7u32);
        rig.put(CAMERA + camera::AXIS, 0x5Au8);
        rig.put(SEMANTIC, 0u16);
        let outcome = rig.reset();
        assert!(!outcome.bind_zero_k, "semantic id 0: no zero-record bind");
        for i in 0..3 {
            assert_eq!(rig.get::<[u8; 16]>(CAMERA + camera::PLANES + 16 * i), [0; 16]);
        }
        assert_eq!(rig.get::<[u8; 16]>(CAMERA + camera::PLANES + 48), [0xAB; 16], "only N planes");
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_LAST), 0);
        // The qword store zeroes the dirty word before the loop sets one bit per vector.
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0b111);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_ENABLED), 0);
        assert_eq!(rig.get::<u8>(CAMERA + camera::AXIS), 0x5A);
    }

    fn identity(rig: &mut Rig) {
        for r in 0..4 {
            for c in 0..4 {
                let v = if r == c { 1.0f32 } else { 0.0 };
                rig.put(CAMERA + camera::K_A + 16 * r + 4 * c, v);
                rig.put(CAMERA + camera::K_B + 16 * r + 4 * c, v);
            }
        }
    }

    fn update(rig: &Rig) -> Result<KBlock> {
        unsafe { update_camera_constant_binding(&rig.cells, rig.base() + CAMERA) }
    }

    #[test]
    fn update_with_zero_mask_binds_the_zero_record_and_mirrors() {
        let mut rig = Rig::new(0, 0);
        rig.put(CAMERA + camera::MASK_LAST, 9u32);
        rig.put(CAMERA + camera::MASK_DIRTY, 3u32);
        assert_eq!(update(&rig).unwrap(), KBlock::Zero);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_LAST), 0);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0);
        rig.put(SEMANTIC, 0u16);
        assert_eq!(update(&rig).unwrap(), KBlock::Unchanged, "no semantic id: nothing bound");
    }

    #[test]
    fn update_publishes_needed_vectors_and_mirrors() {
        let mut rig = Rig::new(0, 0);
        identity(&mut rig);
        rig.put(CAMERA + camera::PLANES, [1.0f32, 2.0, 3.0, 4.0]);
        rig.put(CAMERA + camera::MASK_ENABLED, 1u32);
        rig.put(CAMERA + camera::MASK_DIRTY, 1u32);
        rig.put(CAMERA + camera::MASK_LAST, 1u32);
        let KBlock::Publish(bytes) = update(&rig).unwrap() else { panic!("publish expected") };
        let v: [f32; 4] = std::array::from_fn(|i| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap()));
        assert_eq!(v, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_LAST), 1);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0);
        // Same state again: nothing needed.
        assert_eq!(update(&rig).unwrap(), KBlock::Unchanged);
    }

    #[test]
    fn update_with_zero_vector_count_only_mirrors() {
        let mut rig = Rig::new(0, 0);
        rig.put(COUNT, 0u32);
        rig.put(CAMERA + camera::MASK_ENABLED, 1u32);
        rig.put(CAMERA + camera::MASK_DIRTY, 1u32);
        assert_eq!(update(&rig).unwrap(), KBlock::Unchanged);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_LAST), 1);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0);
    }

    #[test]
    fn singular_k_transform_still_writes_the_mirror() {
        let mut rig = Rig::new(0, 0);
        rig.put(CAMERA + camera::MASK_ENABLED, 1u32);
        rig.put(CAMERA + camera::MASK_DIRTY, 1u32);
        assert!(update(&rig).is_err(), "zero matrices are singular");
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_LAST), 1);
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0);
    }

    fn world_rig() -> Rig {
        let mut rig = Rig::new(0, 0);
        rig.put(CELL, 32.0f32);
        rig.put(SCALE, [32.0f32, 32.0, 0.0, 0.0]);
        // V0..V3 (C+0x5C0..): small integers so every fused chain is exact.
        for (k, row) in [[1.0f32, 0.0, 0.0, 2.0], [0.0, 1.0, 0.0, 3.0], [0.0, 0.0, 1.0, 4.0], [5.0, 6.0, 7.0, 1.0]].iter().enumerate() {
            rig.put(CAMERA + 0x5C0 + 0x10 * k, *row);
        }
        // Origin: (1, 2, 3) in cell (2, -3).
        rig.put(CAMERA + 0x400, [1.0f32, 2.0, 3.0]);
        rig.put(CAMERA + 0x40C, 2i16);
        rig.put(CAMERA + 0x40E, -3i16);
        for off in [0x40usize, 0x80, 0xC0, 0x280, 0x2C0, 0x300, 0x380, 0x3C0] {
            rig.put(CAMERA + off, [0x5Au8; 0x40]);
        }
        rig.put(CAMERA + WORLD_FROM_VIEWPORT, 1u8);
        rig
    }

    const WORLD: [[f32; 4]; 4] = [[2.0, 0.0, 0.0, 9.0], [0.0, 3.0, 0.0, 9.0], [0.0, 0.0, 4.0, 9.0], [100.5, -40.25, 7.0, 9.0]];

    #[test]
    fn world_setter_writes_every_stock_store() {
        let rig = world_rig();
        let camera = rig.base() + CAMERA;
        let before: [u8; 0x718] = rig.get(CAMERA);
        let saved = unsafe { set_camera_world_matrix(&rig.cells, camera, &WORLD) };
        assert_eq!(saved.camera, camera);
        assert_eq!(saved.b715, 1);
        assert_eq!(saved.c00[..], before[..0x40]);
        let f = |off: usize| rig.get::<[f32; 4]>(CAMERA + off);
        assert_eq!(f(0x00), [2.0, 0.0, 0.0, 0.0], "w forced to 0");
        assert_eq!(f(0x10), [0.0, 3.0, 0.0, 0.0]);
        assert_eq!(f(0x20), [0.0, 0.0, 4.0, 0.0]);
        assert_eq!(f(0x30), [100.5, -40.25, 7.0, 1.0], "w forced to 1");
        // Row vector x V: rows i<3 have no V3 term, row 3 adds V3.
        assert_eq!(f(0x510), [2.0, 0.0, 0.0, 4.0]);
        assert_eq!(f(0x520), [0.0, 3.0, 0.0, 9.0]);
        assert_eq!(f(0x530), [0.0, 0.0, 4.0, 16.0]);
        assert_eq!(f(0x540), [105.5, -34.25, 14.0, 201.0 - 120.75 + 28.0 + 1.0]);
        // q = trunc(P/32) = (3, -1): frac = (4.5, -8.25); z raw; cells packed in lane 3.
        let w470: [u32; 4] = rig.get(CAMERA + 0x470);
        assert_eq!(w470, [4.5f32.to_bits(), (-8.25f32).to_bits(), 7.0f32.to_bits(), 0xFFFF_0003]);
        assert_eq!(rig.get::<[u32; 4]>(CAMERA + 0x480), w470);
        // d = (3-2, -1+3) = (1, 2): Trel = (4.5-1+32, -8.25-2+64, 7-3, 1).
        assert_eq!(f(0x270), [35.5, 53.75, 4.0, 1.0]);
        let now: [u8; 0x718] = rig.get(CAMERA);
        assert_eq!(now[0x240..0x270], now[0x00..0x30]);
        assert_eq!(now[0x100..0x140], now[0x00..0x40]);
        assert_eq!(now[0x340..0x380], now[0x240..0x280]);
        assert_eq!(now[WORLD_FROM_VIEWPORT], 0);
        // Not written: view/projection sources, origin, V rows.
        for (a, b) in [(0x40, 0x100), (0x140, 0x240), (0x280, 0x340), (0x380, 0x470), (0x490, 0x510), (0x550, 0x715), (0x716, 0x718)] {
            assert_eq!(now[a..b], before[a..b], "{a:#x}..{b:#x}");
        }
    }

    #[test]
    fn world_setter_cell_size_is_read_live_and_cells_saturate() {
        let mut rig = world_rig();
        rig.put(CELL, 64.0f32);
        let camera = rig.base() + CAMERA;
        unsafe { set_camera_world_matrix(&rig.cells, camera, &WORLD) };
        let w470: [u32; 4] = rig.get(CAMERA + 0x470);
        // q = (1, 0) (trunc(-0.63) = -0): frac = (36.5, -40.25).
        assert_eq!(w470, [36.5f32.to_bits(), (-40.25f32).to_bits(), 7.0f32.to_bits(), 0x0000_0001]);
        let mut far = WORLD;
        far[3][0] = 1.0e7;
        far[3][1] = f32::NAN;
        unsafe { set_camera_world_matrix(&rig.cells, camera, &far) };
        let cells: u32 = rig.get(CAMERA + 0x47C);
        assert_eq!(cells, 0x8000_7FFF, "packssdw saturation; cvttps2dq NaN = 0x80000000");
    }

    #[test]
    fn world_restore_returns_the_entry_bytes() {
        let rig = world_rig();
        let camera = rig.base() + CAMERA;
        let mut before: [u8; 0x718] = rig.get(CAMERA);
        let saved = unsafe { set_camera_world_matrix(&rig.cells, camera, &WORLD) };
        let mut second = WORLD;
        second[3][0] = -77.0;
        unsafe { set_camera_world_matrix(&rig.cells, camera, &second) };
        unsafe { restore_camera_world(&saved) };
        before[WORLD_FROM_VIEWPORT] = 0;
        assert_eq!(rig.get::<[u8; 0x718]>(CAMERA), before);
    }

    #[test]
    fn world_publication_only_for_the_tls_active_camera() {
        let mut rig = world_rig();
        let camera = rig.base() + CAMERA;
        unsafe { set_camera_world_matrix(&rig.cells, camera, &WORLD) };
        let none = unsafe { camera_world_publication(&rig.cells, rig.tls, camera) };
        assert!(none.is_empty(), "TLS camera differs: CPU stores only");
        rig.set_camera();
        let published = unsafe { camera_world_publication(&rig.cells, rig.tls, camera) };
        let (t, _) = &**published.tp.as_ref().expect("T/P for the active camera");
        let now: [u8; 0x718] = rig.get(CAMERA);
        assert_eq!(t[..0x40], now[0x240..0x280]);
        assert_eq!(t[0x40..], now[0x340..0x380]);
        assert_eq!(published.k, None, "no dirty bits and an unchanged mask: no K tail");
        // K tail: dirty bits set -> UpdateCameraConstantBinding (mask 0: zero record) + mirror.
        rig.put(CAMERA + camera::MASK_DIRTY, 1u32);
        let published = unsafe { camera_world_publication(&rig.cells, rig.tls, camera) };
        assert_eq!(published.k, Some(KBlock::Zero));
        assert_eq!(rig.get::<u32>(CAMERA + camera::MASK_DIRTY), 0);
    }

    #[test]
    fn range_switch_outside_a_job_is_a_no_op_and_inside_is_queued() {
        assert_eq!(switch_retail_legacy_command_range(12), RangeSwitch::NoRecorder);
        assert_eq!(switch_retail_legacy_command_range(0x1_0000), RangeSwitch::OutOfRange(0x1_0000));
        let gates = sv_frame::frame_graph::EngineGlobals::default();
        let mut ranges = sv_frame::frame_graph::RangeRecorder::<u32>::new();
        let job = sv_frame::frame_graph::JobRef { fn_va: 0x0131_7B80, job_type: 45, argument: 0, flags: 1, serial: 0 };
        {
            let mut ctx = sv_frame::frame_graph::JobCtx::new(job, sv_frame::frame_graph::JobKey { seq: 0, job_type: 45 }, &gates, &mut ranges);
            assert_eq!(switch_retail_legacy_command_range(12), RangeSwitch::JobSelect(12));
            ctx.end_job();
        }
        assert_eq!(ranges.touched().collect::<Vec<_>>(), [12]);
    }

    #[test]
    fn exports_leave_rax_zero_and_skip_a_null_camera() {
        assert_eq!(unsafe { skylinevice_switch_retail_legacy_command_range(0, 12, 0) }, 0);
        assert_eq!(unsafe { skylinevice_update_camera_constant_binding(0, 0) }, 0);
    }
}
