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
/// `01A2043B -> 01A238B0`: the regular batch material caller.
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
    /// Draw frame and its selected batch. Fills and rectangles use batch zero.
    pub draw_frame: usize,
    /// 08EE8230 writes a new colour only when the mode changes.
    pub blend_enabled: u8,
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
        super::is_ordered_parent(image, parent),
        "surface fill child is outside the ordered parent"
    );
    Ok(parent)
}

/// `01A23A60` frame -> (`01A1FFA0` frame, ordered parent frame).
unsafe fn material_chain(image: usize, rbp: usize) -> Result<(usize, usize)> {
    ensure!(rbp != 0, "missing material frame");
    if unsafe { read::<usize>(rbp + 8) } != image + material_return() {
        // r125: another caller of the selection; the draw frame above it still
        // names the ordered parent (draw_chain walks to it).
        let caller = unsafe { read::<usize>(rbp + 8) }.wrapping_sub(image + PE);
        sv_core::startup_guard_log::observe_once("Scaleform material selection caller", caller as u64, || {
            format!("01A23A60 called from {caller:#010x}")
        });
    }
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
    // r125 (AGENTS.md "Let the game's code run"): the route from the draw to its
    // ordered parent (ring 00512F1B / 005141C6, complex-mesh emits 0051407F /
    // 005129B4, viewport and other batch flushes) is not a gate. The native
    // inputs are keyed by the ordered parent frame (00512B40, return 018E4B82):
    // walk the saved-RBP chain to it. An unlisted route is described once; only
    // a draw with no ordered parent above it (its native target and begin state
    // cannot be resolved: KEEP-a) is refused.
    ensure!(draw != 0, "missing ordered draw frame");
    let parent_ret = image + (*PARENT_RETURN_RVA);
    let known = [
        image + draw_return(),
        image + ring_return(),
        image + PE + sv_core::sym!("SfHalComplexDrawReturn"),
        image + PE + sv_core::sym!("SfHalComplexEmitReturn"),
        image + PE + sv_core::sym!("SfHalExplicitRingReturn"),
        image + PE + sv_core::sym!("SfHalNestedDispatchReturn"),
        image + PE + FLUSH_COMPLEX_EMIT_RETURN,
        image + PE + VIEWPORT_DRAW_RETURN,
        image + PE + VIEWPORT_FLUSH_RETURN,
    ];
    let mut route = Vec::new();
    let mut frame = draw;
    for _ in 0..DRAW_CHAIN_LIMIT {
        if frame == 0 || frame % 8 != 0 {
            break;
        }
        let ret: usize = unsafe { read(frame + 8) };
        if ret == parent_ret || super::is_ordered_parent(image, frame) {
            if route.iter().any(|r| !known.contains(r)) {
                let words: Vec<usize> = route.iter().map(|r: &usize| r.wrapping_sub(image + PE)).collect();
                let key = words.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, w| (h ^ *w as u64).wrapping_mul(0x100_0000_01b3));
                sv_core::startup_guard_log::observe_once("Scaleform draw route to the ordered parent", key, || {
                    format!("return words {words:#x?} below 018E4B82; drawn with the parent's native inputs")
                });
            }
            return Ok(frame);
        }
        route.push(ret);
        frame = unsafe { read(frame) };
    }
    bail!(
        "Scaleform draw has no ordered parent (00512B40, return 018E4B82) within {DRAW_CHAIN_LIMIT} frames: return words {:#x?}",
        route.iter().map(|r| r.wrapping_sub(image + PE)).collect::<Vec<_>>()
    )
}

/// 01A1F175 selects a material from the rectangle frame (01A1F0B0).
/// Like the solid fill it has no 01A1FFA0 batch or saved interface locals.
unsafe fn unbatched_chain(image: usize, hal: usize, rbp: usize) -> Option<Result<(usize, usize)>> {
    let caller = unsafe { read::<usize>(rbp + 8) };
    if caller == image + fill_material_return() {
        Some(unsafe { fill_chain(image, hal, rbp) })
    } else if caller == image + PE + sv_core::sym!("SfRectMaterialReturn")
        || caller == image + PE + 0x08d0_5b03
    {
        let draw = unsafe { read::<usize>(rbp) };
        Some(unsafe { draw_chain(image, draw) }.map(|parent| (draw, parent)))
    } else {
        None
    }
}

/// Frames walked from a draw to its ordered parent.
const DRAW_CHAIN_LIMIT: usize = 16;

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
        let standalone = unsafe { unbatched_chain(image, hal, rbp) };
        let unbatched = standalone.is_some();
        // r125 (AGENTS.md "Let the game's code run"): the caller route is not a
        // gate. A material selected by a caller whose ordered parent cannot be
        // resolved rejoins 01A23A99 (the console half stays skipped) without a
        // native material; a later draw of it then refuses for its missing
        // native inputs (KEEP-a), not this selection.
        let chain = (|| -> Result<(usize, usize)> {
            if let Some(chain) = standalone {
                chain
            } else {
                let (draw, parent) = unsafe { material_chain(image, rbp)? };
                ensure!(
                    unsafe { read::<usize>(draw - 0xb0) } == hal
                        && unsafe { read::<usize>(draw - 0xc8) } == interface,
                    "ordered draw frame does not own this material interface"
                );
                Ok((draw, parent))
            }
        })();
        let (draw, parent) = match chain {
            Ok(pair) => pair,
            Err(error) => {
                let caller = unsafe { read::<usize>(rbp + 8) }.wrapping_sub(image + PE);
                sv_core::startup_guard_log::observe_once("Scaleform material selection route", caller as u64, || {
                    format!("01A23A60 caller {caller:#010x}: {error:#}; rejoined without a native material")
                });
                return Ok(1);
            }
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
        let batch: usize = if unbatched { 0 } else { unsafe { read(draw - 0x120) } };
        ensure!(unbatched || batch != 0, "ordered draw has no selected batch");

        child_begin::with_begun(image, hal, parent, |state, slot| {
            let rebound = (*slot).is_none_or(|previous| previous.pass != pass);
            *state = state.with_pass_override(&record_bytes);
            *slot = Some(SfChildMaterial {
                draw_frame: draw,
                blend_enabled: unsafe { read(hal + 0x212) },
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

/// Match the active receipt to the rectangle that selected it at 01A1F175.
pub(crate) fn rect_material(image: usize, hal: usize, rect_rbp: usize) -> Result<SfChildMaterial> {
    unbatched_material(image, hal, rect_rbp)
}

/// Both rectangle and indexed fill emitters select outside 01A1FFA0.
pub(super) fn unbatched_material(image: usize, hal: usize, rect_rbp: usize) -> Result<SfChildMaterial> {
    let parent = unsafe { draw_chain(image, rect_rbp)? };
    child_begin::with_begun(image, hal, parent, |_, slot| {
        let material = (*slot).context("Scaleform fill has no native material (01A23A60)")?;
        ensure!(
            material.draw_frame == rect_rbp && material.batch == 0,
            "native material belongs to another fill or batch"
        );
        Ok(material)
    })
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
    fn rectangle_material_uses_its_own_frame_without_batch_locals() {
        let image = 0x8_ffff_0000usize;
        assert_eq!(sv_core::sym!("SfRectMaterialReturn"), 0x01a1_f17a);
        let parent = [0usize, image + *PARENT_RETURN_RVA];
        let mask = [parent.as_ptr().addr(), image + ring_return()];
        let rect = [mask.as_ptr().addr(), image + PE + 0x0258_9149];
        let mut selection = [rect.as_ptr().addr(), image + PE + 0x01a1_f17a];
        let chain = unsafe { unbatched_chain(image, 0, selection.as_ptr().addr()) };
        assert_eq!(chain.unwrap().unwrap(), (rect.as_ptr().addr(), parent.as_ptr().addr()));
        selection[1] = image + material_return();
        assert!(unsafe { unbatched_chain(image, 0, selection.as_ptr().addr()) }.is_none());
        selection = [0, image + PE + 0x01a1_f17a];
        assert!(unsafe { unbatched_chain(image, 0, selection.as_ptr().addr()) }.unwrap().is_err());
    }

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
        // r125: another caller of 005126D0 (00513832) or an unlisted draw return
        // still reaches the ordered parent: drawn, the route is only described.
        let other = [parent.as_ptr().addr(), image + PE + 0x0051_3832];
        let draw = [other.as_ptr().addr(), image + PE + 0x0051_28e2];
        assert_eq!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap(), parent.as_ptr().addr());
        let draw = [flush.as_ptr().addr(), image + PE + 0x0051_28e3];
        assert_eq!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap(), parent.as_ptr().addr());
        // No ordered parent above the draw (KEEP-a): refused, naming the route.
        parent[1] = 0;
        let draw = [flush.as_ptr().addr(), image + PE + 0x0051_28e2];
        let error = unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap_err().to_string();
        assert!(error.contains("no ordered parent") && error.contains("0x5128e2"), "{error}");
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
        // r125: the restore flush 00513832, the end flush 00511EE8 and an
        // unlisted emit caller reach the same parent: drawn.
        for other in [0x0051_3832usize, 0x0051_1ee8] {
            link(&mut flush, &parent, at(other));
            assert_eq!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap(), parent.as_ptr().addr(), "{other:#x}");
        }
        link(&mut flush, &parent, at(0x0051_3495));
        link(&mut emit, &flush, at(0x0051_2000));
        assert_eq!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.unwrap(), parent.as_ptr().addr());
        // A foreign parent (no 018E4B82 frame above the draw) is refused.
        parent[1] = at(0x0040_0000);
        assert!(unsafe { draw_chain(image, draw.as_ptr().addr()) }.is_err());
    }
}
