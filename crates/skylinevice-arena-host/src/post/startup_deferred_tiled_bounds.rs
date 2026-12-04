//! Exact native producer for the screen-bounds reset subpass of 062F6D30.
//! Its installer is opt-in until the earlier selected alias barriers and later
//! VTableOffsets/proxy users share this owner. An unavailable recorder or
//! owner is a refusal, not an empty dispatch or stock replay.

use crate::startup_deferred_tiled::deferred_tiled;
use crate::startup_deferred_tiled_vk::{
    Binding, Resource, StageBindings, TiledPass, TiledPipeline, lower_pass,
};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::effect_readiness;
use crate::startup_reader_chokes::{Lease, Recording, startup_reader_deferred};
use crate::startup_row180_mode2_buffers::acquire;
use crate::vk_device::lock_renderer_pool;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, ResourcePath};

const PE_SHIFT: usize = 0x10000;
const OWNER_SELECTION: usize = 0x0B9A_AE58 + PE_SHIFT;
const VIEW_CELL: usize = 0x0B9A_AD30;
const DIRTY_MASK: usize = 0x09AB_6820 + PE_SHIFT;
static PIPELINE: Mutex<Option<(usize, Arc<TiledPipeline>)>> = Mutex::new(None);

/// Invoked by the existing warmup bridge after releasing its CPU bank lock.
/// No per-frame compile, independent submission, or guessed initial buffer.
pub(crate) fn prepare(image: usize) -> Result<()> {
    let db = effect_readiness("deferred_tiled")?;
    let code = lower_pass(&db, TiledPass::Classification(3))?;
    let cs = &code[0];
    ensure!(
        cs.workgroup == Some([64, 1, 1]),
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
    let p = TiledPipeline::build(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        &code,
        None,
    )?;
    let mut slot = PIPELINE
        .lock()
        .ok()
        .context("screen bounds pipeline poisoned")?;
    *slot = Some((image, p));
    Ok(())
}

pub(crate) fn retire_device() -> bool {
    PIPELINE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some()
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

/// # Safety
/// Only ELF 062F9B83, after 062F9B7E's pending CPU work; job=RBX, ctx=R13,
/// count=R14D (job +0x28). Success rejoins at 062F9DD1, after the legacy
/// subpass and its buffer-range barrier. Never skip the job on a refusal.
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
            ensure!(
                acquire(image, VIEW_CELL)?.is_none(),
                "stock tiled effect with native bounds alias"
            );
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
        ensure!(
            unsafe { read::<u32>(image, OWNER_SELECTION) } == 0,
            "unowned screen bounds view selector"
        );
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
        let owner = acquire(image, VIEW_CELL)?.context("screen bounds native alias missing")?;
        let (capacity, stride) = owner.geometry();
        let groups = count.div_ceil(64);
        ensure!(
            stride == 8 && groups <= capacity / 64,
            "screen bounds reset exceeds native 8-byte record span"
        );
        let pipeline = {
            let slot = PIPELINE
                .lock()
                .ok()
                .context("screen bounds pipeline poisoned")?;
            let (owner_image, pipeline) = slot
                .as_ref()
                .context("screen bounds pipeline not prebuilt")?;
            ensure!(*owner_image == image, "foreign screen bounds pipeline");
            pipeline.clone()
        };
        let info = owner.binding();
        let lease: Lease = owner;
        let bindings = [Binding {
            source: ResourcePath::user(0, 0),
            binding: 0,
            resource: Resource::Buffer(info),
            lease,
        }];
        let stage = StageBindings {
            bindings: &bindings,
            push: &[0, 0, stride],
        };
        ensure!(
            startup_reader_deferred::record(image, ctx, &mut |rec| {
                barrier(rec, info, true);
                // SAFETY: this is the ordered frame's compute encoder, with the
                // exact owner range and prior dependency established above.
                unsafe {
                    pipeline.dispatch(rec, &stage, [groups, 1, 1])?;
                }
                barrier(rec, info, false);
                Ok(())
            })?,
            "screen bounds has no owning recorder"
        );
        Ok(1)
    })
    .unwrap_or(2)
}
