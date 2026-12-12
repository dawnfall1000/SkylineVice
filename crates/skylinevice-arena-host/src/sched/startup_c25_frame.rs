//! Native owner of `RunRetailRegularPostAdmissionOwner` (ELF `000B55E0`, spec S5 FD-C25): the
//! per-frame owner of the vehicle two-layer material compute (`standard_vehicle_2lyr_compute`,
//! technique `0xBF738056`, compute stage 5-2406, workgroup 32x1x1).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static map: `docs/engine/ps5-vehicle-2lyr-compute-c25.md`,
//! `-sites.tsv`, pseudo-C `target/pseudoc/00/000B55E0.c`, disassembly `target/wk-c25map/b55e0.dis`.
//!
//! # The cut
//!
//! One checked entry cut at `000B55E0` (`attach_ps5_c25_frame.py`) serves all three callers:
//! `RenderRetailRegularCallback` `0113C930`, the type-36 decal-hit job
//! `ProcessDecalHitDetectionPass_Candidate` `03185218` and `FinishRetailAlternateOutputRenderCallback`
//! `05308C71`. The title body (with its 24 AGC imports, the inlined `002E08E0` flush, the inlined
//! constant-publish bodies and the console context loads) is never entered: the thunk returns to
//! the caller after [`skylinevice_c25_frame`] answers 1, and traps (UD2) on anything else.
//!
//! # Stock steps and what they became
//!
//! [`run`] replays the CPU program of the function exactly in stock order over title memory and
//! emits the renderer operations it performs as [`Op`]s; [`execute`] records those in the same
//! order into the thread's active native recording.
//!
//! * Gates (`000B5603`, `000B5610`): `[0C62B9EE] == 1 && [0C59FDE0] == 1`, else nothing.
//! * Bank `i32 [0E6B6FEC]` (sign-extended), row `0C59FDD0 + bank * 0x1F91C`, count `u32 [row+0x84]`.
//!   The bank and count are re-read where stock re-reads them.
//! * Active arm (count != 0, `000B563F..000B81D4`):
//!   - `0023F890(ctx, 0, FE08/FE10/FE18, whole, 0x99)` -> [`Op::Declare`] (S1 `declare()`).
//!   - per record with `id = i32 [rec+0x1410] >= 0`: declares on `[C59FDF8][id]`, `[C59FE00][id]`.
//!   - per record, in record order (`memcpy` of the 0x1434-byte record):
//!     * `u8 [rec+0x1431] == 1` (simulate; no static writer is known, read as stock reads it):
//!       binds `FE20`/`FE28` at the class-1 semantics `[0C59FDDC]`/`[0C59FDDE]` (native
//!       [`Domain`] of S3 bind tables, no console context), then per entry `j < u32 [rec+0x1414]`
//!       of the 16-byte part table at `rec+0x410`: declares on the two raw-view roots (`a2 = 1`,
//!       `0x85`), one [`Op::Dispatch`] of `(1,1,1)` groups with user dwords
//!       `{entry+0, entry+4, entry+8}` at the stage's value base (`stage+0xF6`), a declare on
//!       `[C59FDF8][u32 entry+12]` and the 4-byte step upload `entry+4 -> [C59FDF8][..] @ 0x400`
//!       (`000B77A9`). After the loop: declares on FE08, FE10 (`000B7988/79C5`).
//!     * uploads (`000B79CA..000B8037`, `0026A900`) in stock order and with stock arithmetic:
//!       see [`plan_uploads`]. They follow the dispatches of the same record (the GPU copies are
//!       the next frame's inputs; the order is kept, not hoisted).
//!   - end of frame: per record, `[C62B9C8] + 20*(u16)id + 16 = 0`, or for `id < 0`
//!     `[C62B9C8] + 20*u16[entry+12] + 17 = 0` for every entry; then `[row+0x84] = 0` and the
//!     cursor words `u16 [0C59FDD0 + 0x8BBB8 + 2*bank]`, `[.. + 0x8BBBC + 2*bank]` = 0.
//! * Tail (both arms, `000B81D4..000B83A3`): declares on FE08/FE10/FE18 (`0x83`); if
//!   `[0C62B9EC] == 1` it is cleared, and if then `[0C62B9ED] == 1` it is cleared, FE30 is declared
//!   (`0x99`) and the 0x44-byte CPU block `[0C59FE48]` is uploaded to FE30 at 0.
//!
//! Console-only steps that have no native counterpart: `ctx+0x12124` stores, the ctx slot and
//! dirty-mask writes, technique select into `ctx+0x12198/+0x10`, the deferred-op sort/drain, user
//! data packets, rollover/semaphore waits, `ctx+0x125D8 = 0`. The dispatch-enable bit
//! `ctx+0x1E6A0 & 1` (from the selected shader header) is the lowered pipeline's existence.
//!
//! # Recording
//!
//! The owner records through `startup_reader_chokes::try_with_recording`, i.e. the arena's
//! `startup_output::reader_recorder`: the calling thread's `WORKER_CONTEXT.first_frame`
//! `FrameCommands` generation (the regular callback's recording, opened by the native frame begin
//! at `RunInitialFrameSetup`). A call with renderer work on a thread with no active generation is
//! a named refusal; a call whose only operations are declarations records nothing.
#![allow(dead_code)] // the pure model is also driven by the unit tests

use crate::startup_effect_readiness::{PassStages, StageId};
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{SlotKey, SlotTarget, SlotView};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, LoweredStage, PassUserData};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use sv_prim::bind_tables::{self, Bound, Domain, Resolution, SlotClass};

const PE: usize = 0x10000;

/// Effect name, technique hash and compute stage of the lane (`startup_row180_vehicle_effects` TINT).
pub(crate) const EFFECT: &str = "standard_vehicle_2lyr_compute";
pub(crate) const TECHNIQUE: u32 = 0xBF73_8056;
pub(crate) const STAGE: StageId = StageId { family: 5, ordinal: 2406 };
pub(crate) const WORKGROUP: [u16; 3] = [32, 1, 1];
/// `CbDispatch(ctx+0x12610, 1, 1, 1)` at `000B7645`: one group per 16-byte entry.
pub(crate) const GROUPS: [u32; 3] = [1, 1, 1];

/// Bank row layout (`0C59FDD0 + bank * ROW_STRIDE`).
pub(crate) const ROW_STRIDE: i64 = 0x1_F91C;
pub(crate) const ROW_COUNT: usize = 0x84;
pub(crate) const ROW_RECORDS: usize = 0x88;
pub(crate) const RECORD_BYTES: usize = 0x1434;
/// Per-bank CPU arrays (byte offsets from the rows base; strides per bank).
pub(crate) const ARRAY100: (usize, i64) = (0x3_F2B8, 0x9C40);
pub(crate) const ARRAY228: (usize, i64) = (0x5_2B38, 0x1_6440);
pub(crate) const ARRAY64: (usize, i64) = (0x7_F3B8, 0x6400);
/// Allocation cursor words cleared at `000B81BC..000B81CC` (`+ 2 * bank`).
pub(crate) const CURSOR_A: usize = 0x8_BBB8;
pub(crate) const CURSOR_B: usize = 0x8_BBBC;

/// Record fields (offsets in the 0x1434-byte record).
pub(crate) mod rec {
    pub const POOL_BASE: usize = 0x400;
    pub const HEADER_BYTES: usize = 0x404;
    pub const PARTS: usize = 0x410;
    pub const PART_BYTES: usize = 0x1000;
    pub const PART_ENTRIES: u32 = 256;
    pub const ID: usize = 0x1410;
    pub const COUNT: usize = 0x1414;
    pub const BASE2: usize = 0x1418;
    pub const BASE3: usize = 0x141C;
    pub const C20: usize = 0x1420;
    pub const C22: usize = 0x1422;
    pub const C24: usize = 0x1424;
    pub const C26: usize = 0x1426;
    pub const A28: usize = 0x1428;
    pub const A2A: usize = 0x142A;
    pub const A2C: usize = 0x142C;
    pub const VALID: usize = 0x142E;
    pub const LAYER1: usize = 0x142F;
    pub const LAYER2: usize = 0x1430;
    pub const SIMULATE: usize = 0x1431;
}

/// `0023F890` access kinds used here (S1 observed immediates).
pub(crate) const READ_99: u32 = 0x99;
pub(crate) const WRITE_85: u32 = 0x85;
pub(crate) const TAIL_83: u32 = 0x83;
pub(crate) const WHOLE: u64 = 0xFFFF_FFFF_FFFF;
pub(crate) const CONSTANT_BYTES: usize = 0x44;

/// ELF call sites of the `0026A900` copies (log labels and test keys).
pub(crate) mod site {
    pub const STEP: u32 = 0x000B_77A9;
    pub const GRID100: u32 = 0x000B_7A92;
    pub const GRID228: u32 = 0x000B_7B3C;
    pub const HEADER: u32 = 0x000B_7BF3;
    pub const PARTS: u32 = 0x000B_7C91;
    pub const PARTS_LAYER: u32 = 0x000B_7D31;
    pub const LAYER2_100: u32 = 0x000B_7DFA;
    pub const LAYER2_228: u32 = 0x000B_7EAE;
    pub const PARTS64_B: u32 = 0x000B_7F72;
    pub const PARTS64_A: u32 = 0x000B_8037;
    pub const CONSTANTS: u32 = 0x000B_83A3;
}

// ------------------------------------------------------------------ title memory

/// Title memory at host addresses. Reads fail on unmapped memory (the stock load would fault).
pub(crate) trait Memory {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()>;
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()>;
}

fn rd<const N: usize>(m: &dyn Memory, address: usize) -> Result<[u8; N]> {
    let mut out = [0u8; N];
    m.read(address, &mut out).with_context(|| format!("C25 read of {N} bytes at {address:#x}"))?;
    Ok(out)
}
fn rd8(m: &dyn Memory, a: usize) -> Result<u8> {
    Ok(rd::<1>(m, a)?[0])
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
fn rd_vec(m: &dyn Memory, a: usize, len: usize) -> Result<Vec<u8>> {
    let mut out = vec![0u8; len];
    m.read(a, &mut out).with_context(|| format!("C25 read of {len:#x} bytes at {a:#x}"))?;
    Ok(out)
}

/// Host addresses of the title cells the owner reads and writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    pub ready: usize,
    pub techniques: usize,
    pub bank: usize,
    pub rows: usize,
    /// `[0C62B9EC]` constant upload pending, `[0C62B9ED]` armed.
    pub pending: usize,
    pub armed: usize,
    pub cpu_block: usize,
    /// `FE08`, `FE10`, `FE18`: 100-B grid, 76-B grid (228-B records), 64-B structured.
    pub grids: [usize; 3],
    /// `FE20`, `FE28`: raw views of FE08 / FE10.
    pub views: [usize; 2],
    pub constants: usize,
    /// `C59FDF8`, `C59FE00`: pointers to the per-type structured root arrays.
    pub headers: usize,
    pub parts: usize,
    /// `C62B998` (48-B type table) and `C62B9C8` (20-B pool rows) pointers.
    pub types: usize,
    pub pools: usize,
    /// Class-1 semantic ids `[0C59FDDC]`, `[0C59FDDE]` (bound at `000B5897`/`000B58D1`).
    pub semantics: [usize; 2],
    /// `[0C59FDF0]` technique byte (`000B5934`).
    pub selector: usize,
}

impl Layout {
    /// ELF VAs from the symbol table, rebased on `base` (the title image + PE shift).
    pub(crate) fn from_elf(base: usize) -> Self {
        let at = |va: usize| base + va;
        Self {
            ready: at(sv_core::sym!("g_RetailC25Ready")),
            techniques: at(sv_core::sym!("g_RetailC25TechniquesResolved")),
            bank: at(sv_core::sym!("RetailRenderThreadBufferIndex")),
            rows: at(sv_core::sym!("g_RetailC25BankRows")),
            pending: at(sv_core::sym!("g_RetailC25ConstantUploadPending")),
            armed: at(sv_core::sym!("g_RetailC25ConstantUploadPending")) + 1,
            cpu_block: at(sv_core::sym!("g_RetailC25ConstantCpuBlock")),
            grids: [
                at(sv_core::sym!("Row180PhG5ReadsGlobal120")),
                at(sv_core::sym!("Row180PhG5ReadsGlobal122")),
                at(sv_core::sym!("Row180PhG5ReadsGlobal124")),
            ],
            views: [at(sv_core::sym!("Row180PhG5ReadsGlobal56")), at(sv_core::sym!("Row180PhG5ReadsGlobal58"))],
            constants: at(sv_core::sym!("Row180PhG5ReadsGlobal108")),
            headers: at(sv_core::sym!("Row180PhG5ReadsGlobal100")),
            parts: at(sv_core::sym!("Row180PhG5ReadsGlobal104")),
            types: at(sv_core::sym!("g_RetailC25TypeTable")),
            pools: at(sv_core::sym!("g_RetailC25PoolTable")),
            semantics: [
                at(sv_core::sym!("Row180VehicleEffectsTintSemantic0")),
                at(sv_core::sym!("Row180VehicleEffectsTintSemantic1")),
            ],
            selector: at(sv_core::sym!("Row180VehicleEffectsTintSelector")),
        }
    }

    /// `0C59FDD0 + bank * 0x1F91C` with the sign-extended bank (`movsxd` + `imul`).
    pub(crate) fn row(&self, bank: i32) -> usize {
        offset(self.rows, i64::from(bank) * ROW_STRIDE)
    }

    /// Per-bank CPU array element: `rows + base + bank * stride + index * element`.
    pub(crate) fn array(&self, array: (usize, i64), bank: i32, byte: u64) -> usize {
        offset(self.rows + array.0, i64::from(bank) * array.1).wrapping_add(byte as usize)
    }
}

fn offset(base: usize, delta: i64) -> usize {
    base.wrapping_add(delta as isize as usize)
}

// ------------------------------------------------------------------ the pure stock program

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// `RecordResourceAccessBookkeeping 0023F890(ctx, a2, record, packed, kind)`.
    Declare { a2: u8, record: usize, packed: u64, kind: u32 },
    /// The inline `CbDispatch(1,1,1)` of record `record`, part entry `entry`.
    Dispatch { record: u32, entry: u32, user: [u32; 3] },
    /// `RendererCopyRegion 0026A900`: CPU bytes into the engine root `root` at `offset`.
    Upload { site: u32, root: usize, offset: u64, bytes: Vec<u8> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arm {
    /// A gate byte is not 1: nothing runs (`000B83A8`).
    Cold,
    Zero,
    Active { records: u32 },
}

#[derive(Debug)]
pub(crate) struct Plan {
    pub arm: Arm,
    pub bank: i32,
    pub ops: Vec<Op>,
}

impl Plan {
    pub(crate) fn dispatches(&self) -> usize {
        self.ops.iter().filter(|op| matches!(op, Op::Dispatch { .. })).count()
    }
    pub(crate) fn uploads(&self) -> usize {
        self.ops.iter().filter(|op| matches!(op, Op::Upload { .. })).count()
    }
    /// Operations that need a recording beyond order-only declarations.
    pub(crate) fn has_work(&self) -> bool {
        self.ops.iter().any(|op| !matches!(op, Op::Declare { .. }))
    }
}

/// One record's fields (the stack copy `v437..v457`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fields {
    pub id: i32,
    pub count: u32,
    pub base2: u32,
    pub base3: u32,
    pub c20: u16,
    pub c22: u16,
    pub c24: u16,
    pub c26: u16,
    pub a28: u16,
    pub a2a: u16,
    pub a2c: u16,
    pub valid: u8,
    pub layer1: u8,
    pub layer2: u8,
    pub simulate: u8,
}

impl Fields {
    pub(crate) fn parse(r: &[u8]) -> Self {
        let u16_at = |o: usize| u16::from_le_bytes([r[o], r[o + 1]]);
        let u32_at = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().expect("four bytes"));
        Self {
            id: u32_at(rec::ID) as i32,
            count: u32_at(rec::COUNT),
            base2: u32_at(rec::BASE2),
            base3: u32_at(rec::BASE3),
            c20: u16_at(rec::C20),
            c22: u16_at(rec::C22),
            c24: u16_at(rec::C24),
            c26: u16_at(rec::C26),
            a28: u16_at(rec::A28),
            a2a: u16_at(rec::A2A),
            a2c: u16_at(rec::A2C),
            valid: r[rec::VALID],
            layer1: r[rec::LAYER1],
            layer2: r[rec::LAYER2],
            simulate: r[rec::SIMULATE],
        }
    }
}

/// Part entry `j` of the record copy: `(u32 +0, u32 +4, u32 +8, u32 +12)`.
fn entry(r: &[u8], j: u32) -> Result<[u32; 4]> {
    ensure!(
        j < rec::PART_ENTRIES,
        "C25 part entry {j} lies past the 256-entry table of the 0x1434-byte record (stock reads past its stack copy)"
    );
    let at = rec::PARTS + 16 * j as usize;
    Ok(std::array::from_fn(|i| u32::from_le_bytes(r[at + 4 * i..at + 4 * i + 4].try_into().expect("four bytes"))))
}

/// `(u32)(view+0x12) | u16(view+0x16) << 32` (`000B5AB7..000B5AD3`).
fn view_range(m: &dyn Memory, view: usize) -> Result<u64> {
    Ok(u64::from(rd32(m, view + 0x12)?) | (u64::from(rd16(m, view + 0x16)?) << 32))
}

/// The uploads `000B79CA..000B8037` of one record, stock order and arithmetic.
pub(crate) fn plan_uploads(
    m: &dyn Memory,
    at: &Layout,
    bank: i32,
    record: &[u8],
    f: &Fields,
    ops: &mut Vec<Op>,
) -> Result<()> {
    if f.id < 0 {
        return Ok(());
    }
    let grid = |i: usize| rd64(m, at.grids[i]);
    let headers = rd64(m, at.headers)?;
    let parts = rd64(m, at.parts)?;
    let typed = |base: usize| -> Result<usize> { rd64(m, base + 8 * f.id as u32 as usize) };
    let mut upload = |site: u32, root: usize, offset: u64, source: Vec<u8>| {
        // An empty copy is recorded as nothing by `execute` (no bytes move).
        ops.push(Op::Upload { site, root, offset, bytes: source });
    };
    let part_table = record[rec::PARTS..rec::PARTS + rec::PART_BYTES].to_vec();
    if f.valid == 1 {
        let n = u64::from(f.count);
        let size = 100 * u64::from(f.c20);
        let src = at.array(ARRAY100, bank, 100 * u64::from(f.a28));
        upload(site::GRID100, grid(0)?, 100 * n, rd_vec(m, src, size as usize)?);
        let size = 228 * u64::from(f.c20);
        let src = at.array(ARRAY228, bank, 228 * u64::from(f.a28));
        upload(site::GRID228, grid(1)?, 228 * n, rd_vec(m, src, size as usize)?);
        // 000B7B41..000B7B7E: the header's dword +0x400 is the pool base of the type's pool row.
        let types = rd64(m, at.types)?;
        let pools = rd64(m, at.pools)?;
        let pool_row = usize::from(rd16(m, types + 48 * f.id as u32 as usize)?);
        let pool_base = rd32(m, pools + 20 * pool_row + 8)?;
        let mut header = record[..rec::HEADER_BYTES].to_vec();
        header[rec::POOL_BASE..rec::POOL_BASE + 4].copy_from_slice(&pool_base.to_le_bytes());
        upload(site::HEADER, typed(headers)?, 0, header);
        if f.c22 | f.c26 == 0 {
            upload(site::PARTS, typed(parts)?, 0, part_table.clone());
        }
    }
    if f.layer2 != 0 || f.layer1 == 1 {
        upload(site::PARTS_LAYER, typed(parts)?, 0, part_table);
        if f.layer2 == 1 {
            if f.c24 != 0 {
                let size = 100 * u64::from(f.c24);
                let src = at.array(ARRAY100, bank, 100 * u64::from(f.a2c));
                upload(site::LAYER2_100, grid(0)?, 100 * u64::from(f.base3), rd_vec(m, src, size as usize)?);
                let size = 228 * u64::from(f.c24);
                let src = at.array(ARRAY228, bank, 228 * u64::from(f.a2c));
                upload(site::LAYER2_228, grid(1)?, 228 * u64::from(f.base3), rd_vec(m, src, size as usize)?);
            }
            if f.c26 != 0 {
                let offset = (u64::from(f.c22) + u64::from(f.base2)) << 6;
                let size = u64::from((u32::from(f.c26)) << 6);
                let src = at.array(ARRAY64, bank, u64::from((u32::from(f.c22) + u32::from(f.a2a)) << 6));
                upload(site::PARTS64_B, grid(2)?, offset, rd_vec(m, src, size as usize)?);
            }
        }
        if (f.layer1 & u8::from(f.c22 != 0)) == 1 {
            let offset = u64::from(f.base2) << 6;
            let size = u64::from(f.c22) << 6;
            let src = at.array(ARRAY64, bank, u64::from(u32::from(f.a2a) << 6));
            upload(site::PARTS64_A, grid(2)?, offset, rd_vec(m, src, size as usize)?);
        }
    }
    Ok(())
}

/// The CPU program of `000B55E0` over title memory: performs every CPU write stock performs at
/// its program point and returns the renderer operations in stock order.
pub(crate) fn run(m: &mut dyn Memory, at: &Layout) -> Result<Plan> {
    let mut ops = Vec::new();
    if rd8(m, at.ready)? != 1 || rd8(m, at.techniques)? != 1 {
        return Ok(Plan { arm: Arm::Cold, bank: 0, ops });
    }
    let bank_of = |m: &dyn Memory| -> Result<i32> { Ok(rd32(m, at.bank)? as i32) };
    let mut bank = bank_of(m)?;
    let count_of = |m: &dyn Memory, bank: i32| rd32(m, at.row(bank) + ROW_COUNT);
    let declare = |ops: &mut Vec<Op>, a2: u8, record: usize, packed: u64, kind: u32| {
        if record != 0 {
            ops.push(Op::Declare { a2, record, packed, kind });
        }
    };
    let mut arm = Arm::Zero;
    if count_of(m, bank)? != 0 {
        for &cell in &at.grids {
            declare(&mut ops, 0, rd64(m, cell)?, WHOLE, READ_99);
        }
        let count = count_of(m, bank)?;
        let first = at.row(bank) + ROW_RECORDS;
        let headers = rd64(m, at.headers)?;
        let parts = rd64(m, at.parts)?;
        for i in 0..count as usize {
            let id = rd32(m, first + i * RECORD_BYTES + rec::ID)? as i32;
            if id >= 0 {
                declare(&mut ops, 0, rd64(m, headers + 8 * id as u32 as usize)?, WHOLE, READ_99);
                declare(&mut ops, 0, rd64(m, parts + 8 * id as u32 as usize)?, WHOLE, READ_99);
            }
        }
        // 000B57EA: bank and count re-read.
        bank = bank_of(m)?;
        let count = count_of(m, bank)?;
        if count != 0 {
            arm = Arm::Active { records: count };
            let first = at.row(bank) + ROW_RECORDS;
            for i in 0..count {
                let record = rd_vec(m, first + i as usize * RECORD_BYTES, RECORD_BYTES)?;
                let f = Fields::parse(&record);
                if f.simulate == 1 {
                    let views = [rd64(m, at.views[0])?, rd64(m, at.views[1])?];
                    let headers = rd64(m, at.headers)?;
                    for j in 0..f.count {
                        for &view in &views {
                            if view != 0 {
                                declare(&mut ops, 1, rd64(m, view + 8)?, view_range(m, view)?, WRITE_85);
                            }
                        }
                        let e = entry(&record, j)?;
                        ops.push(Op::Dispatch { record: i, entry: j, user: [e[0], e[1], e[2]] });
                        let target = rd64(m, headers + 8 * e[3] as usize)?;
                        declare(&mut ops, 0, target, WHOLE, READ_99);
                        ops.push(Op::Upload { site: site::STEP, root: target, offset: 0x400, bytes: e[1].to_le_bytes().to_vec() });
                    }
                    declare(&mut ops, 0, rd64(m, at.grids[0])?, WHOLE, READ_99);
                    declare(&mut ops, 0, rd64(m, at.grids[1])?, WHOLE, READ_99);
                }
                plan_uploads(m, at, rd32(m, at.bank)? as i32, &record, &f, &mut ops)?;
            }
            bank = bank_of(m)?;
            let count = count_of(m, bank)?;
            if count != 0 {
                let pools = rd64(m, at.pools)?;
                let first = at.row(bank) + ROW_RECORDS;
                for i in 0..count as usize {
                    let record = rd_vec(m, first + i * RECORD_BYTES, RECORD_BYTES)?;
                    let f = Fields::parse(&record);
                    if f.id < 0 {
                        for j in 0..f.count {
                            let index = usize::from(entry(&record, j)?[3] as u16);
                            m.write(pools + 20 * index + 17, &[0])?;
                        }
                    } else {
                        m.write(pools + 20 * usize::from(f.id as u16) + 16, &[0])?;
                    }
                }
            }
        }
        // 000B81A8..000B81CC (the active arm only; the zero count branches to 000B81D4).
        m.write(at.row(bank) + ROW_COUNT, &0u32.to_le_bytes())?;
        m.write(offset(at.rows + CURSOR_A, 2 * i64::from(bank)), &0u16.to_le_bytes())?;
        m.write(offset(at.rows + CURSOR_B, 2 * i64::from(bank)), &0u16.to_le_bytes())?;
    }
    // 000B81D4..000B83A3, common to both arms.
    for &cell in &at.grids {
        declare(&mut ops, 0, rd64(m, cell)?, WHOLE, TAIL_83);
    }
    if rd8(m, at.pending)? == 1 {
        m.write(at.pending, &[0])?;
        if rd8(m, at.armed)? == 1 {
            m.write(at.armed, &[0])?;
            let root = rd64(m, at.constants)?;
            declare(&mut ops, 0, root, WHOLE, READ_99);
            let block = rd64(m, at.cpu_block)?;
            ensure!(block != 0, "C25 CPU constant block [0C59FE48] is null");
            ops.push(Op::Upload { site: site::CONSTANTS, root, offset: 0, bytes: rd_vec(m, block, CONSTANT_BYTES)? });
        }
    }
    Ok(Plan { arm, bank, ops })
}

// ------------------------------------------------------------------ bindings (S3 domain)

/// The stock binds of `000B5897..000B5907` into a native compute domain: `FE20` / `FE28` at the
/// class-1 semantics (`ctx+0x39C0` table = [`SlotClass::C12`]). Nothing else is bound by
/// `000B55E0`; a key the stage reads outside these two resolves `Null`.
pub(crate) fn bound_domain(semantics: [u16; 2], views: [usize; 2]) -> Result<Domain> {
    let mut domain = Domain::new();
    for (id, view) in semantics.into_iter().zip(views) {
        domain.bind(SlotClass::C12, id, Bound::record(view))?;
    }
    Ok(domain)
}

/// User dword `k` of the stage: the three entry dwords at the value base, nothing else.
pub(crate) fn user_value(base: u16, user: [u32; 3], k: u16) -> Option<u32> {
    k.checked_sub(base).and_then(|i| user.get(usize::from(i)).copied())
}

struct Resolver {
    image: usize,
}

impl bind_tables::SlotResolver for Resolver {
    fn owner_view(&self, _key: SlotKey, _word: usize) -> Option<SlotView> {
        None
    }
    fn record(&self, _key: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        chokes::resolve_binding(self.image, record)
    }
    fn inline(&self, key: SlotKey, _buffer: &sv_prim::startup_ctx_inline_buffer::InlineBuffer) -> Result<Option<NativeBinding>> {
        bail!("{key:?}: 000B55E0 binds no inline CPU buffer")
    }
}

// ------------------------------------------------------------------ the native compute stage

/// The lowered stage 5-2406 with its bind plan and Vulkan objects.
struct Compute {
    device: ash::Device,
    layouts: binder::Layouts,
    pipeline: vk::Pipeline,
    plan: BindPlan,
    /// Value base `stage+0xF6` (linked user-data layout byte 6).
    value_base: u16,
    /// `(slot, binding, descriptor type)` of every descriptor the stage reads.
    slots: Vec<(SlotKey, u32, vk::DescriptorType)>,
    limits: vk::PhysicalDeviceLimits,
    image: usize,
}

impl Drop for Compute {
    fn drop(&mut self) {
        if self.pipeline != vk::Pipeline::null() {
            unsafe { self.device.destroy_pipeline(self.pipeline, None) };
        }
    }
}

static COMPUTE: Mutex<Option<Arc<Compute>>> = Mutex::new(None);

fn compute(image: usize) -> Result<Arc<Compute>> {
    let (device, enabled, limits) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("no renderer device for the C25 compute stage")?;
        // SAFETY: the pool's live instance/physical pair.
        let limits = unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) }.limits;
        (pool.device.clone(), pool.enabled_shader_features, limits)
    };
    let mut cache = COMPUTE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = cache.as_ref() {
        if known.image == image && known.device.handle() == device.handle() {
            return Ok(Arc::clone(known));
        }
        // A replaced device already destroyed its objects; never destroy on the stale handle.
        if let Some(stale) = cache.take() {
            std::mem::forget(stale);
        }
    }
    let built = Arc::new(build_compute(image, &device, enabled, limits)?);
    eprintln!(
        "SkylineVice C25 compute: {EFFECT} technique {TECHNIQUE:#010x} stage {}-{} lowered (value base {}, {} descriptors)",
        STAGE.family,
        STAGE.ordinal,
        built.value_base,
        built.slots.len()
    );
    *cache = Some(Arc::clone(&built));
    Ok(built)
}

fn build_compute(
    image: usize,
    device: &ash::Device,
    enabled: crate::vk_device::EnabledShaderFeatures,
    limits: vk::PhysicalDeviceLimits,
) -> Result<Compute> {
    let full = crate::sched::effect_services::full_effects()?;
    let ready = full.prepare_effect(EFFECT)?;
    let effect = ready.effect(EFFECT).context("standard_vehicle_2lyr_compute is not mounted")?;
    let bytes = ready.catalog().bytes();
    let technique = effect
        .techniques
        .iter()
        .find(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == TECHNIQUE)
        .with_context(|| format!("{EFFECT}: no technique {TECHNIQUE:#010x}"))?;
    // 000B5934: stock selects the technique by the published byte [0C59FDF0].
    // SAFETY: mapped static of the live title image.
    let selector = unsafe { ((image + PE + sv_core::sym!("Row180VehicleEffectsTintSelector")) as *const u8).read_volatile() };
    ensure!(
        usize::from(selector) == technique.ordinal && technique.passes.len() == 1,
        "{EFFECT}: selector byte {selector} does not select technique {TECHNIQUE:#010x} (ordinal {}, {} passes)",
        technique.ordinal,
        technique.passes.len()
    );
    let pass = &effect.passes[technique.passes.start].stages;
    ensure!(matches!(pass, PassStages::Compute(id) if *id == STAGE), "{EFFECT}: technique does not select CS 5-{}", STAGE.ordinal);
    let workgroup = ready
        .stage(STAGE)
        .and_then(|s| s.program.as_ref())
        .and_then(|p| p.reflection.compute.as_ref())
        .map(|c| c.workgroup)
        .context("missing CS 5-2406 compute metadata")?;
    ensure!(workgroup == WORKGROUP, "CS 5-2406 workgroup {workgroup:?}, expected {WORKGROUP:?}");
    let link = crate::startup_native_pass_slots::link_compute_stage(&ready, effect, EFFECT, STAGE, &mut |class, hash| {
        crate::startup_native_pass_slots::engine_semantic_id(image, class, hash)
    })?;
    ensure!(link.misses.is_empty(), "CS 5-2406 has unregistered slot semantics {:?}", link.misses);
    let user = PassUserData::from_link_bytes(link.user)?;
    let value_base = match user.value_range {
        Some((base, _)) => u16::from(base),
        None => bail!("CS 5-2406 links no value dwords; 000B5B58 writes three at stage+0xF6"),
    };
    let stages: Vec<LoweredStage> = binder::lower_pass(&ready, pass, enabled)?;
    let [stage] = stages.as_slice() else { bail!("CS 5-2406 lowered to {} stages", stages.len()) };
    crate::startup_sv_pixel_binding::check_enabled_features(&stage.lowered, enabled)?;
    let programs = [stage.program()];
    let mut plan = binder::plan(&user, &link.keys(), &programs)?;
    plan.set_title_image(image)?;
    ensure!(plan.owner_claims.is_empty(), "CS 5-2406 needs owners 000B55E0 does not supply: {:?}", plan.owner_claims);
    let outside: Vec<u16> = plan
        .value_dwords
        .iter()
        .map(|&(_, k)| k)
        .filter(|&k| user_value(value_base, [0; 3], k).is_none())
        .collect();
    ensure!(outside.is_empty(), "CS 5-2406 reads user value dwords {outside:?} that 000B55E0 does not write (base {value_base}, 3 dwords)");
    let [stage_plan] = plan.stages.as_slice() else { bail!("CS 5-2406 plan has {} stages", plan.stages.len()) };
    ensure!(stage_plan.push_offset == 0, "CS 5-2406 push block is not at offset 0");
    let mut slots = Vec::new();
    for (key, target) in &plan.slots {
        match target {
            SlotTarget::Descriptor { binding, ty, .. } => slots.push((*key, *binding, *ty)),
            SlotTarget::Unused => {}
            other => bail!("{key:?}: unexpected compute slot target {other:?}"),
        }
    }
    let layouts = unsafe { binder::create_layouts(device, &plan)? };
    let code = binder::relocated_modules(&plan, &programs)?;
    let [(_, words)] = code.as_slice() else { bail!("CS 5-2406 relocated to {} modules", code.len()) };
    let module = unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)? };
    let info = vk::ComputePipelineCreateInfo::default()
        .stage(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main"))
        .layout(layouts.pipeline_layout);
    let result = unsafe { device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), std::slice::from_ref(&info), None) };
    unsafe { device.destroy_shader_module(module, None) };
    let pipeline = match result {
        Ok(pipelines) => pipelines[0],
        Err((partial, error)) => {
            for p in partial.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                unsafe { device.destroy_pipeline(p, None) };
            }
            bail!("CS 5-2406 compute pipeline: {error:?}");
        }
    };
    Ok(Compute { device: device.clone(), layouts, pipeline, plan, value_base, slots, limits, image })
}

impl Compute {
    /// Resolve every slot the stage reads through the stock binds of this call.
    fn bindings(&self, image: usize, semantics: [u16; 2], views: [usize; 2]) -> Result<Vec<(u32, vk::DescriptorType, NativeBinding)>> {
        let domain = bound_domain(semantics, views)?;
        let resolver = Resolver { image };
        let mut out = Vec::new();
        for &(key, binding, ty) in &self.slots {
            let native = match bind_tables::resolve(&resolver, key, domain.entry(key).as_ref()) {
                Resolution::Native(native) => native,
                Resolution::Null => bail!(
                    "CS 5-2406 binding {binding} reads {key:?}, which 000B55E0 does not bind \
                     (it binds only semantics {:#06x}/{:#06x} = FE20/FE28)",
                    semantics[0],
                    semantics[1]
                ),
                other => bail!("CS 5-2406 binding {binding} {key:?}: {other:?}"),
            };
            let planned = self
                .plan
                .bindings
                .iter()
                .find(|b| b.binding == binding)
                .context("planned binding missing")?;
            binder::check_native(planned, &native).with_context(|| format!("CS 5-2406 binding {binding} {key:?}"))?;
            match (&native, ty) {
                (NativeBinding::Buffer { buffer, offset, range, shader_offset, .. }, vk::DescriptorType::STORAGE_BUFFER) => ensure!(
                    *buffer != vk::Buffer::null()
                        && *range != 0
                        && *range <= u64::from(self.limits.max_storage_buffer_range)
                        && *offset % self.limits.min_storage_buffer_offset_alignment.max(1) == 0
                        && *shader_offset == 0,
                    "CS 5-2406 binding {binding}: unsupported storage slice {native:?}"
                ),
                (NativeBinding::Buffer { buffer, offset, range, shader_offset, .. }, vk::DescriptorType::UNIFORM_BUFFER) => ensure!(
                    *buffer != vk::Buffer::null()
                        && *range != 0
                        && *range <= u64::from(self.limits.max_uniform_buffer_range)
                        && *offset % self.limits.min_uniform_buffer_offset_alignment.max(1) == 0
                        && *shader_offset == 0,
                    "CS 5-2406 binding {binding}: unsupported uniform slice {native:?}"
                ),
                _ => bail!("CS 5-2406 binding {binding} {key:?}: descriptor {ty:?} over {native:?} is not lowered"),
            }
            out.push((binding, ty, native));
        }
        Ok(out)
    }
}

struct PoolLease {
    device: ash::Device,
    pool: vk::DescriptorPool,
    _compute: Arc<Compute>,
    _views: Vec<Lease>,
}

impl Drop for PoolLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

/// One descriptor set over the call's bindings (they do not change between entries).
fn descriptor_set(rec: &mut Recording<'_>, compute: &Arc<Compute>, bound: &[(u32, vk::DescriptorType, NativeBinding)]) -> Result<Option<vk::DescriptorSet>> {
    if compute.layouts.set_layout == vk::DescriptorSetLayout::null() {
        return Ok(None);
    }
    let mut sizes: BTreeMap<i32, u32> = BTreeMap::new();
    for (_, ty, _) in bound {
        *sizes.entry(ty.as_raw()).or_default() += 1;
    }
    let sizes: Vec<vk::DescriptorPoolSize> = sizes
        .into_iter()
        .map(|(ty, n)| vk::DescriptorPoolSize::default().ty(vk::DescriptorType::from_raw(ty)).descriptor_count(n))
        .collect();
    let pool = unsafe { rec.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)? };
    let views: Vec<Lease> = bound
        .iter()
        .map(|(_, _, b)| match b {
            NativeBinding::Buffer { lease, .. } | NativeBinding::Image { lease, .. } => lease.clone(),
        })
        .collect();
    let lease = Arc::new(PoolLease { device: rec.device.clone(), pool, _compute: Arc::clone(compute), _views: views });
    (rec.retain)(lease)?;
    let layouts = [compute.layouts.set_layout];
    let set = unsafe {
        rec.device
            .allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts))?
    }[0];
    let infos: Vec<[vk::DescriptorBufferInfo; 1]> = bound
        .iter()
        .map(|(_, _, b)| match b {
            NativeBinding::Buffer { buffer, offset, range, .. } => [vk::DescriptorBufferInfo::default().buffer(*buffer).offset(*offset).range(*range)],
            NativeBinding::Image { .. } => [vk::DescriptorBufferInfo::default()],
        })
        .collect();
    let writes: Vec<vk::WriteDescriptorSet<'_>> = bound
        .iter()
        .zip(&infos)
        .map(|((binding, ty, _), info)| {
            vk::WriteDescriptorSet::default().dst_set(set).dst_binding(*binding).descriptor_type(*ty).buffer_info(info)
        })
        .collect();
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    Ok(Some(set))
}

fn memory_barrier(rec: &Recording<'_>, src: (vk::PipelineStageFlags2, vk::AccessFlags2), dst: (vk::PipelineStageFlags2, vk::AccessFlags2)) {
    let barrier = vk::MemoryBarrier2::default().src_stage_mask(src.0).src_access_mask(src.1).dst_stage_mask(dst.0).dst_access_mask(dst.1);
    // SAFETY: active recording outside rendering.
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&barrier)))
    };
}

const ANY: (vk::PipelineStageFlags2, vk::AccessFlags2) =
    (vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::from_raw(vk::AccessFlags2::MEMORY_READ.as_raw() | vk::AccessFlags2::MEMORY_WRITE.as_raw()));
const SHADER: (vk::PipelineStageFlags2, vk::AccessFlags2) = (
    vk::PipelineStageFlags2::COMPUTE_SHADER,
    vk::AccessFlags2::from_raw(
        vk::AccessFlags2::SHADER_STORAGE_READ.as_raw()
            | vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
            | vk::AccessFlags2::UNIFORM_READ.as_raw(),
    ),
);

#[derive(Debug, Default)]
pub(crate) struct Recorded {
    pub declared: usize,
    pub dispatched: usize,
    pub uploaded: usize,
}

/// Record the plan's operations in order into the thread's active native recording.
fn execute(image: usize, at: &Layout, plan: &Plan) -> Result<Recorded> {
    let mut done = Recorded::default();
    if plan.ops.is_empty() {
        return Ok(done);
    }
    let memory = Live;
    let compute = if plan.dispatches() != 0 { Some(compute(image)?) } else { None };
    let bound = match &compute {
        Some(compute) => {
            let semantics = [rd16(&memory, at.semantics[0])?, rd16(&memory, at.semantics[1])?];
            let views = [rd64(&memory, at.views[0])?, rd64(&memory, at.views[1])?];
            compute.bindings(image, semantics, views)?
        }
        None => Vec::new(),
    };
    // Every upload target must be a native root before anything is recorded.
    let mut roots = Vec::with_capacity(plan.uploads());
    for op in &plan.ops {
        if let Op::Upload { site, root, offset, bytes } = op {
            if bytes.is_empty() {
                roots.push(None);
                continue;
            }
            let backing = crate::startup_prim_rawview::resolve_root(image, *root)?.with_context(|| {
                format!("C25 copy at ELF {site:#010x} targets {root:#x}, which has no native root ({} bytes at {offset:#x})", bytes.len())
            })?;
            roots.push(Some(backing));
        }
    }
    let recorded = chokes::try_with_recording(image, &mut |rec| {
        let set = match &compute {
            Some(compute) => {
                ensure!(rec.device.handle() == compute.device.handle(), "C25 compute pipeline belongs to another device");
                descriptor_set(rec, compute, &bound)?
            }
            None => None,
        };
        let sets: Vec<vk::DescriptorSet> = set.into_iter().collect();
        let mut roots = roots.iter();
        for op in &plan.ops {
            match op {
                Op::Declare { a2, record, packed, kind } => {
                    // SAFETY: `record` is the engine resource record stock passes to 0023F890.
                    unsafe {
                        sv_prim::startup_resource_access::declare_engine(
                            image,
                            sv_prim::startup_resource_access::Sink::Record(&mut *rec),
                            0,
                            *a2,
                            *record,
                            *packed,
                            *kind,
                        )
                    }
                    .with_context(|| format!("C25 declaration of {record:#x} kind {kind:#x}"))?;
                    done.declared += 1;
                }
                Op::Dispatch { record, entry, user } => {
                    let compute = compute.as_ref().context("C25 dispatch without a compute stage")?;
                    let push = compute.plan.push(|_, k| user_value(compute.value_base, *user, k))?;
                    let push: Vec<u8> = push.into_iter().next().map(|(_, _, bytes)| bytes).unwrap_or_default();
                    let direct = sv_prim::startup_direct_compute::DirectCompute {
                        pipeline: compute.pipeline,
                        layout: compute.layouts.pipeline_layout,
                        sets: &sets,
                        push: &push,
                        limits: compute.limits.max_compute_work_group_count,
                    };
                    direct
                        .validate(rec.command, GROUPS)
                        .with_context(|| format!("C25 record {record} entry {entry}"))?;
                    // Earlier copies and dispatches (uploads of the previous record, the step
                    // value of the previous entry) before this dispatch reads and writes.
                    memory_barrier(rec, ANY, SHADER);
                    // SAFETY: validated; outside rendering; bindings and pipeline are retained.
                    unsafe { direct.encode(rec.device, rec.command, GROUPS) };
                    memory_barrier(rec, SHADER, ANY);
                    done.dispatched += 1;
                }
                Op::Upload { root: _, offset, bytes, site } => {
                    let backing = roots.next().context("C25 upload root list out of step")?;
                    let Some(backing) = backing else {
                        ensure!(bytes.is_empty(), "C25 upload without a resolved root");
                        continue;
                    };
                    sv_prim::startup_reader_draws::copy_transfer::record_cpu_buffer_copy(image, backing, *offset, bytes, rec)
                        .with_context(|| format!("C25 copy at ELF {site:#010x}"))?;
                    done.uploaded += 1;
                }
            }
        }
        Ok(())
    })?;
    if !recorded {
        ensure!(
            !plan.has_work(),
            "no active native recording on this thread for the C25 frame ({} dispatches, {} uploads)",
            plan.dispatches(),
            plan.uploads()
        );
        sv_core::startup_guard_log::observe_once("c25 declarations without recording", 0, || {
            "SkylineVice C25: order-only declarations on a thread without a native recording are not recorded".into()
        });
    }
    Ok(done)
}

// ------------------------------------------------------------------ live title memory

struct Live;

impl Memory for Live {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        crate::startup_title_memory::read_title_memory(address as *const u8, out)
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        // SAFETY: the stock program writes these title cells at this point; same widths.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len()) };
        Ok(())
    }
}

static SEEN: AtomicU64 = AtomicU64::new(0);

/// Entry cut at ELF `000B55E0` (all three callers). `return_address` is the caller's return word.
/// Returns 1: done, the thunk returns to the caller; anything else: focused UD2.
///
/// # Safety
/// `image` is the live retail PE base; called where stock calls `000B55E0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_c25_frame(image: usize, return_address: usize) -> u32 {
    let caller = return_address.wrapping_sub(image + PE);
    let result = std::panic::catch_unwind(|| -> Result<(Plan, Recorded)> {
        ensure!(image != 0, "missing title image");
        let at = Layout::from_elf(image + PE);
        let plan = run(&mut Live, &at)?;
        // The vehicle 2-layer owner records compute only: a Compute child of the caller's
        // recording scope when there is one (t_9035cb1c; refused inside a Graphics scope).
        let recorded = sv_frame::recording_scope::with_child(
            sv_frame::recording_scope::Domain::Compute,
            sv_frame::recording_scope::Producer::Region(0x000B_55E0),
            || execute(image, &at, &plan),
        )??;
        Ok((plan, recorded))
    });
    match result {
        Ok(Ok((plan, recorded))) => {
            let class = match plan.arm {
                Arm::Cold => 0,
                Arm::Zero => 1 + u64::from(plan.uploads() != 0),
                Arm::Active { .. } => 3,
            };
            let bit = 1u64 << (class * 8 + (caller as u64 % 8));
            if SEEN.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                eprintln!(
                    "SkylineVice C25 frame (000B55E0 native, caller ret {caller:#010x}): {:?} bank {} declared {} dispatched {} uploaded {}",
                    plan.arm, plan.bank, recorded.declared, recorded.dispatched, recorded.uploaded
                );
            }
            1
        }
        Ok(Err(error)) => {
            eprintln!("SkylineVice C25 frame refused (000B55E0, caller ret {caller:#010x}): {error:#}");
            2
        }
        Err(_) => {
            eprintln!("SkylineVice C25 frame panicked (000B55E0, caller ret {caller:#010x})");
            2
        }
    }
}

#[cfg(test)]
#[path = "startup_c25_frame_tests.rs"]
mod tests;
