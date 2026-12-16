//! AP3: row sites of the output passes PO-20 (`passlist_post_03837D00.tsv` seq 113-122, range
//! 165) and PO-27 (seq 194-197, range 174) of `RenderFrameWithTemporalReconstruction 03837D00`
//! (brief `docs/engine/boundary-coverage/batch-live1/AP-output-pass-sites.md` section AP3, call
//! map `AO3-po20-po27-calls.md`, `diagnosis/output-routing.md`).
//!
//! Every row has one [`SiteRecorder`] (`chain::register_site`, so `RefuseOutput` preflight admits
//! the PO). Each row evaluates its **stock gate** from title memory (ordered float compares: NaN
//! fails) and logs the gate inputs once per distinct value set; then
//! - gate false (stock records nothing at this row): `Ok(false)`;
//! - gate true with a native owner: the existing recorder (`rec_postfx::postfx_pass`,
//!   `rec_postfx::technique_fullscreen`); a write onto the selected primary is reported by
//!   `PreparedPostfx::record` with `PostFrame::note_output_write`. Every input is resolved first
//!   and all missing ones are reported together, so a refusal records nothing;
//! - gate true without a native owner (or with an input no native owner publishes): a named
//!   [`OutputRefusal`] naming pass, seq, callee VA and the gate that fired.
//!
//! Gate inputs and call arguments were re-read from the original ELF (`_decomp/ps5-retail/
//! eboot.elf`, RIP-relative targets resolved by hand; [R]) where AO3 gives only the cell:
//!
//! - `V = [rsp+18]` is `UiCompositePostBank 0CD4E270 + 0x11E50 * i32 [0E6B6FEC]`
//!   (`03837ED4..03837EF6`, stored at `038380EE`, the only store of `rsp+18`), the same bank row
//!   job 30 reads (`job30::UI_COMPOSITE_POST_BANK`, high dword of `RetailUpdateThreadBufferIndex`).
//! - Seq 114 `082129A0(1)` entry gate (`082129B4..08212A0B`): bank `D51A7B0 + 0x7B0 *
//!   (1 - u32 [D51B760])`, byte `+0x10 == 1` and dword `[D51A448 + 0xD0 * u32(i8 bank+0x1C)] != 0`;
//!   otherwise the body returns without work (`08213616`).
//! - Seq 116 arg1 is `r15 = [rsp+40]` (`0384B5AC`, spilled from `03846457`), arg2 `[rsp+E0]`
//!   (`038458CA`), arg4 `[D6FF330]` (`0384B730`). The two spills have no native publication.
//! - Seq 117/118 rectangle arm: pre-route `03849CC4..03849D2C` / `03849FCB..03849FEB`, bank
//!   index field `+5C` when `fs:-F0 & 6` or `& 0x20`, else `+58` (`0384BA1B..BA37`), bank row
//!   `BED1F90 + 0x38 * i32 [E6B6F90 + field]`, row `+0x12 != 0`, rectangle record
//!   `BED2000 + 48 * (u32 [BED2060] ^ 1) + 0x20` with `-r0 <= r2 && -r1 <= r3` (ordered,
//!   `09C7BE20` = sign mask). Seq 118's colour state is `StartupColorMaskAllStateId 0E7693F0`.
//! - Seq 119-121 dispatch `0384AD2C..0384AD55` precedes seq 113 in the CFG: `u32 [BF0BFC0] == 1 &&
//!   byte [BF0BFC4] & 1` stores dword 4 into `[[C31D4A8]]` (`0384BF29/30`, the FreezeFrame owner
//!   `062A8B60` reads), replayed here at row 113.
//! - Seq 122: `rdi = back(BF6DF20)`, `rsi = back(BF6DF30)` (`0384C201..0384C213`), `rcx =
//!   [D6FF330]`, record `row + 0x1C..0x34` (`0384C1D0..0384C1E3`).
//! - Seq 195 `0385681B` from the normalization arm (`03855F0B..03856080`): adjusted extent from
//!   the active temporal owner `[B3D2138]` vslot `+0x60` (TAA2 `062EAE30` scales both signed dimensions),
//!   else `CD4E260/64`; `cur(S) == P` skips the self-copy (`03855F8C`); relative 25, or 32 when the
//!   source wrapper format byte is `0x18`, the destination `0x1C` and `[E7BBBB4] == 0`
//!   (`03855F9A..5FC5`); configuration `[B3D1540 + 16 * relative]`. The copy then joins
//!   `03856820` (seq 195b test), **bypassing** `0385643F` and seq 194. Arms 1 (resize, seq 193),
//!   4 (TAA2 resolve) and 5 (no writer) all join `03856948`, past seq 194/195.
//! - Seq 197 admission (`03855BDE..03855DB0`): `u32 [C0664EC] == 2` and `back(S) != 0` store
//!   `[C0664EC] = 3` and `[BF6DBE8] = u32 [E7BB964]` (replayed natively), then `[C0664F0] != 0`
//!   and any footage payload lane. In the CFG this precedes seq 192.
//!
//! Seq 193 (normalization arm 1, relative 26 into `P`) is a PO-26 row and is not registered here.
#![allow(dead_code)] // Plans and helpers are also read by the unit tests.

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use ash::vk;
use sv_frame::frame_graph::JobCtx;

use super::chain::{self, OutputRefusal, PostFrame, SiteRecorder};
use super::frame_contract::{FrameKey, TargetRef};
use super::job30::{BANK_STRIDE, UI_COMPOSITE_POST_BANK, UPDATE_THREAD_BUFFER_INDEX};
use super::live_env::{self, TargetOwner};
use super::rec_postfx::{self, RasterStateFacts, StockStateIds};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};

// ---------------------------------------------------------------- cells (original-ELF VAs)

pub(crate) mod cells {
    // PO-20 seq 113 (`0384AEA3/AEB5`).
    pub(crate) const RENDER_W: u32 = 0x0D6F_ABB0;
    pub(crate) const RENDER_H: u32 = 0x0D6F_ABB4;
    pub(crate) const DISPLAY_W: u32 = 0x0D6F_F360;
    pub(crate) const DISPLAY_H: u32 = 0x0D6F_F364;
    // Seq 114 `082129A0` entry gate.
    pub(crate) const DRAWABLE_BANK_SELECT: u32 = 0x0D51_B760;
    pub(crate) const DRAWABLE_BANKS: u32 = 0x0D51_A7B0;
    pub(crate) const DRAWABLE_BANK_STRIDE: u64 = 0x7B0;
    pub(crate) const DRAWABLE_SLOTS: u32 = 0x0D51_A448;
    pub(crate) const DRAWABLE_SLOT_STRIDE: u64 = 0xD0;
    // Seq 115 `0384B707/B710/B719`.
    pub(crate) const RADAR_BYTE: u32 = 0x0D42_AE18;
    pub(crate) const RADAR_COUNT_A: u32 = 0x0CD2_5CD8;
    pub(crate) const RADAR_COUNT_B: u32 = 0x0CD2_6168;
    // Seq 116/122.
    pub(crate) const SCENE_SECOND_R8_UINT_PRIMARY: u32 = 0x0D6F_F330;
    pub(crate) const VIEW_MASK_GATES: [usize; 3] = [0x1C58, 0x1C5C, 0x1CB8];
    pub(crate) const VIEW_MASK_RECORD: usize = 0x1C90;
    pub(crate) const MASK_FIRST: u32 = 0x0BF6_DF20;
    pub(crate) const MASK_SECOND: u32 = 0x0BF6_DF30;
    // Seq 117/118/122 bank route.
    pub(crate) const BANK_FLAGS: [u32; 6] = [0x0BED_1F81, 0x0BED_1F80, 0x0BED_1F82, 0x0BED_1F83, 0x0BED_1F84, 0x0BED_1F85];
    pub(crate) const BANK_REDIRECT: u32 = 0x0BED_1F86;
    pub(crate) const BANK_INDEX_BASE: u32 = 0x0E6B_6F90;
    pub(crate) const BANK_ROWS: u32 = 0x0BED_1F90;
    pub(crate) const BANK_ROW_STRIDE: usize = 0x38;
    pub(crate) const RECT_SELECT: u32 = 0x0BED_2060;
    pub(crate) const RECT_ROWS: u32 = 0x0BED_2000;
    pub(crate) const RECT_ROW_STRIDE: usize = 48;
    // Seq 119-121.
    pub(crate) const CAPTURE_MODE: u32 = 0x0BF0_BFC0;
    pub(crate) const CAPTURE_FLAGS: u32 = 0x0BF0_BFC4;
    pub(crate) const FREEZE_FRAME_OWNER: u32 = 0x0C31_D4A8;
    pub(crate) const SCENE_TAIL_PRIMARY: u32 = 0x0CD4_E250;
    // PO-27.
    pub(crate) const FIRST_DEPTH_EXTENT: u32 = 0x0C04_2D18;
    pub(crate) const SECOND_DEPTH_EXTENT: u32 = 0x0CD7_4850;
    pub(crate) const OUTPUT_W: u32 = 0x0CD4_E260;
    pub(crate) const OUTPUT_H: u32 = 0x0CD4_E264;
    pub(crate) const ACTIVE_TEMPORAL_OWNER: u32 = 0x0B3D_2138;
    pub(crate) const TAA2_OWNER: u32 = 0x0B3D_2DB0;
    pub(crate) const TAA2_VTABLE: u32 = 0x0A34_C4E0;
    pub(crate) const TAA2_EXTENT: u32 = 0x062E_AE30;
    pub(crate) const HDR_OUTPUT_ENABLE: u32 = 0x0E7B_BBB4;
    pub(crate) const DIRECT_ROUTE_DISABLE: u32 = 0x0E3B_DD41;
    pub(crate) const DIRECT_ROUTE_ENABLE: u32 = 0x0B3D_2128;
    pub(crate) const SELECTED_MODE: u32 = 0x0B3D_2130;
    pub(crate) const MENU_SCALE_TARGET: u32 = 0x0BF0_F0F0;
    pub(crate) const CONFIG_COPY_BASE: u32 = 0x0B3D_1540;
    pub(crate) const CONFIG_MENU_TO_SELECTED: u32 = 0x0B3D_16D0;
    pub(crate) const CONFIG_MENU: u32 = 0x0B3D_1518;
    pub(crate) const VIEW_MENU_COPY: usize = 0x11D64;
    pub(crate) const VIEW_EXPLICIT_EXPOSURE: usize = 0x210;
    pub(crate) const LUX_BANK_INDEX_USED: u32 = 0x0BF0_3728;
    // Seq 197.
    pub(crate) const CAPTURE_STATE: u32 = 0x0C06_64EC;
    pub(crate) const CAPTURE_WRAPPER: u32 = 0x0C06_64F0;
    pub(crate) const CAPTURE_EPOCH: u32 = 0x0BF6_DBE8;
    pub(crate) const FRAME_EPOCH: u32 = 0x0E7B_B964;
    /// Ordered `f32 > 0` lanes of the `vcmpltps` at `03855D08` (xmm `C062280`, then inserts / broadcasts).
    pub(crate) const FOOTAGE_F32_VECTOR: [u32; 8] =
        [0x0C06_2280, 0x0C05_FDC4, 0x0C05_FED4, 0x0C05_FFE4, 0x0C06_00F4, 0x0C06_0204, 0x0C06_0314, 0x0C06_0424];
    pub(crate) const FOOTAGE_F32: [u32; 4] = [0x0C06_0534, 0x0C06_0644, 0x0C06_0754, 0x0C06_45F0];
    pub(crate) const FOOTAGE_I32: [u32; 5] = [0x0C06_10E4, 0x0C06_1984, 0x0C06_2224, 0x0C06_2990, 0x0C06_30A0];
    pub(crate) const FOOTAGE_BYTE: u32 = 0x0C05_FDAC;
}

// ---------------------------------------------------------------- title reads

fn u8g(mem: &dyn TitleMemory, va: u32) -> Result<u8> {
    mem.u8_at(mem.global(va))
}
fn u32g(mem: &dyn TitleMemory, va: u32) -> Result<u32> {
    mem.u32_at(mem.global(va))
}
fn u64g(mem: &dyn TitleMemory, va: u32) -> Result<u64> {
    mem.u64_at(mem.global(va))
}
fn f32g(mem: &dyn TitleMemory, va: u32) -> Result<f32> {
    mem.f32_at(mem.global(va))
}

/// `V = [rsp+18]`: the frame's settings row of `UiCompositePostBank` (see module doc).
pub(crate) fn view_row(mem: &dyn TitleMemory) -> Result<usize> {
    let index = mem.u32_at(mem.global(UPDATE_THREAD_BUFFER_INDEX) + 4)? as i32;
    Ok(mem.global(UI_COMPOSITE_POST_BANK).wrapping_add_signed(BANK_STRIDE as isize * index as isize))
}

/// `fs:-0xF0` of the job's title thread (`None`: the guest TLS of this thread is unknown).
fn thread_flags(mem: &dyn TitleMemory, tls_base: Option<usize>) -> Result<Option<u32>> {
    tls_base.map(|t| mem.u32_at(t - tls::THREAD_FLAGS)).transpose()
}

/// One representative per class the stock tests distinguish (`& 6`, `& 0x20`, neither).
fn flag_classes(flags: Option<u32>) -> Vec<u32> {
    match flags {
        Some(f) => vec![f],
        None => vec![0x2, 0x20, 0x0],
    }
}

/// Stock gate of one row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Gate<T> {
    Off,
    On(T),
    /// The gate depends on an input with no native publication (named).
    Unknown(String),
}

/// Evaluates `eval` for every thread-flag class; agreement decides, disagreement is unknown.
fn over_flags<T: Clone + PartialEq + std::fmt::Debug>(
    flags: Option<u32>,
    mut eval: impl FnMut(u32) -> Result<Gate<T>>,
) -> Result<Gate<T>> {
    let mut first: Option<Gate<T>> = None;
    for f in flag_classes(flags) {
        let g = eval(f)?;
        match &first {
            None => first = Some(g),
            Some(prev) if *prev == g => {}
            Some(_) => {
                return Ok(Gate::Unknown(
                    "the row depends on the 03837D00 thread flags fs:-F0 (& 6 / & 0x20) and the guest TLS of the job \
                     thread is not published (title_mem::guest_tls)"
                        .into(),
                ));
            }
        }
    }
    Ok(first.unwrap_or(Gate::Off))
}

/// Ordered `x > 0` (stock `vucomiss; jbe skip` / `ja take`): NaN fails.
fn positive(x: f32) -> bool {
    x > 0.0
}

/// FNV-1a over the gate inputs (the `observe_once` key).
fn key(values: &[u64]) -> u64 {
    values.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| {
        v.to_le_bytes().iter().fold(h, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    })
}

/// `observe_once` key of a decision's text.
fn key_str(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn log_gate(site: &'static str, values: &[u64], line: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(site, key(values), || format!("AP3 {site}: {}", line()));
}

// ---------------------------------------------------------------- PO-20 gates

/// Seq 113: render extent `D6FABB0/B4` differs from display `D6FF360/364` (CS935 arm `0384B0A2`).
pub(crate) fn depth_upscale_gate(mem: &dyn TitleMemory) -> Result<(bool, [u32; 4])> {
    let v = [u32g(mem, cells::RENDER_W)?, u32g(mem, cells::RENDER_H)?, u32g(mem, cells::DISPLAY_W)?, u32g(mem, cells::DISPLAY_H)?];
    Ok((v[0] != v[2] || v[1] != v[3], v))
}

/// The CS935 constant record `(W, H, 0, 0)` (16 B, `rsp+14C0`) and its 8x8 groups.
pub(crate) fn depth_upscale_dispatch(width: u32, height: u32) -> ([u8; 16], [u32; 3]) {
    let (w, h) = (width.max(1), height.max(1));
    let mut record = [0u8; 16];
    record[0..4].copy_from_slice(&w.to_le_bytes());
    record[4..8].copy_from_slice(&h.to_le_bytes());
    (record, [w.div_ceil(8), h.div_ceil(8), 1])
}

/// Seq 114: the `082129A0(1)` entry gate (module doc). `Ok((runs, bank select, bank byte, slot dword))`.
pub(crate) fn drawable_records_gate(mem: &dyn TitleMemory) -> Result<(bool, [u64; 3])> {
    let select = u32g(mem, cells::DRAWABLE_BANK_SELECT)?;
    let bank = (mem.global(cells::DRAWABLE_BANKS) as u64)
        .wrapping_add(1u64.wrapping_sub(u64::from(select)).wrapping_mul(cells::DRAWABLE_BANK_STRIDE)) as usize;
    let active = mem.u8_at(bank + 0x10)?;
    if active != 1 {
        return Ok((false, [u64::from(select), u64::from(active), 0]));
    }
    // `movsx rax, byte [bank+1C]; mov eax, eax; imul rax, 0D0h`.
    let index = u64::from(mem.u8_at(bank + 0x1C)? as i8 as i32 as u32);
    let slot = mem.u32_at((mem.global(cells::DRAWABLE_SLOTS) as u64).wrapping_add(index.wrapping_mul(cells::DRAWABLE_SLOT_STRIDE)) as usize)?;
    Ok((slot != 0, [u64::from(select), u64::from(active), u64::from(slot)]))
}

/// Seq 115: any nonzero `u8 [D42AE18]`, `u32 [CD25CD8]`, `u32 [CD26168]`.
pub(crate) fn radar_gate(mem: &dyn TitleMemory) -> Result<(bool, [u32; 3])> {
    let v = [u32::from(u8g(mem, cells::RADAR_BYTE)?), u32g(mem, cells::RADAR_COUNT_A)?, u32g(mem, cells::RADAR_COUNT_B)?];
    Ok((v.iter().any(|&x| x != 0), v))
}

/// Seq 116, title-memory part: ordered `V+1C58/+1C5C/+1CB8 > 0` and `[D6FF330] != 0`. The two
/// outer spills `[rsp+40]` / `[rsp+E0]` are also tested nonnull by stock.
pub(crate) fn entity_mask_116_gate(mem: &dyn TitleMemory, view: usize) -> Result<(bool, [u64; 4])> {
    let [a, b, c] = cells::VIEW_MASK_GATES.map(|o| mem.f32_at(view + o));
    let f = [a?, b?, c?];
    let target = u64g(mem, cells::SCENE_SECOND_R8_UINT_PRIMARY)?;
    let on = f.iter().all(|&x| positive(x)) && target != 0;
    Ok((on, [u64::from(f[0].to_bits()), u64::from(f[1].to_bits()), u64::from(f[2].to_bits()), target]))
}

fn bank_row(mem: &dyn TitleMemory, field: usize) -> Result<usize> {
    let index = mem.u32_at(mem.global(cells::BANK_INDEX_BASE) + field)? as i32;
    Ok(mem.global(cells::BANK_ROWS).wrapping_add_signed(cells::BANK_ROW_STRIDE as isize * index as isize))
}

fn bank_field(flags: u32) -> usize {
    if flags & 6 != 0 || flags & 0x20 != 0 { 0x5C } else { 0x58 }
}

/// The shared bank pre-route (`03849CC4..03849D2C` for 117/118, `0384B7EF..0384B857` and
/// `0384C165..C185` for 122): `fs:-F0 & 6` -> bank row (`+5C`) byte `+0x10 != 0`; else any of
/// `BED1F81/80/82/83/84/85 != 0` or `BED1F86 == 1`.
pub(super) fn bank_pre_route(mem: &dyn TitleMemory, flags: u32) -> Result<bool> {
    if flags & 6 != 0 {
        return Ok(mem.u8_at(bank_row(mem, 0x5C)? + 0x10)? != 0);
    }
    for va in cells::BANK_FLAGS {
        if u8g(mem, va)? != 0 {
            return Ok(true);
        }
    }
    Ok(u8g(mem, cells::BANK_REDIRECT)? == 1)
}

/// Seq 117/118: the rectangle arm (module doc). `On(rect record r0..r3)`.
pub(crate) fn rectangle_arm_gate(mem: &dyn TitleMemory, flags: Option<u32>) -> Result<Gate<[u32; 4]>> {
    over_flags(flags, |f| {
        if !bank_pre_route(mem, f)? {
            return Ok(Gate::Off);
        }
        if mem.u8_at(bank_row(mem, bank_field(f))? + 0x12)? == 0 {
            return Ok(Gate::Off);
        }
        let select = u32g(mem, cells::RECT_SELECT)?;
        let row = mem.global(cells::RECT_ROWS) + cells::RECT_ROW_STRIDE * ((select ^ 1) as usize) + 0x20;
        let r = [mem.f32_at(row)?, mem.f32_at(row + 4)?, mem.f32_at(row + 8)?, mem.f32_at(row + 12)?];
        // `vcmpleps(-r, (r2, r3, r3, r3))`, both low lanes must be true (ordered).
        let admitted = -r[0] <= r[2] && -r[1] <= r[3];
        Ok(if admitted { Gate::On(r.map(f32::to_bits)) } else { Gate::Off })
    })
}

/// Seq 119-121 mode cells (`0384AD2C..AD55`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CaptureMode {
    pub mode: u32,
    pub flags: u8,
}
impl CaptureMode {
    pub(crate) fn read(mem: &dyn TitleMemory) -> Result<Self> {
        Ok(Self { mode: u32g(mem, cells::CAPTURE_MODE)?, flags: u8g(mem, cells::CAPTURE_FLAGS)? })
    }
    /// `0384BF29/30`: the FreezeFrame owner's first dword becomes 4.
    pub(crate) fn stores_owner_state(self) -> bool {
        self.mode == 1 && self.flags & 1 != 0
    }
    pub(crate) fn seq119(self) -> bool {
        self.mode == 1 && self.flags != 0
    }
    pub(crate) fn seq120(self) -> bool {
        self.mode == 1
    }
    pub(crate) fn seq121(self) -> bool {
        self.mode == 2 && self.flags != 0
    }
}

/// Seq 122: bank pre-route, then the 24 B record of bank row `+0x1C` (field by thread flags) has a
/// nonzero or unordered lane (`vcmpneqps` over lanes 0..3, then lanes 4/5 `jne/jp`).
pub(crate) fn entity_mask_122_gate(mem: &dyn TitleMemory, flags: Option<u32>) -> Result<Gate<[u8; 24]>> {
    over_flags(flags, |f| {
        if !bank_pre_route(mem, f)? {
            return Ok(Gate::Off);
        }
        let row = bank_row(mem, bank_field(f))?;
        let mut record = [0u8; 24];
        mem.read(row + 0x1C, &mut record)?;
        let lane = |i: usize| f32::from_le_bytes(record[4 * i..4 * i + 4].try_into().expect("four bytes"));
        let admitted = (0..6).any(|i| lane(i) != 0.0 || lane(i).is_nan());
        Ok(if admitted { Gate::On(record) } else { Gate::Off })
    })
}

// ---------------------------------------------------------------- PO-27 routes

/// Identity of one target for the normalization tests: its engine view identity (the stock
/// wrapper pointer compare) and native view format (for the `+0x13` format byte test).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Ident {
    pub view: usize,
    pub format: vk::Format,
}
impl Ident {
    pub(crate) fn of(t: &TargetRef) -> Self {
        Self { view: t.engine_view_identity, format: t.facts.fact().view_format }
    }
}

/// `wrapper+0x13 == code` [I]: the native view format equals the engine format code's format.
fn has_engine_format(t: Ident, code: u8) -> Option<bool> {
    crate::vk_formats::engine_format_to_vk(code, 0).map(|f| f.format == t.format)
}

/// Which normalization arm `03855EAB` takes (output-routing.md, module doc).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Route {
    /// `[rsp+A0] != 0` (resize x mode 1): seq 193 (PO-26), then `03856948`.
    Resize193,
    /// `cur(S) == P` with full adjusted extent: no self-copy; `0385643F` follows.
    Identity,
    /// `back(S) -> P` at `0385681B` (seq 195a from `03856078`), then `03856820`.
    Copy { relative: u8 },
    /// Undecidable natively (named).
    Unknown(String),
}

/// `[rsp+A0]`: resize (`D6FABB0/B4` vs `CD4E260/64`, `0384C333/C341`) AND temporal mode 1 on the
/// direct route (`E3BDD41 == 0 && B3D2128 != 0 && B3D2130 == 1`; the cold route returns false).
pub(crate) fn resize_mode1(mem: &dyn TitleMemory) -> Result<(bool, [u32; 7])> {
    let v = [
        u32g(mem, cells::RENDER_W)?,
        u32g(mem, cells::RENDER_H)?,
        u32g(mem, cells::OUTPUT_W)?,
        u32g(mem, cells::OUTPUT_H)?,
        u32::from(u8g(mem, cells::DIRECT_ROUTE_DISABLE)?),
        u32::from(u8g(mem, cells::DIRECT_ROUTE_ENABLE)?),
        u32g(mem, cells::SELECTED_MODE)?,
    ];
    let resize = v[0] != v[2] || v[1] != v[3];
    let mode1 = v[4] == 0 && v[5] != 0 && v[6] == 1;
    Ok((resize && mode1, v))
}

/// 062EAE30 uses signed VCVTSI2SS, VMULSS and VCVTTSS2SI. The latter
/// returns the indefinite integer on unordered or out-of-range input.
fn taa2_dimension(value: i32, scale: f32) -> i32 {
    let scaled = value as f32 * scale;
    if (-2147483648.0..2147483648.0).contains(&scaled) {
        scaled as i32
    } else {
        i32::MIN
    }
}

pub(crate) fn normalization_route(mem: &dyn TitleMemory, staging: Option<Ident>, primary: Ident) -> Result<Route> {
    let (resize, inputs) = resize_mode1(mem)?;
    if resize {
        return Ok(Route::Resize193);
    }
    let owner = u64g(mem, cells::ACTIVE_TEMPORAL_OWNER)?;
    if owner != 0 {
        // 03855F57 dispatches through the live vtable. Only the TAA2
        // singleton and its original slot have this scale field and ABI.
        if owner != mem.global(cells::TAA2_OWNER) as u64 {
            return Ok(Route::Unknown(format!("03855F57 unknown temporal owner [B3D2138] = {owner:#x}")));
        }
        let vtable = mem.u64_at(owner as usize)?;
        if vtable != mem.global(cells::TAA2_VTABLE) as u64 {
            return Ok(Route::Unknown(format!("03855F57 unknown TAA2 vtable {vtable:#x}")));
        }
        let slot = mem.u64_at(vtable as usize + 0x60)?;
        if slot != mem.global(cells::TAA2_EXTENT) as u64 {
            return Ok(Route::Unknown(format!("03855F57 unknown TAA2 vslot +0x60 = {slot:#x}")));
        }
        let scale = mem.f32_at(owner as usize + 0x94)?;
        let [w, h] = [inputs[2] as i32, inputs[3] as i32];
        let [aw, ah] = [w, h].map(|v| taa2_dimension(v, scale));
        // The signed comparisons at 03855F7B and 03855F84 precede the
        // self-copy check. A smaller result takes a separate resolve arm.
        if aw < w || ah < h {
            return Ok(Route::Unknown(format!(
                "03856085 smaller TAA2 extent {aw}x{ah} from {w}x{h} scale={scale:?} requires temporal resolve"
            )));
        }
    }
    let Some(source) = staging else {
        return Ok(Route::Unknown("MissingPublication: the staging tuple S (rsp+280, G ?: A) has no native owner".into()));
    };
    if source.view == primary.view {
        return Ok(Route::Identity);
    }
    let hdr = u8g(mem, cells::HDR_OUTPUT_ENABLE)?;
    let (Some(src18), Some(dst1c)) = (has_engine_format(source, 0x18), has_engine_format(primary, 0x1C)) else {
        return Ok(Route::Unknown("engine format codes 0x18/0x1C have no native format mapping".into()));
    };
    Ok(Route::Copy { relative: if src18 && dst1c && hdr == 0 { 32 } else { 25 } })
}

/// `0385643F`: `C042D18/CD74850` differ from `D6FF360/364` (seq 194 and 195a from `0385676C`).
pub(crate) fn menu_scale_gate(mem: &dyn TitleMemory) -> Result<(bool, [u32; 4])> {
    let v = [
        u32g(mem, cells::FIRST_DEPTH_EXTENT)?,
        u32g(mem, cells::SECOND_DEPTH_EXTENT)?,
        u32g(mem, cells::DISPLAY_W)?,
        u32g(mem, cells::DISPLAY_H)?,
    ];
    Ok((v[0] != v[2] || v[1] != v[3], v))
}

/// Seq 197 admission (module doc). `stores`: `C0664EC == 2` with a nonnull `back(S)` (the CPU
/// stores happen); `footage`: `[C0664F0] != 0` and a payload lane qualifies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FootageGate {
    pub state: u32,
    pub wrapper: u64,
    pub payload: bool,
}
impl FootageGate {
    pub(crate) fn read(mem: &dyn TitleMemory) -> Result<Self> {
        let mut payload = false;
        for va in cells::FOOTAGE_F32_VECTOR.iter().chain(&cells::FOOTAGE_F32) {
            payload |= positive(f32g(mem, *va)?);
        }
        for va in cells::FOOTAGE_I32 {
            payload |= (u32g(mem, va)? as i32) > 0;
        }
        payload |= u8g(mem, cells::FOOTAGE_BYTE)? != 0;
        Ok(Self { state: u32g(mem, cells::CAPTURE_STATE)?, wrapper: u64g(mem, cells::CAPTURE_WRAPPER)?, payload })
    }
    pub(crate) fn armed(self) -> bool {
        self.state == 2
    }
    pub(crate) fn footage(self) -> bool {
        self.armed() && self.wrapper != 0 && self.payload
    }
}

/// Seq 196 variant (`03856955`, `03856B08..B7A`): explicit exposure (seq 213, CS51) when ordered
/// `f32 [V+210] > 0`; else on the direct route relative 15 (`B3D2130 < 2 || == 6`), 16, or 17
/// (`== 5`); the cold capability route is named.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExposureVariant {
    Explicit,
    Automatic { relative: u8 },
    ColdRoute,
}
pub(crate) fn exposure_variant(mem: &dyn TitleMemory, view: usize) -> Result<ExposureVariant> {
    if positive(mem.f32_at(view + cells::VIEW_EXPLICIT_EXPOSURE)?) {
        return Ok(ExposureVariant::Explicit);
    }
    if u8g(mem, cells::DIRECT_ROUTE_DISABLE)? != 0 || u8g(mem, cells::DIRECT_ROUTE_ENABLE)? == 0 {
        return Ok(ExposureVariant::ColdRoute);
    }
    let mode = u32g(mem, cells::SELECTED_MODE)?;
    let relative = if mode == 5 {
        17
    } else if mode < 2 || mode == 6 {
        15
    } else {
        16
    };
    Ok(ExposureVariant::Automatic { relative })
}

// ---------------------------------------------------------------- plans

/// A sampled source of one native draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Src {
    /// `back(cur(S))`, `cur(S) = G ?: A` of the staging tuple.
    StagingCurrent,
    /// `back([cell])` of a keyed wrapper cell.
    Keyed { cell: u32, name: &'static str },
}

/// The colour destination of one native draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Dst {
    /// The stable selected primary `P = [rsp+100]` (`PostFrame.state.selected_primary`).
    SelectedPrimary,
    Keyed { cell: u32, name: &'static str },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PostfxDraw {
    pub seq: u16,
    pub site: u32,
    pub relative: u8,
    /// `012DE6D0 a6` configuration cell (logged; the fixed ids come from `012DE9B0`).
    pub config: u32,
    pub input: Src,
    pub destination: Dst,
    /// Seq 194 calls `0197AF70` directly with a display/adjusted scale (`a8/a9`).
    pub direct_scaled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// Stock records nothing at this row (reason logged once).
    Nothing(String),
    Postfx(Vec<PostfxDraw>),
    Fullscreen { record: [u8; 24] },
    Refuse(String),
}

const MENU_SCALE: Dst = Dst::Keyed { cell: cells::MENU_SCALE_TARGET, name: "PostFxMenuScaleTarget [BF0F0F0]" };
const MENU_SCALE_SRC: Src = Src::Keyed { cell: cells::MENU_SCALE_TARGET, name: "PostFxMenuScaleTarget [BF0F0F0]" };

fn route_refusal(seq: u16, route: &Route) -> Option<Action> {
    match route {
        Route::Unknown(why) => Some(Action::Refuse(format!("row {seq}: the 03855EAB normalization arm is undecidable: {why}"))),
        _ => None,
    }
}

/// Seq 194 plan.
pub(crate) fn plan_194(route: &Route, menu_scale: bool) -> Action {
    if let Some(refusal) = route_refusal(194, route) {
        return refusal;
    }
    match (route, menu_scale) {
        (Route::Identity, true) => Action::Postfx(vec![PostfxDraw {
            seq: 194,
            site: 0x0385_674F,
            relative: 25,
            config: cells::CONFIG_MENU,
            input: Src::StagingCurrent,
            destination: MENU_SCALE,
            direct_scaled: true,
        }]),
        (Route::Identity, false) => Action::Nothing("0385643F: equal extents C042D18/CD74850 == D6FF360/364 (to 03856820)".into()),
        (Route::Copy { .. }, _) => Action::Nothing("the normalization copy 0385681B joins 03856820, bypassing 0385643F".into()),
        (Route::Resize193, _) => Action::Nothing("resize arm (seq 193, PO-26) joins 03856948".into()),
        (Route::Unknown(_), _) => unreachable!("refused above"),
    }
}

/// Seq 195 plan: 195a from its reached predecessor, then 195b when `u8 [V+11D64] == 1`.
pub(crate) fn plan_195(route: &Route, menu_scale: bool, menu_copy: bool) -> Action {
    if let Some(refusal) = route_refusal(195, route) {
        return refusal;
    }
    let mut draws = Vec::new();
    match (route, menu_scale) {
        (Route::Resize193, _) => return Action::Nothing("resize arm (seq 193, PO-26) joins 03856948, past seq 195".into()),
        (Route::Copy { relative }, _) => draws.push(PostfxDraw {
            seq: 195,
            site: 0x0385_681B,
            relative: *relative,
            config: cells::CONFIG_COPY_BASE + 16 * u32::from(*relative),
            input: Src::StagingCurrent,
            destination: Dst::SelectedPrimary,
            direct_scaled: false,
        }),
        (Route::Identity, true) => draws.push(PostfxDraw {
            seq: 195,
            site: 0x0385_681B,
            relative: 25,
            config: cells::CONFIG_MENU_TO_SELECTED,
            input: MENU_SCALE_SRC,
            destination: Dst::SelectedPrimary,
            direct_scaled: false,
        }),
        // Self-copy skip (03855F8C) and equal menu extents: no 195a.
        (Route::Identity, false) => {}
        (Route::Unknown(_), _) => unreachable!("refused above"),
    }
    if menu_copy {
        draws.push(PostfxDraw {
            seq: 195,
            site: 0x0385_68E4,
            relative: 25,
            config: cells::CONFIG_MENU,
            input: Src::StagingCurrent,
            destination: MENU_SCALE,
            direct_scaled: false,
        });
    }
    if draws.is_empty() {
        Action::Nothing("self-copy skipped (cur(S) == P, 03855F8C), equal menu extents and V+11D64 != 1".into())
    } else {
        Action::Postfx(draws)
    }
}

// ---------------------------------------------------------------- outer records

/// The outer `03837D00` CPU records both `012DE6D0` calls of seq 194/195 pass: `rsp+380` (1392 B)
/// and `rsp+320` (96 B). They are built by CPU stores across PO-25..PO-27 (AO3: field trace open);
/// the producer that owns them publishes here for its frame. Nothing does yet, so the draws refuse.
struct OuterRecords {
    frame: FrameKey,
    record: Box<[u8; 1392]>,
    constants: [u8; 96],
}
static OUTER_RECORDS: Mutex<Option<OuterRecords>> = Mutex::new(None);

/// Publishes the outer `rsp+380` / `rsp+320` records of `frame` (latest stock bytes).
pub(crate) fn publish_outer_records(frame: FrameKey, record: Box<[u8; 1392]>, constants: [u8; 96]) {
    if let Ok(mut slot) = OUTER_RECORDS.lock() {
        *slot = Some(OuterRecords { frame, record, constants });
    }
}

fn outer_records(frame: FrameKey) -> Option<(Box<[u8; 1392]>, [u8; 96])> {
    let slot = OUTER_RECORDS.lock().ok()?;
    slot.as_ref().filter(|r| r.frame == frame).map(|r| (r.record.clone(), r.constants))
}

fn update_outer_constants(frame: FrameKey, constants: [u8; 96]) {
    if let Ok(mut slot) = OUTER_RECORDS.lock()
        && let Some(r) = slot.as_mut().filter(|r| r.frame == frame)
    {
        r.constants = constants;
    }
}

// ---------------------------------------------------------------- live execution

fn refusal(pass: &'static str, why: String) -> anyhow::Error {
    OutputRefusal { pass, why }.into()
}

const MENU_SCALE_CREATOR: &str = "creator not mapped (AO3: selected at 0385669E / 038568B8 as the menu-scale working target)";

/// # Safety
/// `image` is the live mapped title image of the running job.
unsafe fn resolve_src(image: usize, frame: &PostFrame, src: Src) -> Result<TargetRef> {
    match src {
        Src::StagingCurrent => {
            let tuple = frame.state.staging.as_ref().context(
                "MissingPublication: the staging tuple S (rsp+280) has no native owner (PostFrame.state.staging)",
            )?;
            let t = tuple.source()?.clone();
            anyhow::ensure!(
                t.facts.fact().view_usage.contains(vk::ImageUsageFlags::SAMPLED),
                "MissingPublication: cur(S) has no sampled view"
            );
            Ok(t)
        }
        Src::Keyed { cell, name } => {
            let owner = TargetOwner::Keyed { cell, name, creator: MENU_SCALE_CREATOR };
            // SAFETY: caller contract.
            let attested = unsafe { live_env::attest_target(image, frame.frame.device_epoch, owner, frame) }?;
            Ok(attested.sampled(name)?.clone())
        }
    }
}

/// # Safety
/// As [`resolve_src`].
unsafe fn resolve_dst(image: usize, frame: &PostFrame, dst: Dst) -> Result<TargetRef> {
    let (owner, name) = match dst {
        Dst::SelectedPrimary => (TargetOwner::Primary, "selected primary P"),
        Dst::Keyed { cell, name } => (TargetOwner::Keyed { cell, name, creator: MENU_SCALE_CREATOR }, name),
    };
    // SAFETY: caller contract.
    let attested = unsafe { live_env::attest_target(image, frame.frame.device_epoch, owner, frame) }?;
    Ok(attested.attachment(name)?.clone())
}

fn job_image(misses: &mut Vec<String>) -> Option<usize> {
    crate::native_mainview::services::job_env()
        .map(|env| env.image)
        .map_err(|e| misses.push(format!("MissingPublication: no native render job on this thread: {e:#}")))
        .ok()
}

/// One `012DE6D0` draw (seq 194/195): every input resolved first, all misses reported together.
fn record_postfx(ctx: &mut JobCtx<'_>, frame: &mut PostFrame, mem: &dyn TitleMemory, draw: &PostfxDraw) -> Result<()> {
    let mut misses = Vec::new();
    if draw.direct_scaled {
        misses.push(
            "SelectedShaderUnavailable: the direct 0197AF70 call passes a display/adjusted scale (a8/a9) that \
             rec_postfx::postfx_pass (012DE6D0: null offset/scale) does not carry"
                .to_owned(),
        );
    }
    let records = outer_records(frame.frame);
    if records.is_none() {
        misses.push(
            "MissingPublication: the outer 03837D00 records rsp+380 (1392 B) and rsp+320 (96 B) have no native \
             producer (publish_outer_records)"
                .to_owned(),
        );
    }
    let image = job_image(&mut misses);
    let mut take = |r: Result<TargetRef>| r.map_err(|e| misses.push(format!("{e:#}"))).ok();
    // SAFETY: the job's mapped title image.
    let (input, destination, black) = match image {
        Some(image) => unsafe {
            (
                take(resolve_src(image, frame, draw.input)),
                take(resolve_dst(image, frame, draw.destination)),
                take(
                    live_env::attest_target(image, frame.frame.device_epoch, live_env::black_slot(), frame)
                        .and_then(|a| a.sampled("RetailDefaultBlackOpaque2dSlot").cloned()),
                ),
            )
        },
        None => (None, None, None),
    };
    let position = live_env::position_stream().map_err(|e| misses.push(format!("{e:#}"))).ok();
    let state = match (image, &destination) {
        // SAFETY: the mapped title image; 012DE9B0's fixed ids and blend constants.
        (Some(image), Some(dst)) => unsafe {
            RasterStateFacts::resolve(image, StockStateIds::postfx_pass(image), Some(rec_postfx::POSTFX_BLEND_CONSTANTS), dst)
        }
        .map_err(|e| misses.push(format!("{e:#}")))
        .ok(),
        _ => None,
    };
    let env = image.and_then(|image| live_env::PostRecordEnv::new(image, frame).map_err(|e| misses.push(format!("{e:#}"))).ok());
    let phase = u32g(mem, rec_postfx::CELL_POSTFX_PHASE as u32).map_err(|e| misses.push(format!("{e:#}"))).ok();
    let ring = crate::native_mainview::job::services(ctx).map(|(_, ring)| ring);
    if ring.is_none() {
        misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".to_owned());
    }
    let (Some((record, constants)), Some(input), Some(destination), Some(black), Some(position), Some(state), Some(mut env), Some(phase), Some(ring), true) =
        (records, input, destination, black, position, state, env, phase, ring, misses.is_empty())
    else {
        return Err(refusal(
            "PO-27",
            format!(
                "row {} 012DE6D0 at {:08X} (postfx relative {}, config [{:08X}], {:?} -> {:?}) cannot record natively: {}",
                draw.seq,
                draw.site,
                draw.relative,
                draw.config,
                draw.input,
                draw.destination,
                misses.join("; ")
            ),
        ));
    };
    let prepared = env.prepare("postfx", ring, |penv| {
        // SAFETY: live env of this job's recording; the ids are this draw's effective state.
        unsafe {
            rec_postfx::postfx_pass(
                rec_postfx::PostfxPassCall {
                    site: draw.site,
                    relative: draw.relative,
                    phase,
                    record: &record,
                    constants: &constants,
                    destination: &destination,
                    input: &input,
                    black: &black,
                    inherited: &[],
                    position: &position,
                },
                state,
                penv,
            )
        }
    })?;
    let after = prepared.caller_constants().copied();
    let receipt = env.record(prepared, frame)?;
    if let Some(after) = after {
        update_outer_constants(frame.frame, after);
    }
    log_gate("PO-27 012DE6D0 recorded", &[u64::from(draw.site), u64::from(receipt.wrote_selected_output)], || {
        format!(
            "row {} {:08X} relative {} {:?} -> {:?} recorded (selected output write: {})",
            draw.seq, draw.site, draw.relative, draw.input, draw.destination, receipt.wrote_selected_output
        )
    });
    Ok(())
}

/// Raster/depth ids `0646CA00` inherits from the console context (`ctx+1221C`, `ctx+1221E`): no
/// native owner tracks the caller's state at seq 122.
fn inherited_fullscreen_state() -> Option<(u8, u16)> {
    None
}

/// Seq 122 `0646CA00(back(BF6DF20), back(BF6DF30), record, [D6FF330])`.
fn record_fullscreen_122(ctx: &mut JobCtx<'_>, frame: &mut PostFrame, record: &[u8; 24]) -> Result<()> {
    let mut misses = Vec::new();
    let image = job_image(&mut misses);
    let epoch = frame.frame.device_epoch;
    let keyed = |cell: u32, name: &'static str| TargetOwner::Keyed {
        cell,
        name,
        creator: "see AO3 seq 122 (TemporalReconstructionInputCellE00 / g_retailSceneSecondR8UintPrimary publications)",
    };
    let mut take = |r: Result<TargetRef>| r.map_err(|e| misses.push(format!("{e:#}"))).ok();
    // SAFETY: the job's mapped title image.
    let (first, second, destination) = match image {
        Some(image) => unsafe {
            (
                take(live_env::attest_target(image, epoch, keyed(cells::MASK_FIRST, "[BF6DF20]"), frame).and_then(|a| a.sampled("back(BF6DF20)").cloned())),
                take(live_env::attest_target(image, epoch, keyed(cells::MASK_SECOND, "[BF6DF30]"), frame).and_then(|a| a.sampled("back(BF6DF30)").cloned())),
                take(
                    live_env::attest_target(image, epoch, keyed(cells::SCENE_SECOND_R8_UINT_PRIMARY, "g_retailSceneSecondR8UintPrimary [D6FF330]"), frame)
                        .and_then(|a| a.attachment("[D6FF330]").cloned()),
                ),
            )
        },
        None => (None, None, None),
    };
    let inherited = inherited_fullscreen_state();
    if inherited.is_none() {
        misses.push(
            "MissingPublication: 0646CA00 inherits the raster/depth state ids of the console context (ctx+1221C / \
             ctx+1221E) at 0384C21F; no native owner tracks them"
                .to_owned(),
        );
    }
    let state = match (image, &destination, inherited) {
        // SAFETY: the mapped title image; 0646CA00's colour id with the inherited raster/depth.
        (Some(image), Some(dst), Some((raster, depth))) => unsafe {
            RasterStateFacts::resolve(image, StockStateIds::fullscreen(image, raster, depth), None, dst)
        }
        .map_err(|e| misses.push(format!("{e:#}")))
        .ok(),
        _ => None,
    };
    let env = image.and_then(|image| live_env::PostRecordEnv::new(image, frame).map_err(|e| misses.push(format!("{e:#}"))).ok());
    let ring = crate::native_mainview::job::services(ctx).map(|(_, ring)| ring);
    if ring.is_none() {
        misses.push("MissingPublication: the job context has no constant ring (ContextServices.ring)".to_owned());
    }
    let (Some(first), Some(second), Some(destination), Some(state), Some(mut env), Some(ring), true) =
        (first, second, destination, state, env, ring, misses.is_empty())
    else {
        return Err(refusal(
            "PO-20",
            format!(
                "row 122 RecordPostFxTechniqueFullscreenDraw 0646CA00 at 0384C21F (EntityMask PostFxMask 4337BFFE rel 0, \
                 bank record admitted) cannot record natively: {}",
                misses.join("; ")
            ),
        ));
    };
    let prepared = env.prepare("EntityMask", ring, |penv| {
        // SAFETY: live env of this job's recording.
        unsafe {
            rec_postfx::technique_fullscreen(
                rec_postfx::TechniqueFullscreenCall {
                    site: 0x0384_C21F,
                    first: Some(&first),
                    second: Some(&second),
                    record,
                    destination: &destination,
                    inherited: &[],
                },
                state,
                penv,
            )
        }
    })?;
    env.record(prepared, frame)?;
    Ok(())
}

// ---------------------------------------------------------------- sites

/// The rows this module owns.
pub(crate) const PO20_ROWS: [u16; 10] = [113, 114, 115, 116, 117, 118, 119, 120, 121, 122];
pub(crate) const PO27_ROWS: [u16; 4] = [194, 195, 196, 197];

/// Decides one row from title memory (`staging`/`primary` only feed seq 194/195).
pub(crate) fn plan_row(
    mem: &mut dyn TitleMemory,
    tls_base: Option<usize>,
    seq: u16,
    staging: Option<Ident>,
    primary: Ident,
) -> Result<Action> {
    let flags = thread_flags(mem, tls_base)?;
    let view = view_row(mem)?;
    Ok(match seq {
        113 => {
            // CFG predecessor 0384AD2C..AD43 (seq 119-121 dispatch): the FreezeFrame owner store.
            let capture = CaptureMode::read(mem)?;
            if capture.stores_owner_state() {
                let owner = u64g(mem, cells::FREEZE_FRAME_OWNER)? as usize;
                if owner != 0 {
                    mem.put_u32(owner, 4)?;
                } else {
                    log_gate("PO-20 FreezeFrame owner null", &[0], || {
                        "0384BF29: [C31D4A8] is null; the stock dword store (4) has no target".into()
                    });
                }
            }
            let (unequal, v) = depth_upscale_gate(mem)?;
            log_gate("PO-20 row 113 gate", &v.map(u64::from), || {
                format!("render {}x{} vs display {}x{}: CS935 arm {unequal}", v[0], v[1], v[2], v[3])
            });
            if unequal {
                let (record, groups) = depth_upscale_dispatch(v[2], v[3]);
                Action::Refuse(format!(
                    "row 113 RecordScheduledItemComputeDispatch 00920B80 at 0384B53D (postfx 6E413D11 rel 18 CS935 \
                     CS_DepthUpscale, record {record:02x?}, groups {groups:?} at the display extent) gated in by render \
                     {}x{} != display {}x{}: its writable plane BF0F138 over the display-suffix depth BF0F130 is a D32 \
                     image without STORAGE usage (startup_display_direct_suffix) and no native owner publishes the typed \
                     R32F intermediate (output_initialization_evidence)",
                    v[0], v[1], v[2], v[3]
                ))
            } else {
                Action::Nothing("equal render/display extent: the depth copy is row 112 (0384AFE4, PO-19)".into())
            }
        }
        114 => {
            let (on, v) = drawable_records_gate(mem)?;
            log_gate("PO-20 row 114 gate", &v, || format!("082129A0(1) entry: select {} bank byte {} slot {:#x}: runs {on}", v[0], v[1], v[2]));
            if on {
                Action::Refuse(
                    "row 114 sub_82129A0 at 0384B677/0384B6E2 (drawable records, D51B71C 48 B publication, technique \
                     selector D51B71B, SubmitDrawableGeometryVariants) passed its entry gate (bank +0x10 == 1, slot dword \
                     != 0); the drawable compositor has no native owner"
                        .into(),
                )
            } else {
                Action::Nothing("082129A0 entry gate false (returns at 08213616)".into())
            }
        }
        115 => {
            let (on, v) = radar_gate(mem)?;
            log_gate("PO-20 row 115 gate", &v.map(u64::from), || format!("D42AE18 {} CD25CD8 {} CD26168 {}: runs {on}", v[0], v[1], v[2]));
            if on {
                Action::Refuse(format!(
                    "row 115 sub_8167A30 at 0384B722 (radar / IM / drawable compositor) gated in (D42AE18 {}, CD25CD8 {}, \
                     CD26168 {}); it has no native owner",
                    v[0], v[1], v[2]
                ))
            } else {
                Action::Nothing("D42AE18, CD25CD8 and CD26168 are zero".into())
            }
        }
        116 => {
            let (on, v) = entity_mask_116_gate(mem, view)?;
            log_gate("PO-20 row 116 gate", &v, || {
                format!(
                    "V+1C58 {} V+1C5C {} V+1CB8 {} [D6FF330] {:#x}: title part {on}",
                    f32::from_bits(v[0] as u32),
                    f32::from_bits(v[1] as u32),
                    f32::from_bits(v[2] as u32),
                    v[3]
                )
            });
            if on {
                Action::Refuse(
                    "row 116 RecordPostFxTechniqueFullscreenDraw 0646CA00 at 0384B7B6 (EntityMask into [D6FF330]) gated in by \
                     the view fields and [D6FF330]: its inputs r15 = [rsp+40] (spilled at 03846457) and [rsp+E0] (038458CA) \
                     are outer 03837D00 spills with no native publication (stock also tests them nonnull)"
                        .into(),
                )
            } else {
                Action::Nothing("ordered V+1C58/+1C5C/+1CB8 > 0 and [D6FF330] != 0 do not all hold".into())
            }
        }
        117 | 118 => {
            let gate = rectangle_arm_gate(mem, flags)?;
            log_gate(if seq == 117 { "PO-20 row 117 gate" } else { "PO-20 row 118 gate" }, &[u64::from(flags.unwrap_or(u32::MAX)), key_str(&format!("{gate:?}"))], || {
                format!("thread flags {flags:?}: rectangle arm {gate:?}")
            });
            match (seq, gate) {
                (_, Gate::Off) => Action::Nothing("the bank rectangle arm is not admitted (03849FF1)".into()),
                (_, Gate::Unknown(why)) => Action::Refuse(format!("row {seq} bank rectangle arm: {why}")),
                (117, Gate::On(_)) => Action::Nothing(
                    "Row180InternAltImBind 011EE9E0 (0x401) at 0384BAF6: console IM state bind and command-context \
                     rollover; no native consumer"
                        .into(),
                ),
                (_, Gate::On(r)) => Action::Refuse(format!(
                    "row 118 RecordPostFxTechniqueRectangleB 06463960 at 0384BC42 (im blit_draw AFFD2FC6, scene G ?: A -> \
                     scene D, colour StartupColorMaskAllStateId) admitted with rect {:?}: its viewport rectangle (CPU vector \
                     math 0384BA61..BBF9 into ctx+12200) is not transcribed and the scene tuple has no native owner",
                    r.map(f32::from_bits)
                )),
            }
        }
        119 | 120 | 121 => {
            let c = CaptureMode::read(mem)?;
            log_gate("PO-20 rows 119-121 gate", &[u64::from(c.mode), u64::from(c.flags)], || {
                format!("BF0BFC0 {} BF0BFC4 {:#x}", c.mode, c.flags)
            });
            match seq {
                119 if c.seq119() => Action::Refuse(format!(
                    "row 119 RecordPostFxTechniqueRectangle 064A9C80 at 0384BF4F (BF0BFC0 == 1, BF0BFC4 = {:#x}): \
                     CD4E250 -> the FreezeFrame captured image [[C31D4A8]+128], which has no native publication",
                    c.flags
                )),
                120 if c.seq120() => Action::Refuse(
                    "row 120 RendererCopyRegion 0026A900 at 0384C07B (BF0BFC0 == 1): the 4 B descriptor index into buffer \
                     BF0BFB0 has no native owner (a native semantic publication of the selected image replaces it)"
                        .into(),
                ),
                121 if c.seq121() => Action::Refuse(format!(
                    "row 121 RecordPostFxTechniqueRectangle 064A9C80 at 0384C101 (BF0BFC0 == 2, BF0BFC4 = {:#x}): the \
                     FreezeFrame captured image [[C31D4A8]+128] -> CD4E250; the captured image has no native publication",
                    c.flags
                )),
                _ => Action::Nothing(format!("BF0BFC0 = {} / BF0BFC4 = {:#x}: row {seq} not admitted", c.mode, c.flags)),
            }
        }
        122 => {
            let gate = entity_mask_122_gate(mem, flags)?;
            log_gate("PO-20 row 122 gate", &[u64::from(flags.unwrap_or(u32::MAX)), u64::from(matches!(gate, Gate::On(_)))], || {
                format!("thread flags {flags:?}: {gate:?}")
            });
            match gate {
                Gate::Off => Action::Nothing("bank route not taken or the 24 B record is zero (0384C254)".into()),
                Gate::Unknown(why) => Action::Refuse(format!("row 122 bank route: {why}")),
                Gate::On(record) => Action::Fullscreen { record },
            }
        }
        194 | 195 => {
            let route = normalization_route(mem, staging, primary)?;
            let (menu_scale, m) = menu_scale_gate(mem)?;
            let menu_copy = mem.u8_at(view + cells::VIEW_MENU_COPY)? == 1;
            let (_, a0) = resize_mode1(mem)?;
            log_gate(
                if seq == 194 { "PO-27 row 194 gate" } else { "PO-27 row 195 gate" },
                &[key(&a0.map(u64::from)), key(&m.map(u64::from)), u64::from(menu_copy), key_str(&format!("{route:?}"))],
                || format!("resize/mode cells {a0:?}, route {route:?}, menu extents {m:?} (unequal {menu_scale}), V+11D64 == 1 {menu_copy}"),
            );
            if seq == 194 { plan_194(&route, menu_scale) } else { plan_195(&route, menu_scale, menu_copy) }
        }
        196 => {
            let variant = exposure_variant(mem, view)?;
            let upload = mem.u16_at(mem.global(cells::LUX_BANK_INDEX_USED))?;
            log_gate("PO-27 row 196 gate", &[key_str(&format!("{variant:?}")), u64::from(upload)], || {
                format!("avgLuminance variant {variant:?}, u16 [BF03728] = {upload}")
            });
            let what = match variant {
                ExposureVariant::Explicit => "the explicit exposure dispatch (seq 213 03858E4E, avgLuminanceCompute rel 18 CS51 SetLuxCompressionInfo)".to_owned(),
                ExposureVariant::Automatic { relative } => format!("avgLuminanceCompute B71584AA relative {relative} (CS{})", 33 + u32::from(relative)),
                ExposureVariant::ColdRoute => "avgLuminanceCompute on the cold capability route (038581AB/8213/83A5)".to_owned(),
            };
            Action::Refuse(format!(
                "row 196 RecordScheduledItemComputeDispatch 00920B80 at 03857016 records {what} every frame: no native \
                 ExposureOwner / mounted avgLuminance ComputeProgram is published to the post frame (frame.state.exposure) \
                 and the 240 B rsp+14C0 constant pack is not transcribed (AO3: field trace open)"
            ))
        }
        197 => {
            let g = FootageGate::read(mem)?;
            log_gate("PO-27 row 197 gate", &[u64::from(g.state), g.wrapper, u64::from(g.payload)], || format!("{g:?}"));
            if !g.armed() {
                Action::Nothing(format!("C0664EC = {} != 2: no capture/footage arm", g.state))
            } else if staging.is_none() {
                Action::Refuse(
                    "row 197 capture arm (03855BDE, C0664EC == 2) tests back(S) before its CPU stores; the staging tuple S \
                     has no native owner"
                        .into(),
                )
            } else {
                // 03855C89 / 03855C93: the stock CPU stores of the armed state.
                let epoch = u32g(mem, cells::FRAME_EPOCH)?;
                mem.put_u32(mem.global(cells::CAPTURE_STATE), 3)?;
                mem.put_u32(mem.global(cells::CAPTURE_EPOCH), epoch)?;
                if g.footage() {
                    Action::Refuse(format!(
                        "row 197 RecordPostFxFootage 062BBE30 at 03857754 (capture owner C064600, destination [C0664F0] = \
                         {:#x}) admitted by a footage payload lane: no native footage owner (06493D50 layers, B-FOOTAGE)",
                        g.wrapper
                    ))
                } else if g.wrapper == 0 {
                    Action::Nothing("C0664F0 is null after the state store (to 03855EA6)".into())
                } else {
                    Action::Nothing("no footage payload lane: the IM capture arm (seq 198-203, PO-28) runs instead".into())
                }
            }
        }
        other => anyhow::bail!("AP3 owns PO-20 rows 113-122 and PO-27 rows 194-197, not row {other}"),
    })
}

/// The site recorder of every AP3 row.
struct Po2027Site;

impl SiteRecorder for Po2027Site {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        let pass = if PO20_ROWS.contains(&seq) { "PO-20" } else { "PO-27" };
        let mut mem = ImageMemory::live().map_err(|e| {
            refusal(pass, format!("row {seq}: MissingPublication: the title image is not attached ({e:#}); its stock gate cannot be read"))
        })?;
        let staging = frame.state.staging.as_ref().and_then(|t| t.source().ok()).map(Ident::of);
        let primary = Ident::of(&frame.state.selected_primary);
        if seq == 113 {
            // 0384AE3A..4D saves A before the depth-upscale gate. Keep the
            // exact lease for row 171 even if CD4E250 changes in between.
            let cell = super::po25::cell::SAVED_COLOUR;
            match mem.global_ptr(cell).and_then(|token| super::scene_tail::acquire(frame, 17, token)) {
                Ok(target) => { frame.state.inherited_blur_bindings.insert(cell, target); }
                Err(error) => {
                    frame.state.inherited_blur_bindings.remove(&cell);
                    log_gate("PO-20 saved colour", &[0], || format!("row 113 scene 17 unavailable: {error:#}"));
                }
            }
        }
        let result = match plan_row(&mut mem, guest_tls(), seq, staging, primary)? {
            Action::Nothing(why) => {
                log_gate("AP3 row omitted by stock", &[u64::from(seq), key_str(&why)], || format!("{pass} row {seq}: {why}"));
                Ok(false)
            }
            Action::Refuse(why) => Err(refusal(pass, why)),
            Action::Fullscreen { record } => record_fullscreen_122(ctx, frame, &record).map(|()| true),
            Action::Postfx(draws) => {
                for draw in &draws {
                    record_postfx(ctx, frame, &mem, draw)?;
                }
                Ok(true)
            }
        };
        if seq == 122 {
            // 0384C289 follows the optional rectangle. The current frame
            // owns the staging tuple even when there was no rectangle.
            let env = crate::native_mainview::services::job_env()?;
            if let Err(error) = super::staging_seed::seed(frame, env.image, env.tls) {
                log_gate("PO-20 staging inputs", &[0], || format!("{error:#}"));
            }
        }
        result
    }
}

/// Registers the PO-20 and PO-27 rows (once, before the first native chain run).
pub(crate) fn register_sites() -> Result<()> {
    let site: Arc<dyn SiteRecorder> = Arc::new(Po2027Site);
    chain::register_site("PO-20", &PO20_ROWS, site.clone())?;
    chain::register_site("PO-27", &PO27_ROWS, site)?;
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn put_u32(m: &mut FakeMemory, va: u32, v: u32) {
        let a = m.g(va);
        m.put_u32(a, v).unwrap();
    }
    fn put_u8(m: &mut FakeMemory, va: u32, v: u8) {
        let a = m.g(va);
        m.put_u8(a, v).unwrap();
    }
    fn put_f32(m: &mut FakeMemory, va: u32, v: f32) {
        put_u32(m, va, v.to_bits());
    }
    fn view(m: &FakeMemory) -> usize {
        view_row(m).unwrap()
    }
    const P: Ident = Ident { view: 0x5000, format: vk::Format::R8G8B8A8_UNORM };

    #[test]
    fn every_row_of_po20_and_po27_has_a_site() {
        let mut sites = chain::SiteTable::default();
        let site: Arc<dyn SiteRecorder> = Arc::new(Po2027Site);
        sites.register("PO-20", &PO20_ROWS, site.clone(), false).unwrap();
        sites.register("PO-27", &PO27_ROWS, site, false).unwrap();
        for id in ["PO-20", "PO-27"] {
            let def = &super::super::table::PASSES[super::super::table::pass_index(id).unwrap()];
            assert!(sites.owns_all(def), "{id}");
        }
        // Row 193 (normalization arm 1) belongs to PO-26 and is not ours.
        assert!(sites.get(193).is_none());
    }

    #[test]
    fn view_row_is_the_ui_composite_post_bank_row() {
        let mut m = FakeMemory::default();
        put_u32(&mut m, UPDATE_THREAD_BUFFER_INDEX + 4, 1);
        assert_eq!(view(&m), m.g(0x0CD4_E270) + 0x11E50);
        assert_eq!(UPDATE_THREAD_BUFFER_INDEX + 4, 0x0E6B_6FEC);
    }

    #[test]
    fn depth_upscale_runs_only_on_unequal_extent() {
        let mut m = FakeMemory::default();
        for va in [cells::RENDER_W, cells::DISPLAY_W] {
            put_u32(&mut m, va, 1920);
        }
        for va in [cells::RENDER_H, cells::DISPLAY_H] {
            put_u32(&mut m, va, 1080);
        }
        assert!(!depth_upscale_gate(&m).unwrap().0);
        assert!(matches!(plan_row(&mut m, None, 113, None, P).unwrap(), Action::Nothing(_)));
        put_u32(&mut m, cells::RENDER_H, 720);
        assert!(depth_upscale_gate(&m).unwrap().0);
        let Action::Refuse(why) = plan_row(&mut m, None, 113, None, P).unwrap() else { panic!() };
        assert!(why.contains("0384B53D") && why.contains("CS935"), "{why}");
        let (record, groups) = depth_upscale_dispatch(1921, 0);
        assert_eq!(groups, [241, 1, 1]);
        assert_eq!(&record[..8], &[0x81, 7, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&record[8..], &[0; 8]);
    }

    #[test]
    fn row113_replays_the_freeze_frame_owner_store() {
        let mut m = FakeMemory::default();
        let owner = m.g(0x0100_0000);
        let cell = m.g(cells::FREEZE_FRAME_OWNER);
        m.put_u64(cell, owner as u64).unwrap();
        put_u32(&mut m, cells::CAPTURE_MODE, 1);
        put_u8(&mut m, cells::CAPTURE_FLAGS, 2);
        plan_row(&mut m, None, 113, None, P).unwrap();
        assert_eq!(m.u32_at(owner).unwrap(), 0, "flags & 1 clear: no store");
        put_u8(&mut m, cells::CAPTURE_FLAGS, 3);
        plan_row(&mut m, None, 113, None, P).unwrap();
        assert_eq!(m.u32_at(owner).unwrap(), 4);
    }

    #[test]
    fn drawable_records_entry_gate() {
        let mut m = FakeMemory::default();
        assert!(!drawable_records_gate(&m).unwrap().0);
        // select 0 -> bank 1.
        let bank = m.g(cells::DRAWABLE_BANKS) + 0x7B0;
        m.put_u8(bank + 0x10, 1).unwrap();
        m.put_u8(bank + 0x1C, 2).unwrap();
        assert!(!drawable_records_gate(&m).unwrap().0, "slot dword zero");
        let slot = m.g(cells::DRAWABLE_SLOTS) + 2 * 0xD0;
        m.put_u32(slot, 9).unwrap();
        assert!(drawable_records_gate(&m).unwrap().0);
        assert!(matches!(plan_row(&mut m, None, 114, None, P).unwrap(), Action::Refuse(w) if w.contains("0384B677")));
        // select 1 -> bank 0 (inactive).
        put_u32(&mut m, cells::DRAWABLE_BANK_SELECT, 1);
        assert!(!drawable_records_gate(&m).unwrap().0);
    }

    #[test]
    fn radar_and_entity_mask_116_gates_are_ordered() {
        let mut m = FakeMemory::default();
        assert!(!radar_gate(&m).unwrap().0);
        put_u32(&mut m, cells::RADAR_COUNT_B, 1);
        assert!(radar_gate(&m).unwrap().0);

        let v = view(&m);
        for o in cells::VIEW_MASK_GATES {
            m.put_f32(v + o, 1.0).unwrap();
        }
        assert!(!entity_mask_116_gate(&m, v).unwrap().0, "[D6FF330] null");
        let a = m.g(cells::SCENE_SECOND_R8_UINT_PRIMARY);
        m.put_u64(a, 0x1234).unwrap();
        assert!(entity_mask_116_gate(&m, v).unwrap().0);
        m.put_f32(v + 0x1C5C, f32::NAN).unwrap();
        assert!(!entity_mask_116_gate(&m, v).unwrap().0, "NaN fails the ordered compare");
        m.put_f32(v + 0x1C5C, 1.0).unwrap();
        let Action::Refuse(why) = plan_row(&mut m, None, 116, None, P).unwrap() else { panic!() };
        assert!(why.contains("[rsp+40]") && why.contains("0384B7B6"), "{why}");
    }

    fn arm_bank(m: &mut FakeMemory, field: usize, index: i32, byte_off: usize, value: u8) -> usize {
        let base = m.g(cells::BANK_INDEX_BASE) + field;
        m.put_u32(base, index as u32).unwrap();
        let row = m.g(cells::BANK_ROWS).wrapping_add_signed(0x38 * index as isize);
        m.put_u8(row + byte_off, value).unwrap();
        row
    }

    #[test]
    fn rectangle_arm_needs_the_bank_route_row_and_a_valid_rect() {
        let mut m = FakeMemory::default();
        assert_eq!(rectangle_arm_gate(&m, Some(0)).unwrap(), Gate::Off);
        put_u8(&mut m, cells::BANK_REDIRECT, 1);
        arm_bank(&mut m, 0x58, 3, 0x12, 1);
        // select 0 -> rect row 1.
        let rect = m.g(cells::RECT_ROWS) + 48 + 0x20;
        for (i, v) in [0.0f32, 0.0, 1.0, 1.0].iter().enumerate() {
            m.put_f32(rect + 4 * i, *v).unwrap();
        }
        assert!(matches!(rectangle_arm_gate(&m, Some(0)).unwrap(), Gate::On(_)));
        // -r0 <= r2 fails.
        m.put_f32(rect, -2.0).unwrap();
        assert_eq!(rectangle_arm_gate(&m, Some(0)).unwrap(), Gate::Off);
        m.put_f32(rect, f32::NAN).unwrap();
        assert_eq!(rectangle_arm_gate(&m, Some(0)).unwrap(), Gate::Off, "unordered fails");
        m.put_f32(rect, 0.0).unwrap();
        // Unknown TLS: the & 6 class reads bank row (+5C)+0x10 (zero) -> Off, the others On.
        assert!(matches!(rectangle_arm_gate(&m, None).unwrap(), Gate::Unknown(_)));
        assert!(matches!(plan_row(&mut m, None, 118, None, P).unwrap(), Action::Refuse(w) if w.contains("fs:-F0")));
        // Row 117 is the CPU IM bind when admitted.
        assert!(matches!(plan_row(&mut m, None, 117, None, P).unwrap(), Action::Refuse(_)));
        let tls = m.g(0x0200_0000);
        m.put_u32(tls - tls::THREAD_FLAGS, 0).unwrap();
        assert!(matches!(plan_row(&mut m, Some(tls), 117, None, P).unwrap(), Action::Nothing(_)));
        assert!(matches!(plan_row(&mut m, Some(tls), 118, None, P).unwrap(), Action::Refuse(w) if w.contains("06463960")));
    }

    #[test]
    fn capture_mode_rows_follow_the_0384ad2c_dispatch() {
        for (mode, flags, (r119, r120, r121, store)) in [
            (0u32, 3u8, (false, false, false, false)),
            (1, 0, (false, true, false, false)),
            (1, 2, (true, true, false, false)),
            (1, 1, (true, true, false, true)),
            (2, 0, (false, false, false, false)),
            (2, 2, (false, false, true, false)),
        ] {
            let c = CaptureMode { mode, flags };
            assert_eq!((c.seq119(), c.seq120(), c.seq121(), c.stores_owner_state()), (r119, r120, r121, store), "{c:?}");
        }
    }

    #[test]
    fn entity_mask_122_admits_any_nonzero_or_unordered_lane() {
        let mut m = FakeMemory::default();
        assert_eq!(entity_mask_122_gate(&m, Some(0)).unwrap(), Gate::Off);
        put_u8(&mut m, cells::BANK_FLAGS[3], 1);
        let row = arm_bank(&mut m, 0x58, 0, 0, 0);
        assert_eq!(entity_mask_122_gate(&m, Some(0)).unwrap(), Gate::Off, "zero record");
        m.put_f32(row + 0x1C + 20, f32::NAN).unwrap();
        let Gate::On(record) = entity_mask_122_gate(&m, Some(0)).unwrap() else { panic!() };
        assert_eq!(&record[20..24], &f32::NAN.to_le_bytes());
        // With the & 6 flag class the route reads bank row (+5C)+0x10, which is zero here.
        assert_eq!(entity_mask_122_gate(&m, Some(6)).unwrap(), Gate::Off);
        assert!(matches!(plan_row(&mut m, None, 122, None, P).unwrap(), Action::Refuse(_)));
        let mut m2 = FakeMemory::default();
        assert!(matches!(plan_row(&mut m2, None, 122, None, P).unwrap(), Action::Nothing(_)), "all classes agree: Off");
    }

    fn staging(view: usize, format: vk::Format) -> Option<Ident> {
        Some(Ident { view, format })
    }

    #[test]
    fn taa2_extent_uses_signed_binary32_and_truncates() {
        assert_eq!(taa2_dimension(16_777_217, 1.0), 16_777_216);
        assert_eq!(taa2_dimension(-5, 0.5), -2);
        assert_eq!(taa2_dimension(5, 0.5), 2);
        assert_eq!(taa2_dimension(i32::MAX, 1.0), i32::MIN);
        for scale in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -2_147_483_904.0] {
            assert_eq!(taa2_dimension(1, scale), i32::MIN);
        }
    }

    #[test]
    fn taa2_requires_exact_extent_slot_and_checks_both_axes_before_copy() {
        let mut m = FakeMemory::default();
        let owner = m.g(cells::TAA2_OWNER);
        let vtable = m.g(cells::TAA2_VTABLE);
        let extent = m.g(cells::TAA2_EXTENT);
        m.put_u64(m.g(cells::ACTIVE_TEMPORAL_OWNER), owner as u64).unwrap();
        m.put_u64(owner, (vtable + 8) as u64).unwrap();
        assert!(matches!(normalization_route(&m, Some(P), P).unwrap(), Route::Unknown(w) if w.contains("vtable")));
        m.put_u64(owner, vtable as u64).unwrap();
        m.put_u64(vtable + 0x60, (extent + 8) as u64).unwrap();
        assert!(matches!(normalization_route(&m, Some(P), P).unwrap(), Route::Unknown(w) if w.contains("vslot")));
        m.put_u64(vtable + 0x60, extent as u64).unwrap();
        put_u32(&mut m, cells::OUTPUT_W, 1920);
        put_u32(&mut m, cells::OUTPUT_H, 1080);
        m.put_f32(owner + 0x94, 1.0).unwrap();
        assert_eq!(normalization_route(&m, Some(P), P).unwrap(), Route::Identity);
        m.put_f32(owner + 0x94, 2.0).unwrap();
        put_u8(&mut m, cells::HDR_OUTPUT_ENABLE, 1);
        assert_eq!(normalization_route(&m, staging(0x6000, P.format), P).unwrap(), Route::Copy { relative: 25 });
        m.put_f32(owner + 0x94, 0.5).unwrap();
        assert!(matches!(normalization_route(&m, Some(P), P).unwrap(),
            Route::Unknown(w) if w.contains("03856085") && w.contains("960x540") && w.contains("1920x1080")));
        put_u32(&mut m, cells::OUTPUT_W, (-4i32) as u32);
        assert!(matches!(normalization_route(&m, Some(P), P).unwrap(), Route::Unknown(w) if w.contains("-2x540")));
        put_u32(&mut m, cells::OUTPUT_H, (-6i32) as u32);
        assert_eq!(normalization_route(&m, Some(P), P).unwrap(), Route::Identity);
    }

    #[test]
    fn normalization_route_and_selected_primary_copy() {
        let mut m = FakeMemory::default();
        let f18 = crate::vk_formats::engine_format_to_vk(0x18, 0).unwrap().format;
        let f1c = crate::vk_formats::engine_format_to_vk(0x1C, 0).unwrap().format;
        let p = Ident { view: 0x5000, format: f1c };
        // Self-copy skip.
        assert_eq!(normalization_route(&m, staging(0x5000, f18), p).unwrap(), Route::Identity);
        // Format/HDR test: 0x18 -> 0x1C with SDR = rel 32, HDR = rel 25.
        assert_eq!(normalization_route(&m, staging(0x6000, f18), p).unwrap(), Route::Copy { relative: 32 });
        put_u8(&mut m, cells::HDR_OUTPUT_ENABLE, 1);
        assert_eq!(normalization_route(&m, staging(0x6000, f18), p).unwrap(), Route::Copy { relative: 25 });
        put_u8(&mut m, cells::HDR_OUTPUT_ENABLE, 0);
        assert_eq!(normalization_route(&m, staging(0x6000, f1c), p).unwrap(), Route::Copy { relative: 25 });
        assert!(matches!(normalization_route(&m, None, p).unwrap(), Route::Unknown(_)));
        // Active owner: adjusted extent comes from a title vfunc.
        let a = m.g(cells::ACTIVE_TEMPORAL_OWNER);
        m.put_u64(a, 0x77).unwrap();
        assert!(matches!(normalization_route(&m, staging(0x6000, f18), p).unwrap(), Route::Unknown(w) if w.contains("B3D2138")));
        // Resize x mode 1 takes seq 193 first.
        put_u32(&mut m, cells::RENDER_W, 1280);
        put_u8(&mut m, cells::DIRECT_ROUTE_ENABLE, 1);
        put_u32(&mut m, cells::SELECTED_MODE, 1);
        assert_eq!(normalization_route(&m, staging(0x6000, f18), p).unwrap(), Route::Resize193);
        put_u32(&mut m, cells::SELECTED_MODE, 2);
        assert!(matches!(normalization_route(&m, staging(0x6000, f18), p).unwrap(), Route::Unknown(_)));
    }

    #[test]
    fn plans_194_195_follow_the_cfg() {
        // Copy: 195a(i) into P with config B3D1540 + 16 * rel, 194 bypassed, then 195b if V+11D64.
        let copy = Route::Copy { relative: 32 };
        assert!(matches!(plan_194(&copy, true), Action::Nothing(_)));
        let Action::Postfx(d) = plan_195(&copy, true, true) else { panic!() };
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].site, d[0].relative, d[0].config, d[0].input, d[0].destination), (0x0385_681B, 32, 0x0B3D_1740, Src::StagingCurrent, Dst::SelectedPrimary));
        assert_eq!((d[1].site, d[1].relative, d[1].config, d[1].input, d[1].destination), (0x0385_68E4, 25, cells::CONFIG_MENU, Src::StagingCurrent, MENU_SCALE));
        // Identity with unequal menu extents: 194 into BF0F0F0, then 195a(ii) BF0F0F0 -> P.
        let Action::Postfx(d) = plan_194(&Route::Identity, true) else { panic!() };
        assert!(d[0].direct_scaled && d[0].destination == MENU_SCALE && d[0].site == 0x0385_674F);
        let Action::Postfx(d) = plan_195(&Route::Identity, true, false) else { panic!() };
        assert_eq!((d.len(), d[0].input, d[0].destination, d[0].config), (1, MENU_SCALE_SRC, Dst::SelectedPrimary, cells::CONFIG_MENU_TO_SELECTED));
        // Identity, equal extents, no menu copy: self-copy skipped, nothing recorded.
        assert!(matches!(plan_195(&Route::Identity, false, false), Action::Nothing(w) if w.contains("self-copy")));
        // Resize arm joins 03856948: neither 194 nor 195.
        assert!(matches!(plan_194(&Route::Resize193, true), Action::Nothing(_)));
        assert!(matches!(plan_195(&Route::Resize193, true, true), Action::Nothing(_)));
        assert!(matches!(plan_195(&Route::Unknown("x".into()), false, false), Action::Refuse(_)));
    }

    #[test]
    fn exposure_variant_and_row196_refusal() {
        let mut m = FakeMemory::default();
        let v = view(&m);
        assert_eq!(exposure_variant(&m, v).unwrap(), ExposureVariant::ColdRoute);
        put_u8(&mut m, cells::DIRECT_ROUTE_ENABLE, 1);
        for (mode, rel) in [(0, 15), (1, 15), (6, 15), (2, 16), (3, 16), (5, 17)] {
            put_u32(&mut m, cells::SELECTED_MODE, mode);
            assert_eq!(exposure_variant(&m, v).unwrap(), ExposureVariant::Automatic { relative: rel }, "mode {mode}");
        }
        m.put_f32(v + 0x210, f32::NAN).unwrap();
        assert!(matches!(exposure_variant(&m, v).unwrap(), ExposureVariant::Automatic { .. }), "NaN fails");
        m.put_f32(v + 0x210, 0.5).unwrap();
        assert_eq!(exposure_variant(&m, v).unwrap(), ExposureVariant::Explicit);
        let Action::Refuse(why) = plan_row(&mut m, None, 196, None, P).unwrap() else { panic!() };
        assert!(why.contains("03857016") && why.contains("CS51"), "{why}");
    }

    #[test]
    fn footage_admission_and_capture_stores() {
        let mut m = FakeMemory::default();
        assert!(matches!(plan_row(&mut m, None, 197, staging(1, vk::Format::UNDEFINED), P).unwrap(), Action::Nothing(_)));
        put_u32(&mut m, cells::CAPTURE_STATE, 2);
        put_u32(&mut m, cells::FRAME_EPOCH, 77);
        // Armed without a native staging tuple: named refusal, no store.
        assert!(matches!(plan_row(&mut m, None, 197, None, P).unwrap(), Action::Refuse(w) if w.contains("back(S)")));
        assert_eq!(m.u32_at(m.g(cells::CAPTURE_STATE)).unwrap(), 2);
        // Armed, null capture wrapper: the stores happen, nothing records.
        assert!(matches!(plan_row(&mut m, None, 197, staging(1, vk::Format::UNDEFINED), P).unwrap(), Action::Nothing(w) if w.contains("C0664F0")));
        assert_eq!((m.u32_at(m.g(cells::CAPTURE_STATE)).unwrap(), m.u32_at(m.g(cells::CAPTURE_EPOCH)).unwrap()), (3, 77));
        // Re-armed with a wrapper and one payload lane: footage refusal.
        put_u32(&mut m, cells::CAPTURE_STATE, 2);
        let a = m.g(cells::CAPTURE_WRAPPER);
        m.put_u64(a, 0x9000).unwrap();
        assert!(matches!(plan_row(&mut m, None, 197, staging(1, vk::Format::UNDEFINED), P).unwrap(), Action::Nothing(w) if w.contains("IM capture")));
        put_u32(&mut m, cells::CAPTURE_STATE, 2);
        put_u32(&mut m, cells::FOOTAGE_I32[2], 1);
        assert!(matches!(plan_row(&mut m, None, 197, staging(1, vk::Format::UNDEFINED), P).unwrap(), Action::Refuse(w) if w.contains("062BBE30")));
        let g = FootageGate::read(&m).unwrap();
        assert!(g.payload);
        put_u32(&mut m, cells::FOOTAGE_I32[2], u32::MAX); // -1: signed > 0 fails
        put_f32(&mut m, cells::FOOTAGE_F32_VECTOR[5], f32::NAN);
        assert!(!FootageGate::read(&m).unwrap().payload);
        put_f32(&mut m, cells::FOOTAGE_F32_VECTOR[5], 0.25);
        assert!(FootageGate::read(&m).unwrap().payload);
    }

    #[test]
    fn rows_outside_ap3_are_rejected() {
        let mut m = FakeMemory::default();
        assert!(plan_row(&mut m, None, 193, None, P).is_err());
    }
}
