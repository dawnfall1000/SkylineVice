//! Job 65 depth-only pipeline preparation. No rendering scope or submission.
use super::{depth_target::Target, depth_techniques::Packet};
use crate::native_geometry::{mesh_route, world_material::FixedState};
use crate::startup_reader_pipelines::interner_state_from_ids;
use crate::vk_device::{self, EnabledShaderFeatures};
use anyhow::{Context, Result};
use ash::{Device, vk};
use std::collections::{BTreeMap, HashSet};

fn ids(fixed: Option<FixedState>) -> std::result::Result<(u16, u16, u8, u32), &'static str> {
    let state = fixed.ok_or("fixed state")?;
    Ok((
        state.color.ok_or("color id")?,
        state.depth.ok_or("depth id")?,
        state.raster.ok_or("raster id")?,
        state.stencil.ok_or("stencil reference")?,
    ))
}

pub(super) fn renderer() -> Result<(Device, EnabledShaderFeatures)> {
    let guard = vk_device::lock_renderer_pool()?;
    let pool = guard
        .as_ref()
        .context("missing renderer for depth pipelines")?;
    Ok((pool.device.clone(), pool.enabled_shader_features))
}

#[derive(Default)]
pub(super) struct Summary {
    prepared: usize,
    handles: HashSet<vk::Pipeline>,
    missing: BTreeMap<&'static str, usize>,
    failed: usize,
    failures: BTreeMap<String, usize>,
}

impl Summary {
    fn missing(&mut self, reason: &'static str) {
        *self.missing.entry(reason).or_default() += 1;
    }

    fn failure(&mut self, error: &anyhow::Error) {
        self.failed += 1;
        let message: String = format!("{error:#}").chars().take(512).collect();
        if self.failures.len() < 8 || self.failures.contains_key(&message) {
            *self.failures.entry(message).or_default() += 1;
        }
    }

    pub(super) fn describe(&self) -> String {
        format!(
            "prepared={} distinct_handles={} missing={} reasons={:?} failed={} failures={:?}",
            self.prepared,
            self.handles.len(),
            self.missing.values().sum::<usize>(),
            self.missing,
            self.failed,
            self.failures
        )
    }
}

pub(super) fn prepare(target: Option<&Target>, packets: &mut [Packet]) -> Summary {
    let mut summary = Summary::default();
    let format = target.map(|t| t.target.binding().format);
    let image = sv_core::startup_core_win32::title_image().map(|(base, _)| base);
    let mut renderer_state = None;
    for packet in packets {
        packet.pipeline = None;
        let Some(format) = format else {
            summary.missing("depth target");
            continue;
        };
        let Some(program) = &packet.program else {
            summary.missing("mesh program");
            continue;
        };
        let Some(storage) = &packet.storage else {
            summary.missing("storage bindings");
            continue;
        };
        let (color, depth, raster, reference) = match ids(packet.fixed) {
            Ok(ids) => ids,
            Err(reason) => {
                summary.missing(reason);
                continue;
            }
        };
        if image != Some(packet.plan.image) {
            summary.missing("matching live image");
            continue;
        }
        // Release the pool before entering the shared mesh pipeline cache.
        let (device, enabled) = match renderer_state.get_or_insert_with(renderer) {
            Ok(pair) => pair,
            Err(error) => {
                summary.failure(error);
                continue;
            }
        };
        // SAFETY: the material plan's image is the executing title, and the
        // interner validates ids before reading the live pools. 01200F14/F82
        // establish unit blend constants and the full context write mask.
        let state = unsafe {
            interner_state_from_ids(
                packet.plan.image,
                color,
                depth,
                raster,
                u64::MAX,
                reference,
                [1.0f32.to_bits(); 4],
            )
        };
        match state.and_then(|state| {
            mesh_route::depth_pipeline(device, *enabled, program, &storage.plan, &storage.writes, state, format)
        }) {
            Ok(pipeline) => {
                summary.prepared += 1;
                summary.handles.insert(pipeline.pipeline);
                packet.pipeline = Some(pipeline);
            }
            Err(error) => summary.failure(&error),
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_inputs_preserve_zero_ids_and_reject_each_missing_field() {
        let state = FixedState {
            color: Some(0),
            depth: Some(0x101),
            raster: Some(0),
            stencil: Some(0),
        };
        assert_eq!(ids(Some(state)), Ok((0, 0x101, 0, 0)));
        assert_eq!(ids(None), Err("fixed state"));
        for partial in [
            FixedState {
                color: None,
                ..state
            },
            FixedState {
                depth: None,
                ..state
            },
            FixedState {
                raster: None,
                ..state
            },
            FixedState {
                stencil: None,
                ..state
            },
        ] {
            assert!(ids(Some(partial)).is_err());
        }
    }

    #[test]
    fn failed_pipeline_examples_are_bounded_and_counts_are_exact() {
        let mut summary = Summary::default();
        for i in 0..10 {
            summary.failure(&anyhow::anyhow!("pipeline {i}"));
        }
        summary.failure(&anyhow::anyhow!("pipeline 0"));
        summary.missing("storage bindings");
        assert_eq!(summary.failures.len(), 8);
        assert_eq!(summary.failures["pipeline 0"], 2);
        assert_eq!(summary.failed, 11);
        assert!(summary.describe().contains("missing=1"));
    }
}
