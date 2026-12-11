//! Native producer for the tile-mask reset subpass of 062F6D30
//! (deferred_tiled technique 1 variation 2, CS 5-277) at ELF 062F8E55.
//!
//! Static contract (retail ELF, r58):
//! - The reset is not behind a selector of its own. Both arms of the light
//!   count test at 062F8B83 reach it: zero jumps directly to 062F8E55, and
//!   the laser/fallback dispatch (062F8DE5) falls through to it. Skipping it
//!   would drop real work, so this cut is either a native dispatch or a refusal.
//! - 062F8E55..062F8FAB selects pass +0x30 of the [0B3EFA91] technique.
//!   062F8FAB/8FE5/9020 bind job+110/+20/+100 through semantic words
//!   0B3EFAB4/B6/BC (hashes 03445CCD/1B4D1415/79C314C3, compute table 1/C
//!   fields 0/2/4 -> USER[0]+0/+0x10/+0x20, r56-a5). 062F8972..89B8 publishes
//!   those job fields from the row 180 tiled alias cells 0B9AAB00/08/10.
//! - 062F905A..9083 dispatches ceil([[[job+110]+8]+8] / 64), 1, 1. [alias+8]
//!   is the root record. 025D5A11 stores the factory's element count (EDI,
//!   n*0x1A0 from 041FD179) at root+8. That count is the First owner's
//!   `geometry().0`.
//! - The lowered stage checks every texel store against its own view size
//!   (ImageQuerySize, ULessThan), so the stock grid derived from the First
//!   count cannot write past any of the three views.
//! - Native rejoin 062F90D5 follows the dispatch and the legacy command-budget
//!   flush, matching the bounds owner's 062F9DD1 rejoin. RBX, R13 and R12 are
//!   preserved, and the code at 062F90D5 reloads R13/R12/R14/R15 itself.
//!
//! 062F8972 admits a complete native publication without inventing guest
//! pointers. The eight reachable AB00/08/10 range sites lower to scoped
//! dependencies on the owning recorder. Nonempty RT, portal and proxy work
//! and the downstream cluster pass keep their existing guards.

use crate::startup_deferred_tiled::deferred_tiled;
use crate::startup_deferred_tiled_vk::{
    Binding, Resource, StageBindings, TiledPass, TiledPipeline, lower_pass,
};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::effect_readiness;
use crate::startup_reader_chokes::{Lease, Recording, startup_reader_deferred};
use crate::startup_row180_tiled_buffers::{TiledBuffer, acquire, mask_aliases_published};
use crate::vk_device::lock_renderer_pool;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, Comp, DescKind, ResourcePath};

const PE_SHIFT: usize = 0x10000;
const DIRTY_MASK: usize = 0x09AB_6820 + PE_SHIFT;
const CTX_WORK: usize = 0x12124;
/// (job field, row 180 alias cell, reflected USER[0] offset), in the stock
/// bind order 062F8FAB, 062F8FE5, 062F9020.
const ROUTES: [(usize, usize, u32); 3] = [
    (0x110, 0x0B9A_AB00, 0x00),
    (0x020, 0x0B9A_AB08, 0x10),
    (0x100, 0x0B9A_AB10, 0x20),
];

fn range_route(site: u32) -> Option<usize> {
    let is = |sites: &[u32]| sites.contains(&site);
    Some(if is(&[sv_core::sym!("DeferredTiledCpuMaskRangesSite11") as u32, sv_core::sym!("DeferredTiledCpuLaserRangesSite35") as u32, sv_core::sym!("DeferredTiledCpuMaskRangesSite23") as u32]) {
        0 // AB00
    } else if is(&[sv_core::sym!("DeferredTiledCpuMaskRangesSite12") as u32, sv_core::sym!("DeferredTiledCpuMaskRangesSite19") as u32]) {
        1 // AB08
    } else if is(&[sv_core::sym!("DeferredTiledBoundsFirstRangeRejoin") as u32, sv_core::sym!("DeferredTiledCpuMaskRangesSite21") as u32, sv_core::sym!("DeferredTiledCpuMaskRangesSite25") as u32]) {
        2 // AB10
    } else {
        return None;
    })
}

type Prepared = (usize, std::result::Result<Arc<TiledPipeline>, String>);
static PIPELINE: Mutex<Option<Prepared>> = Mutex::new(None);

fn build() -> Result<Arc<TiledPipeline>> {
    let db = effect_readiness("deferred_tiled")?;
    let code = lower_pass(&db, TiledPass::Classification(2))?;
    let cs = &code[0];
    ensure!(
        cs.workgroup == Some([64, 1, 1]),
        "tile mask reset workgroup changed"
    );
    ensure!(
        cs.descriptors.len() == ROUTES.len(),
        "tile mask reset descriptor count changed"
    );
    for (_, _, offset) in ROUTES {
        let mut matches = cs
            .descriptors
            .iter()
            .filter(|d| d.source == ResourcePath::user(0, offset));
        let d = matches
            .next()
            .with_context(|| format!("tile mask reset missing USER[0]+{offset:#x}"))?;
        ensure!(
            matches.next().is_none()
                && d.kind
                    == DescKind::TexelBuffer {
                        storage: true,
                        comp: Comp::Uint,
                    }
                && d.writable
                && matches!(
                    d.detail,
                    BindingDetail::Single | BindingDetail::TexelStoreChannels { .. }
                ),
            "tile mask reset USER[0]+{offset:#x} is not one writable Uint storage texel view"
        );
    }
    // s0:s1 is the console table pointer; there are no scalar inputs. The
    // three stores (CS 5-277 +0x20/+0x28/+0x30) are buffer_store_format_x
    // idxen, offen=0, offset=0, soffset=inline 0, so the reflection marks
    // each typed view `needs_stride` and the lowerer reserves one
    // buffer_stride_<binding> word per view after `user`. The lowered element
    // is the index itself, so the module only reads push dwords 0..1. The
    // words are still part of the reflected block, and the dispatch fills
    // them with the owner's element stride.
    let user = cs
        .push
        .field("user")
        .context("tile mask reset missing user field")?;
    ensure!(
        (user.at, user.dwords) == (0, 2),
        "tile mask reset user push changed: {:?}",
        cs.push
    );
    for d in &cs.descriptors {
        let stride = cs
            .push
            .field(&format!("buffer_stride_{}", d.binding))
            .with_context(|| format!("tile mask reset binding {} has no stride word", d.binding))?;
        ensure!(
            stride.dwords == 1 && stride.at >= 2 && stride.at < cs.push.dwords,
            "tile mask reset stride word for binding {} changed: {:?}",
            d.binding,
            cs.push
        );
    }
    // Fields are allocated sequentially and named uniquely, so one user pair
    // plus one word per view and nothing else is the whole block.
    ensure!(
        cs.push.dwords as usize == 2 + ROUTES.len() && cs.push.fields.len() == 1 + ROUTES.len(),
        "tile mask reset push reflection changed: {:?}",
        cs.push
    );
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for deferred tile mask reset")?;
    TiledPipeline::build(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        &code,
        None,
    )
}

/// Invoked by the deferred_tiled recipe warmup bridge outside its bank lock.
/// A failure is kept and reported by the first native dispatch.
pub(crate) fn prepare(image: usize) {
    let built = build().map_err(|error| format!("{error:#}"));
    if let Err(error) = &built {
        eprintln!("SkylineVice deferred tile mask reset pipeline unavailable: {error}");
    }
    *PIPELINE.lock().unwrap_or_else(|e| e.into_inner()) = Some((image, built));
}

fn pipeline(image: usize) -> Result<Arc<TiledPipeline>> {
    let slot = PIPELINE
        .lock()
        .ok()
        .context("tile mask reset pipeline poisoned")?;
    match slot.as_ref() {
        Some((owner, built)) => {
            ensure!(*owner == image, "foreign tile mask reset pipeline");
            match built {
                Ok(pipeline) => Ok(pipeline.clone()),
                Err(error) => bail!("tile mask reset pipeline unavailable: {error}"),
            }
        }
        None => bail!("tile mask reset pipeline not prebuilt"),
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

/// The three native alias owners, or `None` when every job field holds a
/// guest view. A mix of guest and native is a refusal.
unsafe fn native_aliases(image: usize, job: usize) -> Result<Option<[Arc<TiledBuffer>; 3]>> {
    let guest = ROUTES.map(|(field, _, _)| unsafe { read::<usize>(job, field) } != 0);
    if guest.iter().all(|&g| g) {
        return Ok(None);
    }
    ensure!(
        !guest.iter().any(|&g| g),
        "mixed guest and native tile mask aliases {guest:?}"
    );
    let mut owners = Vec::with_capacity(ROUTES.len());
    for (field, cell, _) in ROUTES {
        owners.push(acquire(image, cell)?.with_context(|| {
            format!("null tile mask alias job+{field:#x} without a native owner for {cell:#x}")
        })?);
    }
    Ok(Some(
        owners
            .try_into()
            .map_err(|_| anyhow::anyhow!("tile mask owner count"))?,
    ))
}

enum Dependency {
    BeforeReset,
    AfterReset,
    Range,
}

fn barrier<const N: usize>(rec: &Recording<'_>, owners: [&TiledBuffer; N], op: Dependency) {
    let stages = vk::PipelineStageFlags2::VERTEX_SHADER
        | vk::PipelineStageFlags2::FRAGMENT_SHADER
        | vk::PipelineStageFlags2::COMPUTE_SHADER;
    let access = vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let (src_stages, src_access, dst_stages, dst_access) = match op {
        Dependency::BeforeReset => (stages, access, compute, write),
        Dependency::AfterReset => (compute, write, stages, access),
        // 0x85/mode 1 and 0x83/mode 0 both journal alias accesses; neither
        // writes texels. Cover admitted storage shader readers and writers
        // conservatively, without a guest range, host wait, or fake write.
        Dependency::Range => (stages, access, stages, access),
    };
    let dependencies = owners.map(|owner| {
        vk::BufferMemoryBarrier2::default()
            .buffer(owner.buffer())
            .offset(0)
            .size(owner.byte_range())
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(src_stages)
            .src_access_mask(src_access)
            .dst_stage_mask(dst_stages)
            .dst_access_mask(dst_access)
    });
    // SAFETY: the recorder supplies the active same-queue command buffer
    // outside rendering and the backing is retained for its generation.
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&dependencies),
        )
    };
}

/// # Safety
/// Only ELF 062F8972, before publishing AB00/08/10. The thunk replays the
/// original load on both 0 and 1; each native guest cell must still be null.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_tiled_mask_aliases(image: usize) -> u32 {
    effect_bridge_result("deferred_tiled tile mask alias publication", || {
        if !unsafe { mask_aliases_published(image) }? {
            return Ok(0);
        }
        ensure!(
            deferred_tiled(image)?.is_some(),
            "stock deferred_tiled cannot consume native tile mask aliases"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// The byte-checked range shim lends the live image, RBX job, and actual
/// range-helper context (R13 or R15). 0 replays, 1 takes the native rejoin,
/// 2 traps before an unsafe guest dereference.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_tiled_mask_range(
    image: usize,
    job: usize,
    ctx: usize,
    site: u32,
) -> u32 {
    effect_bridge_result("deferred_tiled tile mask alias range", || {
        let route = range_route(site).with_context(|| format!("unknown mask range {site:#x}"))?;
        ensure!(job != 0, "tile mask range without job at {site:#x}");
        let (field, cell, _) = ROUTES[route];
        if unsafe { read::<usize>(job, field) } != 0 {
            // The producer fence has already excluded mixed ownership.
            return Ok(0);
        }
        ensure!(
            ctx != 0 && unsafe { read::<usize>(job, 8) } == ctx,
            "unexpected tile mask range context at {site:#x}"
        );
        ensure!(
            deferred_tiled(image)?.is_some(),
            "stock tile mask range at {site:#x} has a null alias"
        );
        let owner = acquire(image, cell)?.with_context(|| {
            format!(
                "null tile mask alias job+{field:#x} without live owner for {cell:#x} at {site:#x}"
            )
        })?;
        let lease: Lease = owner.clone();
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut |rec| {
                (rec.retain)(lease.clone())?;
                barrier(rec, [owner.as_ref()], Dependency::Range);
                Ok(())
            })?,
            "tile mask range at {site:#x} has no owning recorder"
        );
        // The admitted stock access marks work before calling 0023F890;
        // publish it only after the actual native dependency is recorded.
        unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Only ELF 062F8E55 (stock `mov rax,[0B3EFA88]`), job=RBX, ctx=R13. Native
/// success rejoins 062F90D5 after the legacy pass select, binds, dispatch and
/// budget flush. Replaces the deferred_tiled consumer guard at 062F8E55.
/// 0 = stock (stock effect), 1 = native, anything else traps at the cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_tiled_tile_masks(
    image: usize,
    job: usize,
    ctx: usize,
) -> u32 {
    effect_bridge_result("deferred_tiled CS_ResetTilesMask", || {
        if deferred_tiled(image)?.is_none() {
            // The 062F8972 fence only admits all-native aliases with a
            // mounted native effect. Stock retains its own pass and binds.
            return Ok(0);
        }
        ensure!(
            job != 0 && ctx != 0 && unsafe { read::<usize>(job, 8) } == ctx,
            "unexpected tile mask reset cut ABI"
        );
        let Some(owners) = (unsafe { native_aliases(image, job)? }) else {
            bail!(
                "selected deferred tiled runtime binding at ELF 0x62f8e55 requires native lowering: \
                 compute 1/2 CS_ResetTilesMask over guest aliases"
            );
        };
        // Same admission as the native screen bounds dispatch.
        let incoming = unsafe { read::<u64>(ctx, 0x20) };
        let prior = unsafe { read::<u64>(ctx, 0x123B8) };
        let mask = unsafe { read::<u64>(image, DIRTY_MASK + 8) };
        ensure!(
            (incoming & mask | prior) & 0x300_0000_0000 == 0
                || unsafe { read::<usize>(ctx, 0x121A0) } == 0,
            "tile mask reset needs stock compute callback"
        );
        ensure!(
            unsafe { read::<u32>(ctx, 0x1E6A0) } & 1 != 0,
            "tile mask reset compute emission is disabled; legacy barrier-only path not admitted"
        );
        let (_groups, mut work) = reset_work(image, owners)?;
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut work)?,
            "tile mask reset has no owning recorder"
        );
        unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
        Ok(1)
    })
    .unwrap_or(2)
}


/// The reset dispatch over the three native alias owners, shared by the stock
/// cut above and the native MV-08 pass (`post/native_lighting`). Returns the
/// group count and the recording work (barrier, dispatch, barrier).
fn reset_work(
    image: usize,
    owners: [Arc<TiledBuffer>; 3],
) -> Result<(u32, impl FnMut(&mut Recording<'_>) -> Result<()>)> {
    let (count, stride) = owners[0].geometry();
    ensure!(
        stride == 4 && count != 0,
        "tile mask reset root is not a nonempty R32_UINT span"
    );
    let groups = count.div_ceil(64);
    let pipeline = pipeline(image)?;
    let bindings: Vec<Binding> = ROUTES
        .iter()
        .zip(&owners)
        .map(|(&(_, _, offset), owner)| {
            let source = ResourcePath::user(0, offset);
            let binding = pipeline
                .descriptors(0)
                .iter()
                .find(|d| d.source == source)
                .map(|d| d.binding)
                .context("tile mask reset binding vanished")?;
            let lease: Lease = owner.clone();
            Ok(Binding {
                source,
                binding,
                resource: Resource::Texel {
                    view: owner.texel(),
                    format: vk::Format::R32_UINT,
                    comp: Comp::Uint,
                    components: 1,
                    storage: true,
                },
                lease,
            })
        })
        .collect::<Result<_>>()?;
    // s0:s1 stay zero (console pointer pair). Each buffer_stride_<binding>
    // word gets the R32_UINT owner stride checked above, matching the
    // native view's element size.
    let layout = pipeline.push_layout(0);
    let mut push = vec![0u32; layout.dwords as usize];
    for d in pipeline.descriptors(0) {
        let field = layout
            .field(&format!("buffer_stride_{}", d.binding))
            .context("tile mask reset stride word vanished")?;
        push[field.at as usize] = u32::try_from(stride).context("tile mask reset stride")?;
    }
    Ok((groups, move |rec: &mut Recording<'_>| {
        let buffers = owners.each_ref().map(Arc::as_ref);
        let stage = StageBindings {
            bindings: &bindings,
            push: &push,
        };
        // A pre-dispatch failure may leave only the dependency command. Its
        // buffers must still outlive submission/retirement of that recording.
        for binding in &bindings {
            (rec.retain)(binding.lease.clone())?;
        }
        barrier(rec, buffers, Dependency::BeforeReset);
        // SAFETY: ordered frame compute encoder; exact owner views,
        // stock grid and prior dependency established above.
        unsafe {
            pipeline.dispatch(rec, &stage, [groups, 1, 1])?;
        }
        barrier(rec, buffers, Dependency::AfterReset);
        Ok(())
    }))
}

/// Result of the native-job entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeMaskReset {
    Recorded { groups: u32 },
    /// The `deferred_tiled` effect is not mounted natively.
    EffectNotMounted,
    /// An alias cell (AB00/08/10) has no native owner yet.
    AliasNotOwned(usize),
    /// No active native recording for this image.
    NoRecording,
}

/// Native-job entry (wave 2-B3, MV-08 `DeferredTiled_FrameLighting`): the
/// same variation-2 reset without the stock job/ctx. The stock reset is
/// reached on both light-count arms (062F8B83), and its grid comes from the
/// First alias root (`geometry().0`), so it needs no CPU worklist. Records on
/// the frame owner's active ordered recording (`try_with_recording`).
pub(crate) fn record_native_mask_reset(image: usize) -> Result<NativeMaskReset> {
    if deferred_tiled(image)?.is_none() {
        return Ok(NativeMaskReset::EffectNotMounted);
    }
    let mut owners = Vec::with_capacity(ROUTES.len());
    for (_, cell, _) in ROUTES {
        match acquire(image, cell)? {
            Some(owner) => owners.push(owner),
            None => return Ok(NativeMaskReset::AliasNotOwned(cell)),
        }
    }
    let owners: [Arc<TiledBuffer>; 3] = owners
        .try_into()
        .map_err(|_| anyhow::anyhow!("tile mask owner count"))?;
    let (groups, mut work) = reset_work(image, owners)?;
    Ok(
        if crate::startup_reader_chokes::try_with_recording(image, &mut work)? {
            NativeMaskReset::Recorded { groups }
        } else {
            NativeMaskReset::NoRecording
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_ranges_replay_only_the_routed_guest_field() {
        let sites = [
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite11") as u32, 0x110),
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite12") as u32, 0x020),
            (sv_core::sym!("DeferredTiledBoundsFirstRangeRejoin") as u32, 0x100),
            (sv_core::sym!("DeferredTiledCpuLaserRangesSite35") as u32, 0x110),
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite19") as u32, 0x020),
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite21") as u32, 0x100),
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite23") as u32, 0x110),
            (sv_core::sym!("DeferredTiledCpuMaskRangesSite25") as u32, 0x100),
        ];
        for (site, field) in sites {
            let mut job = [0usize; 0x118 / 8];
            job[field / 8] = 0x1234;
            // SAFETY: local job is readable; the stock arm never reads ctx.
            let out = unsafe { skylinevice_tiled_mask_range(0, job.as_ptr() as usize, 0, site) };
            assert_eq!(out, 0, "{site:#x} did not select job+{field:#x}");
            job[field / 8] = 0;
            // SAFETY: local job; invalid ctx takes the refusal arm.
            let out = unsafe { skylinevice_tiled_mask_range(0, job.as_ptr() as usize, 0, site) };
            assert_eq!(out, 2, "{site:#x} replayed an unowned null");
        }
        // SAFETY: unknown sites must refuse before reading the job.
        assert_eq!(
            unsafe { skylinevice_tiled_mask_range(0, 0, 0, sv_core::sym!("SelectRetailTiledDerivedLightClusters") as u32) },
            2
        );
    }

    #[test]
    fn stock_effect_replays_and_guest_aliases_never_skip() {
        // No effect is mounted: the bridge replays stock without reading
        // the job or ctx.
        assert_eq!(unsafe { skylinevice_dispatch_tiled_tile_masks(0, 0, 0) }, 0);
        // Guest views in all three fields are a stock-owned (None) set.
        let mut job = [0usize; 0x118 / 8];
        for (field, _, _) in ROUTES {
            job[field / 8] = 0x1000;
        }
        let j = job.as_ptr() as usize;
        assert!(unsafe { native_aliases(0, j) }.unwrap().is_none());
        // A partial native set would be dereferenced by stock.
        job[0x20 / 8] = 0;
        let j = job.as_ptr() as usize;
        assert!(unsafe { native_aliases(0, j) }.is_err());
    }
}
