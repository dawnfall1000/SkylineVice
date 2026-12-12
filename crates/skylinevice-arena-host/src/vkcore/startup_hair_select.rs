//! t_4d7717fa (review batch 1 High 2, director decision 2): the hair callback
//! `RunHairKeyBankTransferCallback 06F684C0` selects the VFX triangle-clip compute stage
//! (`[VfxTriangleClipEffect]`, technique `[VfxTriangleClipTechnique]`) inline, twice, through the
//! console context's compute-state shadow:
//!
//! | stock (select A / select B) | field | native |
//! |---|---|---|
//! | `06F6E5ED` / `06F6E933` `mov [rdi+0x12198],rax` | selected technique pass record | [`skylinevice_hair_select_pass`] |
//! | `06F6E603` / `06F6E949` `mov rcx,[rdi+0x10]` | bound compute stage object | [`skylinevice_hair_bound_stage`] |
//! | `06F6EA64/68` / `06F6EB64/68` `mov [rdi+0x10],rax; or [rdi+0x20],rdx` | bound stage, dirty bits | [`skylinevice_hair_bind_stage`] |
//!
//! Select A (effect in r15, pass record `+0x30`: the technique's third pass) compares at
//! `06F6E607`: equal -> `06F6EA6C`; one-null and stage-diff (`06F6E628..06F6EA5D`) -> rebind
//! `06F6EA64/68` -> `06F6EA6C` (`ebx >>= 6`) -> `06F6ED90` (scalars, dispatch tail `06F6EDC6`).
//! Select B (effect in rbx, first pass) compares at `06F6E94D`: equal -> `06F6EB6C` (table gate);
//! one-null and stage-diff (`06F6E96E..06F6EB5D`) -> rebind `06F6EB64/68` -> `06F6EB6C`.
//!
//! With a null context (`rdi = [fs:0]-0x28 = 0`) these fields live in the compute-state shadow
//! of the current recording scope (`sv_frame::recording_scope::StageShadow`): zero when the owner
//! scope opens, kept across dispatches inside it, dropped at its close. The stock compares and
//! branches stay stock, so every path keeps its gate. A live context replays the stock bytes
//! (installer `installers/sched/attach_ps5_hair_region_cuts.py`).
//!
//! The bind also makes the bound stage the program of the owner's compute item: the stage object
//! is resolved to its typed `StageId` through the retained `EffectReadiness` of the native effect
//! owner (`native_compute_stage`); the item never reads a stage address at dispatch. The pass
//! ordinal comes from the selected pass record (`[effect+0xC70] + 24 * pass`). The dirty bits are
//! kept in the shadow for the stock arithmetic only: the native recorder resolves every slot at
//! each dispatch, so there is no partial rebind for them to select.
//!
//! A selection outside a native recording scope is a missing boundary: logged once by name; the
//! bound stage then reads 0 (stock rebind path) and the item entries refuse by name.

use crate::startup_compute_item::{Admission, run_entry};
use crate::startup_output::startup_row180_passtables::{native_compute_stage, owned_compute_program};
use anyhow::{Context, Result};
use sv_frame::recording_scope as scope;
use sv_prim::bind_tables::SlotClass;
use sv_frame::renderer_context::{ProgramSource, SelectedProgram};

/// Size of one technique pass record (`lea rax,[rax+2*rax]; lea rax,[rsi+8*rax]` at 06F6E92B).
const PASS_RECORD: usize = 24;
/// Pass record table of an effect object (`mov rsi,[rbx+0xC70]` at 06F6E910).
const EFFECT_PASS_RECORDS: usize = 0xC70;

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

fn refuse(what: &'static str, error: anyhow::Error) {
    sv_core::startup_guard_log::observe_once("hair stage selection refused", what.as_ptr() as u64, || {
        format!("hair stage selection {what} (06F6E933..06F6EB68) with a null renderer context: {error:#}; nothing recorded (no scope = missing native recording boundary)")
    });
}

/// `06F6E933`: the selected technique pass record (`rax`) of the hair select.
///
/// # Safety
/// Null-context arm of the byte-checked `06F6E933` thunk.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_select_pass(record: usize) -> u32 {
    match scope::update_stage_shadow(|s| s.selected_pass_record = record) {
        Ok(_) => 1,
        Err(error) => {
            refuse("select pass", error);
            0
        }
    }
}

/// `06F6E949`: the bound compute stage of the current scope (0 when none is bound, or without
/// a scope).
///
/// # Safety
/// Null-context arm of the byte-checked `06F6E949` thunk.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_bound_stage() -> usize {
    match scope::stage_shadow() {
        Some(shadow) => shadow.bound_stage,
        None => {
            refuse("bound stage", anyhow::anyhow!("no native recording scope on this thread"));
            0
        }
    }
}

/// `06F6EA64/68` and `06F6EB64/68`: bind `stage` (`rax`) and OR `dirty` (`rdx`), then make the
/// stage the owner item's program. Returns 1 when bound (the program may still be absent: a null
/// or non-native stage deselects the item), 0 without a scope.
///
/// # Safety
/// Null-context arm of the byte-checked rebind thunks; `image` is the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_bind_stage(stage: usize, dirty: u64, image: usize) -> u32 {
    let shadow = match scope::update_stage_shadow(|s| {
        s.bound_stage = stage;
        s.dirty |= dirty;
    }) {
        Ok(shadow) => shadow,
        Err(error) => {
            refuse("bind stage", error);
            return 0;
        }
    };
    let program = if stage == 0 { None } else { Some(unsafe { program_of(image, stage, shadow.selected_pass_record) }) };
    let selected = run_entry(image, 0x06F6_EA64, Admission::Consume, |cx| {
        match &program {
            Some(Ok(program)) => cx.select(program.clone()),
            // Stock binds the null / unknown stage; the item has no program until the next select.
            _ => cx.deselect(),
        }
        Ok(())
    });
    if let Err(error) = selected {
        refuse("bind stage", error);
    }
    if let Some(Err(error)) = program {
        sv_core::startup_guard_log::observe_once("hair bound stage not native", stage as u64, || {
            format!("hair select bound stage {stage:#x}: {error:#}; the item has no program (its dispatch refuses by name)")
        });
    }
    1
}

/// The typed program of the stage object `stage` the hair select bound: identity from the native
/// effect owner; pass ordinal from the selected pass record of `[VfxTriangleClipEffect]`
/// (`06F6E8ED`), cross-checked against the owned select `(effect, [VfxTriangleClipTechnique], 0)`.
///
/// # Safety
/// `image` is the mapped title image.
unsafe fn program_of(image: usize, stage: usize, record: usize) -> Result<SelectedProgram> {
    let (name, ready, id, _shell) =
        native_compute_stage(image, stage).with_context(|| format!("{stage:#x} is not a compute stage a native effect owner published"))?;
    let base = image + 0x10000;
    let effect = unsafe { rd::<usize>(base + sv_core::sym!("VfxTriangleClipEffect")) };
    let technique = usize::from(unsafe { rd::<u8>(base + sv_core::sym!("VfxTriangleClipTechnique")) });
    let table = if effect == 0 { 0 } else { unsafe { rd::<usize>(effect + EFFECT_PASS_RECORDS) } };
    let pass = record
        .checked_sub(table)
        .filter(|offset| table != 0 && offset % PASS_RECORD == 0)
        .map(|offset| offset / PASS_RECORD)
        .with_context(|| format!("selected pass record {record:#x} is not in the pass table {table:#x} of effect {effect:#x}"))?;
    // The two selects differ by variation: 06F6E933 takes the technique's first pass, 06F6E5ED
    // the third (`+0x30` = 2 records). Variation = pass - first pass of the technique.
    let first = owned_compute_program(image, effect, technique, 0).map(|(_, _, first, _)| first).unwrap_or(pass);
    let variation = pass.saturating_sub(first);
    match owned_compute_program(image, effect, technique, variation) {
        Ok((owned_name, _, owned_pass, owned_stage)) if owned_name == name && owned_stage == id && owned_pass == pass => {}
        other => {
            let owned = other.map(|(n, _, p, s)| format!("{n} CS {} pass {p}", s.ordinal)).unwrap_or_else(|e| format!("{e:#}"));
            sv_core::startup_guard_log::observe_once("hair select cross-check", stage as u64, || {
                format!(
                    "hair select: stage {stage:#x} is {name} CS {} pass {pass}; the owned select (technique {technique}, variation {variation}) gives {owned}; the bound stage object wins",
                    id.ordinal
                )
            });
        }
    }
    Ok(SelectedProgram { name, ready, stage: id, pass, source: ProgramSource { effect, technique, variation } })
}

/// Inline C12 binds before hair select A and B. Stock has already gated the semantic
/// and chosen the view (including the rotating lane at 06F6E70A). A zero view clears
/// the binding. The item owns slot cleanup and resolves the record at dispatch.
///
/// # Safety
/// Null-context arm of a byte-checked hair bind. `image` is the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_bind_view(id: u32, record: usize, image: usize, site: u32) -> u32 {
    match run_entry(image, site, Admission::Consume, |cx| cx.bind(SlotClass::C12, id as u16, record)) {
        Ok(()) => 1,
        Err(error) => {
            sv_core::startup_guard_log::observe_once("hair compute view bind refused", u64::from(site), || {
                format!("{site:08X} hair compute view {record:#x} for semantic {id:#x}: {error:#}")
            });
            0
        }
    }
}

/// `00933580(ctx, id, ptr, bytes, stride)` (`BindCpuStructuredBuffer`: `00936560(ctx, id, ptr,
/// bytes, stride, 0)`, the slot release `0092E0D0(ctx, id >> 2, 0)` and `word [ctx+0x6200+2*slot]
/// = 0`) entry cut. A live context replays stock (`0`). With a null context (the hair callback
/// binds at 06F6E595 / 06F6E8E0 / 06F6EC98 / 06F6ECCB, each right before its compute item) the
/// CPU array is bound by pointer into the current scope's item (`ItemCx::bind_inline`, the same
/// bind the triangle-clip item makes); `id == 0` is the stock early return. Returns 1 (handled).
/// No scope: logged once by name, nothing bound (the item's dispatch then refuses by name).
///
/// # Safety
/// Byte-checked entry cut; `ptr` holds `bytes` bytes until the item's dispatch reads them.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_item_bind_cpu_array(ctx: usize, id: u32, ptr: usize, bytes: u32, stride: u32, image: usize) -> u32 {
    if ctx != 0 {
        return 0;
    }
    if id == 0 {
        return 1;
    }
    if let Err(error) = run_entry(image, 0x0093_3580, Admission::Consume, |cx| cx.bind_inline(id as u16, ptr, bytes, stride, 0)) {
        sv_core::startup_guard_log::observe_once("null-context cpu array bind skipped", u64::from(id & 0xFFFF), || {
            format!("00933580 null context: CPU array bind of semantic {:#x} ({bytes} B, stride {stride}) skipped: {error:#}", id & 0xFFFF)
        });
    }
    1
}

/// `025FEB2F` null-context arm of `025FE830` (director decision 1; contract
/// `hair-025FE830-and-scaleform-mask-gaps.md` A4): the dirty arm's console slot publication and
/// release list are skipped (the flag clear at `025FEB2B` already ran stock); the native hair
/// item reads the key bank `[E639D48]` / `[E639E04] / 0x30` itself. Logs once; returns 0.
///
/// # Safety
/// Null-context arm of the byte-checked `025FEB2F` thunk.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_hair_dirty_arm_skipped(_image: usize) -> u32 {
    sv_core::startup_guard_log::observe_once("025FE830 dirty arm skipped", 0x025F_EB2F, || {
        "025FE830 dirty arm skipped (null ctx): console slot record and release list not written; the native hair item reads the key bank [E639D48]/[E639E04] at dispatch".to_string()
    });
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, StagePath};

    fn request() -> ScopeRequest {
        ScopeRequest { image: 0x4000_0000, frame: None, domain: Domain::Unspecified, bind_owner: BindOwner::ActiveFrame, producer: Producer::StockJob { fn_va: 0x06F6_84C0, serial: 1 } }
    }

    #[test]
    fn exports_follow_the_scope_shadow() {
        std::thread::spawn(|| {
            // No scope: named refusal, bound stage reads 0 (stock rebind path).
            assert_eq!(unsafe { skylinevice_hair_select_pass(0x1234) }, 0);
            assert_eq!(unsafe { skylinevice_hair_bound_stage() }, 0);
            assert_eq!(unsafe { skylinevice_hair_bind_stage(0x9000, 1, 0x4000_0000) }, 0);
            scope::with_native_recording(request(), || {
                assert_eq!(unsafe { skylinevice_hair_bound_stage() }, 0, "fresh scope: nothing bound");
                assert_eq!(unsafe { skylinevice_hair_select_pass(0x7700) }, 1);
                // A null stage binds (one-null rebind) and deselects the item.
                assert_eq!(unsafe { skylinevice_hair_bind_stage(0, 0x2_0000, 0x4000_0000) }, 1);
                let shadow = scope::stage_shadow().unwrap();
                assert_eq!((shadow.selected_pass_record, shadow.bound_stage, shadow.dirty), (0x7700, 0, 0x2_0000));
                assert_eq!(shadow.path(0), StagePath::Equal);
            });
        })
        .join()
        .unwrap();
    }
}
