//! Per-job prologue cut of the render-job consumer (r403): export for the
//! PROLOGUE thunk in `tools/title-startup/installers/frame/attach_ps5_frame_graph_jobs.py`.
//!
//! `FrameMarkerWorkerThreadEntry` 08BD10E0, after popping a record (`r12`),
//! runs 08BD1FD1..08BD23B0 before the job call: it loads the renderer context
//! `r14 = [fs:0]-0x28` (null natively, `docs/design/renderer-context.md`) and
//! resets it, interleaved with a few game-visible stores. With native jobs armed
//! (bit 0 of `skylinevice_native_jobs_enabled`) the thunk at 08BD1FE9 (after the
//! converter TLS shim and the weak-hook compare, which it replicates) calls
//! [`skylinevice_render_job_prologue`], which replays only those stores in stock
//! order, then sets `rax = fs base`, `rbx = 0E3D1BE0`, `r14 = [fs:0]-0x28` as
//! stock leaves them and enters the existing dispatch cut at 08BD23B0.
//!
//! Replayed (class b), in stock order, with the native renderer standing in for
//! the primary context (the `test r14,r14` at 08BD200B is the "context present"
//! arm; the native `JobCtx::reset_for_job` owns the context reset):
//!
//! | ELF | effect |
//! |---|---|
//! | 08BD2035 | `byte [0E63A7E0 + idx] = 1`, `idx = u8 TLS[-0x144] + u8 TLS[-0x3F8]` |
//! | 08BD2052 / 08BD2584 | slot loop over `[0E3D1C28]` entries of 0E3D1BE0 (stride 0x18) |
//! | 08BD2097 | `or qword [C+0x20], 1<<40`, `C = TLS[-0x3F0]` when nonnull |
//! | 08BD20C2 | `byte [0E63A7E0 + idx + 0xC] = 1` (C nonnull) |
//! | 08BD20E0 / 08BD25D1 | second slot loop (C nonnull) |
//! | 08BD211C | `or qword [C+0x20], 1<<40` (C nonnull) |
//! | 08BD2379/2383/238A | `TLS[-0x410] = 0 (u32)`, `TLS[-0x40C] = 0 (u8)`, `TLS[-0x408] = 0 (u64)` |
//! | 08BD23A5 | `TLS[-0x20] = 0 (u64)` |
//!
//! Skipped: every load/store through the primary context (`r14`, `rcx`/`rdx`
//! at 08BD208A/08BD2118), the post-job callback slots 0E758020/28 (they only
//! feed `+0x121A0` of a context) and the context reset 08BD2170..08BD2361.
//!
//! Status: 1 = replayed, continue at 08BD23B0; 0 = run the stock prologue
//! (disarmed, or a weak profiling hook cell 0A3E9D68/0A3E9CC0 is live: its
//! `call` cannot be replayed here); 2 = named stop.

use std::sync::atomic::{AtomicBool, Ordering};

use sv_frame::frame_graph::gates::PE_BIAS;

use crate::startup_frame_graph_jobs::skylinevice_native_jobs_enabled;

/// `RenderJobWorkerContextBusyBytes` (0E63A7E0): one byte per context index.
pub(crate) const BUSY_BYTES: u32 = 0x0E63_A7E0;
/// `RenderJobWorkerSlotTable` (0E3D1BE0): entries of 0x18 bytes, count at 0E3D1C28.
pub(crate) const SLOT_TABLE: u32 = 0x0E3D_1BE0;
pub(crate) const SLOT_COUNT: u32 = 0x0E3D_1C28;
pub(crate) const SLOT_STRIDE: u32 = 0x18;
/// Per-entry inner count (`[entry+0x14]`) of the all-slots arm (TLS[-0x3F8] == 0).
pub(crate) const SLOT_INNER_COUNT: u32 = 0x14;
/// Weak profiling hook cells tested at 08BD1FDA and 08BD2368.
pub(crate) const WEAK_HOOK_BEGIN: u32 = 0x0A3E_9D68;
pub(crate) const WEAK_HOOK_RESET: u32 = 0x0A3E_9CC0;
/// Bit 40 ORed into `+0x20` of the companion context.
pub(crate) const COMPANION_FLAG: u64 = 0x100_0000_0000;

/// TLS offsets below the guest fs base.
pub(crate) mod tls {
    pub const ORDINAL: usize = 0x144;
    pub const MODE: usize = 0x3F8;
    pub const COMPANION: usize = 0x3F0;
    pub const RESET_DWORD: usize = 0x410;
    pub const RESET_BYTE: usize = 0x40C;
    pub const RESET_QWORD: usize = 0x408;
    pub const SCOPE: usize = 0x20;
}

/// Memory the prologue touches: title globals by ELF VA, guest TLS by offset
/// below the fs base, and the companion context by address.
pub(crate) trait PrologueMem {
    fn global_i32(&self, va: u32) -> i32;
    fn global_u64(&self, va: u32) -> u64;
    fn set_global_u8(&mut self, va: u32, value: u8);
    fn set_global_u32(&mut self, va: u32, value: u32);
    fn tls_u8(&self, below: usize) -> u8;
    fn tls_u64(&self, below: usize) -> u64;
    fn set_tls_u8(&mut self, below: usize, value: u8);
    fn set_tls_u32(&mut self, below: usize, value: u32);
    fn set_tls_u64(&mut self, below: usize, value: u64);
    fn or_u64(&mut self, address: u64, bits: u64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prologue {
    /// A weak profiling hook is live; the stock prologue must run.
    Stock,
    Replayed,
}

/// 08BD2048..08BD2069 (`mode != 0`) or 08BD2566..08BD25AC (`mode == 0`).
fn reset_slots<M: PrologueMem>(mem: &mut M, mode: u8, idx: u64) {
    let mut count = mem.global_i32(SLOT_COUNT);
    if count <= 0 {
        return;
    }
    let mut k: i64 = 0;
    if mode != 0 {
        // One dword per entry at entry + 4*idx; the count is re-read every iteration.
        loop {
            let at = SLOT_TABLE as u64 + 4 * idx + SLOT_STRIDE as u64 * k as u64;
            mem.set_global_u32(at as u32, u32::MAX);
            k += 1;
            if k >= mem.global_i32(SLOT_COUNT) as i64 {
                break;
            }
        }
    } else {
        // Every inner dword of every entry ([entry+0x14] of them).
        loop {
            let entry = SLOT_TABLE + SLOT_STRIDE * k as u32;
            if mem.global_i32(entry + SLOT_INNER_COUNT) > 0 {
                let mut j: i64 = 0;
                loop {
                    mem.set_global_u32(entry + 4 * j as u32, u32::MAX);
                    j += 1;
                    if j >= mem.global_i32(entry + SLOT_INNER_COUNT) as i64 {
                        break;
                    }
                }
                count = mem.global_i32(SLOT_COUNT);
            }
            k += 1;
            if k >= count as i64 {
                break;
            }
        }
    }
}

/// Game-visible stores of 08BD1FD1..08BD23B0 in stock order (primary context
/// owned by the native renderer).
pub(crate) fn replay<M: PrologueMem>(mem: &mut M) -> Prologue {
    if mem.global_u64(WEAK_HOOK_BEGIN) != 0 || mem.global_u64(WEAK_HOOK_RESET) != 0 {
        return Prologue::Stock;
    }
    let companion = mem.tls_u64(tls::COMPANION); // 08BD2004
    // 08BD2024..08BD2069
    let mode = mem.tls_u8(tls::MODE);
    let idx = mem.tls_u8(tls::ORDINAL) as u64 + mode as u64;
    mem.set_global_u8(BUSY_BYTES + idx as u32, 1);
    reset_slots(mem, mode, idx);
    // 08BD206B..08BD208A: primary context +0x20 (skipped).
    if companion != 0 {
        mem.or_u64(companion + 0x20, COMPANION_FLAG); // 08BD2097
        // 08BD20A1..08BD20F7
        let mode = mem.tls_u8(tls::MODE);
        let idx = mem.tls_u8(tls::ORDINAL) as u64 + mode as u64;
        mem.set_global_u8(BUSY_BYTES + idx as u32 + 0xC, 1);
        reset_slots(mem, mode, idx);
        // 08BD2118 primary context (skipped); 08BD211C companion.
        mem.or_u64(companion + 0x20, COMPANION_FLAG);
    }
    // 08BD2120..08BD2361: callback slots and context reset (skipped).
    mem.set_tls_u32(tls::RESET_DWORD, 0); // 08BD2379
    mem.set_tls_u8(tls::RESET_BYTE, 0); // 08BD2383
    mem.set_tls_u64(tls::RESET_QWORD, 0); // 08BD238A
    mem.set_tls_u64(tls::SCOPE, 0); // 08BD23A5
    Prologue::Replayed
}

/// Live title image and guest TLS.
struct Live {
    image: usize,
    tls: usize,
}

impl Live {
    fn global(&self, va: u32) -> usize {
        self.image + va as usize + PE_BIAS
    }
}

impl PrologueMem for Live {
    fn global_i32(&self, va: u32) -> i32 {
        unsafe { (self.global(va) as *const i32).read_unaligned() }
    }
    fn global_u64(&self, va: u32) -> u64 {
        unsafe { (self.global(va) as *const u64).read_unaligned() }
    }
    fn set_global_u8(&mut self, va: u32, value: u8) {
        unsafe { (self.global(va) as *mut u8).write_volatile(value) }
    }
    fn set_global_u32(&mut self, va: u32, value: u32) {
        unsafe { (self.global(va) as *mut u32).write_unaligned(value) }
    }
    fn tls_u8(&self, below: usize) -> u8 {
        unsafe { ((self.tls - below) as *const u8).read() }
    }
    fn tls_u64(&self, below: usize) -> u64 {
        unsafe { ((self.tls - below) as *const u64).read_unaligned() }
    }
    fn set_tls_u8(&mut self, below: usize, value: u8) {
        unsafe { ((self.tls - below) as *mut u8).write(value) }
    }
    fn set_tls_u32(&mut self, below: usize, value: u32) {
        unsafe { ((self.tls - below) as *mut u32).write_unaligned(value) }
    }
    fn set_tls_u64(&mut self, below: usize, value: u64) {
        unsafe { ((self.tls - below) as *mut u64).write_unaligned(value) }
    }
    fn or_u64(&mut self, address: u64, bits: u64) {
        // Stock `or qword [rax+0x20], rdx` is a plain RMW (no lock prefix).
        let at = address as *mut u64;
        unsafe { at.write_unaligned(at.read_unaligned() | bits) }
    }
}

static LOGGED_FIRST: AtomicBool = AtomicBool::new(false);
static LOGGED_STOCK: AtomicBool = AtomicBool::new(false);

/// Replaces the per-job context prologue 08BD1FD1..08BD23B0 when native jobs are armed.
///
/// # Safety
/// `image` is the mapped title image; called on the consumer thread with its guest TLS.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_render_job_prologue(image: *const u8) -> u32 {
    if skylinevice_native_jobs_enabled.load(Ordering::Acquire) & 1 == 0 {
        return 0;
    }
    if image.is_null() {
        eprintln!("SkylineVice frame graph: render-job prologue without image");
        return 2;
    }
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image as usize) };
    if tls == 0 {
        eprintln!("SkylineVice frame graph: render-job prologue without guest TLS");
        return 2;
    }
    let mut live = Live { image: image as usize, tls };
    match replay(&mut live) {
        Prologue::Replayed => {
            if !LOGGED_FIRST.swap(true, Ordering::Relaxed) {
                let ctx = live.tls_u64(0x28);
                let companion = live.tls_u64(tls::COMPANION);
                eprintln!(
                    "SkylineVice frame graph: render-job prologue native (08BD1FE9 -> 08BD23B0), \
                     context {ctx:#x} companion {companion:#x} ordinal {} mode {}",
                    live.tls_u8(tls::ORDINAL),
                    live.tls_u8(tls::MODE)
                );
            }
            1
        }
        Prologue::Stock => {
            if !LOGGED_STOCK.swap(true, Ordering::Relaxed) {
                eprintln!(
                    "SkylineVice frame graph: render-job prologue runs stock: weak hook cell 0A3E9D68 {:#x} / 0A3E9CC0 {:#x} is live",
                    live.global_u64(WEAK_HOOK_BEGIN),
                    live.global_u64(WEAK_HOOK_RESET)
                );
            }
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Sparse synthetic image: byte-addressed globals, TLS bytes below the base, and
    /// a companion context at an arbitrary address.
    #[derive(Default)]
    struct Synthetic {
        globals: HashMap<u32, u8>,
        tls: HashMap<usize, u8>,
        heap: HashMap<u64, u8>,
        writes: Vec<String>,
    }

    impl Synthetic {
        fn get(map: &HashMap<u32, u8>, va: u32, n: u32) -> u64 {
            (0..n).fold(0, |acc, i| acc | (*map.get(&(va + i)).unwrap_or(&0) as u64) << (8 * i))
        }
        fn put_global(&mut self, va: u32, value: u64, n: u32) {
            for i in 0..n {
                self.globals.insert(va + i, (value >> (8 * i)) as u8);
            }
        }
        fn tls_get(&self, below: usize, n: usize) -> u64 {
            (0..n).fold(0, |acc, i| acc | (*self.tls.get(&(below - i)).unwrap_or(&0) as u64) << (8 * i))
        }
        fn tls_put(&mut self, below: usize, value: u64, n: usize) {
            for i in 0..n {
                self.tls.insert(below - i, (value >> (8 * i)) as u8);
            }
        }
        fn heap_u64(&self, at: u64) -> u64 {
            (0..8).fold(0, |acc, i| acc | (*self.heap.get(&(at + i)).unwrap_or(&0) as u64) << (8 * i))
        }
    }

    impl Synthetic {
        fn global_u8(&self, va: u32) -> u8 {
            Self::get(&self.globals, va, 1) as u8
        }
    }

    impl PrologueMem for Synthetic {
        fn global_i32(&self, va: u32) -> i32 {
            Self::get(&self.globals, va, 4) as u32 as i32
        }
        fn global_u64(&self, va: u32) -> u64 {
            Self::get(&self.globals, va, 8)
        }
        fn set_global_u8(&mut self, va: u32, value: u8) {
            self.writes.push(format!("g8 {va:08X}={value}"));
            self.put_global(va, value as u64, 1);
        }
        fn set_global_u32(&mut self, va: u32, value: u32) {
            self.writes.push(format!("g32 {va:08X}={value:#x}"));
            self.put_global(va, value as u64, 4);
        }
        fn tls_u8(&self, below: usize) -> u8 {
            self.tls_get(below, 1) as u8
        }
        fn tls_u64(&self, below: usize) -> u64 {
            self.tls_get(below, 8)
        }
        fn set_tls_u8(&mut self, below: usize, value: u8) {
            self.writes.push(format!("t8 -{below:#x}={value}"));
            self.tls_put(below, value as u64, 1);
        }
        fn set_tls_u32(&mut self, below: usize, value: u32) {
            self.writes.push(format!("t32 -{below:#x}={value}"));
            self.tls_put(below, value as u64, 4);
        }
        fn set_tls_u64(&mut self, below: usize, value: u64) {
            self.writes.push(format!("t64 -{below:#x}={value}"));
            self.tls_put(below, value, 8);
        }
        fn or_u64(&mut self, address: u64, bits: u64) {
            self.writes.push(format!("or {address:#x}|={bits:#x}"));
            let value = self.heap_u64(address) | bits;
            for i in 0..8 {
                self.heap.insert(address + i, (value >> (8 * i)) as u8);
            }
        }
    }

    fn image(ordinal: u8, mode: u8, count: i32) -> Synthetic {
        let mut s = Synthetic::default();
        s.tls_put(tls::ORDINAL, ordinal as u64, 1);
        s.tls_put(tls::MODE, mode as u64, 1);
        s.tls_put(0x28, 0, 8); // primary context: null natively, never touched
        s.put_global(SLOT_COUNT, count as u32 as u64, 4);
        // TLS words the prologue clears.
        s.tls_put(tls::RESET_DWORD, 0xdead_beef, 4);
        s.tls_put(tls::RESET_BYTE, 0x77, 1);
        s.tls_put(tls::RESET_QWORD, u64::MAX, 8);
        s.tls_put(tls::SCOPE, 0x1234, 8);
        s
    }

    #[test]
    fn busy_byte_and_indexed_slot_loop() {
        let mut s = image(3, 1, 3);
        assert_eq!(replay(&mut s), Prologue::Replayed);
        // idx = 3 + 1
        assert_eq!(s.global_u8(BUSY_BYTES + 4), 1);
        assert_eq!(s.global_u8(BUSY_BYTES + 4 + 0xC), 0, "no companion: no second busy byte");
        for k in 0..3 {
            assert_eq!(s.global_i32(SLOT_TABLE + 16 + SLOT_STRIDE * k), -1, "entry {k}");
        }
        assert_eq!(s.global_i32(SLOT_TABLE + 16 + SLOT_STRIDE * 3), 0, "count bound");
        assert_eq!(s.tls_get(tls::RESET_DWORD, 4), 0);
        assert_eq!(s.tls_u8(tls::RESET_BYTE), 0);
        assert_eq!(s.tls_u64(tls::RESET_QWORD), 0);
        assert_eq!(s.tls_u64(tls::SCOPE), 0);
        assert_eq!(s.writes.first().unwrap(), "g8 0E63A7E4=1", "stock order: busy byte first");
        assert_eq!(s.writes.last().unwrap(), "t64 -0x20=0", "stock order: scope word last");
    }

    #[test]
    fn all_slots_arm_when_mode_zero() {
        let mut s = image(2, 0, 2);
        s.put_global(SLOT_TABLE + SLOT_INNER_COUNT, 2, 4);
        s.put_global(SLOT_TABLE + SLOT_STRIDE + SLOT_INNER_COUNT, 0, 4);
        assert_eq!(replay(&mut s), Prologue::Replayed);
        assert_eq!(s.global_u8(BUSY_BYTES + 2), 1);
        assert_eq!(s.global_i32(SLOT_TABLE), -1);
        assert_eq!(s.global_i32(SLOT_TABLE + 4), -1);
        assert_eq!(s.global_i32(SLOT_TABLE + 8), 0, "inner count bound");
        assert_eq!(s.global_i32(SLOT_TABLE + SLOT_STRIDE), 0, "entry with inner count 0");
    }

    #[test]
    fn companion_flag_and_second_half() {
        let mut s = image(1, 1, 1);
        let companion = 0x7000_0000u64;
        s.tls_put(tls::COMPANION, companion, 8);
        assert_eq!(replay(&mut s), Prologue::Replayed);
        assert_eq!(s.heap_u64(companion + 0x20), COMPANION_FLAG);
        assert_eq!(s.global_u8(BUSY_BYTES + 2), 1);
        assert_eq!(s.global_u8(BUSY_BYTES + 2 + 0xC), 1);
        assert_eq!(s.writes.iter().filter(|w| w.starts_with("or ")).count(), 2, "08BD2097 and 08BD211C");
        // Only the companion is ORed; the primary context address (0) is never written.
        assert!(s.writes.iter().all(|w| !w.starts_with("or 0x20")));
    }

    #[test]
    fn empty_slot_table_skips_loops() {
        let mut s = image(0, 1, 0);
        assert_eq!(replay(&mut s), Prologue::Replayed);
        assert!(s.writes.iter().all(|w| !w.starts_with("g32")));
    }

    #[test]
    fn live_weak_hook_runs_stock_without_effects() {
        for cell in [WEAK_HOOK_BEGIN, WEAK_HOOK_RESET] {
            let mut s = image(3, 1, 3);
            s.put_global(cell, 0x1000, 8);
            assert_eq!(replay(&mut s), Prologue::Stock);
            assert!(s.writes.is_empty(), "no partial replay before the stock prologue");
        }
    }

    #[test]
    fn disarmed_export_runs_stock() {
        assert_eq!(skylinevice_native_jobs_enabled.load(Ordering::Acquire), 0);
        assert_eq!(unsafe { skylinevice_render_job_prologue(std::ptr::null()) }, 0);
    }
}
