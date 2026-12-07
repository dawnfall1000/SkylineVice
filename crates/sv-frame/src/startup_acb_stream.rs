//! Native lowering contract of the async-compute (ACB) stream, round 23 p3.
//!
//! Console half replaced: the ACB packet encoders `sceAgcAcbDispatchIndirect`
//! (direct/indirect dispatch), `AcbWriteData`, `AcbJump`, `AcbCondExec`, the
//! sync twins (p4 of round 22) and `sceAgcDriverSubmitAcb`. Engine meaning
//! kept: the scheduled-compute dispatch description that
//! `BuildScheduledComputeItemBatches` (0x024A0420) hands to the ACB dispatch
//! encoder `0x0634E710` (callers 0x024A2409 and 0x024A287C), the label values
//! of `AcbWriteData`, and the continuation (the encoder is void and retires its
//! description with `[desc+8] = 0xFFFFFFFF00000000`, `[desc+0x10] = 0`).
//!
//! Evidence (ELF disassembly of the retail image; menu-x1 boundary hits):
//!   * `0634E710(ctx = rdi, desc = rsi)`: `[desc+8] == 0` is the no-work early
//!     return (0634E733). Otherwise stock encodes two dispatches into the ACB
//!     embedded at `ctx+0x121B0`, both gated on `[ctx+0x1E240] & 1`
//!     (0634EB31, 0634EF56): phase 1 a direct dispatch of `ceil(items/64)`
//!     groups (call 08F68F30 at 0634EB5A), phase 2 `AcbDispatchIndirect` of
//!     the 12-byte triplet at `[desc+0x58]` (0634EF6D). The retired description
//!     is written at 0634E739 on every path.
//!   * descriptor fields read: +4 pipeline index; +8 active; +0xC first item;
//!     +0x10 end item; +0x30 size and +0x38 address of the base V# written at
//!     0634ECA2..ECB3 (format dword 0x30005004); +0x40 record count (16-byte
//!     records at +0x48, size `count << 4`); +0x50 address and +0x60 byte size
//!     of the dword array (stride 4, format 0x20400000014); +0x58 indirect
//!     triplet. Pipeline-indexed tables (qword A at 0B6F5A50, dword B at
//!     09C8FF80, qword C at 0B6F59C0) supply the shader constants and objects.
//!   * the retail wait at 00265D2C / 024A01BA / 0315F053 / 032366E1 and eight
//!     siblings push the job on the ACB retire list `[ctx+0x48BE0]` and compare
//!     `[job+0x50] >= [E7BB964]`. E7BB964 is the frame-retire counter: the only
//!     writers are `inc dword [E7BB964]` at 02DE7C8A inside
//!     RetireRetailFrameResultAndAdvance (02DE7C20) and the zero store at
//!     0851A91E (device-state init). So the reference is the current frame
//!     index (0x1160, 0x1161 in the x1 log are consecutive frames). The
//!     producer of `[job+0x50]` is an INFERENCE: the ACB `AcbWriteData(dst 2,
//!     address [r13+0x108], 1 dword)` in the Toolkit routine 08F515B0 (call
//!     0853AA4F; sites 08F52C06, 08F53465, 08F534B4, 08F539D5, 08F53A0E) writes
//!     the frame value. The owner now records those writes as labels, and the
//!     provenance diagnostics (first-wait lines) name the producer class at
//!     runtime, so one boot settles it.
//!
//! Vulkan mapping: a claimed dispatch is a prepared compute pass that the
//! resolver builds from the decoded description (pipeline, snapshot of the
//! CPU-written record arrays, bindings); the owner only orders it with the
//! sync log of the same ACB context and records it into the primary recording
//! (async compute rides the single native queue, so ordering is by recording
//! position and global barriers, exactly as the p4 sync twins).

use anyhow::{Result, bail, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

/// Bytes of the dispatch description the encoder reads (+0x60 dword ends at +0x64).
pub const DESC_BYTES: usize = 0x64;
/// ELF VA of the ACB dispatch encoder (entry hook, 8-byte prologue).
pub static ENCODER_ENTRY: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("AcbDispatchScheduledComputeBatch")) as u32);
/// ELF VAs of the encoder's callers inside BuildScheduledComputeItemBatches.
pub static ENCODER_CALLERS: std::sync::LazyLock<[u32; 2]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("AcbStreamEncoderCallers1024A2409")) as u32,
        (sv_core::sym!("AcbStreamEncoderCallers2024A287C")) as u32,
    ]
});
/// ELF VA tables indexed by the pipeline index (`desc+4`).
pub const TABLE_A_QWORD: u32 = 0x0B6F_5A50;
pub const TABLE_B_DWORD: u32 = 0x09C8_FF80;
pub const TABLE_C_QWORD: u32 = 0x0B6F_59C0;
/// `[ctx+0x1E240] & 1` gates every ACB dispatch emission.
pub const CTX_COMPUTE_ENABLE: usize = 0x1E240;
/// The ACB embedded in the engine context; every ACB call receives this pointer.
pub const CTX_ACB: usize = 0x121B0;
/// Threads per group of the phase-1 direct dispatch (`(n + 63) >> 6`).
pub const PHASE1_GROUP_ITEMS: u32 = 64;

/// Decoded dispatch description of one scheduled-compute batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcbDispatchDesc {
    /// `+4`: index into the pipeline tables.
    pub pipeline: u32,
    /// `+8`: non-zero when the batch has work.
    pub active: u32,
    /// `+0xC` and `+0x10`: item range; items = end - first.
    pub first: u32,
    pub end: u32,
    /// `+0x30` / `+0x38`: size in bytes and address of the base buffer.
    pub base_size: u32,
    pub base_addr: u64,
    /// `+0x40` / `+0x48`: record count and address of the 16-byte records.
    pub list_count: u32,
    pub list_addr: u64,
    /// `+0x50` / `+0x60`: address and byte size of the dword array.
    pub dwords_addr: u64,
    pub dwords_bytes: u32,
    /// `+0x58`: address of the 12-byte indirect dispatch triplet (phase 2).
    pub indirect_addr: u64,
}

/// Pipeline-indexed engine tables, already read for `desc.pipeline`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PipelineTables {
    pub a: u64,
    pub b: u32,
    pub c: u64,
}

fn u32_at(raw: &[u8; DESC_BYTES], at: usize) -> u32 {
    u32::from_le_bytes(raw[at..at + 4].try_into().unwrap())
}

fn u64_at(raw: &[u8; DESC_BYTES], at: usize) -> u64 {
    u64::from_le_bytes(raw[at..at + 8].try_into().unwrap())
}

impl AcbDispatchDesc {
    pub fn decode(raw: &[u8; DESC_BYTES]) -> Self {
        Self {
            pipeline: u32_at(raw, 0x04),
            active: u32_at(raw, 0x08),
            first: u32_at(raw, 0x0C),
            end: u32_at(raw, 0x10),
            base_size: u32_at(raw, 0x30),
            base_addr: u64_at(raw, 0x38),
            list_count: u32_at(raw, 0x40),
            list_addr: u64_at(raw, 0x48),
            dwords_addr: u64_at(raw, 0x50),
            indirect_addr: u64_at(raw, 0x58),
            dwords_bytes: u32_at(raw, 0x60),
        }
    }

    /// Items of the phase-1 work range. Stock computes `end - first` in 32 bits
    /// and a descending range would wrap into a huge grid, so it is refused.
    pub fn items(&self) -> Result<u32> {
        self.end
            .checked_sub(self.first)
            .ok_or_else(|| anyhow::anyhow!("descending item range {}..{}", self.first, self.end))
    }

    /// Groups of the phase-1 direct dispatch (call 08F68F30: x, 1, 1).
    pub fn phase1_groups(&self) -> Result<u32> {
        Ok(self.items()?.div_ceil(PHASE1_GROUP_ITEMS))
    }

    /// Bytes of the 16-byte record list (`shl r15d, 4` at 0634E772, 32-bit).
    pub fn list_bytes(&self) -> Result<u32> {
        self.list_count
            .checked_mul(16)
            .ok_or_else(|| anyhow::anyhow!("record count {} overflows 32 bits", self.list_count))
    }

    /// User data of phase 1 as stock hands it to 00855100: `{0, first, items, B[pipeline]}`.
    pub fn phase1_user_data(&self, tables: &PipelineTables) -> Result<[u32; 4]> {
        Ok([0, self.first, self.items()?, tables.b])
    }

    /// Structural checks that hold for every legal stock description.
    pub fn validate(&self) -> Result<()> {
        ensure!(self.active != 0, "inactive description reached validation");
        self.items()?;
        self.list_bytes()?;
        ensure!(
            self.indirect_addr != 0,
            "phase 2 of the scheduled dispatch needs the indirect triplet at desc+0x58 (stock emits \
             AcbDispatchIndirect(0) which the console would fault on)"
        );
        ensure!(self.indirect_addr % 4 == 0, "unaligned indirect triplet {:#x}", self.indirect_addr);
        Ok(())
    }
}

/// What the retired description looks like after the encoder (0634E739/0634E743/0634E747).
pub fn retire_pattern() -> (u64, u32) {
    (0xFFFF_FFFF_0000_0000, 0)
}

/// A prepared native compute dispatch for one claimed description. Built by the
/// resolver on the producing thread (snapshots of CPU-written inputs included),
/// recorded once into the primary recording.
pub trait AcbPrepared: Send {
    fn describe(&self) -> String;
    /// Record bind/dispatch commands. `retain` keeps resources alive until the
    /// recording's fence.
    ///
    /// # Safety
    /// `command` is recording on `device`, outside a rendering scope.
    unsafe fn record(
        &mut self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        retain: &mut dyn FnMut(Arc<dyn Send + Sync>) -> Result<()>,
    ) -> Result<()>;
}

/// Resolves a scheduled-compute description into native compute work. The
/// implementation owns the shader/pipeline identity (prebuilt FXDB pipelines),
/// the buffer resolution of the base/list/dwords/indirect addresses and the
/// snapshot of CPU-written ranges. It must not call back into the sync owner.
pub trait AcbDispatchResolver: Send + Sync {
    /// `Ok(Some)`: claimed. `Ok(None)`/`Err`: the owner refuses (the console
    /// encoder cannot be replayed once the ACB stream is native).
    ///
    /// # Safety
    /// `image` is the mapped title image and `ctx` the engine context; guest
    /// addresses in `desc` are readable for the sizes the description declares.
    unsafe fn claim(
        &self,
        image: *const u8,
        ctx: u64,
        desc: &AcbDispatchDesc,
        tables: &PipelineTables,
    ) -> Result<Option<Box<dyn AcbPrepared>>>;
}

static RESOLVER: Mutex<Option<Arc<dyn AcbDispatchResolver>>> = Mutex::new(None);

fn resolver_slot() -> std::sync::MutexGuard<'static, Option<Arc<dyn AcbDispatchResolver>>> {
    RESOLVER.lock().unwrap_or_else(|e| e.into_inner())
}

/// `SKYLINEVICE_ARM_ACB_STREAM=1` lets a registered resolver switch the whole
/// ACB stream (sync twins, WriteData, Jump, Submit, dispatch) to native.
/// Default off: until a boot confirms the async-compute placement (replay at
/// the end of the primary, see handoff-r23-p3) it must be opted into.
pub fn stream_opt_in() -> bool {
    std::env::var_os("SKYLINEVICE_ARM_ACB_STREAM").is_some_and(|v| v == "1")
}

/// Register the dispatch resolver. Enables the native ACB stream when the
/// opt-in is set. Returns whether the stream is now native.
pub fn register_resolver(resolver: Arc<dyn AcbDispatchResolver>) -> bool {
    *resolver_slot() = Some(resolver);
    let on = stream_opt_in();
    if on {
        crate::startup_sync_contexts::set_acb_native(true);
    }
    on
}

pub fn clear_resolver() {
    *resolver_slot() = None;
}

pub fn resolver() -> Option<Arc<dyn AcbDispatchResolver>> {
    resolver_slot().clone()
}

/// Whether every ACB producer the owner claims has its native counterpart.
pub fn stream_ready() -> bool {
    resolver_slot().is_some()
}

/// Counters for diagnostics and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamStats {
    pub dispatches_claimed: u64,
    pub dispatches_noop: u64,
    pub write_data: u64,
    pub jumps: u64,
    pub submits: u64,
}

/// Checks the arguments of one `AcbWriteData` call that the label lowering can
/// express: a memory destination (`dst == 2`, the only value observed), one or
/// two dwords, aligned plausible address. Returns the number of dwords.
pub fn check_write_data(dst: u8, address: u64, dwords: u32) -> Result<u32> {
    ensure!(dst == 2, "AcbWriteData destination {dst} has no native owner (only memory, 2, was observed)");
    ensure!(matches!(dwords, 1 | 2), "AcbWriteData of {dwords} dwords has no label lowering");
    let align = 4 * u64::from(dwords);
    ensure!(
        address >= 0x1_0000 && address < (1 << 47) && address % align == 0,
        "AcbWriteData to implausible or unaligned address {address:#x}"
    );
    Ok(dwords)
}

/// Used by the owner when a raw call site of an unlowered ACB encoder runs
/// while the stream is native: the console packet would be dropped silently.
pub fn refuse_raw(what: &str, site: u32) -> Result<u32> {
    bail!(
        "{what} at ELF {site:#010x} has no native owner while the ACB stream is native; \
         lower it at its engine producer (see handoff-r23-p3)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> [u8; DESC_BYTES] {
        let mut r = [0u8; DESC_BYTES];
        r[0x04..0x08].copy_from_slice(&3u32.to_le_bytes());
        r[0x08..0x0C].copy_from_slice(&1u32.to_le_bytes());
        r[0x0C..0x10].copy_from_slice(&10u32.to_le_bytes());
        r[0x10..0x14].copy_from_slice(&138u32.to_le_bytes());
        r[0x30..0x34].copy_from_slice(&0x400u32.to_le_bytes());
        r[0x38..0x40].copy_from_slice(&0x1234_5000u64.to_le_bytes());
        r[0x40..0x44].copy_from_slice(&7u32.to_le_bytes());
        r[0x48..0x50].copy_from_slice(&0x2000_0000u64.to_le_bytes());
        r[0x50..0x58].copy_from_slice(&0x3000_0000u64.to_le_bytes());
        r[0x58..0x60].copy_from_slice(&0x4000_0000u64.to_le_bytes());
        r[0x60..0x64].copy_from_slice(&64u32.to_le_bytes());
        r
    }

    #[test]
    fn decode_matches_the_stock_field_offsets() {
        let d = AcbDispatchDesc::decode(&raw());
        assert_eq!((d.pipeline, d.active, d.first, d.end), (3, 1, 10, 138));
        assert_eq!((d.base_size, d.base_addr), (0x400, 0x1234_5000));
        assert_eq!((d.list_count, d.list_addr), (7, 0x2000_0000));
        assert_eq!((d.dwords_addr, d.dwords_bytes, d.indirect_addr), (0x3000_0000, 64, 0x4000_0000));
        assert_eq!(d.items().unwrap(), 128);
        assert_eq!(d.phase1_groups().unwrap(), 2);
        assert_eq!(d.list_bytes().unwrap(), 112);
        assert_eq!(
            d.phase1_user_data(&PipelineTables { a: 0, b: 9, c: 0 }).unwrap(),
            [0, 10, 128, 9]
        );
        d.validate().unwrap();
    }

    #[test]
    fn groups_round_up_by_sixty_four() {
        let mut r = raw();
        for (n, groups) in [(0u32, 0u32), (1, 1), (64, 1), (65, 2)] {
            r[0x0C..0x10].copy_from_slice(&0u32.to_le_bytes());
            r[0x10..0x14].copy_from_slice(&n.to_le_bytes());
            assert_eq!(AcbDispatchDesc::decode(&r).phase1_groups().unwrap(), groups);
        }
    }

    #[test]
    fn refuses_descending_range_overflowing_list_and_missing_indirect() {
        let mut r = raw();
        r[0x0C..0x10].copy_from_slice(&200u32.to_le_bytes());
        assert!(AcbDispatchDesc::decode(&r).validate().is_err());
        let mut r = raw();
        r[0x40..0x44].copy_from_slice(&0x1000_0000u32.to_le_bytes());
        assert!(AcbDispatchDesc::decode(&r).validate().is_err());
        let mut r = raw();
        r[0x58..0x60].fill(0);
        assert!(AcbDispatchDesc::decode(&r).validate().is_err());
        let mut r = raw();
        r[0x08..0x0C].fill(0);
        assert!(AcbDispatchDesc::decode(&r).validate().is_err());
    }

    #[test]
    fn retire_pattern_is_the_stock_early_exit_store() {
        assert_eq!(retire_pattern(), (0xFFFF_FFFF_0000_0000, 0));
    }

    #[test]
    fn write_data_accepts_only_the_observed_label_shape() {
        assert_eq!(check_write_data(2, 0x1_0000, 1).unwrap(), 1);
        assert_eq!(check_write_data(2, 0x1_0008, 2).unwrap(), 2);
        assert!(check_write_data(0, 0x1_0000, 1).is_err());
        assert!(check_write_data(2, 0x1_0000, 3).is_err());
        assert!(check_write_data(2, 0x1_0004, 2).is_err());
        assert!(check_write_data(2, 0x10, 1).is_err());
    }

    struct Nothing;
    impl AcbDispatchResolver for Nothing {
        unsafe fn claim(
            &self,
            _: *const u8,
            _: u64,
            _: &AcbDispatchDesc,
            _: &PipelineTables,
        ) -> Result<Option<Box<dyn AcbPrepared>>> {
            Ok(None)
        }
    }

    #[test]
    fn resolver_registration_gates_readiness_and_opt_in() {
        clear_resolver();
        assert!(!stream_ready());
        crate::startup_sync_contexts::set_acb_native(false);
        // Without the opt-in the registration never flips the stream native.
        if !stream_opt_in() {
            assert!(!register_resolver(Arc::new(Nothing)));
            assert!(!crate::startup_sync_contexts::acb_native());
        }
        assert!(stream_ready());
        clear_resolver();
        assert!(!stream_ready());
    }
}
