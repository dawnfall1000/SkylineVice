//! bc-hair (t_d4ff687f, t_44dcb2dd): native entry owners of the scheduled compute items the hair
//! key-bank transfer callback `RunHairKeyBankTransferCallback 06F684C0` and the decal job
//! `03180380` (with its trail updater `UpdateProjDecalTrails 081571D0`, called at `031840D0`)
//! run. ELF VAs; PE RVA = VA + 0x10000. Installer: `installers/sched/attach_ps5_hair_compute_items.py`.
//!
//! Stock builds each item in the removed renderer context (`ctx = [fs:0]-0x28`, null natively)
//! and then calls `RecordScheduledItemComputeDispatch 00920B80`. Every body here dereferences
//! the context before that call, so the entries are replaced whole and fill the native compute
//! item of the current recording scope instead ([`crate::startup_compute_item`]: ownership,
//! stickiness, transactions); the generic owner records the dispatch from it. Nothing is written
//! into title memory except the stores stock makes to the item object itself (declaration
//! flags at `+0x1C` and six semantic words published after the technique store).
//!
//! | export | cut | admission | stock body |
//! |---|---|---|---|
//! | `skylinevice_item_publish_semantics` | `041C2B59` | none | six numeric probes after the technique store at `041C2B56` |
//! | `skylinevice_item_select_dispatch` | `08542770` | consume | `08542A00` flag declarations, inlined technique select, dispatch `(groups,1,1)` |
//! | `skylinevice_item_flag_declarations` | `08542A00` | none (declarations only) | `[item+0x1C] |= mask`, declare flagged records, clear (decal job `03182D12`) |
//! | `skylinevice_item_triangle_clip` | `082043C0` | self-contained | CPU structured buffer bind (52 B x n), `g_VfxTriangleClipEffect` select, dispatch `(1,1,n)` |
//! | `skylinevice_item_bind_targets` | `085425C0` | consume | two access declarations (mode `0x85`), class-1/2 binds of `item[+136/+144]`, class-3 CPU constants cell `item+72` |
//! | `skylinevice_item_scalar_args` | `001537B0`, `00855100` | consume | CN-C scalar write into the compute user dwords (null context only) |
//! | `skylinevice_hair_mip_item_region` | `02499A20` @ `0249A05D` | self-contained | per-mip context half of the hair key-bank mip item |
//!
//! Program selection is typed (review batch 1, High 1): the stock select arithmetic is resolved in
//! the owned effect's retained readiness
//! (`startup_row180_passtables::owned_compute_program`), never by reading stage objects. The hair
//! mip item selects `volume_atlas_utils` by the `InitVolumeAtlasUtilsEffect 0299CE70` tuple
//! (contract null-ctx-constants-and-release.md section 3).
//!
//! Return codes: the whole-entry cuts return 0 (the stock return value is unused by every
//! caller). Inputs the native side cannot serve are logged once and skipped (the entry's item
//! mutations are rolled back): the dispatch is the only consumer, and there is no console context
//! to fall through to.

use crate::startup_compute_item::{Admission, ItemCx, run_entry};
use crate::startup_native_pass_slots::{USER_LAYOUT_BYTES, compute_stage_layout, linked_scalar_window};
use crate::startup_output::startup_row180_passtables::{native_compute_stage, owned_compute_program};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Arc;
use sv_frame::renderer_context::{ITEM_USER_DWORDS, ProgramSource, SelectedProgram};
use sv_prim::bind_tables::SlotClass;

const STOCK: u32 = 0;
const DONE: u32 = 1;

/// `RendererResourceRegistryCapacity` test of the access declarations (`u16 [backing+0x12] - 1`).
fn registry_capacity(image: usize) -> u32 {
    unsafe { rd::<u16>(image + 0x10000 + sv_core::sym!("RendererResourceRegistryCapacity")) as u32 }
}

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

fn skip(entry: u32, what: &str, error: anyhow::Error) -> u32 {
    sv_core::startup_guard_log::observe_once("compute-item entry skipped", u64::from(entry), || {
        format!("compute item entry {entry:08X} ({what}): {error:#}; skipped, the title continues without this dispatch")
    });
    0
}

fn caught<T>(entry: u32, what: &str, work: impl FnOnce() -> Result<T>) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            skip(entry, what, error);
            None
        }
        Err(_) => {
            skip(entry, what, anyhow::anyhow!("panic"));
            None
        }
    }
}

/// The numeric probes leave +0x3A and +0x3C to their original owners.
/// A missing semantic writes zero even if this item was previously populated.
unsafe fn publish_item_semantics(item: usize, mut resolve: impl FnMut(u8, u32) -> u16) {
    for (offset, class, hash) in [
        (0x32, 3, 0x94D7_266B),
        (0x34, 1, 0x2ABA_53BA),
        (0x36, 1, 0x6FFA_1143),
        (0x38, 1, 0x5FD8_18B0),
        (0x3E, 1, 0xF0AC_CFBA),
        (0x40, 1, 0x7E08_2F31),
    ] {
        let id = resolve(class, hash);
        unsafe { ((item + offset) as *mut u16).write_unaligned(id) };
    }
}

/// 041C2B59: use the same stock and mounted semantic tables as the pass linker.
///
/// # Safety
/// The installer supplies the current mapped image and a live item with
/// writable semantic fields through byte +0x41 after the stock technique store.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_publish_semantics(item: usize, image: usize) {
    unsafe {
        publish_item_semantics(item, |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash))
    };
}

/// The typed program of the stock inlined select `(effect, technique, pass)` on an owned effect.
fn select_owned(image: usize, effect: usize, technique: usize, variation: usize) -> Result<SelectedProgram> {
    ensure!(effect != 0, "compute item without an effect object");
    let (name, ready, pass, stage) = owned_compute_program(image, effect, technique, variation)?;
    Ok(SelectedProgram { name, ready, stage, pass, source: ProgramSource { effect, technique, variation } })
}

/// Stock `0023F890(ctx, 1, backing, packed, mode)` of a record `rec` (`[rec+8]` = backing),
/// guarded by the registry test the stock call sites carry.
///
/// # Safety
/// `record` is zero or a readable title record (`[+8]` backing, `u32 +0x12`, `u16 +0x16`).
unsafe fn declare_record(image: usize, record: usize, mode: u32) -> Result<()> {
    if record == 0 {
        return Ok(());
    }
    let backing = unsafe { rd::<usize>(record + 8) };
    if backing == 0 {
        return Ok(());
    }
    let id = unsafe { rd::<u16>(backing + 0x12) } as u32;
    if id.wrapping_sub(1) & 0xFFFF >= registry_capacity(image) {
        return Ok(());
    }
    let packed = u64::from(unsafe { rd::<u32>(record + 0x12) }) | (u64::from(unsafe { rd::<u16>(record + 0x16) }) << 32);
    let status = unsafe { crate::startup_resource_access_bridge::skylinevice_declare_resource_access(image, 1, backing, packed, mode) };
    ensure!(status == 0, "resource-access declaration of {backing:#x} (mode {mode:#x}) stopped");
    Ok(())
}

/// 08542FF1, after the stock declarations. The owned technique's variation
/// zero supplies the pass selected by stock's C68 first-pass field. R12 is
/// the argument root at [[item+0xB0]+8], with a zero relative dispatch offset.
/// Return 1 after recording or FIFO admission. Deferred failures remain job errors.
///
/// # Safety
/// The installer supplies a live item, the selected root and the current mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_dispatch_indirect(item: usize, technique: u32, root: usize, image: usize) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("08542FF1 compute item indirect dispatch", || {
        ensure!(item != 0 && root != 0, "missing indirect item {item:#x} or root {root:#x}");
        run_entry(image, 0x0854_2FF1, Admission::Consume, |cx| {
            let effect = unsafe { rd::<usize>(item + 0x28) };
            cx.select(select_owned(image, effect, technique as usize, 0)?);
            crate::startup_compute_items::dispatch_item_indirect(cx, root)
        })?;
        Ok(DONE)
    }).unwrap_or(0)
}

/// `08542770(item, groups, technique, pass, mask)`: `08542A00(item, mask)` then the inlined
/// select of `item+40`'s effect and a `(groups, 1, 1)` dispatch.
///
/// # Safety
/// Byte-checked entry cut; `item` is a live compute item object, `image` the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_select_dispatch(
    item_object: usize,
    groups: u32,
    technique: u32,
    pass: u32,
    mask: u32,
    image: usize,
) -> u32 {
    if item_object == 0 {
        return skip(0x0854_2770, "select/dispatch", anyhow::anyhow!("no item object"));
    }
    // 08542A00: or the pending-declaration mask into [item+0x1C]; bit i declares the record at
    // [item+0x88+8*i] (mode 0x85, bit 5: 0x86), then the mask is cleared. The CPU stores are the
    // title's and happen whether or not the native item records.
    let flags = unsafe { rd::<u8>(item_object + 0x1C) } | mask as u8;
    unsafe { ((item_object + 0x1C) as *mut u8).write(flags) };
    caught(0x0854_2770, "select/dispatch", || {
        run_entry(image, 0x0854_2770, Admission::Consume, |cx| {
            unsafe { flag_declarations(image, item_object, flags)? };
            let effect = unsafe { rd::<usize>(item_object + 40) };
            cx.select(select_owned(image, effect, technique as usize, pass as usize)?);
            cx.dispatch([groups, 1, 1])
        })
    });
    if flags != 0 {
        unsafe { ((item_object + 0x1C) as *mut u8).write(0) };
    }
    0
}

/// The declarations of `08542A00`: bit `i` of `flags` declares the record at
/// `[item+0x88+8*i]` (mode 0x85; bit 5: 0x86) through the resource-access bridge, in bit order.
///
/// # Safety
/// `item_object` is a live compute item object.
unsafe fn flag_declarations(image: usize, item_object: usize, flags: u8) -> Result<()> {
    for bit in (0..6usize).filter(|bit| flags & (1 << bit) != 0) {
        let record = unsafe { rd::<usize>(item_object + 0x88 + 8 * bit) };
        unsafe { declare_record(image, record, if bit == 5 { 0x86 } else { 0x85 })? };
    }
    Ok(())
}

/// `08542A00(item, mask)` entry cut (t_4d7717fa, review batch 1 High 2: the decal job calls it
/// directly at `03182D12`, outside `08542770`): `[item+0x1C] |= mask`; with a nonzero result each
/// flagged record is declared (stock: `mov byte [ctx+0x12124],1` + `0023F890(ctx, 1, ...)` per
/// bit, the context half of which has no native counterpart), then `[item+0x1C] = 0`. The two
/// title stores are the item's and happen whether or not a declaration is served. No item state
/// is mutated (declarations only), so no compute-item scope is needed. Returns 0 (callers ignore
/// `rax`).
///
/// # Safety
/// Byte-checked entry cut; `item_object` is a live compute item object.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_flag_declarations(item_object: usize, mask: u32, image: usize) -> u32 {
    if item_object == 0 {
        return skip(0x0854_2A00, "flag declarations", anyhow::anyhow!("no item object"));
    }
    let flags = unsafe { rd::<u8>(item_object + 0x1C) } | mask as u8;
    unsafe { ((item_object + 0x1C) as *mut u8).write(flags) };
    if flags == 0 {
        return 0;
    }
    caught(0x0854_2A00, "flag declarations", || unsafe { flag_declarations(image, item_object, flags) });
    unsafe { ((item_object + 0x1C) as *mut u8).write(0) };
    0
}

/// `082043C0(buffer, count, pass)`: the VFX triangle clip item.
///
/// # Safety
/// Byte-checked entry cut; `buffer` holds `count` 52-byte records.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_triangle_clip(buffer: usize, count: u32, pass: u32, image: usize) -> u32 {
    caught(0x0820_43C0, "triangle clip", || {
        let base = image + 0x10000;
        let semantic = unsafe { rd::<u16>(base + sv_core::sym!("VfxTriangleClipBufferSemantic")) };
        let effect = unsafe { rd::<usize>(base + sv_core::sym!("VfxTriangleClipEffect")) };
        let technique = usize::from(unsafe { rd::<u8>(base + sv_core::sym!("VfxTriangleClipTechnique")) });
        run_entry(image, 0x0820_43C0, Admission::SelfContained, |cx| {
            cx.bind_inline(semantic, buffer, count.wrapping_mul(52), 52, 0)?;
            cx.select(select_owned(image, effect, technique, (pass & 0xFF) as usize)?);
            cx.dispatch([1, 1, count])
        })
    });
    0
}

/// `085425C0(item)`: the item's bind block.
///
/// # Safety
/// Byte-checked entry cut; `item_object` is a live compute item object. Its nonempty
/// constants cell must remain readable and stable for the indicated vector count during the call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_bind_targets(item_object: usize, image: usize) -> u32 {
    caught(0x0854_25C0, "bind block", || {
        ensure!(item_object != 0, "no item object");
        run_entry(image, 0x0854_25C0, Admission::Consume, |cx| unsafe { bind_targets(cx, item_object, image) })
    });
    0
}

/// # Safety
/// As [`skylinevice_item_bind_targets`].
unsafe fn bind_targets(cx: &ItemCx, item_object: usize, image: usize) -> Result<()> {
    let rec136 = unsafe { rd::<usize>(item_object + 136) };
    let rec144 = unsafe { rd::<usize>(item_object + 144) };
    unsafe {
        declare_record(image, rec136, 0x85)?;
        declare_record(image, rec144, 0x85)?;
    }
    let id54 = unsafe { rd::<u16>(item_object + 54) };
    if id54 != 0 {
        cx.bind(SlotClass::C12, id54, rec144)?;
    }
    let id50 = unsafe { rd::<u16>(item_object + 50) };
    if id50 != 0 {
        // The class-3 slot names the item's embedded constants cell `item+72`
        // (`+0x08` = 16-byte vector count, `+0x18` = data pointer); stock leaves the pending
        // length cell 0, so the cell itself is the source. Copy before returning to the
        // engine because the job's deferred queue can outlive that storage.
        let (data, vec4) = (unsafe { rd::<usize>(item_object + 72 + 0x18) }, unsafe { rd::<u32>(item_object + 72 + 0x08) });
        if data == 0 || vec4 == 0 {
            sv_core::startup_guard_log::observe_once("compute-item constants cell empty", id50.into(), || {
                format!("085425C0 item {item_object:#x}: constants cell data {data:#x} vec4 {vec4}; slot {id50:#x} bound null")
            });
            cx.bind(SlotClass::C3, id50, 0)?;
        } else {
            unsafe { cx.bind_cpu_constants(id50, data, (vec4 as usize) << 4)? };
        }
    }
    let id52 = unsafe { rd::<u16>(item_object + 52) };
    if id52 != 0 {
        cx.bind(SlotClass::C12, id52, rec136)?;
    }
    Ok(())
}

/// Absolute first dword and the number of `count` values that fit, for a CN-C write at `base`
/// into a stage whose linked user layout is `layout` (t_9035cb1c, finding 1). Stock adds the
/// *linked* value base `[stage+0xF6]` (`0851FA08` places it after the descriptor-table pointers
/// and inline-pointer ranges; [`linked_scalar_window`]) to `base`; the values the program reads
/// are the `[stage+0xF7]` dwords from there, inside the 16 user dwords. `Err` = the stage links
/// no value dwords (stock would offset by 0xFF).
fn scalar_window(layout: &[u8; USER_LAYOUT_BYTES], base: usize, count: usize) -> Result<(usize, usize)> {
    let (value_base, values) = linked_scalar_window(layout).with_context(|| {
        format!("the selected stage links no value dwords (layout {layout:02x?}): no [stage+0xF6] base for a scalar write")
    })?;
    let first = base.saturating_add(usize::from(value_base));
    let end = (usize::from(value_base) + usize::from(values)).min(ITEM_USER_DWORDS);
    Ok((first, end.saturating_sub(first).min(count)))
}

/// CN-C `WriteComputeScalarArguments 001537B0` / `SetAcbShUserDataRangeShadowed 00855100`
/// `(ctx, values, count, base)`. A live context replays stock (`STOCK`). No context: `count == 0`
/// returns before touching `values`; otherwise the accepted prefix is written into the user
/// dwords of the current scope's item at `base + reflected start` of its (sticky) selected
/// program, clamped to the reflected range (`DONE`). Without a selected program a nonempty write
/// is a named refusal (no invented base-zero offset).
///
/// # Safety
/// Byte-checked entry cut; `values` holds `count` dwords.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_scalar_args(ctx: usize, values: *const u32, count: u32, base: u32, image: usize) -> u32 {
    if ctx != 0 {
        return STOCK;
    }
    if count == 0 {
        return DONE;
    }
    caught(0x0015_37B0, "scalar arguments", || {
        ensure!(!values.is_null(), "scalar write of {count} dwords without a source");
        // Copy the guest values before any native state is touched.
        let all = unsafe { std::slice::from_raw_parts(values, count as usize) }.to_vec();
        run_entry(image, 0x0015_37B0, Admission::Consume, |cx| {
            let program = cx
                .selected()
                .context("scalar arguments before the item selected a program (stock offsets by the selected stage)")?;
            let layout = compute_stage_layout(image, &program.ready, program.name, program.stage)
                .with_context(|| format!("{program:?}: no native link for the scalar base"))?;
            let (first, fit) = scalar_window(&layout, base as usize, all.len())?;
            if fit < all.len() {
                sv_core::startup_guard_log::observe_once("compute-item scalars clamped", (first as u64) << 32 | all.len() as u64, || {
                    format!("{program:?}: scalar write {first}+{} exceeds the linked value window {:?}: clamped to {fit}", all.len(), linked_scalar_window(&layout))
                });
            }
            cx.set_user_dwords(first, &all[..fit])
        })
    });
    DONE
}

// ---- 02499A20: per-mip context half of the hair key-bank mip/downsample item --------------

/// Frame variables of `02499A20` (rbx-based locals) the per-mip context half reads.
mod frame {
    pub const DIV: usize = 0x18; // i32 mip divisor (1, 2, 4, ...)
    pub const ID_C12: usize = 0x28; // u16 class-1/2 semantic id of the source mip record
    pub const ID_C0: usize = 0x2C; // u16 class-0 semantic id of the destination view
    pub const ITEM: usize = 0x38; // item object
    pub const OFFSET_X: usize = 0x44; // i32 per-pass x offset
    pub const OFFSET_Y: usize = 0x48; // i32 per-pass y offset
    pub const GROUP_Z: usize = 0x4C; // u32 item+344
    pub const SCALE_Y: usize = 0x50; // f32
    pub const SCALE_X: usize = 0x54; // f32
    pub const TEXTURE: usize = 0x60; // sampled texture (view at +0x28)
    pub const GROUPS: usize = 0x6C; // u32 ((max(w, h) + 7) >> 3)
    pub const INV_H: usize = 0x70; // f32
    pub const INV_W: usize = 0x74; // f32
    pub const BIAS_Y: usize = 0x78; // f32
    pub const BIAS_X: usize = 0x7C; // f32
    pub const EXTENT: usize = 0x90; // i32 max(item[336], item[340])
    pub const STAGE_OFFSET: usize = 0xB8; // u64: 0x1C8 + 8 * variant (0249A013 / 0249A02A)
}
const MIP_RECORDS: usize = 0x238; // item+568: array of mip view records
const MIP_PUBLISH_ID: usize = 0x1E2; // item+482: class-3 id of the 64-byte constants record
/// `0299CE70` item fields: selected technique byte (0xFF = miss), the variant-0 subpass byte and
/// the two stage words it publishes.
const ITEM_TECHNIQUE: usize = 0x1D8;
const ITEM_SUBPASS: usize = 0x173;
const ITEM_STAGE_V0: usize = 0x1C8;
const ITEM_STAGE_V1: usize = 0x1D0;
/// Variant 1 always selects pass `range.start + 2` (`0299CFE8`: `C70[base + 2].byte5`).
const VARIANT1_SUBPASS: usize = 2;
const HAIR_EFFECT: &str = "volume_atlas_utils";
/// `0299CF35..43`: mode 2 matches `ComputeTechniques2D` (hash 95492842), mode 3
/// `ComputeTechniques3D` (BBE8F661); `fxdb_catalog.json` ranges [0,4) and [4,8).
const HAIR_TECHNIQUES: [(&str, std::ops::Range<usize>); 2] = [("ComputeTechniques2D", 0..4), ("ComputeTechniques3D", 4..8)];

/// The technique name of `technique` in `program`'s retained readiness.
fn technique_name(program: &SelectedProgram) -> Result<String> {
    let entry = program.ready.effect(program.name).with_context(|| format!("{}: effect left its readiness", program.name))?;
    let t = entry.techniques.get(program.source.technique).context("technique left its readiness")?;
    let bytes = program.ready.catalog().bytes().get(t.name.clone()).context("technique name outside the catalog")?;
    Ok(String::from_utf8_lossy(bytes).trim_end_matches('\0').to_string())
}

/// The typed `volume_atlas_utils` compute program of the hair mip item for the stage word the
/// stock consumer selected (`frame+0xB8` = `0x1C8 + 8 * variant`), from the `0299CE70` tuple:
/// effect `[0BF04ED8]`, technique `u8(item+0x1D8)`, variation `u8(item+0x173)` (variant 0) or 2
/// (variant 1). Cross-checked against the stage word `0299CE70` published into the item (pointer
/// identity only; a null word is the stock miss).
///
/// # Safety
/// `item_object` is the live hair mip item; `image` the mapped title image.
unsafe fn hair_program(image: usize, item_object: usize, stage_offset: usize) -> Result<SelectedProgram> {
    let variation = match stage_offset {
        ITEM_STAGE_V0 => usize::from(unsafe { rd::<u8>(item_object + ITEM_SUBPASS) }),
        ITEM_STAGE_V1 => VARIANT1_SUBPASS,
        other => bail!("hair mip item stage offset {other:#x} is neither item+0x1C8 nor item+0x1D0"),
    };
    let technique = unsafe { rd::<u8>(item_object + ITEM_TECHNIQUE) };
    ensure!(technique != 0xFF, "0299CE70 found no ComputeTechniques2D/3D for this item (stock miss: both stages zero)");
    let effect = unsafe { rd::<usize>(image + 0x10000 + sv_core::sym!("VolumeAtlasUtilsEffect")) };
    let program = select_owned(image, effect, usize::from(technique), variation)?;
    ensure!(program.name == HAIR_EFFECT, "[0BF04ED8] {effect:#x} is the owned effect `{}`, not {HAIR_EFFECT}", program.name);
    let name = technique_name(&program)?;
    let Some((_, documented)) = HAIR_TECHNIQUES.iter().find(|(n, _)| *n == name) else {
        bail!("item+0x1D8 selector {technique} names technique `{name}`, not ComputeTechniques2D/3D (0299CE70 hashes 95492842/BBE8F661)");
    };
    let range = program.ready.effect(HAIR_EFFECT).and_then(|e| e.techniques.get(usize::from(technique))).map(|t| t.passes.clone());
    if range.as_ref() != Some(documented) {
        sv_core::startup_guard_log::observe_once("hair mip technique range", u64::from(technique), || {
            format!("{HAIR_EFFECT} {name}: mounted pass range {range:?}, catalog notes {documented:?} (stock arithmetic kept)")
        });
    }
    let published = unsafe { rd::<usize>(item_object + stage_offset) };
    ensure!(published != 0, "item+{stage_offset:#x} is null: 0299CE70 published no stage for {name} variation {variation}");
    match native_compute_stage(image, published) {
        Some((n, ready, id, _)) if n == program.name && Arc::ptr_eq(&ready, &program.ready) && id == program.stage => Ok(program),
        Some((n, _, id, _)) => bail!(
            "item+{stage_offset:#x} holds {n} CS {} but the 0299CE70 tuple selects {program:?}: selector namespace mismatch",
            id.ordinal
        ),
        None => bail!("item+{stage_offset:#x} {published:#x} is not a stage the native effect owner published"),
    }
}

fn needs_mounted_mip(
    stage: crate::startup_effect_readiness::StageId, id: u16, view: usize,
    native: impl FnOnce() -> Result<bool>,
) -> Result<bool> {
    Ok(stage.family == 5 && (2882..=2885).contains(&stage.ordinal) && id != 0 && view != 0 && !native()?)
}

/// One iteration of the `02499A20` mip loop from `0249A05D` (declare the output mip, bind it,
/// build and publish the 64-byte constants record, select the item program, bind the sampled
/// view, dispatch) with no renderer context. The CPU values it consumes were computed by the
/// stock prologue of the iteration into the frame. The program and its descriptor plan are
/// checked before any item mutation (named refusal: `volume_atlas_utils` plan unsupported).
///
/// # Safety
/// Byte-checked mid-function cut at `0249A05D`; `frame` is the live rbx frame of `02499A20`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_mip_item_region(frame_base: usize, mip: usize, image: usize) -> u32 {
    caught(0x0249_9A20, "hair mip item", || {
        let f = |offset: usize| frame_base + offset;
        let item_object = unsafe { rd::<usize>(f(frame::ITEM)) };
        ensure!(item_object != 0, "no hair item");
        let div = unsafe { rd::<i32>(f(frame::DIV)) };
        ensure!(div > 0, "mip divisor {div}");
        let program = unsafe { hair_program(image, item_object, rd::<usize>(f(frame::STAGE_OFFSET)))? };
        let texture = unsafe { rd::<usize>(f(frame::TEXTURE)) };
        let context = || format!("volume atlas item={item_object:#x} mip={mip} stage={:?} texture={texture:#x}", program.stage);
        crate::startup_compute_items::preflight(image, &program).with_context(context)?;
        run_entry(image, 0x0249_9A20, Admission::SelfContained, |cx| {
            let output = unsafe { rd::<usize>(rd::<usize>(item_object + MIP_RECORDS) + 8 * mip) };
            unsafe { declare_record(image, output, 0x85)? };
            let id_c12 = unsafe { rd::<u16>(f(frame::ID_C12)) };
            if id_c12 != 0 {
                cx.bind(SlotClass::C12, id_c12, output)?;
            }
            // The 64-byte per-mip record (contract t_74ef6494 section 2).
            let record = unsafe { mip_record(frame_base, div, mip) };
            cx.select(program.clone());
            // CS2882..2885 read the 2D source at +28 and write the mip at +0.
            let view = if texture == 0 { 0 } else { unsafe { rd::<usize>(texture + 0x28) } };
            let id_c0 = unsafe { rd::<u16>(f(frame::ID_C0)) };
            if needs_mounted_mip(program.stage, id_c0, view, || {
                Ok(crate::startup_reader_chokes::resolve_binding(image, view)?.is_some())
            })? {
                let memory = crate::native_geometry::title_mem::ImageMemory::live()?;
                let binding = crate::native_mainview::water_txd::acquire(&memory, texture)?;
                cx.bind_native_sample(id_c0, binding)?;
            } else if id_c0 != 0 {
                cx.bind(SlotClass::C0, id_c0, view)?;
            }
            let publish = unsafe { rd::<u16>(item_object + MIP_PUBLISH_ID) };
            if publish != 0 {
                cx.publish_constants(publish, &record)?;
            }
            let groups = unsafe { rd::<u32>(f(frame::GROUPS)) };
            cx.dispatch([groups, groups, unsafe { rd::<u32>(f(frame::GROUP_Z)) }])
        }).with_context(context)
    });
    0
}

/// # Safety
/// `frame_base` is the live rbx frame of `02499A20`.
unsafe fn mip_record(frame_base: usize, div: i32, mip: usize) -> [u8; 64] {
    let f = |offset: usize| frame_base + offset;
    let mut record = [0u8; 64];
    let mut put = |at: usize, value: [u8; 4]| record[at..at + 4].copy_from_slice(&value);
    let extent = unsafe { rd::<i32>(f(frame::EXTENT)) } / div;
    put(0x00, extent.to_le_bytes());
    put(0x04, extent.to_le_bytes());
    put(0x08, unsafe { rd::<u32>(f(frame::GROUP_Z)) }.to_le_bytes());
    put(0x0C, (mip as u32).to_le_bytes());
    put(0x10, (unsafe { rd::<i32>(f(frame::OFFSET_X)) } / div).to_le_bytes());
    put(0x14, (unsafe { rd::<i32>(f(frame::OFFSET_Y)) } / div).to_le_bytes());
    put(0x20, unsafe { rd::<u32>(f(frame::SCALE_X)) }.to_le_bytes());
    put(0x24, unsafe { rd::<u32>(f(frame::SCALE_Y)) }.to_le_bytes());
    put(0x28, unsafe { rd::<u32>(f(frame::BIAS_X)) }.to_le_bytes());
    put(0x2C, unsafe { rd::<u32>(f(frame::BIAS_Y)) }.to_le_bytes());
    put(0x30, unsafe { rd::<u32>(f(frame::INV_W)) }.to_le_bytes());
    put(0x34, unsafe { rd::<u32>(f(frame::INV_W)) }.to_le_bytes());
    put(0x38, unsafe { rd::<u32>(f(frame::INV_H)) }.to_le_bytes());
    record
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unresolved_2d_volume_atlas_samples_use_the_mounted_owner() -> Result<()> {
        use crate::startup_effect_readiness::StageId;
        for ordinal in 2882..=2885 {
            let stage = StageId { family: 5, ordinal };
            assert!(needs_mounted_mip(stage, 4, 8, || Ok(false))?);
            assert!(!needs_mounted_mip(stage, 4, 8, || Ok(true))?);
            assert!(needs_mounted_mip(stage, 4, 8, || bail!("stale publication")).is_err());
        }
        for (family, ordinal, id, view) in [(1, 2882, 4, 8), (5, 2881, 4, 8), (5, 2886, 4, 8),
            (5, 2882, 0, 8), (5, 2882, 4, 0)] {
            assert!(!needs_mounted_mip(StageId { family, ordinal }, id, view, || panic!("unexpected lookup"))?);
        }
        Ok(())
    }

    #[test]
    fn item_publish_semantics_preserves_technique_gaps_and_other_fields_even_on_misses() {
        let mut item = [0xA5u8; 0x98];
        let mut expected = item;
        let probes = [
            (0x32, 3, 0x94D7_266Bu32, 713u16),
            (0x34, 1, 0x2ABA_53BA, 2349),
            (0x36, 1, 0x6FFA_1143, 2357),
            (0x38, 1, 0x5FD8_18B0, 2409),
            (0x3E, 1, 0xF0AC_CFBA, 2405),
            (0x40, 1, 0x7E08_2F31, 2413),
        ];
        for mounted in [true, false] {
            unsafe {
                publish_item_semantics(item.as_mut_ptr() as usize, |class, hash| {
                    let &(_, _, _, id) = probes.iter().find(|&&(_, c, h, _)| (c, h) == (class, hash)).expect("unexpected probe");
                    if mounted { id } else { 0 }
                });
            }
            for (offset, _, _, id) in probes {
                let value = if mounted { id } else { 0 };
                expected[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            }
            assert_eq!(item, expected);
        }
    }

    #[test]
    fn scalar_offsets_are_the_linkers_value_base_after_descriptors_and_inline_pointers() {
        use crate::startup_native_pass_slots::user_layout;
        // A stage with descriptor tables 0 and 2, inline range A (1 qword), inline range B
        // (2 qwords) and 3 value dwords: 0851FA08 lays out t0 @0, t2 @2, A @4..6, B @6..10,
        // values @10..13. The scalar base is the linked value base, not dword 0 of the
        // hardware user-data span.
        let flags = (3u64 << 58) | (1 << 53) | (2 << 47);
        let layout = user_layout(&[flags], [true, false, true, false]);
        assert_eq!(linked_scalar_window(&layout), Some((10, 3)), "the linker's value window");
        assert_eq!(scalar_window(&layout, 0, 3).unwrap(), (10, 3));
        assert_eq!(scalar_window(&layout, 1, 2).unwrap(), (11, 2), "base adds to the linked value base");
        assert_eq!(scalar_window(&layout, 1, 5).unwrap(), (11, 2), "clamped to the linked value window");
        assert_eq!(scalar_window(&layout, 4, 1).unwrap(), (14, 0), "past the window writes nothing");
        // Bank pair + one table, values only: base 4 (bank @0, t1 @2).
        let layout = user_layout(&[(1u64 << 62) | (4 << 58)], [false, true, false, false]);
        assert_eq!(scalar_window(&layout, 0, 4).unwrap(), (4, 4));
        // A stage without values has no scalar base: refused, never offset 0xFF or 0.
        let layout = user_layout(&[0], [true, false, false, false]);
        assert!(scalar_window(&layout, 0, 1).is_err());
    }

    #[test]
    fn scalar_entry_returns_before_reading_an_empty_source() {
        std::thread::spawn(|| {
            // count 0 with a null source: DONE, nothing dereferenced, no scope needed.
            assert_eq!(unsafe { skylinevice_item_scalar_args(0, std::ptr::null(), 0, 3, 0x4000_0000) }, DONE);
            // A live context replays stock.
            assert_eq!(unsafe { skylinevice_item_scalar_args(0x1000, std::ptr::null(), 0, 0, 0x4000_0000) }, STOCK);
            // Nonempty with no scope: named skip, still DONE (no console context to fall to).
            let values = [1u32, 2];
            assert_eq!(unsafe { skylinevice_item_scalar_args(0, values.as_ptr(), 2, 0, 0x4000_0000) }, DONE);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn scalars_without_a_selected_program_are_refused_not_based_at_zero() {
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, current_native_recording, with_native_recording};
        std::thread::spawn(|| {
            let request = ScopeRequest {
                image: 0x4000_0000,
                frame: None,
                domain: Domain::Unspecified,
                bind_owner: BindOwner::ActiveFrame,
                producer: Producer::StockJob { fn_va: 0x0318_0380, serial: 1 },
            };
            with_native_recording(request, || {
                let values = [7u32; 3];
                assert_eq!(unsafe { skylinevice_item_scalar_args(0, values.as_ptr(), 3, 0, 0x4000_0000) }, DONE);
                let owner = current_native_recording().unwrap().owner_generation;
                let wrote = sv_frame::renderer_context::with_compute_item(owner, |rec| rec.user_dword(0));
                assert_eq!(wrote, None, "no invented base-zero write");
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn hair_variant_offsets_and_technique_table() {
        assert_eq!((ITEM_STAGE_V0, ITEM_STAGE_V1), (0x1C8, 0x1C8 + 8));
        assert_eq!(HAIR_TECHNIQUES[0].1, 0..4);
        assert_eq!(HAIR_TECHNIQUES[1].1, 4..8);
        // A bogus stage offset is refused before any title read.
        let err = unsafe { hair_program(0, 0, 0x1C0) }.unwrap_err();
        assert!(format!("{err:#}").contains("neither"), "{err:#}");
    }

    #[test]
    fn mip_record_layout_matches_the_stock_record_table() {
        let mut frame_bytes = vec![0u8; 0xC0];
        let put = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut frame_bytes, frame::EXTENT, 64);
        put(&mut frame_bytes, frame::GROUP_Z, 3);
        put(&mut frame_bytes, frame::OFFSET_X, 8);
        put(&mut frame_bytes, frame::INV_W, 0x3f00_0000);
        let record = unsafe { mip_record(frame_bytes.as_ptr() as usize, 2, 1) };
        let word = |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap());
        assert_eq!((word(0x00), word(0x04), word(0x08), word(0x0C), word(0x10)), (32, 32, 3, 1, 4));
        assert_eq!((word(0x30), word(0x34)), (0x3f00_0000, 0x3f00_0000));
    }
}
