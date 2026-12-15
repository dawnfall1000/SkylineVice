//! 00312A10, after the engine's profile, wrapper, capacity and flush decisions.
//! The TLS reservation counter advances in the original loop only after a block.
use super::title_mem::{ImageMemory, TitleMemory};
use crate::startup_effect_readiness::PassStages;
use crate::startup_meshlet_resources::tessellation_buffers;
use crate::startup_meshlet_tessellation::verify_tessellation_setup;
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_core::startup_guard_log::{effect_bridge_result, observe_once};
use sv_prim::startup_reader_chokes::with_recording;

const BINS: usize = 16;
const WORDS: usize = BINS * 6;

// CS673 PCs 04..a8, one group of 32 lanes, s2=16 and s3=0x1134f.
// The three pools share a word address space. Each bin starts with two
// identical triples. CS674 later consumes both triples and advances them.
fn initial_words() -> [u32; WORDS] {
    const PACKED: u32 = 0x1134f;
    let widths = [0, 6, 12].map(|shift| 1u32 << ((PACKED >> shift) & 63));
    let mut result = [0; WORDS];
    for (bin, row) in result.chunks_exact_mut(6).enumerate() {
        let mut base = 0;
        for (i, width) in widths.into_iter().enumerate() {
            row[i] = base + bin as u32 * width;
            row[i + 3] = row[i];
            base += BINS as u32 * width;
        }
    }
    result
}

fn dependency(buffer: vk::Buffer, before: bool) -> vk::BufferMemoryBarrier2<'static> {
    let transfer = (
        vk::PipelineStageFlags2::ALL_TRANSFER,
        vk::AccessFlags2::TRANSFER_WRITE,
    );
    let shader = (
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
    );
    let (src, dst) = if before {
        ((shader.0 | transfer.0, shader.1 | transfer.1), transfer)
    } else {
        (transfer, shader)
    };
    vk::BufferMemoryBarrier2::default()
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .src_stage_mask(src.0)
        .src_access_mask(src.1)
        .dst_stage_mask(dst.0)
        .dst_access_mask(dst.1)
        .buffer(buffer)
        .offset(0)
        .size((WORDS * 4) as u64)
}

pub(crate) fn initialize(image: usize) -> Result<()> {
    verify_tessellation_setup(image)?;
    let bank = tessellation_buffers(image)?;
    let table = &bank[0];
    let binding = table.binding();
    let words = initial_words();
    ensure!(
        binding.offset == 0 && binding.range == (WORDS * 4) as u64,
        "CS673 table range"
    );
    let bytes = words.map(u32::to_le_bytes);
    with_recording(image, &mut |rec| {
        let frame = rec.key.context("missing CS673 recording generation")?;
        (rec.retain)(table.clone())?;
        crate::startup_compute_items::reset_tessellation_indirect(image, frame, rec.command, &bank)?;
        let before = [dependency(binding.buffer, true)];
        let after = [dependency(binding.buffer, false)];
        // SAFETY: capture precedes the material rendering scope. The frame
        // retains the TRANSFER_DST allocation. Update copies all 384 bytes.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&before),
            );
            rec.device
                .cmd_update_buffer(rec.command, binding.buffer, 0, bytes.as_flattened());
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&after),
            );
        }
        observe_once("meshlet tessellation setup", 673, || {
            format!(
                "CS673 frame={frame:?} bins={BINS} buffer={:?}",
                binding.buffer
            )
        });
        Ok(())
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaptureItem {
    pub material: usize,
    pub geometry: usize,
    pub wrapper: usize,
    pub selector: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    cursor: u32,
    first: u32,
    count: u32,
}

fn capture_blocks(cursor: u32, blocks: u32, word: u32) -> Result<impl Iterator<Item = Block>> {
    let meshlets = word & 0x7fff;
    ensure!(
        meshlets.div_ceil(32) == blocks,
        "meshlet reservation {blocks} blocks for {meshlets} meshlets"
    );
    ensure!(
        cursor.checked_add(blocks).is_some_and(|end| end <= 4096),
        "meshlet reservation exceeds capacity at {cursor}+{blocks}"
    );
    Ok((0..blocks).map(move |local| Block {
        cursor: cursor + local,
        first: local * 32,
        count: (meshlets - local * 32).min(32),
    }))
}

/// The list owner publishes the reservation only after all blocks succeed.
pub(crate) fn record_item(
    image: usize,
    item: CaptureItem,
    cursor: u32,
    blocks: u32,
) -> Result<()> {
    let mut mem = ImageMemory::live()?;
    let field = item.geometry.checked_add(0x40).context("meshlet geometry field")?;
    ensure!(
        item.geometry != 0 && item.wrapper != 0 && mem.u64_at(field)? as usize == item.wrapper,
        "meshlet capture wrapper changed for geometry {:#x}", item.geometry
    );
    let word = mem.u32_at(item.wrapper.checked_add(8).context("meshlet count field")?)?;
    for block in capture_blocks(cursor, blocks, word)? {
        record_block(&mut mem, image, item, block)?;
    }
    Ok(())
}

// At 003130C2 the engine has already selected the technique and block.
fn material_block(image: usize, frame: usize, bin: u32, first: u32) -> Result<()> {
    let mut mem = ImageMemory::live()?;
    let item = CaptureItem {
        material: mem.u64_at(frame - 0x68)? as usize,
        geometry: mem.u64_at(frame - 0x70)? as usize,
        wrapper: mem.u64_at(frame - 0x58)? as usize,
        selector: mem.u64_at(frame - 0x60)? as usize,
    };
    let count = (mem.u32_at(item.wrapper + 8)? & 0x7fff)
        .saturating_sub(first)
        .min(32);
    let cursor = mem.u32_at(frame - 0x50)?;
    ensure!(cursor & 15 == bin, "meshlet reservation cursor mismatch");
    record_block(&mut mem, image, item, Block { cursor, first, count })
}

fn record_block(mem: &mut ImageMemory, image: usize, item: CaptureItem, block: Block) -> Result<()> {
    let CaptureItem { material, geometry, wrapper, selector } = item;
    let Block { cursor, first, count } = block;
    let bin = cursor & 15;
    let effect = mem.u64_at(material)? as usize;
    let (name, ready) = owned_effect_readiness(image, effect).with_context(|| {
        format!("unresolved tessellation material {material:#x} effect {effect:#x}")
    })?;
    let entry = ready
        .effect(name)
        .context("missing tessellation material readiness")?;
    let pass = entry
        .techniques
        .get(selector)
        .and_then(|row| row.passes.clone().next())
        .with_context(|| format!("{name} missing tessellation technique {selector}"))?;
    let stages = &entry
        .passes
        .get(pass)
        .context("missing tessellation pass")?
        .stages;
    let PassStages::Compute(id) = stages else {
        bail!("{name} selector={selector} pass={pass} requires compute, selected a non-compute pass");
    };
    let input = sv_shader::fxdb::pass_stage_input(&ready, stages, *id)?;
    let hash = sv_shader::fnv1a64(input.code);
    // Resolve the independent flush route even if this material needs a
    // producer the generic compute-item binder does not own.
    let flush = crate::startup_compute_items::CaptureFlush::prepare(image, cursor);
    let output = crate::startup_sv_pixel_binding::tessellation_material_output(*id, hash);
    let material_plan = output.context("unmapped tessellation setup program").and_then(|_| {
        let vertex = super::meshlet_inputs::vertex(mem, geometry)
            .and_then(|(root, bytes)| super::inline_vertex::acquire(image, root, bytes));
        let payload = super::meshlet_inputs::material(mem, material, effect, pass);
        crate::startup_compute_items::prepare_capture(
            image, name, &ready, *id, mem, material, effect, vertex, payload,
            super::meshlet_slots::Inputs { image, mem, wrapper, material, pass, first, count },
        )
    });
    let (binds, comps) = material_plan.with_context(|| format!(
        "003133A2 {name} selector={selector} pass={pass} CS{} hash={hash:016x} bin={bin} first={first} groups={count} CS674 error={:#?}",
        id.ordinal, flush.as_ref().err()
    ))?;
    let flush = flush?;
    let stamps = super::meshlet_constants::epoch_targets(mem, material, pass)?;
    let epoch = mem.u32_at(mem.global(0x0E7B_B964))?;
    crate::startup_compute_items::record_capture(image, name, &ready, *id, binds, &comps, bin, first, count)
        .with_context(|| format!("003133A2 {name} CS{} bin={bin} first={first} groups={count}", id.ordinal))?;
    if let Some(flush) = flush {
        flush.record(image)?;
    }
    for address in stamps {
        mem.put_u64(address, u64::from(epoch))?;
    }
    observe_once("meshlet material recorded", hash, || {
        format!("{name} CS{} pass={pass} bin={bin} first={first} groups={count}", id.ordinal)
    });
    Ok(())
}

/// # Safety
/// Only the 00312B1C and 003130C2 thunks supply the active TLS and frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_meshlet_capture(
    image: usize,
    tls: usize,
    frame: usize,
    bin: u32,
    first: u32,
) -> u32 {
    effect_bridge_result("00312A10 meshlet capture", || {
        if sv_frame::thread_render_state::current().is_none() {
            return Ok(0);
        }
        if tls != 0 {
            initialize(image)?;
            // 00312B2D, before rejoining the title at 0031308F.
            unsafe { ((tls - 0x10d4) as *mut u8).write(1) };
        } else {
            material_block(image, frame, bin, first)?;
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_crosses_flush_boundary_without_resetting_local_index() -> Result<()> {
        let commands: Vec<_> = capture_blocks(15, 3, 0xffff_8041)?
            .map(|b| (b.cursor, b.cursor & 15, b.first, b.count))
            .collect();
        assert_eq!(commands, [(15, 15, 0, 32), (16, 0, 32, 32), (17, 1, 64, 1)]);
        Ok(())
    }

    #[test]
    fn reservation_checks_all_blocks_before_recording() -> Result<()> {
        assert_eq!(capture_blocks(4095, 1, 32)?.count(), 1);
        assert_eq!(capture_blocks(4096, 0, 0x8000)?.count(), 0);
        assert!(capture_blocks(4095, 2, 33).is_err());
        assert!(capture_blocks(u32::MAX, 1, 1).is_err());
        assert!(capture_blocks(0, 1, 33).is_err());
        assert!(capture_blocks(0, 2, 32).is_err());
        Ok(())
    }

    #[test]
    fn setup_spans_the_third_startup_buffer_exactly() {
        let words = initial_words();
        for (i, row) in words.chunks_exact(6).enumerate() {
            let n = i as u32;
            assert_eq!(
                row[..3],
                [n << 15, 0x80000 + (n << 13), 0xa0000 + (n << 17)]
            );
            assert_eq!(row[..3], row[3..]);
        }
        assert_eq!(words[95] + 0x20000, 0x2a0000);
    }
}
