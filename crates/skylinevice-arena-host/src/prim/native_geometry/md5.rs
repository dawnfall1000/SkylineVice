//! S4 MD-5: the three small MIXED state drivers, ported whole.
//!
//! * `00328B00 RefreshDrawableLodRenderState(lod)`
//! * `0031CDE0 UpdateDrawableRenderThreadState(flag, invalidate)`
//! * `00323740 PrepareDrawableRelatedRenderThreadState(a1, a2, a3, a4, a5, a6)`
//!
//! Title cells are written 1:1 (`RetailFrameCameraBasisConstants`,
//! `RetailFrameDirtyPhaseMasks` = 15 dwords at `0C036A00` (ymm + `C036A20` xmm +
//! `C036A30` qword + `C036A38` dword), `RetailFrameBitZeroConstantSource`): they are
//! game-core-visible frame-constant state read by the CN-D flush and by game code.
//! Every renderer-context access becomes a [`StateSink`] call: the worker dirty bit
//! (`ctx/companion +0x20 |= 1<<40`) is S3 `BindTables::mark_worker_dirty`, the
//! `+0x1221E/+0x12218/+0x12210` stores are S2 lane-state setters (their dirty bits do
//! not exist natively). Weak-cell `sub_0` calls are no-ops (null cells in retail).
//! Branch structure follows the ELF (verified at 0031CE4B `vucomiss`+`jne/jp`, 00323782
//! argument tests, 003238A8..003238FE nibble unpack).

use anyhow::Result;

use super::title_mem::{LaneSlot, TitleMemory, tls};

pub(crate) const CAMERA_BASIS: u32 = 0x0C03_2430;
pub(crate) const CAMERA_BASIS_STRIDE: usize = 68;
pub(crate) const CAMERA_BASIS_LOD: usize = 24;
pub(crate) const DIRTY_MASKS: u32 = 0x0C03_6A00;
pub(crate) const BIT_ZERO_SOURCE: u32 = 0x0C03_21B0;
pub(crate) const BIT_ZERO_STRIDE: usize = 128;
pub(crate) const STENCIL_REFS: u32 = 0x0C03_6A60;
pub(crate) const DEPTH_STENCIL_ID: u32 = 0x0A92_1C64;
pub(crate) const LOD_BROADCAST: u32 = 0x09C7_B9AC;
pub(crate) const BIT0_BROADCAST: u32 = 0x09C7_C770;
pub(crate) const NIBBLE_TABLE: u32 = 0x09E1_F710;
pub(crate) const NIBBLE_MASK: u32 = 0x09C7_A9B4;
pub(crate) const NIBBLE_SCALE: u32 = 0x09C7_B54C;
pub(crate) const SAMPLE_TABLE: u32 = 0x09E1_F310;
pub(crate) const TAA_ENABLED: u32 = 0x0BF0_E388;
pub(crate) const TAA_FLAGS: u32 = 0x0BF0_E558;
pub(crate) const THREAD_RECORD: u32 = 0x0E6B_6F90;
pub(crate) const TAA_EFFECT: u32 = 0x0BF0_E2D0;
/// Five 68/128-byte cells per table (stack indices 0..4).
pub(crate) const CELLS: usize = 5;

/// Renderer-context effects of the stock bodies, as native setters.
pub(crate) trait StateSink {
    /// `ctx+0x20 |= 1<<40` and `companion+0x20 |= 1<<40` (S3 worker dirty bit).
    fn mark_worker_dirty(&mut self);
    /// `ctx+0x1221E` depth-stencil state id.
    fn set_depth_stencil_id(&mut self, id: u16);
    /// `ctx+0x12218` stencil reference.
    fn set_stencil_ref(&mut self, value: u32);
    /// `ctx+0x12210` cached 64-bit render-state word (sample pattern / invalidation `-1`).
    fn set_state_word(&mut self, value: u64);
}

fn mask_dword(mem: &dyn TitleMemory, index: usize) -> usize {
    mem.global(DIRTY_MASKS) + 4 * index
}

/// Stack index 1: byte OR into dwords `[slot]`, `[slot+5]`, `[slot+10]`.
fn or_slot(mem: &mut dyn TitleMemory, slot: usize, bit: u8) -> Result<()> {
    for phase in 0..3 {
        let at = mask_dword(mem, slot + 5 * phase);
        mem.or_u8(at, bit)?;
    }
    Ok(())
}

/// Otherwise: `vorps` of the broadcast dword into dwords 0..11, `qword C036A30 |= imm | imm<<32`,
/// `byte C036A38 |= imm`.
fn broadcast(mem: &mut dyn TitleMemory, broadcast_va: u32, imm: u8) -> Result<()> {
    let value = mem.u32_at(mem.global(broadcast_va))?;
    for index in 0..12 {
        let at = mask_dword(mem, index);
        mem.or_u32(at, value)?;
    }
    let q = mask_dword(mem, 12);
    mem.or_u64(q, u64::from(imm) | (u64::from(imm) << 32))?;
    let b = mask_dword(mem, 14);
    mem.or_u8(b, imm)
}

fn mark(mem: &mut dyn TitleMemory, sink: &mut dyn StateSink, at: LaneSlot, broadcast_va: u32, bit: u8) -> Result<()> {
    sink.mark_worker_dirty();
    if at.stack == 1 { or_slot(mem, at.slot(), bit) } else { broadcast(mem, broadcast_va, bit) }
}

fn basis_lod(mem: &dyn TitleMemory, cell: usize) -> usize {
    mem.global(CAMERA_BASIS) + CAMERA_BASIS_STRIDE * cell + CAMERA_BASIS_LOD
}

fn bit_zero(mem: &dyn TitleMemory, cell: usize) -> usize {
    mem.global(BIT_ZERO_SOURCE) + BIT_ZERO_STRIDE * cell
}

/// `00328B00`. Returns whether any title cell changed.
pub(crate) fn refresh_drawable_lod_render_state(mem: &mut dyn TitleMemory, sink: &mut dyn StateSink, at: LaneSlot, lod: u32) -> Result<bool> {
    if mem.u32_at(basis_lod(mem, at.slot()))? == lod {
        return Ok(false);
    }
    if at.stack & 1 == 0 {
        for cell in 0..CELLS {
            mark(mem, sink, at, LOD_BROADCAST, 2)?;
            let a = basis_lod(mem, cell);
            mem.put_u32(a, lod)?;
        }
    } else {
        mark(mem, sink, at, LOD_BROADCAST, 2)?;
        let a = basis_lod(mem, at.slot());
        mem.put_u32(a, lod)?;
    }
    Ok(true)
}

/// `0031CDE0(flag, invalidate)`.
pub(crate) fn update_drawable_render_thread_state(mem: &mut dyn TitleMemory, sink: &mut dyn StateSink, at: LaneSlot, flag: bool, invalidate: bool) -> Result<()> {
    if flag {
        let current = mem.f32_at(bit_zero(mem, at.slot()))?;
        // 0031CE4B: vucomiss with 1.0, jne/jp: unequal or unordered.
        if current != 1.0 || current.is_nan() {
            if at.stack & 1 != 0 {
                mark(mem, sink, at, BIT0_BROADCAST, 1)?;
                let a = bit_zero(mem, at.slot());
                mem.put_f32(a, 1.0)?;
            } else {
                for cell in 0..CELLS {
                    mark(mem, sink, at, BIT0_BROADCAST, 1)?;
                    let a = bit_zero(mem, cell);
                    mem.put_f32(a, 1.0)?;
                }
            }
        }
    }
    if invalidate {
        sink.set_state_word(u64::MAX);
    }
    if flag {
        write_row(mem, sink, at, [1.0; 4])?;
    }
    Ok(())
}

/// Lanes 4..7 of a bit-zero cell: all five cells when the stack index is 0, else the slot.
fn write_row(mem: &mut dyn TitleMemory, sink: &mut dyn StateSink, at: LaneSlot, row: [f32; 4]) -> Result<()> {
    let cells: Vec<usize> = if at.stack == 0 { (0..CELLS).collect() } else { vec![at.slot()] };
    for cell in cells {
        mark(mem, sink, at, BIT0_BROADCAST, 1)?;
        let base = bit_zero(mem, cell) + 16;
        for (i, v) in row.iter().enumerate() {
            mem.put_f32(base + 4 * i, *v)?;
        }
    }
    Ok(())
}

/// `003238A8..003238FE`: `v = table[min(a5>>3,31)] ^ (u16)-(u8)a4`, lanes
/// `{v, v>>4, v>>8} & mask` and `v>>12`, converted and scaled.
pub(crate) fn nibble_row(mem: &dyn TitleMemory, a4: u8, a5: u32) -> Result<[f32; 4]> {
    let index = (a5 >> 3).min(31) as usize;
    let word = mem.u16_at(mem.global(NIBBLE_TABLE) + 2 * index)?;
    // `movzx edi, cl; neg edi; xor di, [table + 2*index]`.
    let v = u32::from(word ^ u16::from(a4).wrapping_neg());
    let mask = mem.u32_at(mem.global(NIBBLE_MASK))?;
    let scale = mem.f32_at(mem.global(NIBBLE_SCALE))?;
    let lanes = [v & mask, (v >> 4) & mask, (v >> 8) & mask, v >> 12];
    Ok(lanes.map(|l| l as i32 as f32 * scale))
}

/// `00323825..0032384C`: the 64-bit state word of the `a3` arm.
pub(crate) fn sample_word(mem: &dyn TitleMemory, tls_base: Option<usize>, a4: u8, a5: u32) -> Result<u64> {
    let index = (a5 >> 3).min(31) as usize;
    let mut table = mem.global(SAMPLE_TABLE);
    if mem.u8_at(mem.global(TAA_ENABLED))? == 1 && mem.u32_at(mem.global(TAA_FLAGS))? & 0x10 != 0 {
        let flags = match tls_base {
            Some(tls_base) => mem.u32_at(tls_base - tls::THREAD_FLAGS)?,
            None => anyhow::bail!("00323740 a3 arm needs the title thread flags (fs:-0xF0)"),
        };
        let field = if flags & 6 != 0 || flags & 0x20 != 0 { 0x5C } else { 0x58 };
        let record = mem.u32_at(mem.global(THREAD_RECORD) + field)? as i32 as i64;
        let phase_at = (mem.global(TAA_EFFECT) as i64 + record * 0x4C + 0x120) as usize;
        let phase = mem.u32_at(phase_at)? & 3;
        table += 256 * phase as usize;
    }
    let word = mem.u64_at(table + 8 * index)?;
    Ok(word ^ (a4 as u64).wrapping_neg())
}

/// Arguments of `00323740` (SysV: dil, rsi, dl, cl, r8d, r9b).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PrepareArgs {
    pub a1: bool,
    pub a3: bool,
    pub a4: u8,
    pub a5: u32,
    pub a6: bool,
}

/// `00323740`: a6 arm (DS id + stencil ref), a1 arm (invalidate + nibble row), a3 arm (state word).
pub(crate) fn prepare_drawable_related_render_thread_state(mem: &mut dyn TitleMemory, sink: &mut dyn StateSink, at: LaneSlot, tls_base: Option<usize>, args: PrepareArgs) -> Result<()> {
    if args.a6 {
        sink.set_depth_stencil_id(mem.u16_at(mem.global(DEPTH_STENCIL_ID))?);
        sink.set_stencil_ref(mem.u32_at(mem.global(STENCIL_REFS) + 4 * at.slot())?);
    }
    if args.a1 {
        sink.set_state_word(u64::MAX);
        let row = nibble_row(mem, args.a4, args.a5)?;
        write_row(mem, sink, at, row)?;
    }
    if args.a3 {
        sink.set_state_word(sample_word(mem, tls_base, args.a4, args.a5)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[derive(Default, Debug, PartialEq)]
    struct Sink {
        dirty: u32,
        ds: Option<u16>,
        stencil: Option<u32>,
        words: Vec<u64>,
    }
    impl StateSink for Sink {
        fn mark_worker_dirty(&mut self) {
            self.dirty += 1;
        }
        fn set_depth_stencil_id(&mut self, id: u16) {
            self.ds = Some(id);
        }
        fn set_stencil_ref(&mut self, value: u32) {
            self.stencil = Some(value);
        }
        fn set_state_word(&mut self, value: u64) {
            self.words.push(value);
        }
    }

    fn mem() -> FakeMemory {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(LOD_BROADCAST), 2).unwrap();
        m.put_u32(m.g(BIT0_BROADCAST), 1).unwrap();
        m.put_u32(m.g(NIBBLE_MASK), 0xF).unwrap();
        m.put_f32(m.g(NIBBLE_SCALE), f32::from_bits(0x3D88_8889)).unwrap();
        m
    }

    fn masks(m: &FakeMemory) -> [u32; 15] {
        std::array::from_fn(|i| m.u32_at(m.g(DIRTY_MASKS) + 4 * i).unwrap())
    }

    fn lods(m: &FakeMemory) -> [u32; 5] {
        std::array::from_fn(|i| m.u32_at(m.g(CAMERA_BASIS) + 68 * i + 24).unwrap())
    }

    #[test]
    fn lod_odd_stack_one_marks_the_slot() {
        let mut m = mem();
        let mut s = Sink::default();
        let at = LaneSlot { lane: 2, stack: 1 };
        assert!(refresh_drawable_lod_render_state(&mut m, &mut s, at, 3).unwrap());
        let mut want = [0u32; 15];
        for i in [3, 8, 13] {
            want[i] = 2;
        }
        assert_eq!(masks(&m), want);
        assert_eq!(lods(&m), [0, 0, 0, 3, 0]);
        assert_eq!(s.dirty, 1);
        // Idempotence: the same lod writes nothing.
        let before = (masks(&m), lods(&m));
        assert!(!refresh_drawable_lod_render_state(&mut m, &mut s, at, 3).unwrap());
        assert_eq!((masks(&m), lods(&m)), before);
        assert_eq!(s.dirty, 1);
    }

    #[test]
    fn lod_odd_stack_three_broadcasts() {
        let mut m = mem();
        let mut s = Sink::default();
        refresh_drawable_lod_render_state(&mut m, &mut s, LaneSlot { lane: 0, stack: 3 }, 1).unwrap();
        assert_eq!(masks(&m), [2; 15]);
        assert_eq!(lods(&m), [0, 0, 0, 1, 0]);
    }

    #[test]
    fn lod_even_stack_writes_all_five_cells() {
        for lane in 0..4u8 {
            let mut m = mem();
            let mut s = Sink::default();
            refresh_drawable_lod_render_state(&mut m, &mut s, LaneSlot { lane, stack: 0 }, 2).unwrap();
            assert_eq!(masks(&m), [2; 15]);
            assert_eq!(lods(&m), [2; 5]);
            assert_eq!(s.dirty, 5);
        }
    }

    fn bitzero(m: &FakeMemory, cell: usize) -> [f32; 8] {
        std::array::from_fn(|i| m.f32_at(m.g(BIT_ZERO_SOURCE) + 128 * cell + 4 * i).unwrap())
    }

    #[test]
    fn update_render_thread_state_branches() {
        // stack 1, lane 1: slot 2; lane 0 value != 1.0 -> slot marked, cell 2 lane 0 = 1, lanes 4..7 = 1.
        let mut m = mem();
        let mut s = Sink::default();
        update_drawable_render_thread_state(&mut m, &mut s, LaneSlot { lane: 1, stack: 1 }, true, false).unwrap();
        assert_eq!(bitzero(&m, 2), [1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        assert_eq!(bitzero(&m, 0), [0.0; 8]);
        let mut want = [0u32; 15];
        for i in [2, 7, 12] {
            want[i] = 1;
        }
        assert_eq!(masks(&m), want);
        assert_eq!(s.dirty, 2);
        assert!(s.words.is_empty());

        // stack 0: both arms over all five cells.
        let mut m = mem();
        let mut s = Sink::default();
        update_drawable_render_thread_state(&mut m, &mut s, LaneSlot { lane: 0, stack: 0 }, true, true).unwrap();
        for cell in 0..5 {
            assert_eq!(bitzero(&m, cell), [1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        }
        assert_eq!(masks(&m), [1; 15]);
        assert_eq!(s.words, [u64::MAX]);

        // Value already 1.0: first arm writes nothing, second still runs.
        let mut m = mem();
        let at = LaneSlot { lane: 0, stack: 2 };
        m.put_f32(m.g(BIT_ZERO_SOURCE) + 128 * 2, 1.0).unwrap();
        let mut s = Sink::default();
        update_drawable_render_thread_state(&mut m, &mut s, at, true, false).unwrap();
        assert_eq!(s.dirty, 1);
        assert_eq!(bitzero(&m, 2), [1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);

        // flag false: only the invalidation.
        let mut m = mem();
        let mut s = Sink::default();
        update_drawable_render_thread_state(&mut m, &mut s, at, false, true).unwrap();
        assert_eq!((s.dirty, s.words.clone()), (0, vec![u64::MAX]));
        assert_eq!(masks(&m), [0; 15]);
    }

    #[test]
    fn nibble_row_golden() {
        let mut m = mem();
        for i in 0..32u16 {
            m.write(m.g(NIBBLE_TABLE) + 2 * i as usize, &(0x1234u16.wrapping_mul(i + 1)).to_le_bytes()).unwrap();
        }
        let scale = f32::from_bits(0x3D88_8889);
        // a4 = 0: no xor. index = min(40>>3, 31) = 5 -> 0x1234*6 = 0x6D38.
        assert_eq!(nibble_row(&m, 0, 40).unwrap(), [8.0 * scale, 3.0 * scale, 13.0 * scale, 6.0 * scale]);
        // a4 != 0: xor with 0xFFFF & -(u8)a4 sign-extended through `neg edi` on the zero-extended byte.
        // a4 = 1 -> -1 -> low 16 bits 0xFFFF; index 31 (a5 huge) -> 0x1234*32 = 0x4680.
        let v = 0x4680u32 ^ 0xFFFF;
        assert_eq!(nibble_row(&m, 1, u32::MAX).unwrap(), [(v & 15) as f32 * scale, ((v >> 4) & 15) as f32 * scale, ((v >> 8) & 15) as f32 * scale, (v >> 12) as f32 * scale]);
        // a4 = 0x80 -> -0x80 = 0xFF80.
        let v = 0x1234u32 ^ 0xFF80;
        assert_eq!(nibble_row(&m, 0x80, 0).unwrap()[0], (v & 15) as f32 * scale);
    }

    #[test]
    fn prepare_arms() {
        let mut m = mem();
        m.write(m.g(DEPTH_STENCIL_ID), &0x0042u16.to_le_bytes()).unwrap();
        m.put_u32(m.g(STENCIL_REFS) + 4 * 3, 0x77).unwrap();
        m.put_u64(m.g(SAMPLE_TABLE) + 8 * 2, 0x1111_2222_3333_4444).unwrap();
        let mut s = Sink::default();
        let at = LaneSlot { lane: 2, stack: 1 };
        prepare_drawable_related_render_thread_state(&mut m, &mut s, at, None, PrepareArgs { a1: false, a3: true, a4: 0, a5: 16, a6: true }).unwrap();
        assert_eq!((s.ds, s.stencil), (Some(0x42), Some(0x77)));
        assert_eq!(s.words, [0x1111_2222_3333_4444]);
        // a4 xor: -(u8)a4 as u64.
        let mut s = Sink::default();
        prepare_drawable_related_render_thread_state(&mut m, &mut s, at, None, PrepareArgs { a3: true, a4: 1, a5: 16, ..Default::default() }).unwrap();
        assert_eq!(s.words, [0x1111_2222_3333_4444 ^ u64::MAX]);
        // TAA phase selects a 256-byte sub-table; needs the thread flags.
        m.put_u8(m.g(TAA_ENABLED), 1).unwrap();
        m.put_u32(m.g(TAA_FLAGS), 0x10).unwrap();
        assert!(sample_word(&m, None, 0, 16).is_err());
        let tls_base = 0x7000_0000;
        m.put_u32(tls_base - tls::THREAD_FLAGS, 0).unwrap();
        m.put_u32(m.g(THREAD_RECORD) + 0x58, 2).unwrap();
        m.put_u32(m.g(TAA_EFFECT) + 2 * 0x4C + 0x120, 3).unwrap();
        m.put_u64(m.g(SAMPLE_TABLE) + 256 * 3 + 8 * 2, 0xABCD).unwrap();
        assert_eq!(sample_word(&m, Some(tls_base), 0, 16).unwrap(), 0xABCD);
        // a1: invalidation then the nibble row into lanes 4..7.
        let mut s = Sink::default();
        prepare_drawable_related_render_thread_state(&mut m, &mut s, at, Some(tls_base), PrepareArgs { a1: true, a4: 0, a5: 0, ..Default::default() }).unwrap();
        assert_eq!(s.words, [u64::MAX]);
        assert_eq!(s.dirty, 1);
    }
}
