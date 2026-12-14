//! Native producer for the non-RT laser light fallback of 062F6D30
//! (deferred_tiled technique 1 variation 7, CS 5-282
//! `CS_LaserLightShadowRaytracingFallback`) and the two stock whole-range
//! accesses of its alias inside the same job.
//!
//! Static contract (retail ELF and mounted base FXDB, r66):
//! - Selection. 062F8B7C/8B83: nonzero light count `[job]` only. 062F8B99,
//!   062F8BAA and 062FB894/B89D (RT main scene 0BED1BF8 absent, empty, or
//!   +9C/+AC zero with no active secondary +D8->+114) all enter 062FB8A3. That
//!   arm selects pass base + 0xA8 (variation 7) into ctx+12198 and swaps
//!   ctx+10. Both of its tails (062FB9F4/062FBA08) set R13=[job+8],
//!   R12=[job+10], R15D=0 and join the shared suffix 062F8D31/8D3A.
//! - Binding. Pass 16 of the effect (compute 5-282), table bytes 02 0D FF FF,
//!   user layout table0 -> USER[0], table1 -> USER[2]. Side record 13 is
//!   A0 369EBB4C (semantic word 0B3EFA9A), A2 4C24F4E0, C4 8A3DFEE3
//!   (semantic word 0B3EFAC4). Field 4 is byte 0x20, so the only reflected
//!   descriptor USER[2]+0x20 is the class-C entry 8A3DFEE3 = 0B3EFAC4, which
//!   062F8D8C..8DBB binds from R12 = job+10, published at 062F898E from cell
//!   0B9AAB88 (DeferredTiledLaserTransferAlias). 0B3EFA9A (A0, bound at
//!   062F8D3A from [[0B9AAB28]+28]) is not read by the program.
//! - Program (6 instructions): v0 = WorkgroupId.x*32 + LocalId.x; buffer V#
//!   from s_load_dwordx4 [USER[2..3]+0x20]; buffer_store_dword 0x7F7FFFFF
//!   idxen (offset 0, soffset 0). The five push dwords are the user pointer
//!   pair of table0 and table1 (no host meaning, zero) and the MUBUF idxen
//!   `buffer_stride_0`, which the stock V# takes from the 8-byte structured
//!   alias. No scalar input exists.
//! - Dispatch. 062F8DCA..8DE5: ctx+12124 = 1, then
//!   `RecordScheduledItemComputeDispatch(ctx, ceil([job]/32), 1, 1)`. The
//!   budget flush follows, then 062F8E37 calls sub_11F3D80(scene, ctx) only
//!   when R15B is set. The fallback tails zero R15, so the native rejoin is
//!   062F8E37 with R13/R12/R15 as those tails leave them.
//! - Alias ranges. 062F8B36 (prefix, R13) and 062F944C (post-portal, R15)
//!   dereference R12 = the AB88 alias for their 0x85/0x83 access tags. A
//!   native AB88 owner leaves the guest cell null, so each one is a native
//!   dependency or a refusal here.
//!
//! Codes: 0 = stock continuation, 1 = native, anything else traps at the cut.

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
use std::sync::{Arc, LazyLock, Mutex};
use sv_shader::{BindingDetail, DescKind, ResourcePath};

const PE_SHIFT: usize = 0x10000;
fn dirty_mask() -> usize {
    sv_core::sym!("DeferredTiledLaserFallbackDirtyMask") + PE_SHIFT
}
const CTX_WORK: usize = 0x12124;
/// 062F898E publishes this cell into R12 and 062F8B7F into job+10.
fn alias_cell() -> usize {
    sv_core::sym!("DeferredTiledLaserFallbackAliasCell")
}
const JOB_ALIAS: usize = 0x10;
/// Reflected USER[2]+0x20: side record 13 field C4 (hash 8A3DFEE3).
const SOURCE: (u16, u32) = (2, 0x20);
const WORKGROUP: u32 = 32;
/// The structured stride the stock V# carries and the program indexes by.
const STRIDE: u32 = 8;
/// Whole-range access cuts of the AB88 alias in 062F6D30.
static RANGE_SITES: LazyLock<[u32; 2]> = LazyLock::new(|| {
    [
        sv_core::sym!("DeferredTiledCpuLaserRangesSite32") as u32,
        sv_core::sym!("DeferredTiledCpuLaserRangesSite34") as u32,
    ]
});

type Prepared = (usize, std::result::Result<Arc<TiledPipeline>, String>);
static PIPELINE: Mutex<Option<Prepared>> = Mutex::new(None);

fn source() -> ResourcePath {
    ResourcePath::user(SOURCE.0, SOURCE.1)
}

fn build() -> Result<Arc<TiledPipeline>> {
    let db = effect_readiness("deferred_tiled")?;
    let code = lower_pass(&db, TiledPass::Classification(7))?;
    build_laser_pipeline(&code)
}

fn build_laser_pipeline(code: &[sv_shader::Lowered]) -> Result<Arc<TiledPipeline>> {
    let [cs] = code else {
        bail!("laser output requires one compute stage");
    };
    ensure!(
        cs.stage == sv_shader::Stage::Compute && cs.workgroup == Some([WORKGROUP, 1, 1]),
        "laser output workgroup changed"
    );
    ensure!(
        cs.descriptors.len() == 1
            && cs.descriptors[0].kind == DescKind::StorageBuffer
            && cs.descriptors[0].source == source()
            && cs.descriptors[0].detail == BindingDetail::Single
            && cs.descriptors[0].writable,
        "laser output descriptor changed"
    );
    // USER[0..3] are the two table pointer pairs (no host scalar). The only
    // other reflected word is the idxen store stride of the single binding.
    let user = cs
        .push
        .field("user")
        .context("laser output missing user field")?;
    let stride = cs
        .push
        .field(&format!("buffer_stride_{}", cs.descriptors[0].binding))
        .context("laser output missing stride field")?;
    ensure!(
        (
            user.at,
            user.dwords,
            stride.at,
            stride.dwords,
            cs.push.dwords,
            cs.push.fields.len()
        ) == (0, 4, 4, 1, 5, 2),
        "laser output push reflection changed: {:?}",
        cs.push
    );
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for deferred laser output")?;
    TiledPipeline::build(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        code,
        None,
    )
}

/// Invoked by the deferred_tiled recipe warmup bridge outside its bank lock.
/// A failure is kept and reported by the first native dispatch.
pub(crate) fn prepare(image: usize) {
    let built = build().map_err(|error| format!("{error:#}"));
    if let Err(error) = &built {
        eprintln!("SkylineVice deferred laser fallback pipeline unavailable: {error}");
    }
    *PIPELINE.lock().unwrap_or_else(|e| e.into_inner()) = Some((image, built));
}

fn pipeline(image: usize) -> Result<Arc<TiledPipeline>> {
    let slot = PIPELINE
        .lock()
        .ok()
        .context("laser fallback pipeline poisoned")?;
    match slot.as_ref() {
        Some((owner, built)) => {
            ensure!(*owner == image, "foreign laser fallback pipeline");
            match built {
                Ok(pipeline) => Ok(pipeline.clone()),
                Err(error) => bail!("laser fallback pipeline unavailable: {error}"),
            }
        }
        None => bail!("laser fallback pipeline not prebuilt"),
    }
}

pub(crate) fn retire_device() -> bool {
    PIPELINE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some_and(|(_, built)| built.is_ok())
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    // The byte-checked hook lends the mapped image and the live job/ctx pair.
    unsafe { ((pointer + offset) as *const T).read_unaligned() }
}

/// The native AB88 owner behind a null alias, or `None` for a guest view.
/// A null alias without a live owner would be dereferenced by stock.
fn native_alias(image: usize, alias: usize) -> Result<Option<Arc<Row180Mode2Buffer>>> {
    if alias != 0 {
        return Ok(None);
    }
    let owner = acquire(image, alias_cell())?
        .context("null laser transfer alias without a native owner for 0B9AAB88")?;
    Ok(Some(owner))
}

enum Dependency {
    BeforeWrite,
    AfterWrite,
    Range,
}

fn barrier(rec: &Recording<'_>, info: vk::DescriptorBufferInfo, op: Dependency) {
    let stages = vk::PipelineStageFlags2::VERTEX_SHADER
        | vk::PipelineStageFlags2::FRAGMENT_SHADER
        | vk::PipelineStageFlags2::COMPUTE_SHADER;
    let access = vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let (src_stages, src_access, dst_stages, dst_access) = match op {
        Dependency::BeforeWrite => (stages, access, compute, write),
        Dependency::AfterWrite => (compute, write, stages, access),
        // The 0x85/0x83 tags only journal the access; cover admitted storage
        // readers and writers on both sides without a fake write.
        Dependency::Range => (stages, access, stages, access),
    };
    let dependency = vk::BufferMemoryBarrier2::default()
        .buffer(info.buffer)
        .offset(info.offset)
        .size(info.range)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(src_stages)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stages)
        .dst_access_mask(dst_access);
    // SAFETY: the recorder supplies the active same-queue command buffer
    // outside rendering and the backing is retained for its generation.
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[dependency]),
        )
    };
}

/// # Safety
/// Only ELF 062F8B36 (ctx R13, rejoin 062F8B7C) and 062F944C (ctx R15,
/// rejoin 062F94C6 after reloading RCX=[job] and R14 from 0E6B6FEC); job=RBX,
/// alias=R12. A guest alias replays stock; a native one records only its
/// range dependency.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_tiled_laser_alias_range(
    image: usize,
    job: usize,
    ctx: usize,
    site: u32,
    alias: usize,
) -> u32 {
    effect_bridge_result("deferred_tiled laser transfer alias range", || {
        ensure!(
            RANGE_SITES.contains(&site),
            "unknown laser alias range cut {site:#x}"
        );
        if alias != 0 {
            return Ok(0);
        }
        ensure!(
            job != 0 && ctx != 0 && unsafe { read::<usize>(job, 8) } == ctx,
            "unexpected laser alias range ABI at {site:#x}"
        );
        if site == RANGE_SITES[1] {
            // 062F9335 reloaded R12 from job+10, stored at 062F8B7F.
            ensure!(
                unsafe { read::<usize>(job, JOB_ALIAS) } == 0,
                "laser alias range at {site:#x} disagrees with job+10"
            );
        }
        let owner = native_alias(image, alias)?.context("laser alias owner vanished")?;
        ensure!(
            deferred_tiled(image)?.is_some(),
            "stock deferred_tiled reached the native laser alias at {site:#x}"
        );
        let info = owner.binding();
        let lease: Lease = owner;
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut |rec| {
                (rec.retain)(lease.clone())?;
                barrier(rec, info, Dependency::Range);
                Ok(())
            })?,
            "laser alias range at {site:#x} has no owning recorder"
        );
        // The stock access marks work before calling 0023F890.
        unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Only ELF 062FB8A3 (stock `mov rax,[g_DeferredTiledRoot]`), job=RBX,
/// ctx=R13. Native success rejoins 062F8E37 with R13=[job+8], R12=[job+10]
/// and R15D=0, as both stock fallback tails leave them, after the native
/// dispatch replaces the pass select, binds, dispatch and budget flush.
/// Replaces the deferred_tiled consumer guard at 062FB8A3.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_tiled_laser_fallback(
    image: usize,
    job: usize,
    ctx: usize,
) -> u32 {
    effect_bridge_result("deferred_tiled CS_LaserLightShadowRaytracingFallback", || {
        if deferred_tiled(image)?.is_none() {
            // Stock effect: its own pass table, binds and guest alias.
            if acquire(image, alias_cell())?.is_some() {
                ensure!(
                    job != 0 && unsafe { read::<usize>(job, JOB_ALIAS) } != 0,
                    "stock tiled effect with native laser transfer alias"
                );
            }
            return Ok(0);
        }
        ensure!(
            job != 0 && ctx != 0 && unsafe { read::<usize>(job, 8) } == ctx,
            "unexpected laser fallback cut ABI"
        );
        let count = unsafe { read::<u32>(job, 0) };
        ensure!(count != 0, "laser fallback reached with zero light count");
        let alias = unsafe { read::<usize>(job, JOB_ALIAS) };
        let Some(owner) = native_alias(image, alias)? else {
            bail!(
                "selected deferred tiled runtime binding at ELF 0x62fb8a3 requires native lowering: \
                 compute 1/7 CS_LaserLightShadowRaytracingFallback over guest alias {alias:#x}"
            );
        };
        // Same admission as the native screen bounds and tile mask dispatches.
        let incoming = unsafe { read::<u64>(ctx, 0x20) };
        let prior = unsafe { read::<u64>(ctx, 0x123B8) };
        let mask = unsafe { read::<u64>(image, dirty_mask() + 8) };
        ensure!(
            (incoming & mask | prior) & 0x300_0000_0000 == 0
                || unsafe { read::<usize>(ctx, 0x121A0) } == 0,
            "laser fallback needs stock compute callback"
        );
        ensure!(
            unsafe { read::<u32>(ctx, 0x1E6A0) } & 1 != 0,
            "laser fallback compute emission is disabled; legacy barrier-only path not admitted"
        );
        let (_, mut work) = laser_work(count, owner, pipeline(image)?)?;
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut work)?,
            "laser fallback has no owning recorder"
        );
        unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
        Ok(1)
    })
    .unwrap_or(2)
}

fn laser_groups(count: u32, capacity: u32, stride: u32) -> Result<u32> {
    // Stock grid: (count + 31) >> 5 at 062F8DD2..8DE2 (signed, count > 0).
    let groups = count.div_ceil(WORKGROUP);
    ensure!(
        stride == STRIDE && u64::from(groups) * u64::from(WORKGROUP) <= u64::from(capacity),
        "laser grid {groups}x{WORKGROUP} exceeds the native {capacity}x{stride} alias"
    );
    Ok(groups)
}

/// Both laser paths write the same AB88 range through their own program.
fn laser_work(
    count: u32,
    owner: Arc<Row180Mode2Buffer>,
    pipeline: Arc<TiledPipeline>,
) -> Result<(u32, impl FnMut(&mut Recording<'_>) -> Result<()>)> {
    let (capacity, stride) = owner.geometry();
    let groups = laser_groups(count, capacity, stride)?;
    let binding = pipeline
        .descriptors(0)
        .iter()
        .find(|d| d.source == source())
        .map(|d| d.binding)
        .context("laser output binding vanished")?;
    let layout = pipeline.push_layout(0);
    let word = layout
        .field(&format!("buffer_stride_{binding}"))
        .context("laser output stride word vanished")?;
    // Table pointer words stay zero; the stride comes from the typed owner.
    let mut push = vec![0u32; layout.dwords as usize];
    push[word.at as usize] = stride;
    let info = owner.binding();
    let lease: Lease = owner;
    let bindings = [Binding {
        source: source(),
        binding,
        resource: Resource::Buffer(info),
        lease,
    }];
    Ok((groups, move |rec: &mut Recording<'_>| {
        let stage = StageBindings {
            bindings: &bindings,
            push: &push,
        };
        // Pin the buffer before a barrier names it; a later bind/validation
        // refusal may leave only that harmless dependency in the recording.
        (rec.retain)(bindings[0].lease.clone())?;
        barrier(rec, info, Dependency::BeforeWrite);
        // dispatch retains the bound sets and their Arc<TiledPipeline> until
        // retirement, including the uncached CS283 specialization.
        // SAFETY: the frame owner has closed rendering at all entry points;
        // the prior dependency and retained binding cover the exact owner range.
        unsafe {
            pipeline.dispatch(rec, &stage, [groups, 1, 1])?;
        }
        barrier(rec, info, Dependency::AfterWrite);
        Ok(())
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeLaserFallback {
    Recorded {
        groups: u32,
    },
    NoWork,
    EffectNotMounted,
    /// The AB88 alias cell (ELF address) has no native owner.
    AliasNotOwned(usize),
    NoRecording,
}

/// Record the non-RT laser fallback on the frame owner's ordered native
/// recording, outside rendering. `count` is the selected-light count (job+0
/// in the guest cut); the caller has already selected the non-RT path.
pub(crate) fn record_native_laser_fallback(
    image: usize,
    count: u32,
) -> Result<NativeLaserFallback> {
    record_laser(image, count, || pipeline(image))
}

fn check_inactive_mask(count: u32, mask: &[u32; 12]) -> Result<()> {
    ensure!(mask.iter().all(|&word| word == 0), "laser shader has active laser lanes");
    ensure!(count <= mask.len() as u32 * WORKGROUP, "laser light count exceeds mask");
    Ok(())
}

/// CS283 PC 34..48 branches to E00 when every lane is inactive. E04 still
/// stores the result. CS285 takes the equivalent branch to 468, so even this case needs the full rounded dispatch.
pub(crate) fn record_empty_laser_wavefronts(
    image: usize,
    count: u32,
    mask: &[u32; 12],
    code: sv_shader::Lowered,
) -> Result<NativeLaserFallback> {
    check_inactive_mask(count, mask)?;
    record_laser(image, count, || {
        ensure!(
            matches!((code.key.family, code.key.ordinal), (5, 283 | 285)),
            "inactive laser dispatch requires CS283/285, got {}",
            code.key
        );
        build_laser_pipeline(std::slice::from_ref(&code))
    })
}

fn record_laser(
    image: usize,
    count: u32,
    build_pipeline: impl FnOnce() -> Result<Arc<TiledPipeline>>,
) -> Result<NativeLaserFallback> {
    if count == 0 {
        return Ok(NativeLaserFallback::NoWork);
    }
    if deferred_tiled(image)?.is_none() {
        return Ok(NativeLaserFallback::EffectNotMounted);
    }
    let cell = alias_cell();
    let Some(owner) = acquire(image, cell)? else {
        return Ok(NativeLaserFallback::AliasNotOwned(cell));
    };
    ensure!(
        unsafe { read::<usize>(image, PE_SHIFT + cell) } == 0,
        "mixed native and guest laser output alias"
    );
    let (groups, mut work) = laser_work(count, owner, build_pipeline()?)?;
    Ok(if try_with_recording(image, &mut work)? {
        NativeLaserFallback::Recorded { groups }
    } else {
        NativeLaserFallback::NoRecording
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_laser_wavefronts_check_all_words_and_rounded_output() -> Result<()> {
        let mut mask = [0; 12];
        check_inactive_mask(384, &mask)?;
        assert_eq!(laser_groups(54, 384, STRIDE)?, 2);
        assert_eq!(laser_groups(384, 384, STRIDE)?, 12);
        assert!(check_inactive_mask(385, &mask).is_err());
        for i in 0..mask.len() {
            mask[i] = 1 << 31;
            assert!(check_inactive_mask(1, &mask).is_err());
            assert!(check_inactive_mask(0, &mask).is_err());
            mask[i] = 0;
        }
        check_inactive_mask(0, &mask)?;
        assert_eq!(record_laser(0, 0, || unreachable!())?, NativeLaserFallback::NoWork);
        Ok(())
    }

    #[test]
    fn laser_fallback_rounds_selected_lights_up() -> Result<()> {
        assert_eq!(laser_groups(1, 32, 8)?, 1);
        assert_eq!(laser_groups(32, 32, 8)?, 1);
        assert_eq!(laser_groups(33, 64, 8)?, 2);
        Ok(())
    }

    #[test]
    fn laser_fallback_requires_capacity_for_all_rounded_lanes() {
        assert!(laser_groups(33, 63, 8).is_err());
        assert!(laser_groups(1, 32, 4).is_err());
        assert!(laser_groups(u32::MAX, u32::MAX, 8).is_err());
    }

    #[test]
    fn native_laser_fallback_zero_does_not_require_mounted_state() -> Result<()> {
        assert_eq!(
            record_native_laser_fallback(0, 0)?,
            NativeLaserFallback::NoWork
        );
        Ok(())
    }

    #[test]
    fn laser_fallback_replays_stock_and_refuses_unowned_null_alias() {
        // No effect and no mode-two owner: stock, without reading job/ctx.
        assert_eq!(
            unsafe { skylinevice_dispatch_tiled_laser_fallback(0, 0, 0) },
            0
        );
        for site in *RANGE_SITES {
            // A guest alias replays the stock access without reading the job.
            assert_eq!(
                unsafe { skylinevice_tiled_laser_alias_range(0, 0, 0, site, 0x1000) },
                0
            );
            // A null alias with no native owner would be a stock null read.
            let job = [0usize; 3];
            let j = job.as_ptr() as usize;
            assert_eq!(
                unsafe { skylinevice_tiled_laser_alias_range(0, j, 0, site, 0) },
                2
            );
        }
        // Only the two AB88 whole-range cuts share this export.
        assert_eq!(
            unsafe {
                skylinevice_tiled_laser_alias_range(
                    0,
                    0,
                    0,
                    sv_core::sym!("SelectRetailTiledResetTilesMask") as u32,
                    0x1000,
                )
            },
            2
        );
    }
}
