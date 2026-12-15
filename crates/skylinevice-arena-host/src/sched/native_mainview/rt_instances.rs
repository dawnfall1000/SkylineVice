//! Primary model instances. Keep the queue identity separate from Vulkan's
//! dense custom index. A repeated model can have many independent placements.
use super::super::super::{
    rt_instance_mask::{instance_mask, placement_mask},
    rt_layers::Layers,
    rt_placements::IdSource,
};
use super::{Batch, Models};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use sv_frame::startup_frame_commands::FrameGeneration;
use sv_rt::startup_rt_scene::{Bottoms, SceneInstance};

#[derive(Debug)]
struct Hit {
    queue: u32,
    placement: u32,
    source: IdSource,
    layout: u32,
    layers: u64,
    transition: bool,
    child: Option<(u32, u32)>,
}

fn direct_mask(kind: u8, flags: u64, token: u32, enabled: bool) -> u8 {
    // 063F6350 mode zero call to 06411A80, then 00193531.
    let default = if kind == 1 { 0x80 } else { 0x60 };
    instance_mask(enabled, token, placement_mask(flags as u32, default))
}

fn admitted(current: &mut u32, capacity: u32, requested: u64, source: IdSource) -> bool {
    // 001932E5..332E before per-layer saturation.
    if *current == capacity || requested == 0 || matches!(source, IdSource::Object(u16::MAX)) {
        return false;
    }
    *current += 1;
    true
}

pub(in super::super::super) struct Primary {
    instances: Vec<SceneInstance>,
    hits: Arc<Vec<Hit>>,
}

impl Models {
    pub(in super::super::super) fn select_primary(
        &self,
        m: &dyn TitleMemory,
        scene: usize,
        batch: &Batch,
        layers: &mut Layers,
        components_without_draws: bool,
        complete_groups: Option<usize>,
    ) -> Result<Primary> {
        // Instances with raster input errors are not in the primary rows; they are omitted by
        // name at the scene (rt_frame `work`), the others are selected.
        if !batch.errors.is_empty() {
            sv_core::startup_guard_log::observe_once("RT raster input errors omitted", scene as u64, || {
                format!("scene {scene:#x}: raster input errors {:?} (instances omitted)", batch.errors)
            });
        }
        ensure!(
            batch
                .placements
                .values()
                .all(|g| g.routes.expanded.is_empty()),
            "RT expanded geometry pending"
        );
        let capacity = m.u32_at(scene + 0x20)?;
        let mut current = m.u32_at(scene + 0x24)?;
        ensure!(
            current <= capacity,
            "RT instance count {current} exceeds {capacity}"
        );
        let enabled = m.u8_at(scene + 0xe8)? != 0;
        let object_ids = m.u8_at(scene + 0xe9)? & 1 != 0;
        let mut instances = Vec::new();
        let mut hits = Vec::new();
        for &(index, layout) in &self.bindings {
            let draw = &batch.draws[index];
            let item = draw.instance;
            let requested = (item.flags >> 17) & 0x7_ffff_ffff;
            let geometry = self.builds[layout].geometry().key;
            let material = u32::try_from(layout)?;
            let mut append = |source, placement, rows, mask, bits, transition| -> Result<()> {
                if !admitted(&mut current, capacity, requested, source) {
                    return Ok(());
                }
                let id = u32::try_from(hits.len())?;
                let accepted = layers.admit(if bits == 0 { requested } else { bits });
                hits.push(Hit {
                    queue: item.ordinal,
                    placement,
                    source,
                    layout: material,
                    layers: accepted,
                    transition,
                    child: draw.level_child,
                });
                instances.push(SceneInstance {
                    geometry,
                    rows,
                    id,
                    mask,
                    flags: ash::vk::GeometryInstanceFlagsKHR::empty(),
                    material,
                });
                Ok(())
            };
            if matches!(item.kind, 6 | 27) {
                let group = batch
                    .placements
                    .get(&item.ordinal)
                    .context("missing RT group")?;
                for selected in &group.distance_layers {
                    let p = &group.placements[selected.index];
                    append(
                        group.ids,
                        p.ordinal,
                        p.rows,
                        selected.mask,
                        selected.layers,
                        selected.transition,
                    )?;
                }
            } else {
                ensure!(item.kind != 9, "RT secondary placement required");
                let source = if object_ids {
                    IdSource::Object(m.u16_at(super::super::field(item.object, 0x12e)?)?)
                } else {
                    IdSource::Queue(item.token as u32)
                };
                append(
                    source,
                    0,
                    draw.base.context("missing model matrix")?,
                    direct_mask(item.kind, item.flags, item.token as u32, enabled),
                    requested,
                    false,
                )?;
            }
        }
        // Model geometry can be present without any selected placements.
        // Every queue ordinal must have completed its group walk. Missing
        // groups, expanded work, capacity failures and rejected models fail.
        let no_lods = components_without_draws && batch.draws.is_empty()
            && batch.primary.is_empty() && batch.placements.is_empty();
        let culled = all_groups_culled(complete_groups, self.culled,
            batch.placements.values().map(|g| g.distance_layers.len()));
        let empty = (no_lods || culled)
            && current == 0
            && batch.failed.is_empty()
            && self.builds.is_empty()
            && self.bindings.is_empty()
            && self.rejected.is_empty();
        ensure!(
            !instances.is_empty() || empty,
            "RT primary list empty at {current}/{capacity} object_ids={object_ids} (no_lods={no_lods} culled={culled}/{} expected={complete_groups:?} selections={:?} failed={} builds={} bindings={} rejected={} draws={} primary_rows={})",
            self.culled,
            batch.placements.values().map(|g| g.distance_layers.len()).collect::<Vec<_>>(),
            batch.failed.len(), self.builds.len(), self.bindings.len(), self.rejected.len(),
            batch.draws.len(), batch.primary.len()
        );
        Ok(Primary {
            instances,
            hits: Arc::new(hits),
        })
    }
}

fn all_groups_culled(expected: Option<usize>, culled: usize, mut selections: impl ExactSizeIterator<Item = usize>) -> bool {
    // live3d scene 1: one group culled and no placement left at all (`culled=1`, no selections):
    // the walk produced nothing visible, an empty primary list, not a failure.
    // live3l scene 1: one placement whose distance-layer selection chose nothing (`selections=[0]`,
    // `culled=1`, no complete-group count): every placement selected zero layers, so the
    // 001932E5 admission loop emits no instance, as stock. Unresolved selection work is refused
    // separately (rt_frame `work`), failed/rejected/build state by the caller.
    let _ = expected;
    culled != 0 && selections.all(|count| count == 0)
}

#[test]
fn rt_frame_fully_culled_groups_require_all_placements() {
    assert!(all_groups_culled(Some(1), 1, [0].into_iter()));
    assert!(all_groups_culled(Some(2), 1, [0].into_iter()));
    assert!(all_groups_culled(None, 1, [0].into_iter()));
    assert!(!all_groups_culled(Some(2), 1, [0, 1].into_iter()));
    assert!(all_groups_culled(None, 1, std::iter::empty()));
    assert!(!all_groups_culled(None, 0, std::iter::empty()));
    assert!(!all_groups_culled(Some(1), 0, [0].into_iter()));
}

impl Primary {
    pub(in super::super::super) fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    pub(in super::super::super) fn record(
        &self,
        scene_index: usize,
        generation: FrameGeneration,
        bottoms: Bottoms,
    ) -> Result<usize> {
        let count = self.instances.len();
        ensure!(count != 0, "cannot record an empty RT primary");
        let lease = crate::startup_output::finish_job_rt_models(
            scene_index,
            generation,
            bottoms,
            &self.instances,
            self.hits.clone(),
        )?;
        ensure!(
            lease.instance_count as usize == count,
            "RT primary count mismatch"
        );
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_defaults_overrides_and_token_order() {
        assert_eq!(direct_mask(1, 0, 0, false), 0x80);
        assert_eq!(direct_mask(26, 0, 0, false), 0x60);
        assert_eq!(direct_mask(1, 0x40, 0, false), 1);
        assert_eq!(direct_mask(26, 0x2000, 0, true), 0xff);
    }
    #[test]
    fn invalid_source_and_empty_request_do_not_spend_capacity() {
        let mut n = 1;
        assert!(!admitted(&mut n, 2, 1, IdSource::Object(u16::MAX)));
        assert!(!admitted(&mut n, 2, 0, IdSource::Queue(0)));
        assert!(admitted(&mut n, 2, 1 << 34, IdSource::Queue(0)));
        assert!(!admitted(&mut n, 2, 1, IdSource::Object(0)));
        assert_eq!(n, 2);
    }
}
