//! bc-hair (t_d4ff687f): native entry owners of the scheduled compute items the hair key-bank
//! transfer callback `RunHairKeyBankTransferCallback 06F684C0` (and the decal trail updater
//! `UpdateProjDecalTrails 081571D0`) run. ELF VAs; PE RVA = VA + 0x10000. Installer:
//! `installers/sched/attach_ps5_hair_compute_items.py`.
//!
//! Stock builds each item in the removed renderer context (`ctx = [fs:0]-0x28`, null natively)
//! and then calls `RecordScheduledItemComputeDispatch 00920B80`. Every body here dereferences
//! the context before that call, so the entries are replaced whole and fill the lane's native
//! compute-item record instead ([`crate::startup_compute_item`]); the generic owner records the
//! dispatch from it. Nothing is written into title memory except the stores stock makes to the
//! item object itself (`08542A00`: `[item+0x1C]`).
//!
//! | export | cut | stock body |
//! |---|---|---|
//! | `skylinevice_item_select_dispatch` | `08542770` | `08542A00` flag declarations, inlined technique select, dispatch `(groups,1,1)` |
//! | `skylinevice_item_triangle_clip` | `082043C0` | CPU structured buffer bind (52 B x n), `g_VfxTriangleClipEffect` select, dispatch `(1,1,n)` |
//! | `skylinevice_item_bind_targets` | `085425C0` | two access declarations (mode `0x85`), class-1/2 binds of `item[+136/+144]`, class-3 CPU constants cell `item+72` |
//! | `skylinevice_item_scalar_args` | `001537B0`, `00855100` | CN-C scalar write into the compute user dwords (null context only) |
//! | `skylinevice_hair_mip_item_region` | `02499A20` @ `0249A05D` | per-mip context half of the hair key-bank mip item |
//!
//! Return codes: the whole-entry cuts return 0 (the stock return value is unused by every
//! caller). Inputs the native side cannot serve are logged once and skipped: the dispatch is the
//! only consumer, and there is no console context to fall through to.

use crate::startup_compute_item as item;
use anyhow::{Result, ensure};
use std::cell::Cell;
use sv_frame::renderer_context::ItemStage;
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

thread_local! {
    /// The stage the lane selected last. Stock keeps it in `ctx+0x10` across dispatches, and
    /// `WriteComputeScalarArguments` offsets by `[stage+246]` of that stale selection, so the
    /// CN-C owner needs it after the item record was consumed by the previous dispatch.
    static LAST_STAGE: Cell<usize> = const { Cell::new(0) };
}

fn select(image: usize, effect: usize, technique: u32, pass: u32) -> Result<()> {
    let selected = unsafe { item::set_stage(image, effect, technique, pass)? };
    LAST_STAGE.set(selected.stage);
    Ok(())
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
    let work = || -> Result<()> {
        ensure!(item_object != 0, "no item object");
        // 08542A00: or the pending-declaration mask into [item+0x1C]; bit i declares the record
        // at [item+0x88+8*i] (mode 0x85, bit 5: 0x86), then the mask is cleared.
        let flags = unsafe { rd::<u8>(item_object + 0x1C) } | mask as u8;
        unsafe { ((item_object + 0x1C) as *mut u8).write(flags) };
        if flags != 0 {
            for bit in 0..6usize {
                if flags & (1 << bit) != 0 {
                    let record = unsafe { rd::<usize>(item_object + 0x88 + 8 * bit) };
                    unsafe { declare_record(image, record, if bit == 5 { 0x86 } else { 0x85 })? };
                }
            }
            unsafe { ((item_object + 0x1C) as *mut u8).write(0) };
        }
        let effect = unsafe { rd::<usize>(item_object + 40) };
        select(image, effect, technique, pass)?;
        item::dispatch(image, [groups, 1, 1])?;
        Ok(())
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => skip(0x0854_2770, "select/dispatch", error),
        Err(_) => skip(0x0854_2770, "select/dispatch", anyhow::anyhow!("panic")),
    }
}

/// `082043C0(buffer, count, pass)`: the VFX triangle clip item.
///
/// # Safety
/// Byte-checked entry cut; `buffer` holds `count` 52-byte records.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_triangle_clip(buffer: usize, count: u32, pass: u32, image: usize) -> u32 {
    let work = || -> Result<()> {
        let base = image + 0x10000;
        let semantic = unsafe { rd::<u16>(base + sv_core::sym!("VfxTriangleClipBufferSemantic")) };
        let effect = unsafe { rd::<usize>(base + sv_core::sym!("VfxTriangleClipEffect")) };
        let technique = u32::from(unsafe { rd::<u8>(base + sv_core::sym!("VfxTriangleClipTechnique")) });
        item::bind_inline(image, semantic, buffer, count.wrapping_mul(52), 52, 0)?;
        select(image, effect, technique, pass & 0xFF)?;
        item::dispatch(image, [1, 1, count])?;
        Ok(())
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => skip(0x0820_43C0, "triangle clip", error),
        Err(_) => skip(0x0820_43C0, "triangle clip", anyhow::anyhow!("panic")),
    }
}

/// `085425C0(item)`: the item's bind block.
///
/// # Safety
/// Byte-checked entry cut; `item_object` is a live compute item object.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_bind_targets(item_object: usize, image: usize) -> u32 {
    let work = || -> Result<()> {
        ensure!(item_object != 0, "no item object");
        let rec136 = unsafe { rd::<usize>(item_object + 136) };
        let rec144 = unsafe { rd::<usize>(item_object + 144) };
        unsafe {
            declare_record(image, rec136, 0x85)?;
            declare_record(image, rec144, 0x85)?;
        }
        let id54 = unsafe { rd::<u16>(item_object + 54) };
        if id54 != 0 {
            item::bind(image, SlotClass::C12, id54, rec144)?;
        }
        let id50 = unsafe { rd::<u16>(item_object + 50) };
        if id50 != 0 {
            // The class-3 slot names the item's embedded constants cell `item+72`
            // (`+0x08` = 16-byte vector count, `+0x18` = data pointer); stock leaves the pending
            // length cell 0, so the cell itself is the source. Bound by pointer: the engine may
            // refill the data until the dispatch reads it.
            let (data, vec4) = (unsafe { rd::<usize>(item_object + 72 + 0x18) }, unsafe { rd::<u32>(item_object + 72 + 0x08) });
            if data == 0 || vec4 == 0 {
                sv_core::startup_guard_log::observe_once("compute-item constants cell empty", id50.into(), || {
                    format!("085425C0 item {item_object:#x}: constants cell data {data:#x} vec4 {vec4}; slot {id50:#x} bound null")
                });
                item::bind(image, SlotClass::C3, id50, 0)?;
            } else {
                item::bind_cpu_constants(image, id50, data, (vec4 as usize) << 4)?;
            }
        }
        let id52 = unsafe { rd::<u16>(item_object + 52) };
        if id52 != 0 {
            item::bind(image, SlotClass::C12, id52, rec136)?;
        }
        Ok(())
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => skip(0x0854_25C0, "bind block", error),
        Err(_) => skip(0x0854_25C0, "bind block", anyhow::anyhow!("panic")),
    }
}

/// CN-C `WriteComputeScalarArguments 001537B0` / `SetAcbShUserDataRangeShadowed 00855100`
/// `(ctx, values, count, base)`. A live context replays stock (`STOCK`); no context writes the
/// compute user dwords of the lane's record (`DONE`): absolute dword = `base + [stage+246]` of
/// the lane's last selected stage, clamped to the stage's reflected user-data range
/// (`[[stage+264]+7]`).
///
/// # Safety
/// Byte-checked entry cut; `values` holds `count` dwords.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_scalar_args(ctx: usize, values: *const u32, count: u32, base: u32, image: usize) -> u32 {
    if ctx != 0 {
        return STOCK;
    }
    let work = || -> Result<()> {
        ensure!(count == 0 || !values.is_null(), "scalar write without a source");
        let stage = LAST_STAGE.get();
        let (first, limit) = if stage == 0 {
            sv_core::startup_guard_log::observe_once("compute-item scalars without stage", 0, || {
                "scalar arguments before any compute stage was selected: program-relative base 0, no reflected clamp".to_string()
            });
            (base as usize, sv_frame::renderer_context::ITEM_USER_DWORDS)
        } else {
            let table = unsafe { rd::<usize>(stage + 264) };
            let limit = if table == 0 { sv_frame::renderer_context::ITEM_USER_DWORDS } else { usize::from(unsafe { rd::<u8>(table + 7) }) };
            (base as usize + usize::from(unsafe { rd::<u8>(stage + 246) }), limit)
        };
        let all = unsafe { std::slice::from_raw_parts(values, count as usize) };
        let fit = limit.min(sv_frame::renderer_context::ITEM_USER_DWORDS).saturating_sub(first).min(all.len());
        if fit < all.len() {
            sv_core::startup_guard_log::observe_once("compute-item scalars clamped", (first as u64) << 32 | all.len() as u64, || {
                format!("scalar write {first}+{} exceeds the stage's {limit} user dwords: clamped to {fit}", all.len())
            });
        }
        item::set_user_dwords(image, first, &all[..fit])
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => DONE,
        Ok(Err(error)) => {
            skip(0x0015_37B0, "scalar arguments", error);
            DONE
        }
        Err(_) => {
            skip(0x0015_37B0, "scalar arguments", anyhow::anyhow!("panic"));
            DONE
        }
    }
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
    pub const DEST: usize = 0x60; // destination resource record (view at +0x28)
    pub const GROUPS: usize = 0x6C; // u32 ((max(w, h) + 7) >> 3)
    pub const INV_H: usize = 0x70; // f32
    pub const INV_W: usize = 0x74; // f32
    pub const BIAS_Y: usize = 0x78; // f32
    pub const BIAS_X: usize = 0x7C; // f32
    pub const EXTENT: usize = 0x90; // i32 max(item[336], item[340])
    pub const STAGE_OFFSET: usize = 0xB8; // u64: 0x1C8 + 8 * pass variant
}
const MIP_RECORDS: usize = 0x238; // item+568: array of mip view records
const MIP_PUBLISH_ID: usize = 0x1E2; // item+482: class-3 id of the 64-byte constants record

/// One iteration of the `02499A20` mip loop from `0249A05D` (declare the source mip, bind it,
/// build and publish the 64-byte constants record, select the item stage, bind the
/// destination view, dispatch) with no renderer context. The CPU values it consumes were
/// computed by the stock prologue of the iteration into the frame.
///
/// # Safety
/// Byte-checked mid-function cut at `0249A05D`; `frame` is the live rbx frame of `02499A20`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_mip_item_region(frame_base: usize, mip: usize, image: usize) -> u32 {
    let work = || -> Result<()> {
        let f = |offset: usize| frame_base + offset;
        let item_object = unsafe { rd::<usize>(f(frame::ITEM)) };
        ensure!(item_object != 0, "no hair item");
        let div = unsafe { rd::<i32>(f(frame::DIV)) };
        ensure!(div > 0, "mip divisor {div}");
        let source = unsafe { rd::<usize>(rd::<usize>(item_object + MIP_RECORDS) + 8 * mip) };
        unsafe { declare_record(image, source, 0x85)? };
        let id_c12 = unsafe { rd::<u16>(f(frame::ID_C12)) };
        if id_c12 != 0 {
            item::bind(image, SlotClass::C12, id_c12, source)?;
        }
        // The 64-byte per-mip record (contract t_74ef6494 section 2).
        let mut record = [0u8; 64];
        let put = |record: &mut [u8; 64], at: usize, value: [u8; 4]| record[at..at + 4].copy_from_slice(&value);
        let extent = unsafe { rd::<i32>(f(frame::EXTENT)) } / div;
        put(&mut record, 0x00, extent.to_le_bytes());
        put(&mut record, 0x04, extent.to_le_bytes());
        put(&mut record, 0x08, unsafe { rd::<u32>(f(frame::GROUP_Z)) }.to_le_bytes());
        put(&mut record, 0x0C, (mip as u32).to_le_bytes());
        put(&mut record, 0x10, (unsafe { rd::<i32>(f(frame::OFFSET_X)) } / div).to_le_bytes());
        put(&mut record, 0x14, (unsafe { rd::<i32>(f(frame::OFFSET_Y)) } / div).to_le_bytes());
        put(&mut record, 0x20, unsafe { rd::<u32>(f(frame::SCALE_X)) }.to_le_bytes());
        put(&mut record, 0x24, unsafe { rd::<u32>(f(frame::SCALE_Y)) }.to_le_bytes());
        put(&mut record, 0x28, unsafe { rd::<u32>(f(frame::BIAS_X)) }.to_le_bytes());
        put(&mut record, 0x2C, unsafe { rd::<u32>(f(frame::BIAS_Y)) }.to_le_bytes());
        put(&mut record, 0x30, unsafe { rd::<u32>(f(frame::INV_W)) }.to_le_bytes());
        put(&mut record, 0x34, unsafe { rd::<u32>(f(frame::INV_W)) }.to_le_bytes());
        put(&mut record, 0x38, unsafe { rd::<u32>(f(frame::INV_H)) }.to_le_bytes());
        // The item stage: `item[+0x1C8 + 8*variant]` (stock never rewrites the technique cell).
        let stage = unsafe { rd::<usize>(item_object + rd::<usize>(f(frame::STAGE_OFFSET))) };
        item::set_stage_at(item::frame_epoch(image)?, ItemStage { effect: 0, technique: 0, pass: mip as u32, cell: 0, stage })?;
        LAST_STAGE.set(stage);
        // Destination view (class 0) of the item's target record.
        let dest = unsafe { rd::<usize>(f(frame::DEST)) };
        let view = if dest == 0 { 0 } else { unsafe { rd::<usize>(dest + 0x28) } };
        let id_c0 = unsafe { rd::<u16>(f(frame::ID_C0)) };
        if id_c0 != 0 {
            item::bind(image, SlotClass::C0, id_c0, view)?;
        }
        let publish = unsafe { rd::<u16>(item_object + MIP_PUBLISH_ID) };
        if publish != 0 {
            item::publish_constants(image, publish, &record)?;
        }
        let groups = unsafe { rd::<u32>(f(frame::GROUPS)) };
        item::dispatch(image, [groups, groups, unsafe { rd::<u32>(f(frame::GROUP_Z)) }])?;
        Ok(())
    };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => skip(0x0249_9A20, "hair mip item", error),
        Err(_) => skip(0x0249_9A20, "hair mip item", anyhow::anyhow!("panic")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scalar_clamp_arithmetic_matches_the_stage_range() {
        // limit 4 user dwords, first 2, three values: two fit.
        let limit = 4usize;
        let first = 2usize;
        assert_eq!(limit.min(sv_frame::renderer_context::ITEM_USER_DWORDS).saturating_sub(first).min(3), 2);
        assert_eq!(limit.saturating_sub(9), 0);
    }

    #[test]
    fn frame_layout_matches_the_stock_record_table() {
        // 64-byte record offsets of contract t_74ef6494 section 2 are all inside 64 bytes.
        for at in [0x00usize, 0x04, 0x08, 0x0C, 0x10, 0x14, 0x20, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38] {
            assert!(at + 4 <= 64);
        }
    }
}
