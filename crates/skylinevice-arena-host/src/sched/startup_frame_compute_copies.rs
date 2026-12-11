//! Native owner of the queued frame compute-copy loop of `RunInitialFrameSetup` (ELF `0318C870`,
//! loop `0318D693..0318D894`; former stamp `ArenaAttachAnchor1353`).
//!
//! ELF VAs; PE RVA = VA + 0x10000.
//!
//! # Stock program
//!
//! * `rbx = (i64) i32 [0E6B6FEC]` (render-thread buffer index, `RetailRenderThreadBufferIndex`),
//!   `r12 = 0C376C20 + 0x20 + rbx * 0x1F48` (per-buffer record of
//!   `RetailFrameComputeCopyRecordTable`), `r13 = u32 [r12 + 4]` entry count (0: nothing).
//! * Entry `i` (`i < count`): `index = u32 [r12 + 8 + 8i]`, `count = u32 [r12 + 0xC + 8i]`
//!   (base `0C376C20 + 0x2C + rbx * 0x1F48`, `[base + 8i - 4]` / `[base + 8i]`).
//! * Destination root `[0C376C20]` (qword, `Row180PhG5ReadsGlobal130`). When it is non-null and
//!   `u16 [root + 0x12] - 1 < u16 [0E7BBC50]` (16-bit compare, `0318D7B8..0318D7C5`) stock declares
//!   it `0023F890(ctx, 0, root, 0xFFFFFFFFFFFF, 0x99)`.
//! * `RendererCopyRegion 0026A900(ctx, dst, src)`: dst = `{kind 0, root, offset = (index * 48)
//!   as u32 (32-bit `lea`), size = count * 48}`, src = `{kind 1, cpu address = [0C376C20 + 8 *
//!   rbx + 0x3EB0] + index * 48, size = count * 48}`.
//! * `[r12 + 4] = 0` at `0318D8A6` is part of the stock continuation `0318D894` (the thunk jumps
//!   there, so the stock code clears the count itself).
//!
//! # Null root
//!
//! With a null root stock jumps to `0318D78A` (`edx = 0`) and still calls `0026A900`; its first
//! use of the destination is `mov rcx,[rsi+8]` / `movzx eax, word [rcx+0x10]` at `0026AA1F..0026AA30`
//! with no null test before it, so stock faults. The owner therefore refuses a null root with a
//! named error instead of skipping the entry.
//!
//! # Native replacement
//!
//! The destination root resolves through the shared root front
//! (`startup_prim_rawview::resolve_root`); each entry's CPU bytes are staged through the frame
//! upload slice and recorded as `vkCmdCopyBuffer` on the thread's active native recording
//! (`startup_reader_chokes::try_with_recording`) with the S1 declaration first, as the C25 owner
//! does for the same `0026A900` lowering. A root without a native owner is a named refusal.
#![allow(dead_code)] // the pure model is also driven by the unit tests

use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU64, Ordering};

const PE: usize = 0x10000;

/// Per-buffer record stride and first record offset in the table (`0318D679`, `0318D680`).
pub(crate) const RECORD_STRIDE: i64 = 0x1F48;
pub(crate) const RECORD_BASE: usize = 0x20;
/// Entry count word and entry array inside a record (`0318D685`; `[r12+8+8i]` / `[r12+0xC+8i]`).
pub(crate) const COUNT_AT: usize = 4;
pub(crate) const ENTRIES_AT: usize = 8;
/// The record ends where the next begins (stride 0x1F48): the entry array holds at most this many entries.
pub(crate) const MAX_ENTRIES: u32 = ((RECORD_STRIDE as usize - ENTRIES_AT) / 8) as u32;
/// Per-buffer CPU staging array pointers at `table + 0x3EB0 + 8 * buffer` (`0318D812`).
pub(crate) const STAGING_AT: usize = 0x3EB0;
pub(crate) const ELEMENT: u64 = 48;
pub(crate) const WHOLE: u64 = 0xFFFF_FFFF_FFFF;
pub(crate) const ACCESS_99: u32 = 0x99;
/// Word of the root record compared at `0318D7B8` (`u16 [root + 0x12]`).
pub(crate) const ROOT_WORD_AT: usize = 0x12;

pub(crate) trait Memory {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;
}

fn rd<const N: usize>(m: &dyn Memory, address: usize) -> Result<[u8; N]> {
    let mut out = [0u8; N];
    m.read(address, &mut out)
        .with_context(|| format!("frame compute copies: read of {N} bytes at {address:#x}"))?;
    Ok(out)
}
fn rd16(m: &dyn Memory, a: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(rd::<2>(m, a)?))
}
fn rd32(m: &dyn Memory, a: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(rd::<4>(m, a)?))
}
fn rd64(m: &dyn Memory, a: usize) -> Result<usize> {
    Ok(u64::from_le_bytes(rd::<8>(m, a)?) as usize)
}

/// Host addresses of the title cells (image + PE shift applied).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    /// `0C376C20`: qword +0 is the destination root, records at +0x20, staging pointers at +0x3EB0.
    pub table: usize,
    /// `0E7BBC50`: u16 upper bound of the root word test.
    pub limit: usize,
}

impl Layout {
    pub(crate) fn from_elf(base: usize) -> Self {
        Self {
            table: base + sv_core::sym!("RetailFrameComputeCopyRecordTable"),
            limit: base + sv_core::sym!("RetailFrameComputeCopyRootLimit"),
        }
    }

    /// `table + 0x20 + buffer * 0x1F48` with the sign-extended buffer index (`movsxd` + `imul`).
    pub(crate) fn record(&self, buffer: i64) -> usize {
        self.table
            .wrapping_add(RECORD_BASE)
            .wrapping_add(buffer.wrapping_mul(RECORD_STRIDE) as isize as usize)
    }

    /// `table + 8 * buffer + 0x3EB0`: the CPU staging array pointer cell of the buffer.
    pub(crate) fn staging_cell(&self, buffer: i64) -> usize {
        self.table
            .wrapping_add(STAGING_AT)
            .wrapping_add(buffer.wrapping_mul(8) as isize as usize)
    }
}

/// One loop entry decoded from `index` / `count` (element units of 48 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub index: u32,
    pub count: u32,
}

impl Entry {
    /// Destination offset: `shl eax,4; lea eax,[rax+rax*2]` in 32 bits (`0318D805..0318D821`).
    pub(crate) fn dst_offset(self) -> u64 {
        u64::from(self.index.wrapping_mul(48))
    }
    /// Copy size: `shl rsi,4; lea rsi,[rsi+rsi*2]` in 64 bits (`0318D859..0318D85D`).
    pub(crate) fn size(self) -> u64 {
        u64::from(self.count) * ELEMENT
    }
    /// Source address: `staging + index * 48` in 64 bits (`0318D807..0318D812`).
    pub(crate) fn src(self, staging: usize) -> usize {
        staging.wrapping_add((u64::from(self.index) * ELEMENT) as usize)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// `0023F890(ctx, 0, root, WHOLE, 0x99)`.
    Declare { root: usize },
    /// `RendererCopyRegion 0026A900`: `bytes` into `root` at `offset`.
    Copy {
        root: usize,
        offset: u64,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub entries: u32,
    pub root: usize,
    pub root_word: u16,
    pub bytes: u64,
    pub ops: Vec<Op>,
}

impl Plan {
    pub(crate) fn copies(&self) -> usize {
        self.ops
            .iter()
            .filter(|op| matches!(op, Op::Copy { .. }))
            .count()
    }
}

/// The root declaration gate of `0318D7B3..0318D7C5`: non-null and `(word - 1) as u16 < limit`.
pub(crate) fn declares(root: usize, word: u16, limit: u16) -> bool {
    root != 0 && word.wrapping_sub(1) < limit
}

/// The CPU program of the loop over title memory; returns the renderer operations in stock order.
pub(crate) fn run(m: &dyn Memory, at: &Layout, record: usize, buffer: i64) -> Result<Plan> {
    let mut plan = Plan::default();
    let entries = rd32(m, record + COUNT_AT)?;
    plan.entries = entries;
    if entries == 0 {
        return Ok(plan);
    }
    ensure!(
        entries <= MAX_ENTRIES,
        "frame compute copies: record {record:#x} (buffer {buffer}) holds {entries} entries, more than the {MAX_ENTRIES} its 0x1F48 bytes can hold"
    );
    let first = record + ENTRIES_AT;
    let staging = rd64(m, at.staging_cell(buffer))?;
    for i in 0..entries as usize {
        let root = rd64(m, at.table)?;
        plan.root = root;
        ensure!(
            root != 0,
            "frame compute copies: destination root [{:#x}] is null for entry {i} of buffer {buffer}; stock 0026A900 dereferences [root+0x10] (0026AA30) with no null test",
            at.table
        );
        let index = rd32(m, first + 8 * i)?;
        let count = rd32(m, first + 8 * i + 4)?;
        let entry = Entry { index, count };
        let word = rd16(m, root + ROOT_WORD_AT)?;
        plan.root_word = word;
        if declares(root, word, rd16(m, at.limit)?) {
            plan.ops.push(Op::Declare { root });
        }
        let size = entry.size();
        if size == 0 {
            continue;
        }
        let mut bytes = vec![0u8; size as usize];
        m.read(entry.src(staging), &mut bytes)
            .with_context(|| format!("frame compute copies: staging {:#x} + {index} * 48 ({size} bytes) of buffer {buffer}", staging))?;
        plan.bytes += size;
        plan.ops.push(Op::Copy {
            root,
            offset: entry.dst_offset(),
            bytes,
        });
    }
    Ok(plan)
}

/// Record the plan into the thread's active native recording.
fn execute(image: usize, plan: &Plan) -> Result<()> {
    use crate::startup_reader_chokes as chokes;
    if plan.ops.is_empty() {
        return Ok(());
    }
    let mut backings = Vec::new();
    for op in &plan.ops {
        if let Op::Copy {
            root,
            offset,
            bytes,
        } = op
        {
            let backing = crate::startup_prim_rawview::resolve_root(image, *root)?.with_context(|| {
                format!(
                    "frame compute copies: destination root {root:#x} (word +0x12 = {:#06x}) has no native root ({} bytes at {offset:#x})",
                    plan.root_word,
                    bytes.len()
                )
            })?;
            backings.push(backing);
        }
    }
    let recorded = chokes::try_with_recording(image, &mut |rec| {
        let mut backings = backings.iter();
        for op in &plan.ops {
            match op {
                Op::Declare { root } => {
                    // SAFETY: `root` is the engine resource record stock passes to 0023F890.
                    unsafe {
                        sv_prim::startup_resource_access::declare_engine(
                            image,
                            sv_prim::startup_resource_access::Sink::Record(&mut *rec),
                            0,
                            0,
                            *root,
                            WHOLE,
                            ACCESS_99,
                        )
                    }
                    .with_context(|| format!("frame compute copies: declaration of {root:#x}"))?;
                }
                Op::Copy { offset, bytes, .. } => {
                    let backing = backings
                        .next()
                        .context("frame compute copies: root list out of step")?;
                    sv_prim::startup_reader_draws::copy_transfer::record_cpu_buffer_copy(
                        image, backing, *offset, bytes, rec,
                    )
                    .with_context(|| {
                        format!(
                            "frame compute copies: copy of {} bytes at {offset:#x}",
                            bytes.len()
                        )
                    })?;
                }
            }
        }
        Ok(())
    })?;
    if !recorded && plan.copies() != 0 {
        bail!(
            "frame compute copies: no active native recording on this thread ({} copies, {} bytes)",
            plan.copies(),
            plan.bytes
        );
    }
    Ok(())
}

struct Live;

impl Memory for Live {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        crate::startup_title_memory::read_title_memory(address as *const u8, out)
    }
}

static SEEN: AtomicU64 = AtomicU64::new(0);

/// Cut at ELF `0318D693`. `record` is `r12`, `buffer` is `rbx` (sign-extended render buffer index).
/// Returns 1: done, the thunk continues at `0318D894`; anything else: focused UD2.
///
/// # Safety
/// `image` is the live retail PE base; called where stock enters the loop with `count != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_frame_compute_copies(
    image: usize,
    record: usize,
    buffer: usize,
) -> u32 {
    let buffer = buffer as i64;
    let result = std::panic::catch_unwind(|| -> Result<Plan> {
        ensure!(image != 0, "missing title image");
        let at = Layout::from_elf(image + PE);
        let plan = run(&Live, &at, record, buffer)?;
        execute(image, &plan)?;
        Ok(plan)
    });
    match result {
        Ok(Ok(plan)) => {
            let bit = 1u64 << (buffer as u64 & 63);
            if SEEN.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                eprintln!(
                    "SkylineVice frame compute copies: buffer {buffer} entries {} bytes {} root {:#x}",
                    plan.entries, plan.bytes, plan.root
                );
            }
            1
        }
        Ok(Err(error)) => {
            eprintln!(
                "SkylineVice frame compute copies refused (0318D693, buffer {buffer}): {error:#}"
            );
            2
        }
        Err(_) => {
            eprintln!("SkylineVice frame compute copies panicked (0318D693, buffer {buffer})");
            2
        }
    }
}

#[cfg(test)]
#[path = "startup_frame_compute_copies_tests.rs"]
mod tests;
