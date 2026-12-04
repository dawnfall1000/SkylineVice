//! Native lowering for weathering's bin/indirect-argument generator (FXDB 908,
//! Weathering variation 4, ELF 0633CA6A). Not armed: the classifier, reset and
//! tiled draw must share one admitted resource set before the title can use it.

#![allow(dead_code)]

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_menu_emitters::{PreparedCompute, record_compute};
use crate::startup_row180_ph_g3::{G3View, weathering_indirect_root};
use crate::startup_reader_chokes::Recording;
use crate::startup_reader_draws::{BufferSlice, NativeDraw, record_indirect_draw};
use anyhow::{Context, Result, ensure};
use ash::vk;
use skylinevice_color_picker::fnv1a64;
use std::sync::Mutex;

pub(crate) const BINS: u32 = 64;
const COMMAND_BYTES: u32 = std::mem::size_of::<vk::DrawIndirectCommand>() as u32;
const _: () = assert!(COMMAND_BYTES == 16);
pub(crate) const ARGS_BYTES: u64 = COMMAND_BYTES as u64 * BINS as u64;
pub(crate) const LOCAL: [u32; 3] = [8, 8, 1];

/// The argument-buffer half of FXDB 908/Weathering #5 (`CS_ResetTiles`).
/// This does not reset tile flags or the list, or publish the stock completion
/// label. It intentionally cannot serve the reset hook on its own.
pub(crate) struct ArgsReset {
    records: [u8; ARGS_BYTES as usize],
}

impl ArgsReset {
    /// `vertex_count` is the engine count at the reset producer, not a byte
    /// count or float. The stock ELF 0315DCEF path loads 3 via VMOVSS into
    /// the first dword (upper three cleared), then uploads all four words at
    /// 0315DEAB. The selected shader broadcasts that first word from s4.
    pub(crate) fn prepare(
        readiness: &EffectReadiness,
        vertex_count: u32,
        groups: [u32; 3],
    ) -> Result<Self> {
        let effect = readiness.effect("weathering").context("missing weathering effect")?;
        let tech = readiness.technique(effect, "Weathering").context("missing weathering technique")?;
        let pass = effect.pass(tech.ordinal, 5).context("missing weathering reset")?;
        let id = StageId { family: 5, ordinal: 3148 };
        ensure!(matches!(pass.stages, PassStages::Compute(selected) if selected == id),
            "weathering reset stage link changed");
        let stage = readiness.stage(id).context("missing weathering reset stage")?;
        let program = stage.program.as_ref().context("missing weathering reset payload")?;
        ensure!(stage.key == 0xc5de_27e3_8a8a_fc27
            && program.reflection.compute.as_ref().map(|m| m.workgroup) == Some([8, 8, 1])
            && fnv1a64(&readiness.catalog().bytes()[program.code.clone()]) == 0xaac1_8630_5eb9_c60d,
            "weathering reset payload changed");
        ensure!(groups[0] != 0 && groups[1] != 0 && groups[2] == BINS,
            "weathering reset does not cover exactly one command per bin");

        let mut records = [0; ARGS_BYTES as usize];
        // 5-3148 +0x14/+0x18/+0x44: the global (0,0) lane writes
        // {s4, 0, 0, 0} at z*16. This closes only the command-buffer write.
        for record in records.chunks_exact_mut(COMMAND_BYTES as usize) {
            record[..4].copy_from_slice(&vertex_count.to_le_bytes());
        }
        Ok(Self { records })
    }

    /// The engine vertex count every command was prepared with (`03` at `0315DCEF`).
    pub(crate) fn vertex_count(&self) -> u32 {
        u32::from_le_bytes([self.records[0], self.records[1], self.records[2], self.records[3]])
    }

    /// # Safety
    /// Record outside rendering on the owning queue/device. The caller must
    /// order cross-queue accesses, if any, and schedule the other reset outputs
    /// and the stock reset-to-classifier dependency independently. The input
    /// view is the reset's live C09 UAV alias, not a reacquired replacement.
    pub(crate) unsafe fn record(
        &self,
        rec: &mut Recording<'_>,
        image: usize,
        written_alias: &G3View,
    ) -> Result<()> {
        let root = unsafe { weathering_indirect_root(image, written_alias) }?;
        let dst = root.descriptor();
        (rec.retain)(root.buffer)?;

        let barrier = |src: (vk::PipelineStageFlags2, vk::AccessFlags2),
                       dst_scope: (vk::PipelineStageFlags2, vk::AccessFlags2)| {
            let barriers = [vk::BufferMemoryBarrier2::default()
                .buffer(dst.buffer)
                .offset(dst.offset)
                .size(dst.range)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .src_stage_mask(src.0)
                .src_access_mask(src.1)
                .dst_stage_mask(dst_scope.0)
                .dst_access_mask(dst_scope.1)];
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
                );
            }
        };
        let transfer = (vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE);
        let compute_and_draw = (
            vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::DRAW_INDIRECT,
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE
                | vk::AccessFlags2::INDIRECT_COMMAND_READ,
        );
        // Include earlier resets as well as the previous generator and draws.
        barrier((compute_and_draw.0 | transfer.0, compute_and_draw.1 | transfer.1), transfer);
        // C09 was allocated with TRANSFER_DST, at offset 0 with a 0x400-byte
        // range. Vulkan copies the source into the command buffer at record time.
        unsafe { rec.device.cmd_update_buffer(rec.command, dst.buffer, dst.offset, &self.records) };
        barrier(transfer, compute_and_draw);
        Ok(())
    }
}

/// The exact command recording that issued the C09 writer, not a proof of GPU
/// completion. A copied `G3View` or a published CPU record cannot stand in for it.
#[derive(Clone)]
pub(crate) struct RecordedArgs {
    args: BufferSlice,
    image: usize,
    frame: u64,
    command: vk::CommandBuffer,
}

/// # Safety
/// `prepared` uses [`lower`] and binds the live unsigned tile flags, the exact
/// C09 `written_alias` and the tile list in this recording. The owner must
/// order resets (including the previous frame's indirect/vertex reads) and
/// classifier writes before this dispatch. It must retain the descriptor set,
/// pipeline, flags and sufficient list range (at least `grid.list_bytes`) in
/// `prepared.lease`; the C09 alias is retained here.
pub(crate) unsafe fn record_generator(
    rec: &mut Recording<'_>,
    image: usize,
    grid: &TileArgsGrid,
    prepared: &PreparedCompute,
    written_alias: &G3View,
) -> Result<RecordedArgs> {
    ensure!(prepared.descriptor_sets.len() == 1 && prepared.push_constants == Some(grid.push),
        "weathering generator needs exact descriptors and pixel dimensions");
    let root = unsafe { weathering_indirect_root(image, written_alias) }?;
    let info = root.descriptor();
    ensure!(info.range == ARGS_BYTES, "weathering args range changed");
    let args = BufferSlice { buffer: info.buffer, offset: info.offset, range: info.range, lease: root.buffer };
    (rec.retain)(args.lease.clone())?;
    record_compute(rec, prepared, grid.groups)?;
    Ok(RecordedArgs { args, image, frame: rec.frame, command: rec.command })
}

// r53-g1: the generator record the engine-ordered tiled consumer draws read.
//
// Stock calls `0633D990` 64 times (`0633CCBC..0633D7DD`, one per bin, bank half in
// `ESI`), each between its own stock state setup. The native draw therefore happens at
// the shared primitive (`0006B7D0`, `startup_reader_draws::tiled_indirect`), not as a
// 64-draw batch recorded next to the generator. The generator owner publishes its
// `RecordedArgs` here, in the same recording that holds the dispatch; the primitive
// takes the record only through [`with_generator`], which checks the image.
static PUBLISHED: Mutex<Option<(usize, RecordedArgs)>> = Mutex::new(None);

/// Publish the generator record of `image`'s current frame, replacing any older
/// one (a new generator dispatch invalidates the previous frame's C09 contents).
pub(crate) fn publish_generator(recorded: RecordedArgs) -> Result<()> {
    let mut slot = PUBLISHED.lock().ok().context("weathering generator registry poisoned")?;
    *slot = Some((recorded.image, recorded));
    Ok(())
}

/// Drop the published record (frame end, teardown or any reset of C09).
pub(crate) fn retire_generator() -> bool {
    PUBLISHED.lock().map(|mut slot| slot.take().is_some()).unwrap_or(false)
}

/// Run `consume` on the published record for `image`. `Ok(None)` when none is
/// published for that image (the caller decides between a typed stop and stock).
pub(crate) fn with_generator<R>(
    image: usize,
    consume: impl FnOnce(&RecordedArgs) -> Result<R>,
) -> Result<Option<R>> {
    // Clone out so the lock is not held while recording (a future generator owner
    // may publish from inside a draw callback).
    let recorded = {
        let slot = PUBLISHED.lock().ok().context("weathering generator registry poisoned")?;
        match slot.as_ref() {
            Some((owner, recorded)) if *owner == image => recorded.clone(),
            _ => return Ok(None),
        }
    };
    consume(&recorded).map(Some)
}

impl RecordedArgs {
    /// # Safety
    /// `draw` is the prepared non-indexed draw for `bin` and the engine's active
    /// recipe from the 0197A7F0 bind. The caller owns the stock draw-enable gate,
    /// context bookkeeping and the tile-list compute-to-vertex dependency.
    /// C09 must not have been reset or overwritten since `record_generator`.
    pub(crate) unsafe fn record_draw(
        &self,
        rec: &mut Recording<'_>,
        ctx: usize,
        draw: &NativeDraw,
        bin: u32,
    ) -> Result<vk::Extent2D> {
        ensure!(bin < BINS && rec.frame == self.frame && rec.command == self.command,
            "weathering indirect draw is not in its producer recording");
        unsafe { record_indirect_draw(rec, self.image, ctx, draw, &self.args, COMMAND_BYTES * bin) }
    }
}

/// Binding 0: sampled unsigned 2D tile flags, LOD 0 (no sampler).
/// Binding 1: the reset C09 non-indexed args (64 * 16 bytes, instance counts zero).
/// Binding 2: one uint tile center per slot, bin-major, with a full grid per bin.
/// Push constants: `[width, height]` in pixels, from the pass, not the output surface.
/// Preserve the producer's reset->generate dependencies and both the indirect
/// and vertex-consumer dependencies; this module does not own those barriers.
#[derive(Clone, Copy)]
pub(crate) struct TileArgsGrid {
    pub(crate) groups: [u32; 3],
    pub(crate) list_bytes: u64,
    pub(crate) push: [u8; 8],
}

pub(crate) fn grid(width: u32, height: u32, tile_extent: [u32; 2]) -> Result<TileArgsGrid> {
    // Two 16-bit pixel coordinates per output word (5-3147 +0x15c).
    ensure!((1..=65528).contains(&width) && (1..=65535).contains(&height),
        "weathering pixel extent cannot be represented");
    let tiles = [width.div_ceil(32), height.div_ceil(32)];
    ensure!(tiles == tile_extent, "weathering flags must name exactly one tile grid");
    let mut push = [0; 8];
    push[..4].copy_from_slice(&width.to_le_bytes());
    push[4..].copy_from_slice(&height.to_le_bytes());
    Ok(TileArgsGrid {
        groups: [tiles[0].div_ceil(8), tiles[1].div_ceil(8), 1],
        list_bytes: u64::from(tiles[0]) * u64::from(tiles[1]) * u64::from(BINS) * 4,
        push,
    })
}

/// Resolve the actual mounted variant before generating Vulkan words. No
/// console shader payload, SRT index, or register state enters the native ABI.
pub(crate) fn lower(readiness: &EffectReadiness) -> Result<Vec<u32>> {
    let effect = readiness.effect("weathering").context("missing weathering effect")?;
    let tech = readiness.technique(effect, "Weathering").context("missing weathering technique")?;
    let pass = effect.pass(tech.ordinal, 4).context("missing weathering indirect generator")?;
    let id = StageId { family: 5, ordinal: 3147 };
    ensure!(matches!(pass.stages, PassStages::Compute(selected) if selected == id),
        "weathering indirect generator stage link changed");
    let stage = readiness.stage(id).context("missing weathering compute stage")?;
    let program = stage.program.as_ref().context("missing weathering generator payload")?;
    ensure!(stage.key == 0xfb8b_d274_1810_4732
        && program.reflection.compute.as_ref().map(|m| m.workgroup) == Some([8, 8, 1])
        && fnv1a64(&readiness.catalog().bytes()[program.code.clone()]) == 0xa4d9_b526_2729_730f,
        "weathering indirect generator payload changed");
    Ok(emit())
}

// SPIR-V 1.3. No subgroup ops: the stock generator's EXEC masks are lane
// predicates, and the per-slot reservation is a device-storage atomic. The
// low three flags select the class (the 2/3 arm coalesces them); bits 3..5
// add 8/16/32. IDs below the entry point describe interface/constants.
macro_rules! op {
    ($out:ident, $code:expr, $($arg:expr),* $(,)?) => {{
        let operands: &[u32] = &[$($arg),*];
        $out.push(((operands.len() as u32 + 1) << 16) | $code);
        $out.extend_from_slice(operands);
    }};
}

fn emit() -> Vec<u32> {
    let mut w = vec![0x0723_0203, 0x0001_0300, 0, 81, 0];
    op!(w, 17, 1);                // Shader
    op!(w, 14, 0, 1);             // Logical GLSL450
    op!(w, 15, 5, 29, 0x6e69_616d, 0, 21); // GLCompute main, GlobalInvocationId
    op!(w, 16, 29, 17, LOCAL[0], LOCAL[1], LOCAL[2]);
    op!(w, 71, 21, 11, 28);       // GlobalInvocationId
    op!(w, 71, 22, 34, 0); op!(w, 71, 22, 33, 0);
    op!(w, 71, 23, 34, 0); op!(w, 71, 23, 33, 1);
    op!(w, 71, 24, 34, 0); op!(w, 71, 24, 33, 2);
    op!(w, 71, 8, 6, 4);         // ArrayStride
    op!(w, 71, 9, 2); op!(w, 72, 9, 0, 35, 0);
    op!(w, 71, 12, 2); op!(w, 72, 12, 0, 35, 0); op!(w, 72, 12, 1, 35, 4);
    op!(w, 19, 1); op!(w, 20, 2); op!(w, 21, 3, 32, 0);
    op!(w, 23, 4, 3, 2); op!(w, 23, 5, 3, 3); op!(w, 23, 6, 3, 4);
    op!(w, 25, 7, 3, 1, 0, 0, 0, 1, 0); // uint 2D sampled image
    op!(w, 29, 8, 3); op!(w, 30, 9, 8);
    op!(w, 32, 10, 12, 9); op!(w, 32, 11, 12, 3);
    op!(w, 30, 12, 3, 3); op!(w, 32, 13, 9, 12); op!(w, 32, 14, 9, 3);
    op!(w, 32, 15, 1, 5); op!(w, 32, 16, 0, 7); op!(w, 33, 17, 1);
    for (id, value) in [(18, 0), (19, 1), (20, 4), (26, 5), (27, 8), (28, 31), (65, 16), (71, 7), (72, 2), (73, 3), (74, 56)] {
        op!(w, 43, 3, id, value);
    }
    op!(w, 59, 15, 21, 1); op!(w, 59, 16, 22, 0);
    op!(w, 59, 10, 23, 12); op!(w, 59, 10, 24, 12); op!(w, 59, 13, 25, 9);
    op!(w, 54, 1, 29, 0, 17);
    op!(w, 248, 30);
    op!(w, 61, 5, 31, 21); // invocation
    op!(w, 81, 3, 32, 31, 0); op!(w, 81, 3, 33, 31, 1);
    op!(w, 65, 14, 34, 25, 18); op!(w, 65, 14, 35, 25, 19);
    op!(w, 61, 3, 36, 34); op!(w, 61, 3, 37, 35); // width, height
    op!(w, 128, 3, 38, 36, 28); op!(w, 128, 3, 39, 37, 28);
    op!(w, 194, 3, 40, 38, 26); op!(w, 194, 3, 41, 39, 26); // tile extent
    op!(w, 176, 2, 42, 32, 40); op!(w, 176, 2, 43, 33, 41);
    op!(w, 167, 2, 44, 42, 43);
    op!(w, 247, 45, 0); op!(w, 250, 44, 46, 45);
    op!(w, 248, 46);
    op!(w, 80, 4, 47, 32, 33); op!(w, 61, 7, 48, 22);
    op!(w, 95, 6, 49, 48, 47, 2, 18); // fetch flags at LOD 0
    op!(w, 81, 3, 50, 49, 0);
    op!(w, 199, 3, 75, 50, 71); // low three flags
    op!(w, 170, 2, 76, 75, 73);
    op!(w, 169, 3, 77, 76, 72, 75); // 3 -> 2
    op!(w, 170, 2, 78, 75, 20);
    op!(w, 169, 3, 79, 78, 73, 77); // 4 -> 3
    op!(w, 199, 3, 80, 50, 74);
    op!(w, 197, 3, 51, 79, 80);
    op!(w, 132, 3, 52, 51, 20); op!(w, 128, 3, 53, 52, 19);
    op!(w, 65, 11, 54, 23, 18, 53); // args[bin].instanceCount
    op!(w, 234, 3, 55, 54, 19, 18, 19); // relaxed atomicAdd(1); old count is slot
    op!(w, 132, 3, 56, 40, 41); op!(w, 132, 3, 57, 51, 56);
    op!(w, 128, 3, 58, 57, 55); op!(w, 65, 11, 59, 24, 18, 58);
    op!(w, 196, 3, 60, 32, 26); op!(w, 128, 3, 61, 60, 27); // x*32+8
    op!(w, 196, 3, 62, 33, 26); op!(w, 128, 3, 63, 62, 27);
    op!(w, 176, 2, 64, 63, 37);
    op!(w, 130, 3, 67, 37, 63); op!(w, 169, 3, 68, 64, 67, 18); // saturating y
    op!(w, 196, 3, 69, 68, 65); op!(w, 197, 3, 70, 69, 61);
    op!(w, 62, 59, 70);
    op!(w, 249, 45); op!(w, 248, 45); op!(w, 253,); op!(w, 56,);
    w
}
