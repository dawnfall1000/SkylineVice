//! Job 74 EyeCapFlagClear. CS2702 +00..28 bounds the global index by
//! count and stores zero to USER0+1190.x. A fill of that exact R32_UINT
//! window has the same result. The receipt proves recording only.
use super::{
    gbuffer_fill_job::{COUNT_SOURCE, COUNT_TECHNIQUE},
    title_mem::{PE_BIAS, TitleMemory},
};
use crate::{native_mainview::services, startup_effect_readiness::PassStages};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};
use sv_frame::{
    FrameGeneration,
    frame_graph::JobCtx,
    recording_scope::{Domain, Producer, with_child},
};
use sv_prim::{startup_prim_keyedtarget as keyed, startup_prim_rawview as raw};

const WRITER: u32 = 0x0BF6_DF98;
const EFFECT: &str = "tiled_lighting";

struct Receipt {
    image: usize,
    key: FrameGeneration,
    root: usize,
    buffer: vk::Buffer,
    owner: Weak<dyn Send + Sync>,
}

static RECORDED: Mutex<Option<Receipt>> = Mutex::new(None);

fn receipt() -> Result<std::sync::MutexGuard<'static, Option<Receipt>>> {
    RECORDED
        .lock()
        .ok()
        .context("eye cap receipt lock poisoned")
}

/// The reveal consumer supplies the planner allocation's own lease, not
/// the sampled descriptor's wrapper. A recycled handle cannot pass alone.
pub(crate) fn require(
    image: usize,
    key: FrameGeneration,
    root: usize,
    buffer: vk::Buffer,
    lease: &Arc<dyn Send + Sync>,
) -> Result<()> {
    let guard = receipt()?;
    let r = guard.as_ref().context("missing Job74 eye cap clear")?;
    ensure!(
        (r.image, r.key, r.root, r.buffer) == (image, key, root, buffer)
            && r.owner.ptr_eq(&Arc::downgrade(lease)),
        "Job74 eye cap clear mismatch: recorded {:?} {:#x} {:#x} {:?}, requested {key:?} {image:#x} {root:#x} {buffer:?}",
        r.key,
        r.image,
        r.root,
        r.buffer
    );
    Ok(())
}

fn verify_program(m: &dyn TitleMemory) -> Result<()> {
    let selector = usize::from(m.u8_at(m.global(COUNT_TECHNIQUE))?);
    let db = crate::startup_post_services::effect_readiness(EFFECT)?;
    let pass = db
        .effect(EFFECT)
        .and_then(|effect| effect.pass(selector, 0))
        .context("missing eye cap pass")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("eye cap selector {selector} is not compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, 2702),
        "eye cap selector {selector} selected {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    check_code(input.code.len(), sv_shader::fnv1a64(input.code))
}

// r43-shader-programs.tsv: code_len and code_fnv, independent of the program key.
fn check_code(bytes: usize, hash: u64) -> Result<()> {
    ensure!(
        bytes == 272 && hash == 0xdc58_ddd3_c723_0a6b,
        "eye cap CS2702 code changed ({bytes} bytes, fnv={hash:016x})"
    );
    Ok(())
}

fn window(count: u32, shape: raw::ViewShape) -> Result<u64> {
    let bytes = u64::from(
        count
            .checked_mul(4)
            .context("eye cap byte count overflow")?,
    );
    let expected = raw::ViewShape {
        offset: 0,
        range: bytes,
        records: count,
        class: raw::ViewClass::Typed {
            engine_format: 0x2a,
            format: vk::Format::R32_UINT,
            stride: 4,
        },
    };
    ensure!(
        count != 0 && shape == expected,
        "eye cap {count} flags vs {shape:?}"
    );
    Ok(bytes)
}

pub(crate) fn clear(m: &dyn TitleMemory, ctx: &mut JobCtx<'_>, count: u32) -> Result<()> {
    *receipt()? = None;
    if count == 0 {
        return Ok(());
    }
    let image = services::job_env()?.image;
    ensure!(
        m.global(0).checked_sub(PE_BIAS) == Some(image),
        "eye cap image mismatch"
    );
    let key = crate::startup_output::active_frame_generation()?;
    if let Err(e) = verify_program(m) {
        super::note_skip(super::Owner::Job74, &format!("eye-cap clear: {e:#}"));
        return Ok(());
    }

    // 04200189 creates the root with planner key 0077002A. 042001BE
    // creates its direct writer. The sampled record lives at root+28.
    let root = m.global_ptr(COUNT_SOURCE)?;
    let writer = m.global_ptr(WRITER)?;
    ensure!(root != 0 && writer != 0, "missing eye cap root or writer");
    let placed = keyed::acquire_transient_buffer(image, root, 42)?;
    let alias = raw::acquire(image, writer)?.context("missing eye cap raw view")?;
    let bytes = window(count, alias.shape)?;
    let owner = placed.lease();
    let buffer = placed.buffer;
    ensure!(
        (placed.first_pass, placed.last_pass) == (42, 119)
            && placed.size == bytes
            && placed.stride == 4
            && placed.engine_format == 0x2a
            && placed.usage().contains(vk::BufferUsageFlags::TRANSFER_DST)
            && buffer != vk::Buffer::null()
            && alias.root == root
            && alias.buffer == buffer
            && alias.offset == 0
            && alias.shader_offset == 0
            && alias.range == bytes
            && alias.backing_generation == Arc::as_ptr(&owner).cast::<()>().addr() as u64,
        "eye cap writer {writer:#x} does not cover planner root {root:#x} {buffer:?} ({bytes} bytes)"
    );
    let producer = Producer::Job {
        fn_va: ctx.job.fn_va,
        serial: ctx.job.serial,
    };
    with_child(Domain::Compute, producer, || -> Result<()> {
        ctx.select_range(42)?;
        let command = *ctx.segment().context("missing eye cap segment 42")?;
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.key == Some(key)
                    && rec.command == command
                    && command != vk::CommandBuffer::null(),
                "eye cap recording changed"
            );
            (rec.retain)(owner.clone())?;
            (rec.retain)(alias.clone())?;
            let [before, after] = barriers(buffer, bytes);
            // SAFETY: Job74 owns the active segment outside rendering. The
            // retained full buffer is transfer writable and dword aligned.
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&[before]),
                );
                rec.device.cmd_fill_buffer(command, buffer, 0, bytes, 0);
                rec.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&[after]),
                );
            }
            Ok(())
        })
    })??;
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| eprintln!("SkylineVice Job74 eye-cap clear recorded {key:?} root={root:#x} flags={count} bytes={bytes}"));
    *receipt()? = Some(Receipt {
        image,
        key,
        root,
        buffer,
        owner: Arc::downgrade(&owner),
    });
    Ok(())
}

fn barriers(buffer: vk::Buffer, bytes: u64) -> [vk::BufferMemoryBarrier2<'static>; 2] {
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let range = vk::BufferMemoryBarrier2::default()
        .buffer(buffer)
        .offset(0)
        .size(bytes)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
    [
        range
            .src_stage_mask(S::ALL_COMMANDS)
            .src_access_mask(A::MEMORY_READ | A::MEMORY_WRITE)
            .dst_stage_mask(S::ALL_TRANSFER)
            .dst_access_mask(A::TRANSFER_WRITE),
        range
            .src_stage_mask(S::ALL_TRANSFER)
            .src_access_mask(A::TRANSFER_WRITE)
            .dst_stage_mask(S::ALL_COMMANDS)
            .dst_access_mask(A::SHADER_READ | A::SHADER_WRITE),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn code_identity_excludes_program_key_and_truncation() {
        assert!(check_code(272, 0xdc58_ddd3_c723_0a6b).is_ok());
        assert!(check_code(272, 0x349b_d8bf_bfd3_d872).is_err());
        assert!(check_code(271, 0xdc58_ddd3_c723_0a6b).is_err());
    }

    use super::*;
    use ash::vk::Handle;

    #[test]
    fn fill_covers_only_the_count_not_rounded_workgroups() -> Result<()> {
        let shape = raw::ViewShape {
            offset: 0,
            range: 260,
            records: 65,
            class: raw::ViewClass::Typed {
                engine_format: 0x2a,
                format: vk::Format::R32_UINT,
                stride: 4,
            },
        };
        let bytes = window(65, shape)?;
        assert_eq!(bytes, 260);
        assert!(window(64, shape).is_err());
        assert!(window(65, raw::ViewShape { offset: 4, ..shape }).is_err());
        assert!(
            window(
                65,
                raw::ViewShape {
                    class: raw::ViewClass::Raw,
                    ..shape
                }
            )
            .is_err()
        );
        assert!(window(u32::MAX, shape).is_err());
        let buffer = vk::Buffer::from_raw(77);
        let [before, after] = barriers(buffer, bytes);
        for b in [before, after] {
            assert_eq!((b.buffer, b.offset, b.size), (buffer, 0, 260));
        }
        assert_eq!(before.dst_access_mask, vk::AccessFlags2::TRANSFER_WRITE);
        assert_eq!(after.src_access_mask, vk::AccessFlags2::TRANSFER_WRITE);
        assert!(
            after
                .dst_access_mask
                .contains(vk::AccessFlags2::SHADER_READ)
        );
        Ok(())
    }

    #[test]
    fn receipt_requires_generation_and_lease_even_for_recycled_handle() -> Result<()> {
        let key = FrameGeneration::synthetic(74, 1);
        let buffer = vk::Buffer::from_raw(42);
        let lease: Arc<dyn Send + Sync> = Arc::new(1u8);
        let replacement: Arc<dyn Send + Sync> = Arc::new(2u8);
        *receipt()? = Some(Receipt {
            image: 1,
            key,
            root: 2,
            buffer,
            owner: Arc::downgrade(&lease),
        });
        require(1, key, 2, buffer, &lease)?;
        assert!(require(1, FrameGeneration::synthetic(74, 2), 2, buffer, &lease).is_err());
        assert!(require(1, key, 2, buffer, &replacement).is_err());
        assert!(require(1, key, 3, buffer, &lease).is_err());
        assert!(require(2, key, 2, buffer, &lease).is_err());
        assert!(require(1, key, 2, vk::Buffer::from_raw(43), &lease).is_err());
        assert_eq!(Arc::strong_count(&lease), 1);
        *receipt()? = None;
        assert!(require(1, key, 2, buffer, &lease).is_err());
        Ok(())
    }
}
