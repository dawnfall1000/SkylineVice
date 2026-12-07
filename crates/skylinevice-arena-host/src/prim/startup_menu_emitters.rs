//! Native emitter admission at engine entries, before AGC state serialization.
//! No packet cursors, PM4 register values, or queue submits are consumed here.

#[cfg(test)]
#[path = "startup_menu_emitters_test.rs"]
mod tests;

use crate::startup_reader_chokes::{Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{cell::RefCell, sync::Arc};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;
const DRAW_RECTANGLE: u32 = 0x0007_4a50;
const DRAW_DIRECT_AUTO: u32 = 0x0001_f280;
const DRAW_INSTANCED_INDEX: u32 = 0x0030_0190;
const DISPATCH: u32 = 0x0092_0b80;
const COMPUTE_ENABLE: usize = 0x1e6a0;
const COMPUTE_CALLBACK: usize = 0x121a0;
const INCOMING_DIRTY: usize = 0x20;
const COMPUTE_DIRTY: usize = 0x123b8;
const CALLBACK_BITS: u64 = 0x300_0000_0000;
const DIRTY_MASK_VA: usize = 0x09ab_6820;
const PE_BIAS: usize = 0x10000;

/// Filled by a producer that selected a prebuilt pipeline and published its
/// exact native bindings. Immutable sets (and their buffers/images) and the
/// pipeline/layout must all be held alive by `lease` until GPU retirement.
/// The producer owns barriers, descriptor compatibility, render-scope exit,
/// and any push constants other than the verified eight-byte compute payload.
#[allow(dead_code)] // called by the producer when its bind and pipeline owners are integrated
pub(crate) struct PreparedCompute {
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) descriptor_sets: Vec<vk::DescriptorSet>,
    pub(crate) max_groups: [u32; 3],
    pub(crate) push_constants: Option<[u8; 8]>,
    pub(crate) generation: u64,
    pub(crate) lease: Lease,
}

struct ScopedCompute {
    image: usize,
    ctx: usize,
    pass: Arc<PreparedCompute>,
}

thread_local! {
    static COMPUTE: RefCell<Option<ScopedCompute>> = const { RefCell::new(None) };
}

/// Scope one synchronous engine pass; it may call the shared dispatch entry
/// multiple times with different grids. This is not a cache indexed by a
/// recyclable guest address. It must not outlive the recording/pass scope.
///
/// # Safety
/// `body` must run on the active Vulkan recorder's thread, outside rendering,
/// with the same bound compute pass for its entire duration. Before invoking
/// the engine entry, the caller must establish the compute pass's dependencies
/// on that recorder and ensure no pending stock compute callback is needed.
#[allow(dead_code)]
pub(crate) unsafe fn with_compute_pass<T>(
    image: usize,
    ctx: usize,
    pass: Arc<PreparedCompute>,
    body: impl FnOnce() -> T,
) -> Result<T> {
    ensure!(image != 0 && ctx != 0, "null compute pass identity");
    COMPUTE.with(|slot| {
        let mut slot = slot.try_borrow_mut()?;
        ensure!(slot.is_none(), "nested compute pass");
        *slot = Some(ScopedCompute { image, ctx, pass });
        Ok::<(), anyhow::Error>(())
    })?;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            // Drop the lease after ending the TLS borrow (its destructor can re-enter).
            let old = COMPUTE.with(|slot| slot.borrow_mut().take());
            drop(old);
        }
    }
    let _reset = Reset;
    Ok(body())
}

pub(crate) fn record_compute(rec: &mut Recording<'_>, pass: &PreparedCompute, groups: [u32; 3]) -> Result<()> {
    ensure!(
        pass.generation != 0 && pass.generation == rec.frame,
        "stale prepared compute generation"
    );
    let dispatch = DirectCompute {
        pipeline: pass.pipeline,
        layout: pass.layout,
        sets: &pass.descriptor_sets,
        push: pass.push_constants.as_ref().map_or(&[], |p| p.as_slice()),
        limits: pass.max_groups,
    };
    dispatch.validate(rec.command, groups)?;
    (rec.retain)(pass.lease.clone()).context("retain prepared compute pass")?;
    // SAFETY: the prepared producer and the active recorder provide the bind,
    // synchronization and lifetime contract documented on DirectCompute.
    unsafe { dispatch.encode(rec.device, rec.command, groups) };
    Ok(())
}

/// Shared final encoding for already admitted direct compute producers. The
/// borrowed bindings avoid allocating a descriptor-set vector on hot paths.
/// The producer owns dependencies, generation validation and fence retention.
pub(crate) struct DirectCompute<'a> {
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) sets: &'a [vk::DescriptorSet],
    pub(crate) push: &'a [u8],
    pub(crate) limits: [u32; 3],
}

impl DirectCompute<'_> {
    pub(crate) fn validate(&self, command: vk::CommandBuffer, groups: [u32; 3]) -> Result<()> {
        ensure!(command != vk::CommandBuffer::null(), "missing compute command buffer");
        ensure!(self.pipeline != vk::Pipeline::null() && self.layout != vk::PipelineLayout::null(),
            "compute pass has no prebuilt pipeline/layout");
        ensure!(self.sets.iter().all(|s| *s != vk::DescriptorSet::null()), "null compute descriptor set");
        ensure!(self.push.len() % 4 == 0, "unaligned compute push constants");
        ensure!(groups.into_iter().zip(self.limits).all(|(g, max)| max != 0 && g <= max),
            "compute group count exceeds device limits: {groups:?}");
        Ok(())
    }

    /// # Safety
    /// Validate first. Command buffer is actively recording outside rendering;
    /// the device, compatible bindings, declared push range and dependencies
    /// all belong to this recording and are retained through its completion.
    pub(crate) unsafe fn encode(&self, device: &ash::Device, command: vk::CommandBuffer, groups: [u32; 3]) {
        unsafe {
            device.cmd_bind_pipeline(command, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            if !self.sets.is_empty() {
                device.cmd_bind_descriptor_sets(command, vk::PipelineBindPoint::COMPUTE,
                    self.layout, 0, self.sets, &[]);
            }
            if !self.push.is_empty() {
                device.cmd_push_constants(command, self.layout, vk::ShaderStageFlags::COMPUTE, 0, self.push);
            }
            device.cmd_dispatch(command, groups[0], groups[1], groups[2]);
        }
    }
}

unsafe fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Engine branches of `00920B80` a native compute recording must honour: refuses while a stock
/// compute-state callback is pending; `Ok(false)` when the dispatch-enable bit is clear (the stock
/// no-packet return at `00920C63`), `Ok(true)` when a recording is due.
///
/// # Safety
/// `ctx` is the live renderer context of the calling thread.
pub(crate) unsafe fn compute_pending_state_ok(image: usize, ctx: usize) -> Result<bool> {
    let mask = unsafe { read::<u64>(image + PE_BIAS + DIRTY_MASK_VA + 8) };
    let dirty = (unsafe { read::<u64>(ctx + INCOMING_DIRTY) } & mask)
        | unsafe { read::<u64>(ctx + COMPUTE_DIRTY) };
    ensure!(
        dirty & CALLBACK_BITS == 0 || unsafe { read::<usize>(ctx + COMPUTE_CALLBACK) } == 0,
        "pending stock compute-state callback"
    );
    Ok(unsafe { read::<u32>(ctx + COMPUTE_ENABLE) } & 1 != 0)
}

unsafe fn dispatch(image: usize, ctx: usize, groups: [u32; 3]) -> Result<u32> {
    let pass = COMPUTE.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|s| s.image == image && s.ctx == ctx)
            .map(|s| s.pass.clone())
    });
    let Some(pass) = pass else {
        // No scoped producer: a projected-decal compute stage (stage shell at ctx+0x10) is served by
        // its own owner; every other dispatch replays stock.
        return unsafe { crate::startup_projected_decal_dispatch::dispatch(image, ctx, groups) };
    };
    if !unsafe { compute_pending_state_ok(image, ctx)? } {
        // 00920C63 takes the no-packet return. Do not start a recording.
        return Ok(NATIVE);
    }
    // Keep stock dirty state pending: no stock register cache was updated.
    ensure!(
        crate::startup_output::deferred_recorder(image, ctx, &mut |rec| record_compute(rec, &pass, groups))?,
        "prepared compute has no active recording for this context"
    );
    Ok(NATIVE)
}

/// Shared SysV marshalling: (image, ELF entry, ctx, RSI, RDX, RCX, R8).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_menu_emit(
    image: usize,
    entry: u32,
    ctx: usize,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
) -> u32 {
    match std::panic::catch_unwind(|| match entry {
        DRAW_RECTANGLE => unsafe {
            crate::startup_reader_draws::rectangle_entry(image, ctx, a, b, c)
        },
        DRAW_DIRECT_AUTO => unsafe { crate::startup_reader_draws::direct_auto_entry(image, ctx, a) },
        DRAW_INSTANCED_INDEX => unsafe {
            crate::startup_reader_draws::instanced_index_entry(image, ctx, a, b, c, d)
        },
        DISPATCH => unsafe { dispatch(image, ctx, [a, b, c]) },
        _ => anyhow::bail!("unknown emitter entry {entry:#x}"),
    }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice menu emitter {entry:#010x}: {err:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice menu emitter {entry:#010x} panicked");
            STOP
        }
    }
}
