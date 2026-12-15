//! Range 157. Only the draw feeds row 101. The optional grid at 03848B30
//! and the triangle at 03848DE9 share the current exposure scalar.
use super::{
    chain::{self, SiteRecorder},
    compute::*,
    exposure_pair,
    frame_contract::*,
    grid_constants, grid_exposure, grid_images, grid_program,
    live_env::{self, PostRecordEnv, TargetOwner},
    po16::{self, JobImage, cell},
    rec_blur::BlurCell,
    rec_postfx::{self, RasterStateFacts, StockStateIds},
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::{job, services},
    startup_output::{startup_bilateral_grid, startup_local_exposure},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use sv_frame::frame_graph::JobCtx;
use sv_prim::startup_reader_chokes::Recording;

static NEXT: AtomicU64 = AtomicU64::new(1);

fn sample(image: usize, frame: &PostFrame, owner: TargetOwner) -> Result<TargetRef> {
    // SAFETY: job_env supplies the live image. The factory checks the wrapper and backing.
    let target = unsafe { live_env::attest_target(image, frame.frame.device_epoch, owner, frame) }?;
    Ok(target.sampled("PO-17")?.clone())
}

fn captured(frame: &PostFrame, at: usize) -> Result<usize> {
    let record = frame
        .cpu_records
        .get(&po16::site::CONSTANTS_157)
        .context("missing range 157 frame constants")?;
    ensure!(
        record
            .defined
            .iter()
            .any(|r| r.start <= at && r.end >= at + 8),
        "missing PO-16 backing at {at:#x}"
    );
    let bytes = record
        .bytes
        .get(at..at + 8)
        .context("truncated PO-16 backing")?;
    let backing = u64::from_le_bytes(bytes.try_into()?) as usize;
    ensure!(backing != 0, "null PO-16 backing at {at:#x}");
    Ok(backing)
}

fn bank(image: usize, frame: &PostFrame) -> Result<TargetRef> {
    let backing = captured(frame, 0x100)?;
    let mem = JobImage { image };
    let root = mem.global_ptr(cell::VIEW_3750)?;
    ensure!(
        root != 0
            && mem.u64_at(root.checked_add(8).context("bank root overflow")?)? as usize == backing,
        "luminance bank changed since PO-16"
    );
    sample(image, frame, TargetOwner::LuminanceBank { backing })
}

fn keyed(image: usize, frame: &PostFrame, cell: u32) -> Result<TargetRef> {
    let (at, creator) = match cell {
        cell::VIEW_F168 => (0xf8, "03FD0439"),
        cell::VIEW_F158 => (0x108, "03FD01AF"),
        _ => anyhow::bail!("unexpected PO-17 cell {cell:08X}"),
    };
    let target = sample(
        image,
        frame,
        TargetOwner::Keyed {
            cell,
            name: "range 157",
            creator,
        },
    )
    .with_context(|| format!("PO-17 {cell:08X}"))?;
    ensure!(
        target.backing_identity == captured(frame, at)?,
        "PO-17 {cell:08X} backing changed since PO-16"
    );
    Ok(target)
}

fn produced(frame: &PostFrame, src: &TargetRef) -> Result<()> {
    let f = src.facts.fact();
    let matches = |a: &ResourceAccess| {
        matches!(&a.range,AccessRange::Image{image,allocation_generation,range}
        if *image==f.image && *allocation_generation==f.allocation_generation
        && range.aspect_mask==f.view_range.aspect_mask && range.base_mip_level==f.view_range.base_mip_level
        && range.level_count==f.view_range.level_count && range.base_array_layer==f.view_range.base_array_layer
        && range.layer_count==f.view_range.layer_count)
    };
    // A fullscreen store which needs no previous contents covers the entire view.
    // A barrier, attachment load or allocation alone does not establish that.
    ensure!(
        frame
            .state
            .committed_events
            .iter()
            .any(|e| e.segment.recording == frame.frame.segment.recording
                && e.accesses
                    .iter()
                    .any(|a| matches(a) && a.role == AccessRole::AttachmentStore)
                && e.accesses.iter().any(|a| matches(a)
                    && a.role == AccessRole::AttachmentLoad
                    && !a.requires_initialized)),
        "no full post write for {:?} generation {}",
        f.image,
        f.allocation_generation
    );
    Ok(())
}

pub(super) fn require_draw(frame: &PostFrame, a: &TargetRef, d: &TargetRef) -> Result<()> {
    for (cell, now) in [(BlurCell::LocalExposureA, a), (BlurCell::LocalExposureD, d)] {
        ensure!(
            cell.resolve(frame).is_some_and(|then| then.same_range(now)),
            "no PO-17 draw for this frame's {cell:?} generation"
        );
    }
    produced(frame, a)
}

// Order the inline 16-byte exposure range after prior queue writes. The
// backing is leased through the consuming draw/dispatch and never modified here.
fn order(
    rec: &Recording<'_>,
    b: &BufferRef,
    stage: vk::PipelineStageFlags2,
) -> Result<BufferOrdered> {
    let facts = b.facts.fact();
    let access = vk::AccessFlags2::SHADER_STORAGE_READ;
    let frame = rec.key.context("missing exposure recording")?;
    let barriers = [vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(stage)
        .dst_access_mask(access)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(facts.buffer)
        .offset(b.offset)
        .size(b.length)];
    // SAFETY: validated retained buffer, outside rendering on this job's command buffer.
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
        )
    };
    Ok(BufferOrdered {
        frame,
        buffer: facts.buffer,
        allocation_generation: facts.allocation_generation,
        offset: b.offset,
        size: b.length,
        stage,
        access,
    })
}

fn draw(ctx: &mut JobCtx<'_>, frame: &mut PostFrame, image: usize) -> Result<()> {
    let [a, d] = exposure_pair::acquire(frame, image)?;
    let source = keyed(image, frame, cell::VIEW_F168)?;
    let black = sample(image, frame, live_env::black_slot())?;
    let exposure = grid_exposure::acquire(image, frame.frame.device_epoch)?;
    let stages = startup_local_exposure::luminance_stages(image)?;
    produced(frame, &source)?;
    let mem = JobImage { image };
    let ids = StockStateIds {
        raster: mem.u8_at(mem.global(sv_core::sym!("StartupRasterPreset1StateId") as u32))?,
        depth: mem.u16_at(mem.global(sv_core::sym!("ClearDisabledDepthStencilStateId") as u32))?,
        color: mem.u16_at(mem.global(sv_core::sym!("StartupColorMaskAllStateId") as u32))?,
    };
    // SAFETY: retained 025245F1 configuration uses preset 1 and mask-all, no depth attachment.
    let state = unsafe { RasterStateFacts::resolve(image, ids, None, &a) }?;
    ensure!(
        state.raster.cull == vk::CullModeFlags::NONE
            && state.blend.blend_enable == vk::FALSE
            && state.blend.color_write_mask == vk::ColorComponentFlags::RGBA,
        "LocalExposure fixed state changed"
    );
    let mut env = PostRecordEnv::new(image, frame)?;
    let (_, ring) = job::services(ctx).context("no PO-17 job ring")?;
    let prepared = env.prepare("LocalExposure", ring, |p| unsafe {
        rec_postfx::luminance(&source, &black, exposure.clone(), &a, state, p)
    })?;
    let id = prepared.identity().program;
    ensure!(
        stages == [id.vertex, id.pixel],
        "LocalExposure registration changed"
    );
    services::with_job_recording(&mut |rec| {
        frame.check_recording(rec)?;
        order(rec, &exposure, vk::PipelineStageFlags2::FRAGMENT_SHADER)?;
        Ok(())
    })?;
    env.record(prepared, frame)
        .map_err(|e| RecordingFailure(format!("{e:#}")))?;
    for (cell, view) in [(BlurCell::LocalExposureA, a), (BlurCell::LocalExposureD, d)] {
        frame.state.inherited_blur_bindings.insert(cell.va(), view);
    }
    Ok(())
}

fn grid(ctx: &mut JobCtx<'_>, frame: &mut PostFrame, image: usize) -> Result<bool> {
    let Some(owner) = startup_bilateral_grid::bilateral_grid(image)? else {
        return Ok(false);
    };
    let volume = exposure_pair::target(
        frame.frame.device_epoch,
        0x0B3C_F8A8,
        crate::startup_local_exposure_images::grid(image)?,
    )?;
    let working = frame.state.scene.source()?.clone();
    let mem = JobImage { image };
    let pair = |va| -> Result<[u32; 2]> {
        Ok([mem.u32_at(mem.global(va))?, mem.u32_at(mem.global(va + 4))?])
    };
    let full = pair(0x0B3C_F8B8)?;
    let [x, y] = pair(0x0B3C_F8C0)?;
    let size = |t: &TargetRef| {
        let e = t.facts.fact().extent;
        [e.width, e.height]
    };
    if size(&working) != full || size(&volume) != [x, y] {
        return Ok(false);
    }
    let groups = [x, y, 1];
    let mut errors = vec![];
    let mut samples = vec![];
    for (hash, result) in [
        ("E8676FC2", bank(image, frame)),
        ("978FD5DD", Ok(working)),
        ("8C7DCC95", keyed(image, frame, cell::VIEW_F158)),
    ] {
        match result.and_then(|s| {
            produced(frame, &s)?;
            grid_images::validate_source(image, &s, false)?;
            Ok(s)
        }) {
            Ok(s) => samples.push(s),
            Err(e) => errors.push(format!("{hash}: {e:#}")),
        }
    }
    let exposure = grid_exposure::acquire(image, frame.frame.device_epoch)
        .map_err(|e| errors.push(format!("DAAF2AC8: {e:#}")))
        .ok();
    let constants = grid_constants::build(frame, full)
        .map_err(|e| errors.push(format!("CF4E9150: {e:#}")))
        .ok();
    if let Err(e) = grid_images::validate_source(image, &volume, true) {
        errors.push(format!("65E2FF90: {e:#}"))
    }
    ensure!(errors.is_empty(), "CS57 {}", errors.join(" | "));
    let exposure = exposure.context("missing exposure")?;
    let (program, slots) = grid_program::prepare(image, &owner)?;
    let batch = NEXT
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .map_err(|_| anyhow::anyhow!("grid batch exhausted"))?;
    let (_, ring) = job::services(ctx).context("no PO-17 job ring")?;
    let key = frame.frame.segment.recording;
    ring.enter_frame(key);
    let record = super::lut_bake::lut_record::publish_bytes(
        ring,
        &constants.context("missing grid record")?,
        batch,
    )?;
    let mut done = false;
    services::with_job_recording(&mut |rec| {
        frame.check_recording(rec)?;
        ensure!(
            !done && rec.frame == key.generation(),
            "grid recording changed"
        );
        let mut rec = Recording {
            device: rec.device,
            command: rec.command,
            frame: rec.frame,
            key: rec.key,
            dynamic_rendering: false,
            retain: &mut *rec.retain,
        };
        let barrier = order(&rec, &exposure, vk::PipelineStageFlags2::COMPUTE_SHADER)?;
        // SAFETY: the barrier orders this exact range before CS57 on this recording.
        let scalar = ResourceSnapshot {
            batch,
            binding: exposure.binding(),
            access: ComputeAccess::StorageRead,
            owner: ResourceOwner::Buffer {
                facts: exposure.facts,
                ordering: Some(BufferOrdering::Ordered(unsafe { barrier.attest() })),
            },
        };
        let mut resources = vec![(slots[0], scalar)];
        for (i, s) in samples.iter().enumerate() {
            resources.push((
                slots[i + 1],
                grid_images::snapshot(&mut rec, image, s, batch, false)?,
            ));
        }
        resources.push((
            slots[4],
            grid_images::snapshot(&mut rec, image, &volume, batch, true)?,
        ));
        resources.push((slots[5], record.clone()));
        let selected = SelectedCompute::from_mounted(
            program.clone(),
            DispatchInput {
                frame: key,
                device_epoch: frame.frame.device_epoch,
                batch,
                resources,
                samplers: vec![],
                values: Default::default(),
                groups,
            },
        )?;
        program.preflight_dispatch(&rec, &selected.input)?;
        // SAFETY: all inputs have producer writes and dependencies above.
        // The leased output is a distinct, write-only volume.
        let receipt = unsafe { program.record(&mut rec, &selected.input) }?;
        ensure!(
            receipt.key() == key
                && receipt.batch() == batch
                && receipt.groups() == groups
                && receipt.identity() == program.identity(),
            "CS57 receipt changed"
        );
        frame.state.committed_events.push(EventReceipt {
            segment: frame.frame.segment,
            site: 0x0384_8B30,
            program: Some(receipt.identity()),
            selected_shader: Some(program.clone()),
            raster_shader: None,
            accesses: selected.accesses,
            retained: vec![volume.lease.clone(), exposure.lease.clone()],
        });
        done = true;
        Ok(())
    })
    .map_err(|e| RecordingFailure(format!("{e:#}")))?;
    ensure!(done, "CS57 was not recorded");
    Ok(true)
}

#[derive(Debug)]
pub(super) struct RecordingFailure(String);
impl std::fmt::Display for RecordingFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PO-17 recording: {}", self.0)
    }
}
impl std::error::Error for RecordingFailure {}

struct Sites;
impl SiteRecorder for Sites {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        let image = services::job_env()?.image;
        if !po16::range157(&JobImage { image }, seq)? {
            return Ok(false);
        }
        match seq {
            99 => grid(ctx, frame, image),
            100 => draw(ctx, frame, image).map(|_| true),
            _ => anyhow::bail!("unexpected PO-17 row {seq}"),
        }
    }
}
pub(super) fn register_sites() -> Result<()> {
    chain::register_site("PO-17", &[99, 100], Arc::new(Sites))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_post::job30_tests::mock_frame;
    #[test]
    fn rejects_missing_or_truncated_backing() {
        let mut frame = mock_frame(0);
        let at = 0x100;
        let record = frame
            .cpu_records
            .entry(po16::site::CONSTANTS_157)
            .or_default();
        record.defined.push(at..at + 8);
        record.bytes.resize(at + 7, 0);
        assert!(captured(&frame, at).is_err());
        let record = frame
            .cpu_records
            .get_mut(&po16::site::CONSTANTS_157)
            .unwrap();
        record.bytes.push(0);
        assert!(captured(&frame, at).is_err());
        let record = frame
            .cpu_records
            .get_mut(&po16::site::CONSTANTS_157)
            .unwrap();
        record.bytes[at..at + 8].copy_from_slice(&0x10000u64.to_le_bytes());
        assert_eq!(captured(&frame, at).unwrap(), 0x10000);
        assert!(captured(&frame, 0xf8).is_err());
    }
    #[test]
    fn requires_current_draw_and_both_allocation_generations() {
        let mut frame = mock_frame(0);
        let a = frame.state.selected_primary.clone();
        let mut d = a.clone();
        d.publication.generation += 1;
        let f = a.facts.fact();
        let access = |role, requires_initialized| ResourceAccess {
            range: AccessRange::Image {
                image: f.image,
                allocation_generation: f.allocation_generation,
                range: f.view_range,
            },
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            original_path: None,
            slot: None,
            descriptor_binding: None,
            role,
            requires_initialized,
        };
        for (cell, view) in [
            (BlurCell::LocalExposureA, &a),
            (BlurCell::LocalExposureD, &d),
        ] {
            frame
                .state
                .inherited_blur_bindings
                .insert(cell.va(), view.clone());
        }
        assert!(require_draw(&frame, &a, &d).is_err());
        frame.state.committed_events.push(EventReceipt {
            segment: frame.frame.segment,
            site: 0x0384_8de9,
            program: None,
            selected_shader: None,
            raster_shader: None,
            accesses: vec![
                access(AccessRole::AttachmentLoad, true),
                access(AccessRole::AttachmentStore, false),
            ],
            retained: vec![],
        });
        assert!(require_draw(&frame, &a, &d).is_err());
        frame.state.committed_events[0].accesses[0].requires_initialized = false;
        require_draw(&frame, &a, &d).unwrap();
        d.publication.generation += 1;
        assert!(require_draw(&frame, &a, &d).is_err());
        frame.state.committed_events[0].segment.recording =
            sv_frame::FrameGeneration::synthetic(9, 11);
        assert!(produced(&frame, &a).is_err());
    }
}

#[cfg(test)]
#[test]
#[ignore = "reads the local PS5 FXDB"]
fn mounted_range157_programs() -> Result<()> {
    use crate::startup_native_pass_slots::{link_compute_stage, link_graphics_pass};
    use crate::startup_reader_draws::Table;
    use std::io::{Read, Seek, SeekFrom};
    use sv_effects::{
        startup_effect_db::{MountedMember, decode_mode_one},
        startup_effect_readiness::{EffectReadiness, PassStages},
    };
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0xe900dbf];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = Arc::new(
        decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("{e:?}"))?,
    );
    for name in ["BilateralGrid", "LocalExposure"] {
        let r = EffectReadiness::build_for_effect(db.clone(), false, name)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let e = r.effect(name).context("effect")?;
        let pass = e.pass(0, 0).context("pass")?;
        let slots = if name == "BilateralGrid" {
            vec![
                (0, Table::A, 8, 0xdaaf2ac8),
                (1, Table::B, 0, 0xe8676fc2),
                (1, Table::B, 4, 0x978fd5dd),
                (1, Table::B, 8, 0x8c7dcc95),
                (1, Table::D, 12, 0x65e2ff90),
                (1, Table::F, 16, 0xcf4e9150),
            ]
        } else {
            vec![
                (0, Table::A, 8, 0xdaaf2ac8),
                (1, Table::B, 0, 0x3f59fd49),
                (1, Table::B, 4, 0xd5b8a0fd),
            ]
        };
        let mut lookup = |_: u8, h: u32| {
            slots
                .iter()
                .position(|v| v.3 == h)
                .map_or(0, |i| 4 * (1 + i as u16))
        };
        let (linked, ids) = match pass.stages {
            PassStages::Compute(id) => {
                assert_eq!(id.ordinal, 57);
                (
                    link_compute_stage(&r, e, name, id, &mut lookup)?,
                    vec![(id, 6)],
                )
            }
            PassStages::Graphics {
                vertex,
                fragment: Some(ps),
                ..
            } => {
                let program = rec_postfx::PostfxProgram::LocalExposure.resolve(&r)?;
                assert_eq!((vertex, ps), (program.vertex, program.pixel));
                assert_eq!((vertex.ordinal, ps.ordinal), (523, 608));
                (
                    link_graphics_pass(&r, e, name, 0, &mut lookup)?,
                    vec![(vertex, 1), (ps, 2)],
                )
            }
            _ => anyhow::bail!("unexpected pass"),
        };
        for (i, (s, t, d, _)) in slots.into_iter().enumerate() {
            assert!(
                linked.keys().iter().any(|k| k.stage == s
                    && k.table == t
                    && k.dword == d
                    && k.slot == i as u16 + 1)
            );
        }
        for (id, count) in ids {
            let input = sv_shader::fxdb::pass_stage_input(&r, &pass.stages, id)?;
            let shader = sv_shader::lower(&input, &Default::default())?;
            assert_eq!(
                shader
                    .descriptors
                    .iter()
                    .filter(|d| d.source.user_sgpr != u16::MAX)
                    .count(),
                count
            );
        }
    }
    Ok(())
}
