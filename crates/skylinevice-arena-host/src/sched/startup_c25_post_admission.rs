//! Regular post-admission owner: `RunRetailRegularPostAdmissionOwner` (ELF
//! `000B55E0`), the first callee after a successful regular frame begin
//! (`0113C930`). It is the per-frame owner of the row 180 C25 GPU simulation
//! resources built by `064D2A90` (G5 cells `0C59FE08/10/18/20/28/30`,
//! `0C59FDF8/FE00`, CPU constant block `[0C59FE48]`).
//!
//! Static map (retail ELF, target/census/r28-gates-u1.tsv):
//! - Cold path: `[0C62B9EE] != 1` (set to 1 at `064D896D`, the end of the C25
//!   initializer, after the 1400-entry loop roots) or `[0C59FDE0] != 1` (set at
//!   `064D8421`: all three technique ids resolved) returns through the cookie
//!   epilogue `000B83A8`. r27-witness: the initializer finished during epoch 95
//!   (`G5 root 0x064d880e` line), so epoch 96 is the first enabled call.
//! - Enabled: bank `i32[0E6B6FEC]`, row `0C59FDD0 + bank * 0x1F91C`, active
//!   emitter count `u32[row + 0x84]`.
//!   * nonzero (`000B563F` arm): per-emitter GPU simulation (record copies of
//!     0x1434 bytes, ctx+39C0 slot binds of the two raw views, shader select
//!     ctx+12198, compute callback ctx+121A0, deferred drain `00250B00` /
//!     `000227E0`, SetShRegistersIndirect / CondExec / Jump / JumpPatch /
//!     CbDispatch `000B7645`, ten `0026A900` uploads). Not lowered; refused
//!     with the witness that is needed (stock menu-x1: no CbDispatch sample
//!     returns into this function among 7738).
//!   * zero (`000B81D4` arm, also the tail of the active arm): three
//!     `RecordResourceAccessBookkeeping` (`0023F890`, class 0x83) calls on the
//!     roots `0C59FE08/10/18`, skipped by their own null tests because the G5
//!     owner keeps those guest cells null (console hazard tracking only; no
//!     native consumer). Then if `[0C62B9EC]==1` it is cleared, and if
//!     `[0C62B9ED]==1` it is cleared and the 0x44-byte CPU
//!     constant block `[0C59FE48]` (written by `03115900`, which sets both
//!     bytes with `mov word [0C62B9EC], 0x101`) is copied by
//!     `RendererCopyRegion` (`000B83A3 -> 0026A900`, src kind 1, dst root
//!     `[0C59FE30]` offset 0) after a class 0x99 bookkeeping call on that root.
//!     Stock menu-x1 sample 25244 observes `0026A900` returning to `000B83A8`.
//!
//! Native replacement of the zero arm: the 0x44 bytes are written into the G5
//! native root of `0C59FE30` with `vkCmdUpdateBuffer` in the active regular
//! recording, ordered against all earlier and later commands of that queue
//! (the console DMA ran in-order in the frame's command stream), and the
//! backing is retained until the recording's fence. The stock `0026A900`
//! first drains pending deferred renderer operations (`ctx+1E690`); the owner
//! refuses a nonzero count instead (u2 owns the drain). The flag bytes are
//! updated exactly as the stock code does. The thunk then resumes at the
//! cookie epilogue `000B83A8`, the common exit of both arms.

use crate::startup_reader_chokes::Lease;
use crate::startup_row180_ph_g5 as g5;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU64, Ordering};

/// Resume at the cookie epilogue 000B83A8.
pub const NATIVE: u32 = 1;
/// Focused UD2 at the cut.
pub const REFUSE: u32 = 2;

const PE: usize = 0x10000;
#[cfg(test)]
static ENABLE_READY: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("g_RetailC25Ready")) as u32);
#[cfg(test)]
static ENABLE_TECHNIQUES: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("g_RetailC25TechniquesResolved")) as u32);
static BANK_INDEX: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("RetailRenderThreadBufferIndex")) as u32);
static ROWS: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("g_RetailC25BankRows")) as u32);
const ROW_STRIDE: u32 = 0x1_F91C;
const ROW_ACTIVE: u32 = 0x84;
/// Rows that fit before the per-bank word arrays at `ROWS + 0x8BBB8` (written
/// at `000B81C4/CC`); the live index has only been seen through these reads.
const MAX_ROWS: i32 = 4;
static UPLOAD_PENDING: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("WitnessR25WitnessGenG183")) as u32);
static UPLOAD_ARMED: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("WitnessR25WitnessGenG184")) as u32);
static CONSTANTS_CPU: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("g_RetailC25ConstantCpuBlock")) as u32);
static CONSTANTS_ROOT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("Row180PhG5ReadsGlobal108")) as u32);
const CONSTANTS_BYTES: usize = 0x44;
/// Roots whose only zero-arm use is the null-gated console bookkeeping.
static BOOKKEEPING_ROOTS: std::sync::LazyLock<[u32; 3]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("Row180PhG5ReadsGlobal120") as _), (sv_core::sym!("Row180PhG5ReadsGlobal122") as _), (sv_core::sym!("Row180PhG5ReadsGlobal124") as _)]);
/// Renderer context pending deferred-operation count (0026A945 drains it).
const CTX_DEFERRED: usize = 0x1_E690;

/// Guest side (title memory at ELF addresses) and native side, split for tests.
trait Guest {
    fn u8_at(&self, va: u32) -> u8;
    fn set_u8(&mut self, va: u32, value: u8);
    fn u32_at(&self, va: u32) -> u32;
    fn u64_at(&self, va: u32) -> u64;
    fn bytes(&self, address: usize, out: &mut [u8]);
    fn pending_deferred(&self) -> Result<u32>;
}

trait Native {
    fn owns(&self, cell: u32) -> Result<bool>;
    fn upload(&mut self, cell: u32, bytes: &[u8]) -> Result<()>;
}

#[derive(Debug, PartialEq, Eq)]
enum Done {
    /// Upload flags not set (most frames).
    Idle,
    /// `[0C62B9EC]` was set but not `[0C62B9ED]`: only the first flag cleared.
    Cleared,
    /// Both flags set: constants uploaded into the native root, both cleared.
    Uploaded,
}

fn run<G: Guest, N: Native>(guest: &mut G, native: &mut N) -> Result<Done> {
    // Both stock enable branches have already run before 000B561C. A
    // second read of either byte must not veto an already-selected frame.
    let bank = guest.u32_at((*BANK_INDEX)) as i32;
    ensure!((0..MAX_ROWS).contains(&bank), "C25 bank index {bank} outside the row table");
    let row = (*ROWS) + bank as u32 * ROW_STRIDE;
    let active = guest.u32_at(row + ROW_ACTIVE);
    if crate::startup_witness_trace::enabled() {
        let pending = guest.u8_at((*UPLOAD_PENDING));
        let armed = guest.u8_at((*UPLOAD_ARMED));
        // Sample each bank and idle/upload/active class once, without a hot
        // debugger breakpoint on either the admitted or the cold frame path.
        let class = if active != 0 { 2 } else { u32::from(pending == 1 && armed == 1) };
        let bit = 1u64 << (bank as u32 * 3 + class);
        if WITNESS_CLASSES.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
            crate::startup_witness_trace::emit("g3", (sv_core::sym!("WitnessR25WitnessGenC25PostAdmission38") as _), "c25_post_admission",
                format_args!("bank={bank:x} row={row:x} active={active:x} pending={pending:x} armed={armed:x}"));
        }
    }
    if active != 0 {
        bail!(
            "C25 active emitter simulation not lowered: bank {bank}, {active} active records at {:#010x} \
             (000B563F arm: per-record dispatch and uploads); witness the records, technique ids \
             0C59FDD2..DE and the ctx+39C0/12198/121A0 state at 000B5888",
            row + 0x88
        );
    }
    // Every C25 root the zero arm touches must be the G5 native owner's, with
    // the guest cell null so the stock bookkeeping is skipped by its null tests.
    let mut native_cells = 0;
    for cell in BOOKKEEPING_ROOTS.into_iter().chain([(*CONSTANTS_ROOT)]) {
        let owned = native.owns(cell)?;
        ensure!(
            guest.u64_at(cell) == 0 || !owned,
            "native C25 cell {cell:#010x} also holds a guest object"
        );
        native_cells += usize::from(owned);
    }
    ensure!(
        native_cells == BOOKKEEPING_ROOTS.len() + 1,
        "C25 roots are not all native ({native_cells}/4); stock console bookkeeping and DMA are not lowered"
    );
    if guest.u8_at((*UPLOAD_PENDING)) != 1 {
        return Ok(Done::Idle);
    }
    // 000B82CC/D3/E7: clear the first byte, then test and clear the second.
    guest.set_u8((*UPLOAD_PENDING), 0);
    if guest.u8_at((*UPLOAD_ARMED)) != 1 {
        return Ok(Done::Cleared);
    }
    guest.set_u8((*UPLOAD_ARMED), 0);
    let deferred = guest.pending_deferred()?;
    ensure!(
        deferred == 0,
        "C25 constant upload with {deferred} pending deferred renderer operations (0026A945 drains them first)"
    );
    let source = usize::try_from(guest.u64_at((*CONSTANTS_CPU)))?;
    ensure!(source != 0, "C25 CPU constant block 0C59FE48 is null");
    let mut bytes = [0u8; CONSTANTS_BYTES];
    guest.bytes(source, &mut bytes);
    native.upload((*CONSTANTS_ROOT), &bytes)?;
    Ok(Done::Uploaded)
}

struct Title {
    image: usize,
    ctx: usize,
}

impl Title {
    fn at(&self, va: u32) -> *mut u8 {
        (self.image + PE + va as usize) as *mut u8
    }
}

impl Guest for Title {
    fn u8_at(&self, va: u32) -> u8 {
        // SAFETY: static title data in the mapped PE.
        unsafe { self.at(va).read_volatile() }
    }
    fn set_u8(&mut self, va: u32, value: u8) {
        // SAFETY: static title data in the mapped PE, written as the stock code does.
        unsafe { self.at(va).write_volatile(value) }
    }
    fn u32_at(&self, va: u32) -> u32 {
        // SAFETY: as above.
        unsafe { self.at(va).cast::<u32>().read_unaligned() }
    }
    fn u64_at(&self, va: u32) -> u64 {
        // SAFETY: as above.
        unsafe { self.at(va).cast::<u64>().read_unaligned() }
    }
    fn bytes(&self, address: usize, out: &mut [u8]) {
        // SAFETY: the engine's live 0x44-byte allocation from 064D84BA.
        unsafe { std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len()) }
    }
    fn pending_deferred(&self) -> Result<u32> {
        // r137: the legacy context is absent on this build ([fs:0-0x28] == 0), so there are no
        // pending deferred console operations to drain (0026A945 reads [ctx+1E690]). The upload
        // first armed about 4 s into the intro movie and this check stopped 5 of 8 boots there.
        if self.ctx == 0 {
            return Ok(0);
        }
        // SAFETY: TLS renderer context of this thread (guest_thread_context).
        Ok(unsafe { ((self.ctx + CTX_DEFERRED) as *const u32).read_unaligned() })
    }
}

struct Device {
    image: usize,
    ctx: usize,
}

impl Native for Device {
    fn owns(&self, cell: u32) -> Result<bool> {
        // SAFETY: live PE base; the status export only reads the G5 registry.
        match unsafe { g5::skylinevice_row180_ph_g5_status(self.image, cell) } {
            g5::NATIVE => Ok(true),
            g5::STOCK => Ok(false),
            other => bail!("G5 status for {cell:#010x} failed ({other})"),
        }
    }

    fn upload(&mut self, cell: u32, bytes: &[u8]) -> Result<()> {
        let backing = g5::acquire_buffer(self.image, cell, 0)?
            .with_context(|| format!("C25 root {cell:#010x} has no live native buffer"))?;
        let (count, stride) = backing.geometry();
        let size = bytes.len() as vk::DeviceSize;
        ensure!(
            u64::from(count) * u64::from(stride) >= size && size % 4 == 0,
            "C25 root {cell:#010x} cannot hold the {size:#x}-byte constant block"
        );
        let binding = backing.binding();
        let buffer = binding.buffer;
        ensure!(buffer != vk::Buffer::null(), "C25 root {cell:#010x} has no Vulkan buffer");
        let lease: Lease = backing.clone();
        let barrier = |rec: &crate::startup_reader_chokes::Recording<'_>,
                       src: (vk::PipelineStageFlags2, vk::AccessFlags2),
                       dst: (vk::PipelineStageFlags2, vk::AccessFlags2)| {
            let barriers = [vk::BufferMemoryBarrier2::default()
                .buffer(buffer)
                .offset(binding.offset)
                .size(size)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .src_stage_mask(src.0)
                .src_access_mask(src.1)
                .dst_stage_mask(dst.0)
                .dst_access_mask(dst.1)];
            // SAFETY: active recording of this thread's frame, buffer retained.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
                )
            };
        };
        let any = (
            vk::PipelineStageFlags2::ALL_COMMANDS,
            vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
        );
        let copy = (vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE);
        // r138: the legacy deferred recorder proves a live console context; with none
        // ([fs:0-0x28] == 0) the upload records on the active native recording, like the
        // other context-free owners (skin flush, spline bake).
        let mut work = |rec: &mut crate::startup_reader_chokes::Recording<'_>| -> Result<()> {
            (rec.retain)(lease.clone())?;
            barrier(rec, any, copy);
            // SAFETY: outside rendering (deferred_recorder), TRANSFER_DST buffer,
            // 4-byte aligned size <= 65536 and slice base aligned for transfer.
            unsafe { rec.device.cmd_update_buffer(rec.command, buffer, binding.offset, bytes) };
            barrier(rec, copy, any);
            Ok(())
        };
        let recorded = if self.ctx == 0 {
            crate::startup_reader_chokes::try_with_recording(self.image, &mut work)?
        } else {
            crate::startup_output::deferred_recorder(self.image, self.ctx, &mut work)?
        };
        ensure!(recorded, "no active regular recording for the C25 constant upload");
        Ok(())
    }
}

static UPLOADS: AtomicU64 = AtomicU64::new(0);
static WITNESS_CLASSES: AtomicU64 = AtomicU64::new(0);

/// Cut at ELF `000B561C` (both enable bytes already tested equal to one).
/// Returns NATIVE (resume at the cookie epilogue `000B83A8`) or REFUSE (UD2).
///
/// # Safety
/// `image` is the live retail PE base; called on the regular callback thread
/// between frame begin and the stock release, as the stock function is.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_c25_post_admission(image: usize) -> u32 {
    let result = std::panic::catch_unwind(|| -> Result<Done> {
        ensure!(image != 0, "missing title image");
        // SAFETY: callback thread of the mapped image.
        let (_, ctx) =
            unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
        let mut title = Title { image, ctx };
        let mut device = Device { image, ctx };
        run(&mut title, &mut device)
    });
    match result {
        Ok(Ok(done)) => {
            if done == Done::Uploaded && UPLOADS.fetch_add(1, Ordering::Relaxed) < 4 {
                eprintln!("SkylineVice C25 constants uploaded into native root 0x0c59fe30 (regular post-admission)");
            }
            NATIVE
        }
        Ok(Err(error)) => {
            eprintln!("SkylineVice C25 regular post-admission refused: {error:#}");
            REFUSE
        }
        Err(_) => {
            eprintln!("SkylineVice C25 regular post-admission panicked");
            REFUSE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Fake {
        mem: BTreeMap<u32, u8>,
        heap: Vec<u8>,
        deferred: u32,
    }

    impl Fake {
        fn put(&mut self, va: u32, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(va + i as u32, *b);
            }
        }
        fn enabled() -> Self {
            let mut f = Fake::default();
            f.put((*ENABLE_READY), &[1]);
            f.put((*ENABLE_TECHNIQUES), &[1]);
            f.put((*BANK_INDEX), &1u32.to_le_bytes());
            f.put((*CONSTANTS_CPU), &0x10u64.to_le_bytes());
            f.heap = (0..0x60u8).collect();
            f
        }
    }

    impl Guest for Fake {
        fn u8_at(&self, va: u32) -> u8 {
            *self.mem.get(&va).unwrap_or(&0)
        }
        fn set_u8(&mut self, va: u32, value: u8) {
            self.mem.insert(va, value);
        }
        fn u32_at(&self, va: u32) -> u32 {
            u32::from_le_bytes(std::array::from_fn(|i| self.u8_at(va + i as u32)))
        }
        fn u64_at(&self, va: u32) -> u64 {
            u64::from_le_bytes(std::array::from_fn(|i| self.u8_at(va + i as u32)))
        }
        fn bytes(&self, address: usize, out: &mut [u8]) {
            out.copy_from_slice(&self.heap[address..address + out.len()]);
        }
        fn pending_deferred(&self) -> Result<u32> {
            Ok(self.deferred)
        }
    }

    struct Owner {
        owned: bool,
        uploads: Vec<(u32, Vec<u8>)>,
    }

    impl Native for Owner {
        fn owns(&self, _: u32) -> Result<bool> {
            Ok(self.owned)
        }
        fn upload(&mut self, cell: u32, bytes: &[u8]) -> Result<()> {
            self.uploads.push((cell, bytes.to_vec()));
            Ok(())
        }
    }

    fn owner() -> Owner {
        Owner { owned: true, uploads: Vec::new() }
    }

    #[test]
    fn idle_frame_is_native_and_touches_nothing() {
        let mut g = Fake::enabled();
        let mut n = owner();
        assert_eq!(run(&mut g, &mut n).unwrap(), Done::Idle);
        assert!(n.uploads.is_empty());
    }

    #[test]
    fn latched_enable_branches_are_not_checked_again() {
        for (ready, techniques) in [(0, 1), (1, 0), (2, 1), (1, 2)] {
            let mut g = Fake::enabled();
            g.put(*ENABLE_READY, &[ready]);
            g.put(*ENABLE_TECHNIQUES, &[techniques]);
            g.put(*UPLOAD_PENDING, &[1, 1]);
            let mut n = owner();
            assert_eq!(run(&mut g, &mut n).unwrap(), Done::Uploaded);
            assert_eq!(n.uploads, vec![((*CONSTANTS_ROOT), (0x10..0x54u8).collect())]);
        }
    }

    #[test]
    fn armed_flags_upload_the_cpu_block_and_clear_like_stock() {
        let mut g = Fake::enabled();
        g.put((*UPLOAD_PENDING), &[1, 1]);
        let mut n = owner();
        assert_eq!(run(&mut g, &mut n).unwrap(), Done::Uploaded);
        assert_eq!(n.uploads, vec![((*CONSTANTS_ROOT), (0x10..0x54u8).collect())]);
        assert_eq!((g.u8_at((*UPLOAD_PENDING)), g.u8_at((*UPLOAD_ARMED))), (0, 0));
        // Only the first flag: cleared, nothing copied.
        g.put((*UPLOAD_PENDING), &[1, 0]);
        assert_eq!(run(&mut g, &mut n).unwrap(), Done::Cleared);
        assert_eq!(n.uploads.len(), 1);
        assert_eq!(g.u8_at((*UPLOAD_PENDING)), 0);
    }

    #[test]
    fn active_emitters_stock_roots_and_pending_deferred_work_refuse() {
        let mut g = Fake::enabled();
        g.put((*ROWS) + ROW_STRIDE + ROW_ACTIVE, &2u32.to_le_bytes());
        assert!(run(&mut g, &mut owner()).is_err());

        let mut g = Fake::enabled();
        assert!(run(&mut g, &mut Owner { owned: false, uploads: Vec::new() }).is_err());

        let mut g = Fake::enabled();
        g.put((*BANK_INDEX), &7u32.to_le_bytes());
        assert!(run(&mut g, &mut owner()).is_err());

        let mut g = Fake::enabled();
        g.put((*UPLOAD_PENDING), &[1, 1]);
        g.deferred = 3;
        let mut n = owner();
        assert!(run(&mut g, &mut n).is_err());
        assert!(n.uploads.is_empty());
    }

    #[test]
    fn render_buffer_one_reads_row_one() {
        // Row 0 has active emitters, row 1 is idle: buffer 1 must see row 1.
        let mut g = Fake::enabled();
        g.put((*ROWS) + ROW_ACTIVE, &5u32.to_le_bytes());
        assert_eq!(run(&mut g, &mut owner()).unwrap(), Done::Idle);
        // The same rows under buffer 0 reach the (refused) active arm.
        g.put((*BANK_INDEX), &0u32.to_le_bytes());
        assert!(run(&mut g, &mut owner()).is_err());
    }

    #[test]
    fn a_native_cell_holding_a_guest_object_refuses() {
        let mut g = Fake::enabled();
        g.put((*CONSTANTS_ROOT), &0x1234u64.to_le_bytes());
        assert!(run(&mut g, &mut owner()).is_err());
    }
}
