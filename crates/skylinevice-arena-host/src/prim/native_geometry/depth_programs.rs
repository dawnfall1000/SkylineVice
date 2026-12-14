//! Prepare the mounted fast-launch stages for job 65. This only retains
//! shader programs and accounts for groups, without creating draw commands.
use super::depth_techniques::Packet;
use crate::native_geometry::{mesh_draw, mesh_route};
use crate::startup_effect_readiness::StageId;
use crate::vk_device::{self, EnabledShaderFeatures};
use anyhow::{Context, Result};
use ash::vk;
use std::{collections::BTreeMap, fmt::Write};

const MAX_FAILURE_STAGES: usize = 16;

#[derive(Default)]
pub(super) struct Summary {
    candidates: usize,
    prepared: usize,
    groups: u64,
    prepared_groups: u64,
    mismatches: usize,
    failed: usize,
    failures: BTreeMap<(u8, u32), (usize, String)>,
    omitted: usize,
}

impl Summary {
    fn count(&mut self, header: &mesh_draw::MeshletHeader, blocks: u32) -> u32 {
        let count = mesh_draw::group_count(header, blocks);
        self.candidates += 1;
        self.groups += u64::from(count.groups);
        self.mismatches += usize::from(!count.consistent);
        count.groups
    }

    fn failure(&mut self, stage: StageId, first: impl FnOnce() -> String) {
        self.failed += 1;
        let key = (stage.family, stage.ordinal);
        if self.failures.len() >= MAX_FAILURE_STAGES && !self.failures.contains_key(&key) {
            self.omitted += 1;
            return;
        }
        let entry = self
            .failures
            .entry(key)
            .or_insert_with(|| (0, first().chars().take(512).collect()));
        entry.0 += 1;
    }

    pub(super) fn describe(&self) -> String {
        let mut line = format!(
            "candidates={} prepared={} groups={} prepared_groups={} block_mismatches={} failed={} omitted_failures={}",
            self.candidates,
            self.prepared,
            self.groups,
            self.prepared_groups,
            self.mismatches,
            self.failed,
            self.omitted
        );
        for ((family, ordinal), (count, error)) in &self.failures {
            let _ = write!(
                line,
                " stage={family}-{ordinal} failures={count} first({error})"
            );
        }
        line
    }
}

fn renderer() -> Result<(vk::Device, EnabledShaderFeatures)> {
    let (device, enabled) = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard
            .as_ref()
            .context("missing renderer for depth mesh programs")?;
        (pool.device.handle(), pool.enabled_shader_features)
    };
    enabled.mesh_shader()?;
    Ok((device, enabled))
}

pub(super) fn prepare(packets: &mut [Packet]) -> Summary {
    prepare_mesh(packets, false)
}

pub(super) fn prepare_casters(packets: &mut [Packet]) -> Summary {
    prepare_mesh(packets, true)
}

fn prepare_mesh(packets: &mut [Packet], caster: bool) -> Summary {
    let mut stats = Summary::default();
    let mut device = None;
    for packet in packets {
        let Some(mesh) = &packet.mesh else { continue };
        let groups = stats.count(&mesh.header, mesh.blocks);
        let plan = &packet.plan;
        let result = match device.get_or_insert_with(renderer) {
            Ok((handle, enabled)) => {
                mesh_route::depth_program(*handle, *enabled, plan, packet.selector, packet.relative, caster)
            }
            Err(error) => Err(anyhow::anyhow!("{error:#}")),
        };
        packet.program = match result {
            Ok(program) => {
                stats.prepared += 1;
                stats.prepared_groups += u64::from(groups);
                Some(program)
            }
            Err(error) => {
                stats.failure(mesh.vertex_stage, || {
                    format!(
                        "{} pass={} selector={} relative={} fragment={:?} {error:#}",
                        plan.name,
                        plan.pass_ordinal,
                        packet.selector,
                        packet.relative,
                        mesh.fragment_stage
                    )
                });
                None
            }
        };
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_header_groups_even_when_wrapper_blocks_disagree() {
        let mut stats = Summary::default();
        let header = mesh_draw::MeshletHeader {
            count: 33,
            vertex_index_dwords: 0,
        };
        assert_eq!(stats.count(&header, 2), 33);
        assert_eq!(stats.count(&header, 1), 33);
        assert_eq!(
            (stats.candidates, stats.groups, stats.mismatches),
            (2, 66, 1)
        );
    }

    #[test]
    fn failures_are_bounded_and_keep_first_evidence_per_stage() {
        let mut stats = Summary::default();
        let stage = |ordinal| StageId { family: 0, ordinal };
        stats.failure(stage(0), || "original".into());
        for i in 1..=MAX_FAILURE_STAGES {
            stats.failure(stage(i as u32), || "x".repeat(900));
        }
        stats.failure(stage(0), || panic!("duplicate diagnostic"));
        assert_eq!(stats.failed, MAX_FAILURE_STAGES + 2);
        assert_eq!(stats.omitted, 1);
        assert_eq!(stats.failures.len(), MAX_FAILURE_STAGES);
        assert_eq!(stats.failures[&(0, 1)].1.len(), 512);
        assert!(
            stats
                .describe()
                .contains("stage=0-0 failures=2 first(original)")
        );
    }
}
