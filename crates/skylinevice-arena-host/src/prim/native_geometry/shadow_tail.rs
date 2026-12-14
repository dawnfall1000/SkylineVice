//! Execute the surviving mode 4 visits after the ordinary prefix. One
//! selection owns the state change, while each bin owns its indirect call.
use super::{
    TitleMemory, depth_bindings::ShadowBins, depth_fixed, depth_materials::ExecutionPlan,
    depth_pipeline, draw_break, shadow_draw, shadow_roots,
};
use crate::native_geometry::{mesh_route, world_material::FixedState};
use crate::startup_reader_chokes::NativeBinding;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

fn complete(bins: &ShadowBins, count: u32) -> Result<()> {
    ensure!(
        bins.input_errors.is_empty(),
        "inputs {:?}",
        bins.input_errors
    );
    ensure!(
        bins.link.misses.is_empty()
            && bins.plan.owner_claims.is_empty()
            && bins.program.pass.required_zero_user_bits.is_empty()
            && bins.material_offset == Some(0),
        "unresolved shadow layout"
    );
    ensure!(
        count != 0 && bins.commands.len() == count as usize && bins.pushes.len() == count as usize,
        "incomplete shadow bin range"
    );
    let active = bins.plan.bindings.iter().filter(|b| b.immutable.is_none());
    ensure!(
        active.clone().count() == bins.writes.len(),
        "incomplete descriptor set"
    );
    for row in active {
        ensure!(
            bins.writes
                .iter()
                .filter(|w| w.set == 0 && w.binding == row.binding && w.ty == row.ty)
                .count()
                == 1,
            "missing or duplicated binding {}",
            row.binding
        );
    }
    Ok(())
}

pub(super) fn record(
    mem: &dyn TitleMemory,
    image: usize,
    command: vk::CommandBuffer,
    target: &(u64, NativeBinding),
    raw: [f32; 6],
    fixed: &mut FixedState,
    plan: &ExecutionPlan,
) -> Result<usize> {
    let (device, enabled) = depth_pipeline::renderer()?;
    let mut draws = 0;
    for hit in &plan.hits {
        let Some(exec) = &hit.execution else { continue };
        for pass in &exec.passes {
            let Ok((material, _)) = &pass.material else {
                continue;
            };
            depth_fixed::advance(fixed, &material.fixed);
            let Some(Ok(bins)) = &pass.bins else { continue };
            let prepared = (|| -> Result<_> {
                complete(bins, hit.blocks)?;
                let roots = shadow_roots::selected(mem, image, hit.item, bins)?;
                // SAFETY: this is the current title's renderer and the state
                // is inherited in pass order from the same cascade list.
                let state = unsafe {
                    crate::startup_reader_pipelines::interner_state_from_ids(
                        image,
                        fixed.color.context("color")?,
                        fixed.depth.context("depth")?,
                        fixed.raster.context("raster")?,
                        u64::MAX,
                        fixed.stencil.context("reference")?,
                        [1f32.to_bits(); 4],
                    )?
                };
                let pipeline = mesh_route::cascade_pipeline(
                    &device,
                    enabled,
                    &bins.program,
                    &bins.plan,
                    state,
                    std::slice::from_ref(target),
                )?;
                Ok((pipeline, roots))
            })();
            let (pipeline, roots) = match prepared {
                Ok(ready) => ready,
                Err(error) if error.is::<vk::Result>() => return Err(error),
                Err(error) => {
                    draw_break::skipped(
                        "cascade skipped indirect draw",
                        (material.pass, hit.item.source_index),
                        || {
                            format!(
                                "{} pass={} proxy={:#x} first={} count={} {error:#}",
                                material.name,
                                material.pass_ordinal,
                                hit.item.proxy,
                                hit.first,
                                hit.blocks
                            )
                        },
                    );
                    continue;
                }
            };
            // CS674 publishes a compute-write to all-command-read dependency.
            // Require its exact covered interval and bank on this primary.
            let current = crate::startup_compute_items::tessellation_indirect(
                image, bins.frame, command, hit.first, hit.blocks,
            )?;
            ensure!(
                Arc::ptr_eq(&current, &bins.indirect),
                "shadow indirect bank changed"
            );
            draws += shadow_draw::record(image, command, target, raw, bins, pipeline, &roots)?;
        }
    }
    Ok(draws)
}
