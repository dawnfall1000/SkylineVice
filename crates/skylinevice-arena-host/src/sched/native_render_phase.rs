//! Native `BeginRenderPhaseJob` 011F6070 / `EndRenderPhaseJob` 011F61E0 (S5 render-phase scope).
//!
//! One shared pair of functions, used by the MainView owner (`native_mainview/job.rs`), the job-36
//! decoration owner, and the entry cuts that take every stock caller (stock-run render-job bodies:
//! colour picker 01317B80, decal hit 03180380, terrain callback 011F5060, ...). End can release a
//! submission credit on the installed native context. The opaque-world jobs share the prefix, with
//! their installed engine-state block taking the stock default texture bind.
//!
//! # `BeginRenderPhaseJob(phase rdi, type esi, wait dl)` 011F6070, store by store
//!
//! | stock effect | native action |
//! |---|---|
//! | `call [[phase]+0x48](phase)` (011F6089) | game core, runs stock |
//! | `cmp [A3E9CC0],0; call 0` (ThirdFinishWeakCell, 011F609D) | weak profiler hook: logged once if set |
//! | default texture rebind `[ctx+8*(id>>2)+0x40] = [[E383EA8]+0x28]`, `ctx+0x20 \|= 1<<(id&3)`, `ReplaceLegacyTextureSlotRefAndRelease(ctx)` 0092E0D0, `[ctx+2*(id>>2)+0x6200] = 0` | context table: skipped; the native equivalent is returned as [`BeginOutcome::default_bind`] (class C0 slot `id`, record `[[E383EA8]+0x28]`) for a caller with a native frame recording |
//! | `cmp [A3E9CD8],0; call 0` (RetailPostCameraSecondWeakCell, 011F6119) | logged once if set |
//! | `E6B4650[(u8)[fs:0]-0x144] = (phase+12 == -1) ? -1 : phase+12` | written as stock |
//! | `if wait && phase[+0x755]==1 && MapLegacyRangeToGroupClass(type)!=0x5B && phase[+0x760]` `sub_11E2EE0(phase[+0x760])` | camera ticket wait on the null context's frame epoch: no native effect (single serial recording); logged once |
//! | `cmp [A3E9DA8],0; call 0` (011F6177) | logged once if set |
//! | `[fs:0]-0x12BC = (vtbl[-17] & 4) != 0` | written as stock |
//! | `jmp 011F9BC0 RegisterShadowWorkResourceAccesses(type)` | TLS part replayed (below); `[ctx+0x12124]=1` + `RecordResourceAccessBookkeeping` 0023F890 on the context: skipped |
//!
//! `011F9BC0` TLS stores (all `[fs:0]-N`), skipped entirely when `[-0x10C1]==0` set the init marker
//! first (`[-0x1190] &= ~1; [-0x10C1] = 1`) or when flags bit 0 is already set (nested phase):
//! `-0x118C = -1` (dword, all paths), `-0x1188 = 0`, zero bytes `-0x1190+0x10..+0x49`,
//! `-0x1190+0x50..+0x70`, `-0x1190+0x90..+0xB0`, `-0x1110 = 0x40000000400`, `-0x1108 = 0x400`,
//! `-0x1120 = xmmword[09AB6990]`, `-0x10E0 = type`, `-0x1190 (word) = flags` (see
//! [`phase_flags`]).
//!
//! # `EndRenderPhaseJob()` 011F61E0, store by store
//!
//! | stock effect | native action |
//! |---|---|
//! | init marker `[-0x1190] &= ~1; [-0x10C1] = 1` when `[-0x10C1]==0` (also repeated before the ring walk) | as stock |
//! | `[-0x10E0] == 0` -> straight to the tail | as stock |
//! | flags bit 0 clear -> `[-0x10E0] = 0`, tail | as stock |
//! | flags bit 4: `[-0x1178]`, `[-0x1158]` command-segment refcount drops on the context (ctx+0x12180) | only with both cells null (nothing to drop); otherwise named refusal |
//! | ring walk: `[-0x118C] += 1` twice, `[-0x1120]` -> `[-0x1128]`, `[-0x1118]` -> `[-0x111C]`, slot pointers `[-0x1180 + 32k]`, `[-0x1160 + 32k]` | all slot pointers null (the zero state `011F9BC0` leaves): the two null branches run (TLS stores only); a non-null slot is a console command segment: named refusal |
//! | release of `[-0x1140]`, `[-0x1138]`, `[-0x1130]` (context refcounts), then zero `[-0x1140..-0x1118]` | cells null: only the zeroing; non-null: named refusal |
//! | bit 3 without bit 4 releases a packed submission credit and checks pressure at 011F66D7..011F67AA | match the installed context and accounting owner, refuse a required console rollover at 011F7180 |
//! | bit 3 set with bit 4 | clear both without touching submission credits |
//! | `[-0x1190] = flags & ~1`, `[-0x10E0] = 0` | as stock |
//! | tail: `[A3E9DA8]` hook, `[fs:0]-0x12BC = 0`, `[A3E9CD8]` hook, `E6B4650[tid] = -1` | as stock (hooks logged once if set) |
//!
//! Unowned accounting, live console segments and command rollover remain named refusals.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use sv_frame::thread_render_state;

pub const PE_BIAS: usize = 0x10000;

/// `xmmword_E6B4650`: dword per render thread (011F6128).
const PHASE_ID_ARRAY_VA: usize = 0x0E6B_4650;
/// `word_E383E9E` default texture semantic and `qword_E383EA8` owner (011F60A2, 011F60B7).
const DEFAULT_TEXTURE_ID_VA: usize = 0x0E38_3E9E;
const DEFAULT_TEXTURE_OWNER_VA: usize = 0x0E38_3EA8;
/// `ThirdFinishWeakCell` (011F6093), `RetailPostCameraSecondWeakCell` (011F6111), profiler cell (011F6169).
const WEAK_THIRD_FINISH_VA: usize = 0x0A3E_9CC0;
const WEAK_POST_CAMERA_VA: usize = 0x0A3E_9CD8;
const WEAK_PROFILER_VA: usize = 0x0A3E_9DA8;
/// `xmmword_9AB6990` stored at `[fs:0]-0x1120` (011F9C80).
const RING_CONSTANT_VA: usize = 0x09AB_6990;
/// `CascadeShadowSceneState` + `0x3360*([BED0A50]^1) + 0x61B0` bit 7 (011F9D41..011F9D64).
const CASCADE_STATE_VA: usize = 0x0BE8_5980;
const CASCADE_PARITY_VA: usize = 0x0BED_0A50;
const CASCADE_STRIDE: i64 = 0x3360;
const CASCADE_BYTE_OFFSET: i64 = 0x61B0;
const ACCOUNTING_WORD_VA: usize = 0x0E38_4150;
const ACCOUNTING_LIMIT_VA: usize = 0x0ABA_4028;
const SUBMISSION_CREDIT: u32 = 0x0400_0000;

// TLS offsets (`[fs:0] - N`).
const TLS_CONTEXT: usize = 0x28;
const TLS_THREAD_INDEX: usize = 324;
const TLS_VTABLE_FLAG: usize = 4796;
const TLS_INIT_MARKER: usize = 4289;
const TLS_FLAGS: usize = 4496;
const TLS_RING_INDEX: usize = 4492;
const TLS_FLAGS_HI: usize = 4488;
const TLS_PHASE_TYPE: usize = 4320;
const TLS_RING_CONST: usize = 4384;
const TLS_RING_CONST_HI: usize = 4376;
const TLS_RING_CUR_LO: usize = 4392;
const TLS_RING_CUR_HI: usize = 4380;
const TLS_RING_Q: usize = 4368;
const TLS_RING_D: usize = 4360;
const TLS_LIST_A: usize = 4416;
const TLS_LIST_B: usize = 4408;
const TLS_LIST_C: usize = 4400;
const TLS_SEG_A: usize = 4472;
const TLS_SEG_B: usize = 4440;

/// Addresses of every title cell the pair touches (ELF VA + [`PE_BIAS`] + image, or synthetic).
#[derive(Clone, Copy, Debug)]
pub struct PhaseCells {
    pub phase_ids: usize,
    pub default_texture_id: usize,
    pub default_texture_owner: usize,
    pub weak_third_finish: usize,
    pub weak_post_camera: usize,
    pub weak_profiler: usize,
    pub ring_constant: usize,
    pub cascade_state: usize,
    pub cascade_parity: usize,
    pub accounting_word: usize,
    pub accounting_limit: usize,
}

impl PhaseCells {
    pub fn from_image(image: usize) -> Self {
        let at = |va: usize| image + va + PE_BIAS;
        Self {
            phase_ids: at(PHASE_ID_ARRAY_VA),
            default_texture_id: at(DEFAULT_TEXTURE_ID_VA),
            default_texture_owner: at(DEFAULT_TEXTURE_OWNER_VA),
            weak_third_finish: at(WEAK_THIRD_FINISH_VA),
            weak_post_camera: at(WEAK_POST_CAMERA_VA),
            weak_profiler: at(WEAK_PROFILER_VA),
            ring_constant: at(RING_CONSTANT_VA),
            cascade_state: at(CASCADE_STATE_VA),
            cascade_parity: at(CASCADE_PARITY_VA),
            accounting_word: at(ACCOUNTING_WORD_VA),
            accounting_limit: at(ACCOUNTING_LIMIT_VA),
        }
    }
}

/// Default texture rebind the stock function performs on the context's slot table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefaultBind {
    /// `word [E383E9E]`: semantic id (slot class C0).
    pub id: u16,
    /// `[[E383EA8]+0x28]`: the record the stock code stores into the context slot table.
    pub record: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BeginOutcome {
    /// `Some` when the stock function would rebind the default texture slot (phase id != -1,
    /// id and owner set). A caller with a native frame recording binds it; the cuts have none.
    pub default_bind: Option<DefaultBind>,
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

unsafe fn tls_rd<T: Copy>(tls: usize, offset: usize) -> T {
    unsafe { rd(tls - offset) }
}

unsafe fn tls_wr<T: Copy>(tls: usize, offset: usize, value: T) {
    unsafe { wr(tls - offset, value) }
}

fn note(key: &'static str, line: &'static str) {
    crate::native_mainview::job::log_once(format!("render-phase:{key}"), || line.to_owned());
}

fn weak_hook(cell: usize, name: &'static str) {
    // SAFETY: title data cell.
    if unsafe { rd::<usize>(cell) } != 0 {
        note(name, "weak hook cell is set: stock calls it (relocated `call 0`); not called natively");
    }
}

/// `MapLegacyRangeToGroupClass` 011E2E40 (pure).
pub fn map_legacy_range_to_group_class(a: u32) -> u32 {
    if a == 35 || a == 83 || a.wrapping_sub(65) < 0x12 {
        return 83;
    }
    if a > 43 {
        if a <= 83 {
            match a {
                44 => return 88,
                45 => return 87,
                48 => return 85,
                _ => {}
            }
        } else {
            match a {
                84 => return 84,
                85 => return 85,
                86 => return 86,
                87 => return 87,
                88 => return 88,
                _ => {}
            }
        }
        return if a == 41 { 89 } else { 2 * u32::from(a != 89) + 89 };
    }
    if a.wrapping_sub(22) < 7 {
        return 85;
    }
    if a == 18 {
        return 86;
    }
    if a != 21 {
        return if a == 41 { 89 } else { 2 * u32::from(a != 89) + 89 };
    }
    84
}

/// Flags word `011F9BC0` stores at `[fs:0]-0x1190` for `phase_type` given the previous flags word
/// and bit 7 of the cascade state byte (011F9BF8..011F9D87).
pub fn phase_flags(phase_type: u32, flags_in: u16, cascade_bit7: bool) -> u16 {
    let ecx = u32::from(flags_in);
    let ecx = if phase_type.wrapping_sub(12) <= 2 || phase_type == 74 {
        ecx & 0xFFFE
    } else {
        // 45 and 65 and every other type set bit 0.
        ecx | 1
    };
    let ecx = (ecx & 0xC7C1) | 0x1000;
    let dx: u32 = if phase_type == 35 || phase_type == 83 || phase_type.wrapping_sub(0x41) < 0x12 { 0x40 } else { 0 };
    let mut edx = (ecx & 0xF83F) | dx;
    let in_mask = phase_type.wrapping_sub(0x15) < 8
        || (phase_type.wrapping_sub(0x30) <= 0x25 && (0x30_0000_0001u64 >> phase_type.wrapping_sub(0x30)) & 1 != 0);
    if in_mask {
        edx |= u32::from(phase_type == 0x15 || phase_type == 0x54) << 8;
        if phase_type.wrapping_sub(0x16) < 7 || phase_type == 0x55 || phase_type == 0x30 {
            edx |= 0x200;
            let mut ax: u32 = 0x400;
            if cascade_bit7 {
                ax = u32::from(phase_type != 0x1A) << 10;
            }
            edx |= ax;
        }
    }
    edx as u16
}

/// `BeginRenderPhaseJob(phase, phase_type, wait)` without any context access.
///
/// # Safety
/// `phase` is the live title phase object (vtable with a game-core slot `+0x48`); `tls` is this
/// thread's guest TLS base; `cells` address mapped title memory.
pub unsafe fn begin_render_phase_job(cells: &PhaseCells, tls: usize, phase: usize, phase_type: u32, wait: bool) -> BeginOutcome {
    unsafe {
        let (outcome, _) = begin_phase(cells, tls, phase, phase_type, wait, None);
        outcome
    }
}

/// Shared prefix of 011F6070 and 011E1150(phase, 69..71, 0). Returns whether the ring
/// was opened by this call, so the effect owner can make its two stock access declarations.
/// `ctx` is the installed engine-state block, not a console command context.
pub(crate) unsafe fn begin_opaque_effect_phase(cells: &PhaseCells, tls: usize, phase: usize, phase_type: u32, ctx: usize) -> bool {
    unsafe { begin_phase(cells, tls, phase, phase_type, false, Some(ctx)).1 }
}

unsafe fn begin_phase(cells: &PhaseCells, tls: usize, phase: usize, phase_type: u32, wait: bool, ctx: Option<usize>) -> (BeginOutcome, bool) {
    unsafe {
        let vtable: usize = rd(phase);
        let slot48: usize = if ctx.is_some() && vtable == 0 { 0 } else { rd(vtable + 0x48) };
        // Game core virtual, stock.
        if ctx.is_none() || slot48 != 0 {
            let virtual48 = std::mem::transmute::<usize, unsafe extern "sysv64" fn(usize)>(slot48);
            virtual48(phase);
        } else {
            note("phase-vcall", "BeginRetailEffectRenderPassJob: missing phase vtable slot +72");
        }

        let phase_word: u32 = rd(phase + 12);
        let mut outcome = BeginOutcome::default();
        let phase_id = if phase_word == u32::MAX {
            u32::MAX
        } else {
            weak_hook(cells.weak_third_finish, "third-finish");
            let id: u16 = rd(cells.default_texture_id);
            if id != 0 {
                let owner: usize = rd(cells.default_texture_owner);
                // Stock reads `[owner+0x28]`; route it to the block or report it to the caller.
                if owner != 0 {
                    let record = rd::<usize>(owner + 0x28);
                    if let Some(ctx) = ctx {
                        let slot = usize::from(id >> 2);
                        let cell = ctx + 0x40 + 8 * slot;
                        if rd::<usize>(cell) != record {
                            wr(cell, record);
                            wr(ctx + 0x20, rd::<u64>(ctx + 0x20) | (1 << (id & 3)));
                            // Console release records never exist in the state block.
                            wr::<u16>(ctx + 0x6200 + 2 * slot, 0);
                        }
                    } else {
                        outcome.default_bind = Some(DefaultBind { id, record });
                    }
                }
                if ctx.is_none() {
                    note("default-texture", "BeginRenderPhaseJob: default texture slot rebind lives in the null context; native C0 bind only with a frame recording");
                }
            }
            phase_word
        };
        weak_hook(cells.weak_post_camera, "post-camera");
        let tid: u8 = tls_rd(tls, TLS_THREAD_INDEX);
        wr::<u32>(cells.phase_ids + 4 * usize::from(tid), phase_id);
        if wait {
            let flag: u8 = rd(phase + 0x755);
            if flag == 1 && map_legacy_range_to_group_class(phase_type) != 0x5B && rd::<usize>(phase + 0x760) != 0 {
                note("ticket-wait", "BeginRenderPhaseJob: sub_11E2EE0 camera ticket wait has no native effect (single serial recording)");
            }
        }
        let vtable = if ctx.is_some() { rd(phase) } else { vtable };
        let v10: u8 = if ctx.is_some() && vtable == 0 { 0 } else { rd(vtable - 17) };
        weak_hook(cells.weak_profiler, "profiler");
        tls_wr::<u8>(tls, TLS_VTABLE_FLAG, u8::from(v10 & 4 != 0));

        let opened = open_phase_ring(cells, tls, phase_type, ctx.is_some());
        (outcome, opened)
    }
}

/// Shared TLS stores of 011F9BC0 (tail of Begin) and the opaque arm of 011E1150.
unsafe fn open_phase_ring(cells: &PhaseCells, tls: usize, phase_type: u32, effect: bool) -> bool {
    unsafe {
        ensure_init_marker(tls);
        let flags: u16 = tls_rd(tls, TLS_FLAGS);
        if flags & 1 != 0 {
            return false;
        }
        let new_flags = if effect {
            ((flags & 0xC7C0 | 0x1001) & 0xF83F) | 0x40
        } else {
            let parity: i32 = rd(cells.cascade_parity);
            let byte_at = i64::from(parity ^ 1) * CASCADE_STRIDE + CASCADE_BYTE_OFFSET;
            let cascade_bit7 = rd::<u8>((cells.cascade_state as i64 + byte_at) as usize) & 0x80 != 0;
            phase_flags(phase_type, flags, cascade_bit7)
        };
        let flags_base = tls - TLS_FLAGS;
        tls_wr::<u32>(tls, TLS_RING_INDEX, u32::MAX);
        tls_wr::<u32>(tls, TLS_FLAGS_HI, 0);
        if effect {
            std::ptr::write_bytes((flags_base + 0x10) as *mut u8, 0, 0x29 - 0x10);
            std::ptr::write_bytes((flags_base + 0x30) as *mut u8, 0, 0x49 - 0x30);
        } else {
            std::ptr::write_bytes((flags_base + 0x10) as *mut u8, 0, 0x4A - 0x10);
        }
        std::ptr::write_bytes((flags_base + 0x50) as *mut u8, 0, 0x20);
        std::ptr::write_bytes((flags_base + 0x90) as *mut u8, 0, 0x20);
        tls_wr::<u64>(tls, TLS_RING_Q, if effect { 0x0000_0400_0000_0400 } else { 0x0000_0040_0000_0400 });
        tls_wr::<u32>(tls, TLS_RING_D, 0x400);
        let constant: [u8; 16] = rd(cells.ring_constant);
        tls_wr::<[u8; 16]>(tls, TLS_RING_CONST, constant);
        tls_wr::<u32>(tls, TLS_PHASE_TYPE, phase_type);
        tls_wr::<u16>(tls, TLS_FLAGS, new_flags);
        if !effect {
            note(
                "ctx-bookkeeping",
                "RegisterShadowWorkResourceAccesses: [ctx+0x12124]=1 and RecordResourceAccessBookkeeping 0023F890 act on the null context; skipped",
            );
        }
        true
    }
}

/// `if (!byte[-0x10C1]) { byte[-0x1190] &= ~1; byte[-0x10C1] = 1; }` (011F9BC4..011F9F00, 011F61F...).
unsafe fn ensure_init_marker(tls: usize) {
    unsafe {
        if tls_rd::<u8>(tls, TLS_INIT_MARKER) == 0 {
            let flags: u8 = tls_rd(tls, TLS_FLAGS);
            tls_wr::<u8>(tls, TLS_FLAGS, flags & !1);
            tls_wr::<u8>(tls, TLS_INIT_MARKER, 1);
        }
    }
}

/// A state of `EndRenderPhaseJob` that cannot be completed on the native context.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Refusal(pub &'static str);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EndRenderPhaseJob 011F61E0: {}", self.0)
    }
}

impl std::error::Error for Refusal {}

/// Close the active phase. A refusal leaves the ring and outstanding credit retryable.
///
/// # Safety
/// As [`begin_render_phase_job`].
pub unsafe fn end_render_phase_job(cells: &PhaseCells, tls: usize) -> Result<(), Refusal> {
    unsafe { end_with_context(cells, tls, thread_render_state::current) }
}

unsafe fn end_with_context(cells: &PhaseCells, tls: usize, current: impl FnOnce() -> Option<usize>) -> Result<(), Refusal> {
    unsafe {
        ensure_init_marker(tls);
        if tls_rd::<u32>(tls, TLS_PHASE_TYPE) != 0 {
            let flags: u16 = tls_rd(tls, TLS_FLAGS);
            if flags & 1 == 0 {
                tls_wr::<u32>(tls, TLS_PHASE_TYPE, 0);
            } else {
                close_ring(cells, tls, flags, current)?;
            }
        }
        // LABEL_68 tail.
        weak_hook(cells.weak_profiler, "profiler");
        tls_wr::<u8>(tls, TLS_VTABLE_FLAG, 0);
        weak_hook(cells.weak_post_camera, "post-camera");
        let tid: u8 = tls_rd(tls, TLS_THREAD_INDEX);
        wr::<u32>(cells.phase_ids + 4 * usize::from(tid), u32::MAX);
        Ok(())
    }
}

fn rollover_required(packed: u32, limit: u32, [size, start, end]: [u32; 3]) -> bool {
    let (delta, borrow) = end.overflowing_sub(start);
    let used = if borrow { delta.wrapping_add(size) } else { delta };
    ((packed >> 8) & 0xff) > (limit >> 1) || used > (size >> 1)
}

/// 0009BDC4 adds the credit and 000A934D sets bit 3. Only the installed
/// native block can attest to the packed word and circular credit window.
unsafe fn release_credit(cells: &PhaseCells, tls: usize, current: Option<usize>) -> Result<(), Refusal> {
    let ctx = current.filter(|&c| c != 0).ok_or(Refusal("missing native submission context"))?;
    if unsafe { tls_rd::<usize>(tls, TLS_CONTEXT) } != ctx {
        return Err(Refusal("submission context differs from guest TLS"));
    }
    let owner = unsafe { rd::<usize>(ctx + thread_render_state::ACCOUNTING_POINTER) };
    if owner == 0 || owner != cells.accounting_word || owner % std::mem::align_of::<AtomicU32>() != 0 {
        return Err(Refusal("invalid packed submission accounting owner"));
    }
    // 011F6728 is the locked counterpart of the title's acquisition.
    let packed = unsafe { AtomicU32::from_ptr(owner as *mut u32) };
    let after = packed.fetch_sub(SUBMISSION_CREDIT, Ordering::SeqCst).wrapping_sub(SUBMISSION_CREDIT);
    let limit = unsafe { rd(cells.accounting_limit) };
    let window = unsafe { rd(ctx + 0x12138) };
    if rollover_required(after, limit, window) {
        // The outstanding TLS flag is retained on refusal. Undo only our
        // delta so a retry cannot debit twice or overwrite concurrent changes.
        packed.fetch_add(SUBMISSION_CREDIT, Ordering::SeqCst);
        return Err(Refusal("submission pressure requires command context rollover 011F7180"));
    }
    Ok(())
}

/// Ring walk of `EndRenderPhaseJob` (flags bit 0 set, phase type non-zero).
unsafe fn close_ring(cells: &PhaseCells, tls: usize, flags: u16, current: impl FnOnce() -> Option<usize>) -> Result<(), Refusal> {
    unsafe {
        if flags & 0x10 != 0 && (tls_rd::<u64>(tls, TLS_SEG_A) != 0 || tls_rd::<u64>(tls, TLS_SEG_B) != 0) {
            return Err(Refusal("command segment refcount drop on the context (flags bit 4, cells -0x1178/-0x1158 set)"));
        }
        let base = tls - TLS_FLAGS;
        let slot = |index: u32| -> u64 { rd(base + 16 + 32 * (index as usize & 1)) };
        // First half: refuse before any write if a slot or list cell is a live console object.
        let first = tls_rd::<u32>(tls, TLS_RING_INDEX).wrapping_add(1);
        let second = first.wrapping_add(1);
        if slot(first) != 0 || slot(second) != 0 {
            return Err(Refusal("ring slot holds a console command segment"));
        }
        if tls_rd::<u64>(tls, TLS_LIST_A) != 0 || tls_rd::<u64>(tls, TLS_LIST_B) != 0 || tls_rd::<u64>(tls, TLS_LIST_C) != 0 {
            return Err(Refusal("pending command list cell (-0x1140/-0x1138/-0x1130) is set"));
        }
        if flags & 0x18 == 8 {
            release_credit(cells, tls, current())?;
        }
        // Stock stores, null-slot branches.
        let ring_const: u32 = tls_rd(tls, TLS_RING_CONST);
        let ring_const_hi: u32 = tls_rd(tls, TLS_RING_CONST_HI);
        tls_wr::<u32>(tls, TLS_RING_INDEX, second);
        tls_wr::<u32>(tls, TLS_RING_CUR_LO, ring_const);
        tls_wr::<u32>(tls, TLS_RING_CUR_HI, ring_const_hi);
        // The second half re-reads the same cells; the stores repeat with the same values.
        tls_wr::<u64>(tls, TLS_LIST_A, 0);
        tls_wr::<u64>(tls, TLS_LIST_B, 0);
        tls_wr::<u64>(tls, TLS_LIST_C, 0);
        let mut word = flags;
        if word & 8 != 0 {
            // Both the release and the bit-4 path clear bits 3 and 4.
            word = tls_rd::<u16>(tls, TLS_FLAGS) & 0xFFE7;
        }
        tls_wr::<u16>(tls, TLS_FLAGS, word & 0xFFFE);
        tls_wr::<u32>(tls, TLS_PHASE_TYPE, 0);
        Ok(())
    }
}

static REFUSAL_LOGGED: AtomicBool = AtomicBool::new(false);

/// Stop before entering a console-only path or touching an unowned context.
fn stop_on(refusal: Refusal) -> ! {
    if !REFUSAL_LOGGED.swap(true, Ordering::AcqRel) {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice render phase: {refusal}"));
    }
    std::process::abort()
}

/// Entry cut at 011F6070 (`attach_ps5_render_phase_cuts.py`): `rdi` = phase, `esi` = type,
/// `dl` = wait flag, `rcx` = image (thunk). Returns to the caller; no caller reads `rax`/`xmm0`.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread with the stock arguments.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_render_phase_job(phase: usize, phase_type: u32, wait: u32, image: usize) -> u64 {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    if tls == 0 || phase == 0 {
        sv_core::startup_guard_log::log_now("SkylineVice render phase: BeginRenderPhaseJob without guest TLS or phase object; nothing done");
        return 0;
    }
    let cells = PhaseCells::from_image(image);
    let _ = unsafe { begin_render_phase_job(&cells, tls, phase, phase_type, wait & 0xFF != 0) };
    0
}

/// Entry cut at 011F61E0: `rdi` = image (thunk). Returns to the caller (`rax` is unused).
///
/// # Safety
/// As [`skylinevice_begin_render_phase_job`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_end_render_phase_job(image: usize) -> u64 {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    if tls == 0 {
        sv_core::startup_guard_log::log_now("SkylineVice render phase: EndRenderPhaseJob without guest TLS; nothing done");
        return 0;
    }
    let cells = PhaseCells::from_image(image);
    if let Err(refusal) = unsafe { end_render_phase_job(&cells, tls) } {
        stop_on(refusal);
    }
    0
}

fn apply_phase_texture(tables: &mut sv_prim::bind_tables::BindTables, id: u16, record: usize) -> anyhow::Result<()> {
    use sv_prim::bind_tables::{Route, entries::bind_record};
    bind_record(tables, Route::GraphicsOnly, id, record)?;
    sv_core::startup_guard_log::observe_once("billboard phase texture", u64::from(id), || {
        format!("00937EBE billboard phase published graphics C0 id {id:#x} record {record:#x}")
    });
    Ok(())
}

fn publish_phase_texture(image: usize, id: u16, record: usize) -> anyhow::Result<()> {
    publish_graphics(image, "00937EBE", move |tables| apply_phase_texture(tables, id, record))
}

/// Snapshot all guest operands before enqueueing. Only the owning worker
/// applies the publication, in sequence with the other graphics operations.
pub(crate) fn publish_graphics(
    image: usize,
    site: &'static str,
    apply: impl FnOnce(&mut sv_prim::bind_tables::BindTables) -> anyhow::Result<()> + 'static,
) -> anyhow::Result<()> {
    use crate::native_mainview::services::{ArenaBindTables, job_env};
    use anyhow::{Context, ensure};
    use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};
    use sv_frame::recording_scope::{BindOwner, current_native_recording};
    use sv_frame::renderer_context::thread_context_id;
    use sv_prim::bind_tables::{ContextKey, context};

    let scope = current_native_recording();
    if let Some(active) = scope {
        ensure!(active.image == image, "{site} graphics publication crossed title images");
    }
    if job_running_on_thread() {
        let context_key = thread_context_id();
        if let Some(BindOwner::JobServices { context_key: owner }) = scope.map(|s| s.bind_owner) {
            ensure!(owner == context_key, "{site} graphics owner differs from the running worker");
        }
        // A live JobCtx already borrows these tables. Publish in order with the
        // other title binds, before the next consumer drains the job queue.
        let op = DeferredJobOp::RequiredServices(Box::new(move |services: &mut JobServices<'_>| {
            ensure!(thread_context_id() == context_key, "{site} graphics publication changed worker");
            ensure!(job_env()?.image == image, "{site} graphics publication changed job image");
            let binds = services.binds.as_deref_mut()
                .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
                .with_context(|| format!("{site} missing graphics tables in native job"))?;
            apply(&mut binds.tables)
        }));
        return defer_to_running_job(op).map_err(|_| anyhow::anyhow!("{site} render job ended before texture bind"));
    }
    // Outside a job, use only a previously registered graphics owner. A
    // compute-item generation or a synthetic title address cannot serve this bind.
    let active = scope.with_context(|| format!("{site} missing native graphics recording scope"))?;
    ensure!(active.bind_owner == BindOwner::ActiveFrame && active.owner == thread_context_id(),
        "{site} missing active graphics owner on this worker");
    let key = ContextKey::native(u64::from(active.owner)).with_context(|| format!("{site} no registered graphics context key"))?;
    context::with_existing(key, apply)
        .with_context(|| format!("{site} no registered graphics tables for active worker"))?
}

/// Inlined CPU array producers in 001A8C70. Return 0 for stock replay,
/// 1 for a native slot publication and 2 for an invalid native range.
///
/// # Safety
/// The installer supplies the owning thread's context, C0 slot and a CPU
/// source that remains live through consumption of the binding.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_phase_bind_structured(ctx: usize, slot: u32, ptr: usize, count: u32, stride: u32) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("001A8C70 phase structured CPU array", || {
        unsafe { sv_prim::startup_ctx_inline_buffer::publish_structured(ctx, slot, ptr, count, stride) }.map(u32::from)
    }).unwrap_or(2)
}

/// BillboardDepthRenderPhase_Slot9, primary-null arm at 00937EBE. The
/// companion is handled by the original continuation. A null record clears C0.
///
/// # Safety
/// The installer supplies the gated semantic and live title view identity on the
/// owning worker. The view must remain live through the job's bind consumers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_phase_bind_texture(id: u32, record: usize, image: usize) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("00937EBE billboard phase texture", || {
        publish_phase_texture(image, id as u16, record)?;
        Ok(1)
    }).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_texture_publish_and_clear_leave_the_compute_companion_intact() {
        use sv_prim::bind_tables::{BindTables, Route, SlotClass, entries::bind_record};
        let mut tables = BindTables::new(true);
        bind_record(&mut tables, Route::ComputeOnly, 0x7dc, 0x4444).unwrap();
        for record in [0x10A1_60F2_770usize, 0] {
            apply_phase_texture(&mut tables, 0x7dc, record).unwrap();
            assert_eq!(tables.gfx.get(SlotClass::C0, 0x1f7).unwrap().word(), record);
            assert_eq!(tables.domain(true).unwrap().get(SlotClass::C0, 0x1f7).unwrap().word(), 0x4444);
        }
    }

    #[test]
    fn phase_texture_drains_in_job_order_and_refuses_a_missing_owner() {
        use crate::native_mainview::services::{ArenaBindTables, JobEnv, with_job_env};
        use sv_frame::frame_graph::{EngineGlobals, JobCtx, JobKey, JobRef, JobServices, RangeRecorder};
        use sv_prim::bind_tables::SlotClass;

        std::thread::spawn(|| {
            let image = 0x4000_0000;
            assert!(publish_phase_texture(image, 0x7dc, 0x7777).is_err());
            with_job_env(JobEnv { image, tls: 0 }, || {
                let mut arena = ArenaBindTables::new(true);
                let gates = EngineGlobals::default();
                let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
                let job = JobRef { fn_va: 0x0093_7EBE, job_type: 1, argument: 0, flags: 1, serial: 3 };
                let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 1 }, &gates, &mut ranges)
                    .with_services(JobServices { declare: None, binds: Some(&mut arena), constants: None });
                for record in [0x5555, 0] {
                    publish_phase_texture(image, 0x7dc, 0x3333).unwrap();
                    publish_phase_texture(image, 0x7dc, record).unwrap();
                    ctx.sync_deferred();
                    assert!(ctx.take_deferred_failure().is_none());
                    let tables = &ctx.binds::<ArenaBindTables>().unwrap().tables;
                    assert_eq!(tables.gfx.get(SlotClass::C0, 0x1f7).unwrap().word(), record);
                }
                ctx.end_job();
            });
        }).join().unwrap();
    }

    const BLOCK: usize = 0x2000;
    const TLS_AT: usize = 0x1800;

    struct Rig {
        mem: Vec<u64>,
        cells: PhaseCells,
        tls: usize,
        phase: usize,
    }

    thread_local! {
        /// Phase objects the game-core virtual `+0x48` was called with on this (test) thread.
        static VIRTUAL_CALLS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe extern "sysv64" fn virtual48(phase: usize) {
        VIRTUAL_CALLS.with(|calls| calls.borrow_mut().push(phase));
    }

    // Offsets of the synthetic title cells and objects inside the block.
    const PHASE_IDS: usize = 0x100;
    const TEX_ID: usize = 0x140;
    const TEX_OWNER: usize = 0x148;
    const WEAK: usize = 0x150; // three consecutive qwords
    const RING_CONST: usize = 0x180;
    const CASCADE_STATE: usize = 0x200;
    const CASCADE_PARITY: usize = 0x1F0;
    const OWNER_OBJ: usize = 0x300;
    const PHASE_OBJ: usize = 0x400;
    const VTABLE: usize = 0x600; // vtable ptr; [vtbl-17] byte, [vtbl+0x48] slot

    impl Rig {
        fn new() -> Self {
            let mem = vec![0u64; BLOCK / 8 * 4];
            let base = mem.as_ptr() as usize;
            let mut rig = Self {
                cells: PhaseCells {
                    phase_ids: base + PHASE_IDS,
                    default_texture_id: base + TEX_ID,
                    default_texture_owner: base + TEX_OWNER,
                    weak_third_finish: base + WEAK,
                    weak_post_camera: base + WEAK + 8,
                    weak_profiler: base + WEAK + 16,
                    ring_constant: base + RING_CONST,
                    // The cascade byte sits at state + 0x3360*(parity^1) + 0x61B0; parity 1 -> state + 0x61B0.
                    cascade_state: base + CASCADE_STATE - 0x61B0,
                    cascade_parity: base + CASCADE_PARITY,
                    accounting_word: base + 0x1A0,
                    accounting_limit: base + 0x1A4,
                },
                tls: base + BLOCK + TLS_AT,
                phase: base + PHASE_OBJ,
                mem,
            };
            // parity 1: (1 ^ 1) = 0 -> state + 0x61B0 = CASCADE_STATE.
            rig.put(CASCADE_PARITY, 1i32);
            rig.put(PHASE_OBJ, (rig.base() + VTABLE) as u64);
            rig.put(VTABLE + 0x48, virtual48 as *const () as usize as u64);
            rig.put(VTABLE - 17, 0u8);
            rig.put(PHASE_OBJ + 12, 0x42u32);
            rig.put_tls(324, 3u8);
            let constant: [u8; 16] = std::array::from_fn(|i| 0xA0 + i as u8);
            rig.put(RING_CONST, constant);
            rig
        }
        fn base(&self) -> usize {
            self.mem.as_ptr() as usize
        }
        fn put<T: Copy>(&mut self, off: usize, v: T) {
            unsafe { wr(self.base() + off, v) }
        }
        fn put_tls<T: Copy>(&mut self, n: usize, v: T) {
            unsafe { tls_wr(self.tls, n, v) }
        }
        fn tls<T: Copy>(&self, n: usize) -> T {
            unsafe { tls_rd(self.tls, n) }
        }
        fn phase_id(&self, tid: usize) -> u32 {
            unsafe { rd(self.cells.phase_ids + 4 * tid) }
        }
        fn begin(&self, ty: u32, wait: bool) -> BeginOutcome {
            unsafe { begin_render_phase_job(&self.cells, self.tls, self.phase, ty, wait) }
        }
        fn end(&self) -> Result<(), Refusal> {
            unsafe { end_render_phase_job(&self.cells, self.tls) }
        }
    }

    #[test]
    fn group_class_matches_stock_table() {
        assert_eq!(map_legacy_range_to_group_class(35), 83);
        assert_eq!(map_legacy_range_to_group_class(70), 83);
        assert_eq!(map_legacy_range_to_group_class(44), 88);
        assert_eq!(map_legacy_range_to_group_class(45), 87);
        assert_eq!(map_legacy_range_to_group_class(48), 85);
        assert_eq!(map_legacy_range_to_group_class(84), 84);
        assert_eq!(map_legacy_range_to_group_class(86), 86);
        assert_eq!(map_legacy_range_to_group_class(25), 85);
        assert_eq!(map_legacy_range_to_group_class(18), 86);
        assert_eq!(map_legacy_range_to_group_class(21), 84);
        assert_eq!(map_legacy_range_to_group_class(41), 89);
        assert_eq!(map_legacy_range_to_group_class(89), 89);
        assert_eq!(map_legacy_range_to_group_class(1), 91);
    }

    #[test]
    fn flags_follow_011f9bc0() {
        // Types 12..14 and 74 clear bit 0 (74 is in the 65..82 range: 0x40); everything else sets it.
        assert_eq!(phase_flags(12, 0x0001, false), 0x1000);
        assert_eq!(phase_flags(74, 0x0000, false), 0x1040);
        assert_eq!(phase_flags(45, 0x0000, false), 0x1001);
        assert_eq!(phase_flags(36, 0x0000, false), 0x1001);
        // 65: bit 6 from the 65..82 range.
        assert_eq!(phase_flags(65, 0x0000, false), 0x1041);
        assert_eq!(phase_flags(35, 0x0000, false), 0x1041);
        // 21: bit 8, no 0x200, no ax.
        assert_eq!(phase_flags(21, 0x0000, false), 0x1101);
        // 22: 0x200 plus ax=0x400 without cascade; with cascade bit 7: (type != 26) << 10.
        assert_eq!(phase_flags(22, 0x0000, false), 0x1601);
        assert_eq!(phase_flags(22, 0x0000, true), 0x1601);
        assert_eq!(phase_flags(26, 0x0000, true), 0x1201);
        assert_eq!(phase_flags(26, 0x0000, false), 0x1601);
        // 48 and 85 take the 0x200 path; 49 (bit clear in the mask) does not enter it.
        assert_eq!(phase_flags(48, 0x0000, false), 0x1601);
        assert_eq!(phase_flags(85, 0x0000, false), 0x1601);
        assert_eq!(phase_flags(49, 0x0000, false), 0x1001);
        // Retained bits of the old word: only those in 0xC7C1 & 0xF83F survive.
        assert_eq!(phase_flags(45, 0xFFFF, false), 0x1001 | (0xFFFF & 0xC7C1 & 0xF83F & !0x1000));
    }

    #[test]
    fn begin_replays_stock_stores_type_45() {
        let mut rig = Rig::new();
        rig.put_tls(4289, 1u8);
        rig.put(TEX_ID, 0x0014u16);
        rig.put(TEX_OWNER, (rig.base() + OWNER_OBJ) as u64);
        rig.put(OWNER_OBJ + 0x28, 0xCAFE_0000u64);
        rig.put(VTABLE - 17, 0x04u8);
        // Garbage that 011F9BC0 must clear.
        rig.put_tls(4472, 0u64);
        rig.put_tls(4480, 0xFFFF_FFFFu32);
        rig.put_tls(4384, 0u128);
        let outcome = rig.begin(45, true);
        assert_eq!(outcome.default_bind, Some(DefaultBind { id: 0x14, record: 0xCAFE_0000 }));
        assert_eq!(VIRTUAL_CALLS.with(|calls| calls.borrow().clone()), vec![rig.phase]);
        assert_eq!(rig.phase_id(3), 0x42);
        assert_eq!(rig.tls::<u8>(4796), 1);
        assert_eq!(rig.tls::<u16>(4496), 0x1001);
        assert_eq!(rig.tls::<u32>(4492), u32::MAX);
        assert_eq!(rig.tls::<u32>(4488), 0);
        assert_eq!(rig.tls::<u32>(4320), 45);
        assert_eq!(rig.tls::<u64>(4368), 0x0000_0040_0000_0400);
        assert_eq!(rig.tls::<u32>(4360), 0x400);
        let constant: [u8; 16] = std::array::from_fn(|i| 0xA0 + i as u8);
        assert_eq!(rig.tls::<[u8; 16]>(4384), constant);
        assert_eq!(rig.tls::<u64>(4480), 0);
    }

    #[test]
    fn begin_with_minus_one_phase_skips_texture_rebind() {
        let mut rig = Rig::new();
        rig.put(PHASE_OBJ + 12, u32::MAX);
        rig.put(TEX_ID, 0x14u16);
        rig.put(TEX_OWNER, (rig.base() + OWNER_OBJ) as u64);
        let outcome = rig.begin(36, false);
        assert_eq!(outcome.default_bind, None);
        assert_eq!(rig.phase_id(3), u32::MAX);
        assert_eq!(rig.tls::<u8>(4796), 0);
    }

    #[test]
    fn begin_while_phase_open_changes_nothing_in_the_ring_state() {
        let mut rig = Rig::new();
        rig.put_tls(4289, 1u8);
        rig.put_tls(4496, 0x1001u16);
        rig.put_tls(4320, 7u32);
        rig.put_tls(4492, 5u32);
        rig.begin(45, false);
        assert_eq!(rig.tls::<u32>(4320), 7);
        assert_eq!(rig.tls::<u32>(4492), 5);
        assert_eq!(rig.tls::<u16>(4496), 0x1001);
    }

    #[test]
    fn uninitialised_marker_is_set_and_clears_bit_zero_first() {
        let mut rig = Rig::new();
        rig.put_tls(4496, 0x0001u16);
        rig.begin(45, false);
        assert_eq!(rig.tls::<u8>(4289), 1);
        // The old bit 0 was cleared before the check, so the stores ran.
        assert_eq!(rig.tls::<u32>(4320), 45);
    }

    #[test]
    fn begin_then_end_restores_the_idle_state() {
        let rig = Rig::new();
        rig.begin(45, true);
        assert_eq!(rig.tls::<u16>(4496) & 1, 1);
        rig.end().unwrap();
        assert_eq!(rig.tls::<u16>(4496) & 1, 0);
        assert_eq!(rig.tls::<u32>(4320), 0);
        assert_eq!(rig.tls::<u8>(4796), 0);
        assert_eq!(rig.phase_id(3), u32::MAX);
        // Two ring index increments, current-list cells copied from the constant.
        assert_eq!(rig.tls::<u32>(4492), 1);
        assert_eq!(rig.tls::<u32>(4392), 0xA3A2_A1A0);
        assert_eq!(rig.tls::<u32>(4380), 0xAB_AA_A9_A8);
    }

    #[test]
    fn end_without_open_phase_only_runs_the_tail() {
        let mut rig = Rig::new();
        rig.put_tls(4289, 1u8);
        rig.put_tls(4796, 1u8);
        rig.put_tls(4492, 9u32);
        rig.phase_ids_set(3, 77);
        rig.end().unwrap();
        assert_eq!(rig.tls::<u8>(4796), 0);
        assert_eq!(rig.tls::<u32>(4492), 9);
        assert_eq!(rig.phase_id(3), u32::MAX);
    }

    #[test]
    fn end_with_bit_zero_clear_just_resets_the_type() {
        let mut rig = Rig::new();
        rig.put_tls(4289, 1u8);
        rig.put_tls(4320, 12u32);
        rig.put_tls(4496, 0x1000u16);
        rig.put_tls(4492, 9u32);
        rig.end().unwrap();
        assert_eq!(rig.tls::<u32>(4320), 0);
        assert_eq!(rig.tls::<u32>(4492), 9);
    }

    #[test]
    fn end_refuses_a_console_ring_slot_without_writing() {
        let mut rig = Rig::new();
        rig.begin(45, false);
        // Index after +1 is 0 -> slot 0; plant a segment pointer there.
        rig.put_tls(4480, 0x1234_5678u64);
        let before = rig.tls::<u16>(4496);
        assert!(rig.end().is_err());
        assert_eq!(rig.tls::<u16>(4496), before);
        assert_eq!(rig.tls::<u32>(4320), 45);
        assert_eq!(rig.tls::<u32>(4492), u32::MAX);
    }

    #[test]
    fn end_refuses_pending_lists_missing_credit_owner_and_segment_cells() {
        let mut rig = Rig::new();
        rig.begin(45, false);
        rig.put_tls(4416, 1u64);
        assert!(rig.end().is_err());
        rig.put_tls(4416, 0u64);
        rig.put_tls(4496, 0x1009u16);
        assert!(rig.end().is_err(), "credit release without an installed context");
        rig.put_tls(4496, 0x1011u16);
        rig.put_tls(4472, 5u64);
        assert!(rig.end().is_err(), "bit 4 with a live segment");
        rig.put_tls(4472, 0u64);
        rig.end().unwrap();
        assert_eq!(rig.tls::<u16>(4496) & 1, 0, "bit 0 cleared; bit 4 stays when bit 3 is clear");
    }

    #[test]
    fn pressure_tests_are_unsigned_strict_and_wrap_on_borrow() {
        assert!(!rollover_required(0xFFFF_00FF, 0, [0, 0, 0]));
        assert!(!rollover_required(0xFFFF_03FF, 7, [9, 7, 2]));
        assert!(rollover_required(0xFFFF_04FF, 7, [9, 7, 2]));
        assert!(rollover_required(0, 0, [9, 7, 3]));
        assert!(!rollover_required(0, 0, [8, 1, 5]));
        assert!(rollover_required(0, 0, [8, 1, 6]));
        assert!(rollover_required(0, 0, [0, 0, 4]));
        assert!(rollover_required(0, 0, [8, 10, 0]));
    }

    fn credit_fixture() -> (Rig, Vec<u64>) {
        let mut rig = Rig::new();
        rig.begin(71, false);
        rig.put_tls(TLS_FLAGS, 0x1049u16);
        let mut context = vec![0u64; 0x12148 / 8];
        context[thread_render_state::ACCOUNTING_POINTER / 8] = rig.cells.accounting_word as u64;
        rig.put_tls(TLS_CONTEXT, context.as_ptr() as usize);
        rig.put(0x1A0, 0x0B55_03A5u32);
        rig.put(0x1A4, 6u32);
        (rig, context)
    }

    #[test]
    fn matched_release_preserves_packed_bits_and_clears_phase_once() {
        let (rig, context) = credit_fixture();
        let ctx = context.as_ptr() as usize;
        unsafe {
            end_with_context(&rig.cells, rig.tls, || Some(ctx)).unwrap();
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0755_03A5);
            assert_eq!(rig.tls::<u16>(TLS_FLAGS), 0x1040);
            assert_eq!(rig.tls::<u32>(TLS_PHASE_TYPE), 0);
            assert_eq!(rig.tls::<u32>(TLS_RING_INDEX), 1);
            assert_eq!(rig.phase_id(3), u32::MAX);
            end_with_context(&rig.cells, rig.tls, || unreachable!()).unwrap();
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0755_03A5);
        }
    }

    #[test]
    fn release_checks_tls_and_accounting_owner_before_debit() {
        let (rig, mut context) = credit_fixture();
        let ctx = context.as_ptr() as usize;
        unsafe {
            assert!(end_with_context(&rig.cells, rig.tls, || None).is_err());
            assert!(end_with_context(&rig.cells, rig.tls, || Some(ctx + 8)).is_err());
            context[thread_render_state::ACCOUNTING_POINTER / 8] += 4;
            assert!(end_with_context(&rig.cells, rig.tls, || Some(ctx)).is_err());
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0B55_03A5);
            assert_eq!(rig.tls::<u16>(TLS_FLAGS), 0x1049);
            assert_eq!(rig.tls::<u32>(TLS_RING_INDEX), u32::MAX);
        }
    }

    #[test]
    fn pressure_refusal_and_retry_release_only_one_credit() {
        let (mut rig, mut context) = credit_fixture();
        let ctx = context.as_ptr() as usize;
        rig.put(0x1A4, 5u32);
        unsafe {
            let end = || end_with_context(&rig.cells, rig.tls, || Some(ctx));
            assert!(end().unwrap_err().0.contains("011F7180"));
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0B55_03A5);
            wr(rig.cells.accounting_limit, 6u32);
            context[0x12140 / 8] = 4;
            assert!(end().unwrap_err().0.contains("011F7180"));
            assert_eq!(rig.tls::<u16>(TLS_FLAGS), 0x1049);
            assert_eq!(rig.tls::<u32>(TLS_RING_INDEX), u32::MAX);
            assert_eq!(rig.tls::<u32>(TLS_PHASE_TYPE), 71);
            context[0x12140 / 8] = 0;
            end().unwrap();
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0755_03A5);
            assert_eq!(rig.tls::<u16>(TLS_FLAGS), 0x1040);
        }
    }

    #[test]
    fn segment_flag_skips_credit_release_and_clears_both_bits() {
        let (mut rig, _context) = credit_fixture();
        rig.put_tls(TLS_FLAGS, 0x1059u16);
        unsafe {
            end_with_context(&rig.cells, rig.tls, || unreachable!()).unwrap();
            assert_eq!(rd::<u32>(rig.cells.accounting_word), 0x0B55_03A5);
            assert_eq!(rig.tls::<u16>(TLS_FLAGS), 0x1040);
        }
    }

    impl Rig {
        fn phase_ids_set(&mut self, tid: usize, v: u32) {
            unsafe { wr(self.cells.phase_ids + 4 * tid, v) }
        }
    }
}
