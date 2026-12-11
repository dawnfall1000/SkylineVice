//! Exact native producer for the screen-bounds reset subpass of 062F6D30
//! (deferred_tiled technique 1 variation 3, CS 5-278) and every in-job reader
//! of its selected alias. One owner serves four byte-checked cuts:
//!
//! - 062F89AD publishes `AD30[dword 0B9AAE58]` into job+108. Only selector 0
//!   (cell 0B9AAD30) can have a native owner; its guest cell stays null.
//! - 062F8A5E is the first whole-range 0x85 access of job+108 (rejoin 062F8AA6).
//! - 062F9B83 is the nonzero reset dispatch after 062F9B7E's CPU formatting
//!   (rejoin 062F9DD1, after the legacy budget/dispatch/barrier).
//! - 062F9D8D is the shared tail: zero count jumps here from 062F9B54, and
//!   the stock nonzero paths (062F9D4E, 062F9D87, 062FB82D) fall into it.
//!
//! A null job+108 is reachable only through a native publication, so each
//! stock dereference of it above is a native arm or a refusal here. Readers
//! outside this owner keep their own refusals: the proxy bind at 062FCE43
//! precedes the guarded proxy PSO 062FCF77, and the AD20 root read at
//! 062FA8E3 (CS 5-279) is still the mode-two check. Codes: 0 = stock
//! continuation, 1 = native, anything else traps at the cut.

use crate::startup_deferred_tiled::deferred_tiled;
use crate::startup_deferred_tiled_vk::{
    Binding, Resource, StageBindings, TiledPass, TiledPipeline, lower_pass,
};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::effect_readiness;
use crate::startup_reader_chokes::{Lease, Recording, startup_reader_deferred, try_with_recording};
use crate::startup_row180_mode2_buffers::{Row180Mode2Buffer, acquire};
use crate::vk_device::lock_renderer_pool;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, ResourcePath};

const PE_SHIFT: usize = 0x10000;
const OWNER_SELECTION: usize = 0x0B9A_AE58 + PE_SHIFT;
const WORKGROUP: u32 = 64;
static VIEW_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Mode2BuffersCell0B9AAD30"));
const DIRTY_MASK: usize = 0x09AB_6820 + PE_SHIFT;
/// job+108: the alias selected at 062F89AD.
const JOB_ALIAS: usize = 0x108;
/// The two whole-range alias cuts that share `skylinevice_tiled_bounds_range`.
static RANGE_SITES: std::sync::LazyLock<[u32; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("DeferredTiledBoundsFirstRange") as u32,
        sv_core::sym!("DeferredTiledBoundsTail") as u32,
    ]
});
type Prepared = (usize, std::result::Result<Arc<TiledPipeline>, String>);
static PIPELINE: Mutex<Option<Prepared>> = Mutex::new(None);

fn build() -> Result<Arc<TiledPipeline>> {
    let db = effect_readiness("deferred_tiled")?;
    let code = lower_pass(&db, TiledPass::Classification(3))?;
    let cs = &code[0];
    ensure!(
        cs.workgroup == Some([WORKGROUP, 1, 1]),
        "screen bounds workgroup changed"
    );
    ensure!(
        cs.descriptors.len() == 1
            && cs.descriptors[0].binding == 0
            && cs.descriptors[0].kind == DescKind::StorageBuffer
            && cs.descriptors[0].source == ResourcePath::user(0, 0)
            && cs.descriptors[0].detail == BindingDetail::Single
            && cs.descriptors[0].writable,
        "screen bounds descriptor changed"
    );
    // s0:s1 is the nonnumeric table pointer. s2 is WorkgroupId.x, not a
    // pushed value. The only other reflected word is MUBUF idxen stride.
    let user = cs
        .push
        .field("user")
        .context("screen bounds missing user field")?;
    let stride = cs
        .push
        .field("buffer_stride_0")
        .context("screen bounds missing stride field")?;
    ensure!(
        (
            user.at,
            user.dwords,
            stride.at,
            stride.dwords,
            cs.push.dwords
        ) == (0, 2, 2, 1, 3),
        "screen bounds push reflection changed"
    );
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for deferred screen bounds")?;
    TiledPipeline::build(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        &code,
        None,
    )
}

/// Invoked by the deferred_tiled recipe warmup bridge after it releases its
/// CPU bank lock. No per-frame compile. A build failure is kept, not raised:
/// the warmup's own result is unchanged and the first native dispatch refuses
/// with this cause instead of an unexplained missing pipeline.
pub(crate) fn prepare(image: usize) {
    let built = build().map_err(|error| format!("{error:#}"));
    if let Err(error) = &built {
        eprintln!("SkylineVice deferred screen bounds pipeline unavailable: {error}");
    }
    *PIPELINE.lock().unwrap_or_else(|e| e.into_inner()) = Some((image, built));
}

fn pipeline(image: usize) -> Result<Arc<TiledPipeline>> {
    let slot = PIPELINE
        .lock()
        .ok()
        .context("screen bounds pipeline poisoned")?;
    match slot.as_ref() {
        Some((owner, built)) => {
            ensure!(*owner == image, "foreign screen bounds pipeline");
            match built {
                Ok(pipeline) => Ok(pipeline.clone()),
                Err(error) => bail!("screen bounds pipeline unavailable: {error}"),
            }
        }
        None => bail!("screen bounds pipeline not prebuilt"),
    }
}

pub(crate) fn retire_device() -> bool {
    PIPELINE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some_and(|(_, built)| built.is_ok())
}

fn barrier(rec: &Recording<'_>, info: vk::DescriptorBufferInfo, before: bool) {
    let stages = vk::PipelineStageFlags2::VERTEX_SHADER
        | vk::PipelineStageFlags2::FRAGMENT_SHADER
        | vk::PipelineStageFlags2::COMPUTE_SHADER;
    let storage_read = vk::AccessFlags2::SHADER_STORAGE_READ;
    let storage_write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let dependency = vk::BufferMemoryBarrier2::default()
        .buffer(info.buffer)
        .offset(info.offset)
        .size(info.range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(if before {
            stages
        } else {
            vk::PipelineStageFlags2::COMPUTE_SHADER
        })
        .src_access_mask(if before {
            storage_read | storage_write
        } else {
            storage_write
        })
        .dst_stage_mask(if before {
            vk::PipelineStageFlags2::COMPUTE_SHADER
        } else {
            stages
        })
        .dst_access_mask(if before {
            storage_write
        } else {
            storage_read | storage_write
        });
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[dependency]),
        )
    };
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    // The byte-checked hook lends the mapped image and the live job/ctx pair.
    unsafe { ((pointer + offset) as *const T).read_unaligned() }
}

/// Prior shader accesses of the selected alias range -> its later consumers,
/// with no write in between: the native form of the stock whole-range 0x85
/// access at 062F8A5E and 062F9D8D.
fn range_dependency(rec: &Recording<'_>, info: vk::DescriptorBufferInfo) {
    let stages = vk::PipelineStageFlags2::VERTEX_SHADER
        | vk::PipelineStageFlags2::FRAGMENT_SHADER
        | vk::PipelineStageFlags2::COMPUTE_SHADER;
    let access = vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let dependency = vk::BufferMemoryBarrier2::default()
        .buffer(info.buffer)
        .offset(info.offset)
        .size(info.range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(stages)
        .src_access_mask(access)
        .dst_stage_mask(stages)
        .dst_access_mask(access);
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[dependency]),
        )
    };
}

/// The native owner a null job+108 was published from. A non-null alias is a
/// guest view (stock). A null one without the selector-0 native owner would
/// be dereferenced by stock, so it is a refusal, never a replay.
unsafe fn selected_native(image: usize, job: usize) -> Result<Option<Arc<Row180Mode2Buffer>>> {
    if unsafe { read::<usize>(job, JOB_ALIAS) } != 0 {
        return Ok(None);
    }
    let owner =
        acquire(image, *VIEW_CELL)?.context("null screen bounds alias without a native owner")?;
    let selector = unsafe { read::<u32>(image, OWNER_SELECTION) };
    ensure!(
        selector == 0,
        "null screen bounds alias under unowned selector {selector}"
    );
    Ok(Some(owner))
}

/// # Safety
/// Only ELF 062F89AD (`mov rcx,[rdx+rcx*8]` over 0B9AAD30, rcx = dword
/// 0B9AAE58). The thunk replays the original load and 0B9AAB10 load on 0/1,
/// so a native owner publishes its null guest cell into job+108.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_tiled_bounds_alias(
    image: usize,
    selector: u32,
) -> u32 {
    effect_bridge_result("deferred_tiled screen bounds alias publication", || {
        if selector != 0 {
            // AD30[n > 0] has no native owner (the mode-two owner keeps only
            // cell 0B9AAD30); the guest view is stock-owned.
            return Ok(0);
        }
        let Some(_owner) = acquire(image, *VIEW_CELL)? else {
            return Ok(0);
        };
        ensure!(
            unsafe { read::<usize>(image, PE_SHIFT + *VIEW_CELL) } == 0,
            "mixed native and guest screen bounds alias"
        );
        ensure!(
            deferred_tiled(image)?.is_some(),
            "stock deferred_tiled cannot consume the native screen bounds alias"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Only ELF 062F8A5E (rejoin 062F8AA6) and 062F9D8D (rejoin 062F9DD1):
/// job=RBX, ctx=R13, `site` = the ELF cut. Both are the stock whole-range
/// 0x85 access of job+108. A guest alias replays stock; a native one records
/// only its range dependency (no dispatch, so zero count emits no fake work).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_tiled_bounds_range(
    image: usize,
    job: usize,
    ctx: usize,
    site: u32,
) -> u32 {
    effect_bridge_result("deferred_tiled screen bounds alias range", || {
        ensure!(
            RANGE_SITES.contains(&site),
            "unknown screen bounds range cut {site:#x}"
        );
        ensure!(job != 0, "screen bounds range without job");
        let Some(owner) = (unsafe { selected_native(image, job)? }) else {
            return Ok(0);
        };
        ensure!(
            ctx != 0 && unsafe { read::<usize>(job, 8) } == ctx,
            "unexpected screen bounds range cut ABI at {site:#x}"
        );
        ensure!(
            deferred_tiled(image)?.is_some(),
            "stock deferred_tiled reached the native screen bounds alias at {site:#x}"
        );
        let info = owner.binding();
        let lease: Lease = owner;
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut |rec| {
                range_dependency(rec, info);
                (rec.retain)(lease.clone())
            })?,
            "screen bounds range at {site:#x} has no owning recorder"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Only ELF 062F9B83, after 062F9B7E's pending CPU work; job=RBX, ctx=R13,
/// count=R14D (job +0x28, nonzero: zero branches to 062F9D8D). Native success
/// rejoins at 062F9DD1, after the legacy subpass and its buffer-range barrier.
/// This cut also replaces the deferred_tiled consumer guard at 062F9B83: a
/// mounted native effect never replays stock here (the stock pass load reads
/// the unpublished effect root). Never skip the job on a refusal.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_tiled_screen_bounds(
    image: usize,
    job: usize,
    ctx: usize,
    count: u32,
) -> u32 {
    effect_bridge_result("deferred_tiled CS_ResetShadowMaskScreenBounds", || {
        if deferred_tiled(image)?.is_none() {
            // Preserve a stock pass only if it cannot see the owned null alias.
            if acquire(image, *VIEW_CELL)?.is_some() {
                ensure!(
                    job != 0 && unsafe { read::<usize>(job, JOB_ALIAS) } != 0,
                    "stock tiled effect with native bounds alias"
                );
            }
            return Ok(0);
        }
        ensure!(
            job != 0
                && ctx != 0
                && count != 0
                && unsafe { read::<usize>(job, 8) } == ctx
                && unsafe { read::<u32>(job, 0x28) } == count,
            "unexpected screen bounds cut ABI"
        );
        let Some(owner) = (unsafe { selected_native(image, job)? }) else {
            bail!(
                "native deferred_tiled with guest screen bounds alias {:#x}: requires native lowering \
                 (compute 1/3 CS_ResetShadowMaskScreenBounds)",
                unsafe { read::<usize>(job, JOB_ALIAS) }
            );
        };
        // Match the native menu dispatch's refusal of an outstanding stock callback.
        let incoming = unsafe { read::<u64>(ctx, 0x20) };
        let prior = unsafe { read::<u64>(ctx, 0x123B8) };
        let mask = unsafe { read::<u64>(image, DIRTY_MASK + 8) };
        ensure!(
            (incoming & mask | prior) & 0x300_0000_0000 == 0
                || unsafe { read::<usize>(ctx, 0x121A0) } == 0,
            "screen bounds needs stock compute callback"
        );
        ensure!(
            unsafe { read::<u32>(ctx, 0x1E6A0) } & 1 != 0,
            "screen bounds compute emission is disabled; legacy barrier-only path not admitted"
        );
        let (_, mut work) = reset_work(image, count, owner)?;
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut work)?,
            "screen bounds has no owning recorder"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

fn bounds_groups(count: u32, capacity: u32, stride: u32) -> Result<u32> {
    let groups = count.div_ceil(WORKGROUP);
    // CS 5-278 has no count push; the full rounded grid must fit.
    ensure!(
        stride == 8 && groups <= capacity / WORKGROUP,
        "screen bounds reset exceeds native 8-byte record span"
    );
    Ok(groups)
}

/// Prepare the same CS 5-278 recording for the guest cut and native pass.
fn reset_work(
    image: usize,
    count: u32,
    owner: Arc<Row180Mode2Buffer>,
) -> Result<(u32, impl FnMut(&mut Recording<'_>) -> Result<()>)> {
    let (capacity, stride) = owner.geometry();
    let groups = bounds_groups(count, capacity, stride)?;
    let pipeline = pipeline(image)?;
    let info = owner.binding();
    let lease: Lease = owner;
    let bindings = [Binding {
        source: ResourcePath::user(0, 0),
        binding: 0,
        resource: Resource::Buffer(info),
        lease,
    }];
    // s0:s1 stay zero (console pointer pair); buffer_stride_0 comes only
    // from the typed AD30 owner geometry checked above.
    let push = [0, 0, stride];
    Ok((groups, move |rec: &mut Recording<'_>| {
        let stage = StageBindings {
            bindings: &bindings,
            push: &push,
        };
        // The barrier itself refers to this buffer even if descriptor binding
        // or dispatch validation later fails. Pin it before the first command.
        (rec.retain)(bindings[0].lease.clone())?;
        barrier(rec, info, true);
        // SAFETY: the frame owner has closed rendering at both entry points;
        // the prior dependency and retained binding cover the exact owner range.
        unsafe {
            pipeline.dispatch(rec, &stage, [groups, 1, 1])?;
        }
        barrier(rec, info, false);
        Ok(())
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeBoundsReset {
    Recorded {
        groups: u32,
    },
    NoWork,
    EffectNotMounted,
    /// The selected AD30 alias cell (ELF address) has no native owner.
    AliasNotOwned(usize),
    NoRecording,
}

/// Record the bounds reset on the frame owner's ordered native recording,
/// outside rendering. `count` is the distinct shadow-slot count (job+0x28
/// in the guest cut), not the selected-light count.
pub(crate) fn record_native_bounds_reset(image: usize, count: u32) -> Result<NativeBoundsReset> {
    if count == 0 {
        return Ok(NativeBoundsReset::NoWork);
    }
    let Some(_effect) = deferred_tiled(image)? else {
        return Ok(NativeBoundsReset::EffectNotMounted);
    };
    // SAFETY: the mounted effect validated this live retail image identity.
    let selector = unsafe { read::<u32>(image, OWNER_SELECTION) };
    let cell = *VIEW_CELL;
    if selector != 0 {
        return Ok(NativeBoundsReset::AliasNotOwned(
            cell + selector as usize * 8,
        ));
    }
    let Some(owner) = acquire(image, cell)? else {
        return Ok(NativeBoundsReset::AliasNotOwned(cell));
    };
    ensure!(
        unsafe { read::<usize>(image, PE_SHIFT + cell) } == 0,
        "mixed native and guest screen bounds alias"
    );
    let (groups, mut work) = reset_work(image, count, owner)?;
    Ok(if try_with_recording(image, &mut work)? {
        NativeBoundsReset::Recorded { groups }
    } else {
        NativeBoundsReset::NoRecording
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
    use crate::startup_reader_draws::{SlotKey, Table};
    use crate::startup_sv_pixel_binding::binder::{self, PassUserData, StageProgram};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn bounds_reset_rounds_distinct_shadow_slots_up() -> Result<()> {
        assert_eq!(bounds_groups(1, 64, 8)?, 1);
        assert_eq!(bounds_groups(64, 64, 8)?, 1);
        assert_eq!(bounds_groups(65, 128, 8)?, 2);
        Ok(())
    }

    #[test]
    fn bounds_reset_requires_capacity_for_all_rounded_lanes() {
        assert!(bounds_groups(65, 127, 8).is_err());
        assert!(bounds_groups(1, 64, 4).is_err());
        assert!(bounds_groups(u32::MAX, u32::MAX, 8).is_err());
    }

    #[test]
    fn native_bounds_reset_zero_does_not_require_mounted_state() -> Result<()> {
        assert_eq!(record_native_bounds_reset(0, 0)?, NativeBoundsReset::NoWork);
        Ok(())
    }

    #[test]
    fn deferred_tiled_selects_only_proven_job() -> Result<()> {
        // The unowned/unmatched bridge stays on the stock instruction at
        // 062F9B83, not the native rejoin at 062F9DD1. It must not read job/ctx.
        // SAFETY: this test publishes no effect or mode-two owner, and passes
        // scalar sentinels only to the stock-replay arm.
        assert_eq!(
            unsafe { skylinevice_dispatch_tiled_screen_bounds(0, 0, 0, 65) },
            0
        );

        // Exercise the real lowerer and shared binder on the exact mounted
        // classification row; no Vulkan device or title is involved.
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = decode_mode_one(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?;
        let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, "deferred_tiled")?;
        let effect = db
            .effect("deferred_tiled")
            .context("missing deferred_tiled")?;
        let row = effect
            .pass(1, 3)
            .context("missing classification variation 3")?;
        let id = StageId {
            family: 5,
            ordinal: 278,
        };
        assert!(matches!(row.stages, PassStages::Compute(selected) if selected == id));
        assert!(!effect.pass(0, 3).is_some_and(|p| {
            matches!(p.stages, PassStages::Compute(selected) if selected == id)
        }));
        let lowered = lower_pass(&db, TiledPass::Classification(3))?;
        let [cs] = lowered.as_slice() else {
            panic!("expected one compute stage")
        };
        assert_eq!(cs.workgroup, Some([64, 1, 1]));
        let [binding] = cs.descriptors.as_slice() else {
            panic!("expected one storage binding")
        };
        assert_eq!(
            (binding.set, binding.binding, binding.writable),
            (0, 0, true)
        );
        assert_eq!(binding.source, ResourcePath::user(0, 0));

        // Compute metadata +58: ff 0a ff ff; side record 10's only entry
        // is C, hash 530050B6, field 0. 062F9CF6 feeds [job+108] through
        // B3EFAB8. The runtime semantic slot is dynamic: use a fixture slot.
        let user = PassUserData {
            tables: [None, Some(0), None, None],
            ..Default::default()
        };
        let slot = SlotKey {
            stage: 1,
            table: Table::C,
            slot: 17,
            dword: 0,
        };
        let plan = binder::plan(
            &user,
            &[slot],
            &[StageProgram {
                flags: vk::ShaderStageFlags::COMPUTE,
                lowered: cs,
                vertex_tables: vec![],
                user_end: 2,
            }],
        )?;
        assert_eq!(plan.bindings.len(), 1);
        assert_eq!(plan.bindings[0].slot, Some(slot));
        assert_eq!(plan.bindings[0].ty, vk::DescriptorType::STORAGE_BUFFER);
        let pushes = plan.push(|stage, dword| {
            (stage == vk::ShaderStageFlags::COMPUTE && dword == 2).then_some(8)
        });
        assert!(
            pushes.is_ok(),
            "selected 5-278 must pack its owner-supplied stride: {pushes:?}"
        );
        assert_eq!(
            pushes?,
            vec![(
                vk::ShaderStageFlags::COMPUTE,
                0,
                vec![0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0],
            )]
        );
        Ok(())
    }
    #[test]
    fn bounds_alias_cuts_replay_stock_or_refuse_null_alias() {
        // SAFETY: no effect or mode-two owner is published; only the local
        // job record is read, at +0x108.
        unsafe {
            // AD30[n > 0] has no native owner: stock, without reading the image.
            assert_eq!(skylinevice_publish_tiled_bounds_alias(0, 1), 0);
            // No native owner for selector 0 either: the guest load replays.
            assert_eq!(skylinevice_publish_tiled_bounds_alias(0, 0), 0);
        }
        let mut job = [0usize; JOB_ALIAS / 8 + 1];
        job[JOB_ALIAS / 8] = 0x1000;
        for site in *RANGE_SITES {
            // A guest alias at either whole-range cut replays stock.
            let j = job.as_ptr() as usize;
            assert_eq!(unsafe { skylinevice_tiled_bounds_range(0, j, 0, site) }, 0);
        }
        job[JOB_ALIAS / 8] = 0;
        let j = job.as_ptr() as usize;
        for site in *RANGE_SITES {
            // Stock would dereference a null alias that no native owner
            // published: a refusal, never a replay or a silent rejoin.
            assert_eq!(unsafe { skylinevice_tiled_bounds_range(0, j, 0, site) }, 2);
        }
        // Only the two whole-range cuts share this export.
        assert_eq!(
            unsafe {
                skylinevice_tiled_bounds_range(
                    0,
                    j,
                    0,
                    sv_core::sym!("SelectRetailTiledResetShadowMaskScreenBounds") as u32,
                )
            },
            2
        );
    }
}
