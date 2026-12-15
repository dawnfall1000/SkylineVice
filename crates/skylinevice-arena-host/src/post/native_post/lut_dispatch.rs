//! PO-16 row 94. The nine calls share a recording and have independent destinations.
use super::{
    ComputeProgram, LutBake, LutRecordingFailure, ResolvedBake, RowReport, groups, lut_images,
    lut_record,
    lut_slots::{Binding, Source},
};
use crate::native_mainview::{job, services};
use crate::native_post::{compute::DispatchInput, frame_contract::FrameKey, po16::LUT_CALLS};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::HashSet,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
};
use sv_frame::frame_graph::JobCtx;
use sv_prim::startup_reader_chokes::Recording;

static NEXT_BATCH: AtomicU64 = AtomicU64::new(1);

struct Call<'a> {
    bake: &'a LutBake,
    program: &'a Arc<ComputeProgram>,
    images: &'a ResolvedBake,
    bindings: &'a [Binding],
}

fn unique_outputs(outputs: &[vk::Image], samples: &[vk::Image]) -> Result<()> {
    let mut seen = HashSet::new();
    for &image in outputs {
        ensure!(
            image != vk::Image::null() && seen.insert(image),
            "missing or repeated LUT target {image:?}"
        );
        ensure!(
            !samples.contains(&image),
            "LUT target {image:?} aliases a sampled layer"
        );
    }
    Ok(())
}

fn calls(image: usize, report: &RowReport) -> Result<Vec<Call<'_>>> {
    let n = LUT_CALLS.len();
    ensure!(
        report.bakes.len() == n && report.programs.len() == n && report.resolved.len() == n,
        "incomplete row 94 LUT calls"
    );
    let mut calls = Vec::with_capacity(n);
    let mut outputs = Vec::with_capacity(n);
    let mut samples = Vec::new();
    for (i, &(site, _, cell, s1)) in LUT_CALLS.iter().enumerate() {
        let bake = &report.bakes[i];
        ensure!(
            bake.call.site == site
                && bake.call.target_cell == cell
                && bake.call.s1 == s1
                && bake.selection.compute
                && bake.call.edge == 33
                && groups(bake.call.edge) == [5, 5, 33],
            "unexpected LUT call at {site:08X}"
        );
        let program = report.programs[i]
            .as_ref()
            .with_context(|| format!("{site:08X} missing LUT program"))?;
        let images = report.resolved[i]
            .as_ref()
            .with_context(|| format!("{site:08X} missing LUT images"))?;
        let bindings = images
            .bindings
            .as_deref()
            .with_context(|| format!("{site:08X} unresolved LUT slots"))?;
        let id = program.identity();
        ensure!(
            matches!(id.stage.ordinal, 952 | 955 | 957) && id.workgroup == [8, 8, 1],
            "{site:08X} unverified LUT write geometry {id:?}"
        );
        ensure!(
            program.dynamic_samplers().is_empty() && program.value_dwords().is_empty(),
            "{site:08X} unbound LUT samplers {:?} or scalar words {:?}",
            program.dynamic_samplers(),
            program.value_dwords()
        );
        let mut targets = 0;
        let mut records = 0;
        for &(key, source) in bindings {
            match source {
                Source::Target => {
                    ensure!(
                        program.storage_write_only(key),
                        "{site:08X} LUT target {key:?} requires prior contents"
                    );
                    outputs.push(images.target.image);
                    targets += 1;
                }
                Source::Layer(index) => {
                    let sample = &images.layers.get(index).context("missing LUT layer")?.2;
                    ensure!(
                        sample.txd_upload.is_some(),
                        "{site:08X} missing upload point for {key:?}"
                    );
                    samples.push(sample.image);
                }
                Source::Record => records += 1,
            }
        }
        ensure!(
            targets == 1 && records == 1,
            "{site:08X} LUT targets={targets} records={records}"
        );
        calls.push(Call {
            bake,
            program,
            images,
            bindings,
        });
    }
    unique_outputs(&outputs, &samples)?;
    let points = report.txd_upload_points()?;
    if !points.is_empty() {
        let progress =
            sv_vkcore::vk_device::try_upload_progress(&points)?.context("LUT upload queue busy")?;
        ensure!(
            progress.submitted == points.len() && progress.completed == points.len(),
            "LUT uploads completed {} of {}",
            progress.completed,
            points.len()
        );
    }
    // A missing producer must be detected before discarding any destination.
    for call in &calls {
        lut_images::validate_source(image, &call.images.target, true)?;
        let bound = call.bake.bound();
        for &(_, source) in call.bindings {
            if let Source::Layer(index) = source {
                let (j, raw, sample) = &call.images.layers[index];
                if let Some(point) = sample.txd_upload {
                    // The upload receipts above are complete. Recheck the exact
                    // publication before importing its original queue state.
                    let tex = bound.get(index).context("missing mounted LUT layer")?;
                    ensure!((tex.j, tex.slot) == (*j, *raw), "LUT publication order changed");
                    let (_, lease) = super::STARTUP_TXD_VIEWS
                        .acquire_published(tex.texture, tex.view, tex.token)
                        .context("retired LUT dictionary publication")?;
                    ensure!(lease.resource().upload_point() == point
                        && lease.resource().image() == sample.image && lease.view() == sample.view,
                        "LUT dictionary allocation changed");
                    lease.track_completed_volume(image)?;
                }
                lut_images::validate_source(image, sample, false)?;
            }
        }
    }
    Ok(calls)
}

pub(in crate::native_post) fn dispatch(
    ctx: &mut JobCtx<'_>,
    image: usize,
    frame: FrameKey,
    report: &RowReport,
) -> Result<()> {
    ensure!(services::job_env()?.image == image, "LUT job image changed");
    let calls = calls(image, report)?;
    let (_, ring) = job::services(ctx).context("no job ring for LUT records")?;
    let key = frame.segment.recording;
    ring.enter_frame(key);
    let mut records = Vec::with_capacity(calls.len());
    for call in &calls {
        let batch = NEXT_BATCH
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .map_err(|_| anyhow::anyhow!("LUT batch counter exhausted"))?;
        let record = lut_record::publish(ring, &call.bake.record, batch)?;
        records.push(record);
    }
    let mut started = false;
    let mut recorded = 0;
    let result = services::with_job_recording(&mut |rec| {
        ensure!(
            !started && rec.key == Some(key) && rec.frame == key.generation(),
            "LUT recording frame changed"
        );
        // Job sites close their own rendering scopes. As in live_env::record, the
        // parent flag describes rendering capability, not a live rendering scope.
        let mut rec = Recording {
            device: rec.device,
            command: rec.command,
            frame: rec.frame,
            key: rec.key,
            dynamic_rendering: false,
            retain: &mut *rec.retain,
        };
        started = true;
        let mut inputs = Vec::with_capacity(calls.len());
        for (call, record) in calls.iter().zip(&records) {
            let batch = record.batch;
            let mut resources = Vec::with_capacity(call.bindings.len());
            for &(slot, source) in call.bindings {
                let snapshot = match source {
                    Source::Record => record.clone(),
                    Source::Target => {
                        lut_images::snapshot(&mut rec, image, &call.images.target, batch, true)?
                    }
                    Source::Layer(i) => lut_images::snapshot(
                        &mut rec,
                        image,
                        &call.images.layers[i].2,
                        batch,
                        false,
                    )?,
                };
                resources.push((slot, snapshot));
            }
            inputs.push(DispatchInput {
                frame: key,
                device_epoch: frame.device_epoch,
                batch,
                resources,
                samplers: Vec::new(),
                values: Default::default(),
                groups: groups(call.bake.call.edge),
            });
        }
        for (call, input) in calls.iter().zip(&inputs) {
            call.program
                .preflight_dispatch(&rec, input)
                .with_context(|| format!("LUT {:08X} admission", call.bake.call.site))?;
        }
        for (call, input) in calls.iter().zip(&inputs) {
            // SAFETY: this job owns the primary recording. Every write is to a
            // distinct bank volume, sampled images are read-only and disjoint
            // from those outputs. Each host-written slice is exclusive to its
            // dispatch, then retires with the ring without further accesses.
            let receipt = unsafe { call.program.record(&mut rec, input) }
                .with_context(|| format!("LUT {:08X} dispatch", call.bake.call.site))?;
            ensure!(
                receipt.key() == key
                    && receipt.device_epoch() == frame.device_epoch
                    && receipt.batch() == input.batch
                    && receipt.groups() == input.groups
                    && receipt.identity() == call.program.identity(),
                "LUT {:08X} dispatch receipt mismatch",
                call.bake.call.site
            );
            recorded += 1;
        }
        Ok(())
    });
    if let Err(error) = result {
        if started {
            return Err(LutRecordingFailure(format!(
                "{recorded} of {} encoded: {error:#}",
                calls.len()
            ))
            .into());
        }
        return Err(error);
    }
    ensure!(
        recorded == calls.len(),
        "LUT recording callback did not run"
    );
    sv_core::startup_guard_log::observe_once(
        "PO-16 LUT dispatches recorded",
        frame.device_epoch,
        || {
            let stages: Vec<_> = calls
                .iter()
                .map(|c| c.program.identity().stage.ordinal)
                .collect();
            format!(
                "row 94 frame={key:?} recorded={recorded} groups=[5,5,33] stages={stages:?} submission pending"
            )
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn lut_outputs_are_distinct_from_each_other_and_all_sampled_inputs() {
        let [a, b, c] = [1, 2, 3].map(vk::Image::from_raw);
        assert!(unique_outputs(&[a, b], &[c, c]).is_ok());
        assert!(unique_outputs(&[a, a], &[c]).is_err());
        assert!(unique_outputs(&[a, b], &[c, a]).is_err());
        assert!(unique_outputs(&[vk::Image::null()], &[]).is_err());
    }
}
