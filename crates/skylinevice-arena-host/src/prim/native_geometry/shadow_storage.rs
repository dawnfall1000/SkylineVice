//! Resolve the remaining pass 23 inputs while the ordinary proxy still owns
//! the active cascade camera, terrain item and graphics publications.
use super::super::{depth_bindings::ShadowBins, depth_materials::ExecutionPlan};
use super::*;
use crate::native_geometry::{terrain_item, world_material::MaterialOp};
use crate::native_mainview::{job, services};
use crate::startup_native_pass_slots::engine_semantic_id;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};

fn page(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    image: usize,
    frame: FrameGeneration,
    slot: u16,
) -> Result<BufferSlice> {
    let active =
        sv_frame::thread_render_state::current().context("missing shadow terrain context")?;
    let row = terrain_item::shadow_constants(mem, image, active, slot)?;
    let uploads = job::upload_depth_material_rows(ctx, frame, &[row])?;
    let [receipt] = uploads.as_slice() else {
        bail!("missing terrain page upload")
    };
    ensure!(
        receipt.generation != 0 && receipt.range == row.len() as u64,
        "invalid shadow page upload"
    );
    Ok(receipt.buffer_slice())
}

fn resolve(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    image: usize,
    projection: Option<&DepthProjection>,
    camera: usize,
    proxy: usize,
    ops: &[MaterialOp],
    bins: &mut ShadowBins,
) -> Result<()> {
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(bins.frame) && rec.command == bins.command,
            "VS5146 frame or command changed"
        );
        Ok(())
    })?;
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: the live device owner supplies this physical handle.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let mut pair = None;
    let mut strides = BTreeMap::new();
    for original in [1, 5, 8, 10, 12, 13, 16, 15, 17, 18, 19] {
        let result = (|| -> Result<DescriptorWrite> {
            let (b, key) = shadow_slots::destination(&bins.plan, original, |class, hash| {
                engine_semantic_id(image, class, hash)
            })?;
            ensure!(
                !bins.writes.iter().any(|w| w.binding == b.binding),
                "duplicate shadow write {}",
                b.binding
            );
            let slice = match original {
                1 | 5 => shadow_camera::resolve(
                    ctx,
                    mem,
                    bins.frame,
                    projection.context("missing cascade projection")?,
                    camera,
                    proxy,
                    original,
                    key,
                )?,
                8 => page(ctx, mem, image, bins.frame, key.slot)?,
                10 | 12 | 13 | 16 => {
                    shadow_rows::resolve(ctx, mem, bins.frame, ops, original, key)?
                }
                15 | 17..=19 => {
                    // The four sampled images share the same top-down pair.
                    ensure!(key.table == Table::B, "expected shadow texture");
                    return cascade_inputs::shared_bound(
                        mem,
                        bins.frame,
                        ctx,
                        image,
                        b,
                        key,
                        &mut pair,
                        &mut strides,
                        &limits,
                        None,
                        None,
                        || Ok(false),
                    );
                }
                _ => unreachable!(),
            };
            cascade_inputs::buffer(b, slice, &limits)
        })();
        match result {
            Ok(write) => bins.writes.push(write),
            Err(error) => bins
                .input_errors
                .push(format!("VS5146 b{original} {error:#}")),
        }
    }
    Ok(())
}

pub(in crate::native_geometry::depth_lists) fn prepare(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    image: usize,
    projection: Option<&DepthProjection>,
    camera: usize,
    tail: &mut ExecutionPlan,
) {
    for hit in &mut tail.hits {
        let Some(exec) = &mut hit.execution else {
            continue;
        };
        for pass in &mut exec.passes {
            let (Ok((material, _)), Some(Ok(bins))) = (&pass.material, &mut pass.bins) else {
                continue;
            };
            if let Err(error) = resolve(
                ctx,
                mem,
                image,
                projection,
                camera,
                hit.item.proxy,
                &material.ops,
                bins,
            ) {
                bins.input_errors
                    .push(format!("VS5146 resources {error:#}"));
            }
        }
    }
}
