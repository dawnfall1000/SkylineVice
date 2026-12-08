//! Native owner of the Scaleform material selection `01A2043B -> 01A238B0`
//! paired with a native child begin (`startup_sf_child_begin.rs`), and the
//! material identity of the nonempty ordered draw that selected it.
//! ELF VA; PE RVA = VA + 0x10000. Static evidence from the original ELF only.
//!
//! Inputs, all CPU state of the HAL at the cut (`01A23A60`):
//!
//! * `03F78D00` (HAL constructor) passes `rbx + 0x1248` to `03F79060`, which
//!   stores its owner at `+0x1318` (`03F7908A`): the material interface is
//!   `hal + 0x1248` and `[interface + 0x1318] == hal`. `01A1FFA0` spills the
//!   HAL at `[rbp-0xB0]` (`01A2003D`) and the interface at `[rbp-0xC8]`
//!   (`01A20062`), which `01A20431` passes to `01A238B0`.
//! * `01A23945..9BB`: the selector maps to the key `rbx`; the effect row is
//!   `u32 09EBBF90[key - 0x64]` when `key - 0x64 <= 0x349`, else 0.
//! * `01A239E2..F0` / `01A23F79`: the effect is `[[hal+0x1230] + 8*row]` on
//!   both the cached and the lazily created path.
//! * `01A23A09..23`: the entry is `interface + 0x1348 + 32*key`, published at
//!   `interface+0x1338`; `entry.b8 == 0xFF` leaves before the cut (`01A2427A`).
//! * `01A23A3B..5A`: `pass = bextr(u32 [effect+0xC68][entry.b8], 15, 9)`.
//!
//! The first context read is `01A23A60` (`rcx = [hal+0x9BA0]`). Stock then
//! (`01A23A67..01A23A93`, `01A23AE2..01A23BB0`, `01A23E93`) compares the
//! linked pass `ctx+121D8` with `[effect+0xC78][pass]`, stores it with the
//! per-stage dirty mask in `ctx+123B0`, publishes `ctx+125D8 = effect+0xC70 +
//! 24*pass`, and applies the record flag byte `+0xA` overrides
//! (`01A242C3..01A243BD`) to the begin state before rejoining `01A23A99`.
//!
//! With the null context the native owner keeps all of that in the Begun
//! receipt of the paired begin: the bound pass object, the 24-byte record and
//! the overridden `BeginState` (the override persists, as the stock context
//! fields do). It writes no legacy context cell. The thunk rejoins the CPU tail
//! `01A23A99` (`interface+0x8918 = 0`, `AL = +1330 && +1338`). A live context
//! replays stock; anything else is the focused stop, since stock would fault
//! at `01A23A67`.
//!
//! The draw consumer reads the identity with [`ordered_draw_material`], keyed
//! by the `01A1FFA0` frame and its selected batch.
use anyhow::{bail, Context, Result, ensure};

use super::child_begin::{self, BeginState};
use super::{PARENT_RETURN_RVA, effect_bridge_result};
use crate::startup_ui_material::MENU_TECHNIQUES;

const PE: usize = 0x10000;
/// `01A2043B -> 01A238B0`: the only admitted material caller.
fn material_return() -> usize {
    sv_core::sym!("SfChildMaterialMaterialReturn_01A20440") + PE
}
/// `005128DD -> 01A1FFA0` (DrawPreparedViewportRingBatchCall) return, ELF literal.
const VIEWPORT_DRAW_RETURN: usize = 0x0051_28e2;
/// `00513490 -> 005126D0` return inside the ordered parent `00512B40`, ELF literal
/// (symbol UiContextBuildViewportDrawFrontierSite120).
const VIEWPORT_FLUSH_RETURN: usize = 0x0051_3495;
/// r99: `005129B4 call rax` in the batch flush's draw loop (item vt+18 =
/// complex-mesh emit `01A1FD90`/`08F0A490` -> `01A1FDF0`), return `005129B6`.
const FLUSH_COMPLEX_EMIT_RETURN: usize = 0x0051_29b6;

/// `00513FC3 -> 01A1FFA0`: the ordered ring's draw call.
fn draw_return() -> usize {
    sv_core::sym!("SfChildMaterialDrawReturn_00513FC8") + PE
}
/// `00512F1B -> 00513D50`: the ordered parent's ring call.
fn ring_return() -> usize {
    sv_core::sym!("UiContextBuildFrontierSite128") + PE
}
/// `08D05150 -> 01A238B0` (`08D0543B`): the solid surface fill's material
/// selection (`startup_sf_surface_fill.rs`), the second admitted caller.
fn fill_material_return() -> usize {
    sv_core::sym!("SfSurfaceFillAnchorsAnchor10") + PE
}
/// `00514EC5 -> 08D05150`: the fill's only admitted caller.
// Keep the shared PE-RVA operand usable by sibling modules without binding it at compile time.
#[derive(Clone, Copy)]
pub(super) struct FillReturn;
pub(super) const FILL_RETURN: FillReturn = FillReturn;

impl std::ops::Add<FillReturn> for usize {
    type Output = usize;

    fn add(self, _: FillReturn) -> Self::Output {
        self + (sv_core::sym!("SfChildMaterialFillReturn_00514ECA") + PE)
    }
}
/// `00512E63 -> 00514670`: the child viewport producer frame.
fn child_return() -> usize {
    sv_core::sym!("UiContextBuildChildViewportSite122") + PE
}

const INTERFACE: usize = 0x1248;
const INTERFACE_OWNER: usize = 0x1318;
const INTERFACE_ENTRY: usize = 0x1338;
const ENTRIES: usize = 0x1348;
const ENTRY_SIZE: usize = 0x20;
/// `01A23A99`: the first field after the entry array.
const ENTRIES_END: usize = 0x8918;
const HAL_EFFECTS: usize = 0x1230;
const HAL_EFFECT_COUNT: usize = 0x1238;
/// `09EBBF90`: key - 0x64 -> HAL effect-cache row (`01A2399B..B7`).
static ROW_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfChildMaterialRowTable"));
const ROW_KEY_BASE: u32 = 0x64;
const ROW_KEY_SPAN: u32 = 0x349;
const EFFECT_TECHNIQUES: usize = 0xc68;
const EFFECT_RECORDS: usize = 0xc70;
const EFFECT_PASSES: usize = 0xc78;
const RECORD_SIZE: usize = 24;

/// Material identity of one nonempty ordered draw (stock `ctx+121D8` /
/// `ctx+125D8` and the begin state after the record override).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SfChildMaterial {
    /// `01A1FFA0` frame and its selected batch `[rbp-0x120]`.
    pub draw_frame: usize,
    pub batch: usize,
    /// Material key (`rbx` after `01A23945`) and HAL effect-cache row.
    pub key: u32,
    pub row: u32,
    pub effect: usize,
    /// `entry.b8`, its technique word and the selected pass index.
    pub technique: u8,
    pub technique_word: u32,
    pub pass_index: u16,
    /// Linked pass object `[effect+0xC78][pass]` (stock `ctx+121D8`).
    pub pass: usize,
    /// `effect+0xC70 + 24*pass` and its bytes (stock `ctx+125D8`).
    pub record: usize,
    pub record_bytes: [u8; RECORD_SIZE],
    /// Stock dirty mask `ctx+123B0` would be nonzero: the linked pass changed.
    pub rebound: bool,
    /// Fixed-function state of the draw: the begin state with the record's
    /// `+0xA` overrides applied.
    pub state: BeginState,
    /// `MENU_TECHNIQUES` index whose (key, row, ordinal) all match, if any.
    pub menu: Option<usize>,
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// `01A23A5A`: `bextr edx, word, 0x90F` = bits 15..23.
pub(super) fn pass_index(word: u32) -> u16 {
    ((word >> 15) & 0x1ff) as u16
}

/// `01A239A7..B7`: keys outside `[0x64, 0x64+0x349]` keep row 0.
pub(super) fn effect_row(key: u32, table: impl Fn(usize) -> u32) -> u32 {
    match key.checked_sub(ROW_KEY_BASE) {
        Some(index) if index <= ROW_KEY_SPAN => table(index as usize),
        _ => 0,
    }
}

/// Entry offset inside the interface -> key (`01A23A00..09`).
pub(super) fn entry_key(interface: usize, entry: usize) -> Result<u32> {
    let offset = entry
        .checked_sub(interface + ENTRIES)
        .context("material entry precedes the interface entry array")?;
    ensure!(
        offset % ENTRY_SIZE == 0 && offset + ENTRY_SIZE <= ENTRIES_END - ENTRIES,
        "material entry {offset:#x} is not an interface entry"
    );
    Ok((offset / ENTRY_SIZE) as u32)
}

/// Join with the native menu technique table; the ordinal must also agree.
pub(super) fn menu_technique(key: u32, row: u32, technique: u8) -> Option<usize> {
    MENU_TECHNIQUES.iter().position(|t| {
        u32::from(t.material_row) == key && u32::from(t.hal_effect_row) == row && t.ordinal == usize::from(technique)
    })
}

/// `01A23A60` frame of the surface fill -> (`08D05150` frame, ordered parent
/// frame). The fill's saved `RBX` (`[fill-0x28]`) is the HAL of
/// `00514670`, which called it at `00514EC5` from its own frame.
unsafe fn fill_chain(image: usize, hal: usize, rbp: usize) -> Result<(usize, usize)> {
    ensure!(rbp != 0, "missing material frame");
    ensure!(
        unsafe { read::<usize>(rbp + 8) } == image + fill_material_return(),
        "Scaleform material selection has another caller"
    );
    let fill: usize = unsafe { read(rbp) };
    ensure!(
        fill != 0
            && unsafe { read::<usize>(fill + 8) } == image + FILL_RETURN
            && unsafe { read::<usize>(fill - 0x28) } == hal,
        "surface fill frame is not 00514EC5 -> 08D05150 of this HAL"
    );
    Ok((fill, unsafe { fill_parent(image, fill)? }))
}

/// `08D05150` frame -> ordered parent frame (`00512B40`, return `018E4B82`).
pub(super) unsafe fn fill_parent(image: usize, fill: usize) -> Result<usize> {
    let child: usize = unsafe { read(fill) };
    ensure!(
        child != 0 && unsafe { read::<usize>(child + 8) } == image + child_return(),
        "surface fill is outside the child viewport producer"
    );
    let parent: usize = unsafe { read(child) };
    ensure!(
        parent != 0 && unsafe { read::<usize>(parent + 8) } == image + (*PARENT_RETURN_RVA),
        "surface fill child is outside the ordered parent"
    );
    Ok(parent)
}

/// `01A23A60` frame -> (`01A1FFA0` frame, ordered parent frame).
unsafe fn material_chain(image: usize, rbp: usize) -> Result<(usize, usize)> {
    ensure!(rbp != 0, "missing material frame");
    ensure!(
        unsafe { read::<usize>(rbp + 8) } == image + material_return(),
        "Scaleform material selection has another caller"
    );
    let draw: usize = unsafe { read(rbp) };
    let parent = unsafe { draw_chain(image, draw)? };
    Ok((draw, parent))
}

/// `01A1FFA0` frame -> ordered parent frame (`00512B40`, return `018E4B82`).
///
/// r78 (HAL live): the draw frame returns either to the ordinary ring draw
/// (`00513FC3`, return `00513FC8`) or to the complex-mesh emit `01A1FDF0`
/// (`01A1FE91`, return `01A1FE96`), whose own frame returns to the ring's item
/// vcall (`0051407F`, return `00514081`; `01A1FD90`/`08F0A490` tail-jump).
/// The ring frame returns to `00512F1B` (return `00512F20`) or to the
/// explicit-state dispatch `00514190` (`005141C6`, return `005141CB`), whose
/// frame returns to `00512F40` (return `00512F42`) in the same parent.
unsafe fn draw_chain(image: usize, draw: usize) -> Result<usize> {
    ensure!(draw != 0, "missing ordered draw frame");
    let draw_ret: usize = unsafe { read(draw + 8) };
    let ring = if draw_ret == image + draw_return() {
        unsafe { read::<usize>(draw) }
    } else if draw_ret == image + PE + sv_core::sym!("SfHalComplexDrawReturn") {
        let emit: usize = unsafe { read(draw) };
        ensure!(emit != 0, "complex-mesh draw without its emit frame");
        let emit_ret: usize = unsafe { read(emit + 8) };
        if emit_ret == image + PE + FLUSH_COMPLEX_EMIT_RETURN {
            // r99: the batch flush 005126D0 drew a complex-mesh item from its draw
            // loop (005129B4). Its frame returns to the ordered parent's 00513490
            // (00513495); the parent returns to 018E4B82 in both ordered passes
            // (018E469B / 018E473A). The end flush (00511EE8) and the restore flush
            // (00513832) callers are not admitted here.
            let flush: usize = unsafe { read(emit) };
            ensure!(
                flush != 0 && unsafe { read::<usize>(flush + 8) } == image + PE + VIEWPORT_FLUSH_RETURN,
                "flush complex-mesh emit 005129B4 is outside the ordered parent's 00513490"
            );
            let parent: usize = unsafe { read(flush) };
            ensure!(
                parent != 0 && unsafe { read::<usize>(parent + 8) } == image + (*PARENT_RETURN_RVA),
                "flush complex-mesh emit is outside the ordered parent"
            );
            return Ok(parent);
        }
        ensure!(
            emit_ret == image + PE + sv_core::sym!("SfHalComplexEmitReturn"),
            "complex-mesh draw is outside the ring's item emit 0051407F and the flush emit 005129B4 (emit returns to {:#x})",
            emit_ret.wrapping_sub(image + PE)
        );
        unsafe { read::<usize>(emit) }
    } else if draw_ret == image + PE + VIEWPORT_DRAW_RETURN {
        // r87: the display's viewport batch flush 005126D0 (call 005128DD, return
        // 005128E2), called by the ordered parent 00512B40 at 00513490 (return
        // 00513495). Its frame's saved RBP is the parent frame itself.
        let flush: usize = unsafe { read(draw) };
        ensure!(
            flush != 0 && unsafe { read::<usize>(flush + 8) } == image + PE + VIEWPORT_FLUSH_RETURN,
            "viewport batch draw 005128DD is outside the ordered parent's 00513490"
        );
        let parent: usize = unsafe { read(flush) };
        ensure!(
            parent != 0 && unsafe { read::<usize>(parent + 8) } == image + (*PARENT_RETURN_RVA),
            "viewport batch flush is outside the ordered parent"
        );
        return Ok(parent);
    } else {
        bail!("material draw is not the ordered ring draw 00513FC3, the complex-mesh emit 01A1FE91 or the viewport batch draw 005128DD");
    };
    ensure!(ring != 0, "missing ordered ring frame");
    let ring_ret: usize = unsafe { read(ring + 8) };
    let parent = if ring_ret == image + ring_return() {
        unsafe { read::<usize>(ring) }
    } else if ring_ret == image + PE + sv_core::sym!("SfHalExplicitRingReturn") {
        let dispatch: usize = unsafe { read(ring) };
        ensure!(
            dispatch != 0 && unsafe { read::<usize>(dispatch + 8) } == image + PE + sv_core::sym!("SfHalNestedDispatchReturn"),
            "explicit-state ring dispatch is outside the ordered parent's 00512F40"
        );
        unsafe { read::<usize>(dispatch) }
    } else {
        bail!("ordered draw is outside the ordered ring 00512F1B / 005141C6");
    };
    ensure!(
        parent != 0 && unsafe { read::<usize>(parent + 8) } == image + (*PARENT_RETURN_RVA),
        "ordered ring is outside the ordered parent"
    );
    Ok(parent)
}

/// `01A23A60` with `[hal+9BA0] == 0`. Registers at the cut: RCX = HAL,
/// R13 = interface, RAX = effect, EDX = pass index, RBP = `01A238B0` frame.
/// Status 1 rejoins `01A23A99`; anything else is the focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_sf_child_material(
    image: usize,
    hal: usize,
    interface: usize,
    rbp: usize,
    effect: usize,
    pass_register: usize,
) -> u32 {
    effect_bridge_result("ordered Scaleform child material", || {
        ensure!(image != 0 && hal != 0 && effect != 0, "missing Scaleform material identity");
        ensure!(
            unsafe { read::<usize>(hal + 0x9ba0) } == 0,
            "Scaleform material with a legacy context"
        );
        ensure!(
            interface == hal + INTERFACE && unsafe { read::<usize>(interface + INTERFACE_OWNER) } == hal,
            "Scaleform material interface is not the HAL's own (03F78D4D)"
        );
        let fill = unsafe { read::<usize>(rbp + 8) } == image + fill_material_return();
        let (draw, parent) = if fill {
            unsafe { fill_chain(image, hal, rbp)? }
        } else {
            let (draw, parent) = unsafe { material_chain(image, rbp)? };
            ensure!(
                unsafe { read::<usize>(draw - 0xb0) } == hal
                    && unsafe { read::<usize>(draw - 0xc8) } == interface,
                "ordered draw frame does not own this material interface"
            );
            (draw, parent)
        };
        ensure!(unsafe { read::<u32>(hal + 0x5c) } & 4 != 0, "material outside an active begin (flag 4)");

        // Recompute the CPU selection and require the live registers to agree.
        let entry: usize = unsafe { read(interface + INTERFACE_ENTRY) };
        let key = entry_key(interface, entry)?;
        let row = effect_row(key, |i| unsafe { read(image + PE + (*ROW_TABLE) + 4 * i) });
        let count: usize = unsafe { read(hal + HAL_EFFECT_COUNT) };
        ensure!((row as usize) < count, "material row {row} outside the HAL effect cache ({count})");
        let effects: usize = unsafe { read(hal + HAL_EFFECTS) };
        ensure!(
            effects != 0 && unsafe { read::<usize>(effects + 8 * row as usize) } == effect,
            "material effect is not the HAL cache entry of row {row}"
        );
        let technique: u8 = unsafe { read(entry + 8) };
        ensure!(technique != 0xff, "material entry has no technique (01A2427A)");
        let techniques: usize = unsafe { read(effect + EFFECT_TECHNIQUES) };
        ensure!(techniques != 0, "material effect has no technique table");
        let technique_word: u32 = unsafe { read(techniques + 4 * usize::from(technique)) };
        let pass_index = pass_index(technique_word);
        ensure!(
            pass_register as u32 == u32::from(pass_index),
            "live pass index {pass_register:#x} differs from technique {technique} ({pass_index:#x})"
        );
        let passes: usize = unsafe { read(effect + EFFECT_PASSES) };
        let records: usize = unsafe { read(effect + EFFECT_RECORDS) };
        ensure!(passes != 0 && records != 0, "material effect has no pass tables");
        let pass: usize = unsafe { read(passes + 8 * usize::from(pass_index)) };
        ensure!(pass != 0, "material technique {technique} selects a null linked pass");
        let record = records + RECORD_SIZE * usize::from(pass_index);
        let record_bytes: [u8; RECORD_SIZE] = unsafe { read(record) };
        // The fill has no batch list: batch 0 of its own frame.
        let batch: usize = if fill { 0 } else { unsafe { read(draw - 0x120) } };
        ensure!(fill || batch != 0, "ordered draw has no selected batch");

        child_begin::with_begun(image, hal, parent, |state, slot| {
            let rebound = (*slot).is_none_or(|previous| previous.pass != pass);
            *state = state.with_pass_override(&record_bytes);
            *slot = Some(SfChildMaterial {
                draw_frame: draw,
                batch,
                key,
                row,
                effect,
                technique,
                technique_word,
                pass_index,
                pass,
                record,
                record_bytes,
                rebound,
                state: *state,
                menu: menu_technique(key, row, technique),
            });
            Ok(1)
        })
    })
    .unwrap_or(2)
}

/// Material identity of the nonempty ordered draw in `draw_rbp` (an
/// `01A1FFA0` frame entered from `00513FC3`) for its current batch.
#[allow(dead_code, reason = "read by the nonempty ordered draw owner")]
pub(crate) fn ordered_draw_material(image: usize, hal: usize, draw_rbp: usize) -> Result<SfChildMaterial> {
    let parent = unsafe { draw_chain(image, draw_rbp)? };
    let batch: usize = unsafe { read(draw_rbp - 0x120) };
    child_begin::with_begun(image, hal, parent, |_, slot| {
        let material = (*slot).context("nonempty ordered draw has no native material (01A23A60)")?;
        ensure!(
            material.draw_frame == draw_rbp && material.batch == batch,
            "native material belongs to another draw or batch"
        );
        Ok(material)
    })
}

/// r78: the ordered parent frame of an admitted `01A1FFA0` frame.
pub(crate) fn draw_parent(image: usize, draw_rbp: usize) -> Result<usize> {
    unsafe { draw_chain(image, draw_rbp) }
}

/// Material identity of the solid surface fill in `fill_rbp` (an `08D05150`
/// frame entered from `00514EC5`): its begun receipt and the selected key.
pub(crate) fn fill_material(image: usize, hal: usize, fill_rbp: usize) -> Result<SfChildMaterial> {
    ensure!(
        fill_rbp != 0 && unsafe { read::<usize>(fill_rbp + 8) } == image + FILL_RETURN,
        "surface fill frame has another caller"
    );
    let parent = unsafe { fill_parent(image, fill_rbp)? };
    child_begin::with_begun(image, hal, parent, |_, slot| {
        let material = (*slot).context("surface fill has no native material (01A23A60)")?;
        ensure!(
            material.draw_frame == fill_rbp && material.batch == 0,
            "native material belongs to another draw"
        );
        Ok(material)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_index_is_bextr_15_9() {
        assert_eq!(pass_index(0), 0);
        assert_eq!(pass_index(0x1ff << 15), 0x1ff);
        assert_eq!(pass_index(0xffff_ffff), 0x1ff);
        assert_eq!(pass_index((0x20 << 15) | 0x7fff), 0x20);
    }

    #[test]
    fn effect_row_follows_01a2399b() {
        let table = |i: usize| i as u32 + 7;
        assert_eq!(effect_row(0x20, table), 0);
        assert_eq!(effect_row(0x64, table), 7);
        assert_eq!(effect_row(0xe8, table), 0x84 + 7);
        assert_eq!(effect_row(0x64 + 0x349, table), 0x349 + 7);
        assert_eq!(effect_row(0x64 + 0x34a, table), 0);
    }

    #[test]
    fn entry_key_requires_an_aligned_interface_entry() {
        let interface = 0x10_0000;
        assert_eq!(entry_key(interface, interface + 0x1348).unwrap(), 0);
        assert_eq!(entry_key(interface, interface + 0x1348 + 32 * 0xe8).unwrap(), 0xe8);
        assert!(entry_key(interface, interface + 0x1349).is_err());
        assert!(entry_key(interface, interface + 0x1300).is_err());
        assert!(entry_key(interface, interface + 0x8918).is_err());
    }

    #[test]
    fn menu_join_needs_key_row_and_ordinal() {
        assert_eq!(menu_technique(32, 0, 32), Some(0));
        assert_eq!(menu_technique(232, 2, 32), Some(1));
        assert_eq!(menu_technique(16, 0, 16), Some(2));
        assert_eq!(menu_technique(32, 0, 31), None);
        assert_eq!(menu_technique(32, 1, 32), None);
    }
}

#[cfg(test)]
mod r87_viewport_route {
    use super::*;

    /// Frames as stock r14 shows them: 01A1FFA0 -> 005128E2 (005126D0) ->
    /// 00513495 (00512B40) -> 018E4B82.
    #[test]
    fn viewport_batch_draw_reaches_the_ordered_parent() {
        assert_eq!(sv_core::sym!("UiContextBuildViewportDrawFrontierSite120"), VIEWPORT_FLUSH_RETURN);
        let image = 0x8_ffff_0000usize;
        let mut parent = [0usize; 2];
        parent[1] = image + *PARENT_RETURN_RVA;
        assert_eq!(*PARENT_RETURN_RVA, 0x018e_4b82 + PE);
        let flush = [parent.as_ptr().addr(), image + PE + 0x0051_3495];
        let draw = [flush.as_ptr().addr(), image + PE + 0x0051_28e2];
        assert_eq!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap(), parent.as_ptr().addr());
        // Another caller of 005126D0 (00513832) or a foreign parent is refused.
        let other = [parent.as_ptr().addr(), image + PE + 0x0051_3832];
        let draw = [other.as_ptr().addr(), image + PE + 0x0051_28e2];
        assert!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.is_err());
        parent[1] = 0;
        let draw = [flush.as_ptr().addr(), image + PE + 0x0051_28e2];
        assert!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.is_err());
        // Unknown draw return: named refusal.
        let draw = [flush.as_ptr().addr(), image + PE + 0x0051_28e3];
        let error = unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap_err().to_string();
        assert!(error.contains("viewport batch draw 005128DD"), "{error}");
    }

    /// r99: stock (stock-r92 mat_sel 0x100E, cm_kind 4/9, draw_ent) reaches the
    /// complex-mesh emit from the batch flush: 01A1FE96 <- 005129B6 <- 00513495
    /// <- 018E4B82, in both ordered passes (018E469B / 018E473A sit above the
    /// parent, which returns to 018E4B82 either way). ELF literals.
    #[test]
    fn flush_complex_mesh_emit_reaches_the_ordered_parent() {
        assert_eq!(sv_core::sym!("SfHalFlushComplexEmitReturn"), 0x0051_29b6);
        assert_eq!(sv_core::sym!("SfHalComplexDrawReturn"), 0x01a1_fe96);
        let image = 0x9_0000_0000usize;
        let at = |va: usize| image + PE + va;
        // frames: [saved rbp, return]
        let mut parent = [0usize; 2];
        let mut flush = [0usize; 2];
        let mut emit = [0usize; 2];
        let mut draw = [0usize; 2];
        let link = |frame: &mut [usize; 2], up: &[usize; 2], ret: usize| {
            frame[0] = up.as_ptr().addr();
            frame[1] = ret;
        };
        parent[1] = at(0x018e_4b82);
        link(&mut flush, &parent, at(0x0051_3495));
        link(&mut emit, &flush, at(0x0051_29b6));
        link(&mut draw, &emit, at(0x01a1_fe96));
        let got = unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap();
        assert_eq!(got, parent.as_ptr().addr());
        // The restore flush 00513832 and the end flush 00511EE8 are refused.
        for other in [0x0051_3832usize, 0x0051_1ee8] {
            link(&mut flush, &parent, at(other));
            assert!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.is_err(), "{other:#x}");
        }
        // A foreign parent is refused.
        link(&mut flush, &parent, at(0x0051_3495));
        parent[1] = at(0x0040_0000);
        assert!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.is_err());
        // An unknown emit caller is named.
        parent[1] = at(0x018e_4b82);
        link(&mut emit, &flush, at(0x0051_2000));
        let err = unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap_err().to_string();
        assert!(err.contains("0x512000"), "{err}");
    }
}
