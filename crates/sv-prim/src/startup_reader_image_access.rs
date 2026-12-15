//! Exact compute-view preparation. GPU-free tests; exercised by the director.
use ash::vk;
#[cfg(test)]
use ash::vk::Handle;
use sv_frame::resource_access::{AccessState, Want};

use anyhow::{Result, ensure};
use std::collections::HashMap;
use sv_frame::resource_access::{
    AspectClass, PlannedBarrier, Rect, SubRange, SubresourceTracker, TrackerError,
};

pub(super) fn sampled_state() -> AccessState {
    AccessState {
        layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_SAMPLED_READ,
    }
}

pub(super) fn storage_state() -> AccessState {
    AccessState {
        layout: vk::ImageLayout::GENERAL,
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
    }
}

pub(crate) fn resolve_range(
    mut r: vk::ImageSubresourceRange,
    dims: (u32, u32),
) -> Result<vk::ImageSubresourceRange> {
    ensure!(
        dims.0 > 0 && dims.1 > 0,
        "compute image has empty backing dimensions"
    );
    if r.level_count == vk::REMAINING_MIP_LEVELS {
        r.level_count = dims
            .0
            .checked_sub(r.base_mip_level)
            .ok_or_else(|| anyhow::anyhow!("compute view mip base"))?;
    }
    if r.layer_count == vk::REMAINING_ARRAY_LAYERS {
        r.layer_count = dims
            .1
            .checked_sub(r.base_array_layer)
            .ok_or_else(|| anyhow::anyhow!("compute view layer base"))?;
    }
    let selected = rect(r)?;
    ensure!(
        selected.end_mip() <= dims.0 && selected.end_layer() <= dims.1,
        "compute view exceeds its backing dimensions"
    );
    Ok(r)
}

pub(crate) fn rect(r: vk::ImageSubresourceRange) -> Result<SubRange> {
    ensure!(
        r.level_count > 0
            && r.layer_count > 0
            && r.level_count != vk::REMAINING_MIP_LEVELS
            && r.layer_count != vk::REMAINING_ARRAY_LAYERS,
        "compute view needs resolved finite mip/layer counts"
    );
    ensure!(
        r.base_mip_level.checked_add(r.level_count).is_some()
            && r.base_array_layer.checked_add(r.layer_count).is_some(),
        "compute view range overflow"
    );
    ensure!(
        !r.aspect_mask.is_empty()
            && (r.aspect_mask
                & !(vk::ImageAspectFlags::COLOR
                    | vk::ImageAspectFlags::DEPTH
                    | vk::ImageAspectFlags::STENCIL))
                .is_empty(),
        "compute view has unsupported aspects"
    );
    Ok(SubRange {
        mip0: r.base_mip_level,
        mips: r.level_count,
        layer0: r.base_array_layer,
        layers: r.layer_count,
        aspect: if r.aspect_mask == vk::ImageAspectFlags::COLOR {
            AspectClass::Color
        } else {
            AspectClass::DepthStencil
        },
    })
}

fn intersection(a: SubRange, b: SubRange) -> Option<SubRange> {
    let mip0 = a.mip0.max(b.mip0);
    let layer0 = a.layer0.max(b.layer0);
    let end_mip = a.end_mip().min(b.end_mip());
    let end_layer = a.end_layer().min(b.end_layer());
    (mip0 < end_mip && layer0 < end_layer).then(|| SubRange {
        mip0,
        mips: end_mip - mip0,
        layer0,
        layers: end_layer - layer0,
        aspect: a.aspect,
    })
}

#[derive(Clone, Copy)]
pub(crate) struct ViewUse {
    pub image: vk::Image,
    pub range: vk::ImageSubresourceRange,
    pub sampled: bool,
    pub storage: bool,
}

pub(crate) struct ComputeRegion {
    pub source: usize,
    pub range: vk::ImageSubresourceRange,
    pub state: AccessState,
    pub sampled: bool,
}

pub(crate) struct ComputePlan {
    pub general: Vec<bool>,
    pub regions: Vec<ComputeRegion>,
}

/// One descriptor has one layout for its entire view. Propagate GENERAL through
/// overlapping view components, but never turn a sampled access into storage.
/// Partition at view boundaries so each subresource gets the union of actual uses.
pub(crate) fn compute_plan(views: &[ViewUse]) -> Result<ComputePlan> {
    let ranges: Vec<_> = views.iter().map(|v| rect(v.range)).collect::<Result<_>>()?;
    let overlaps = |i: usize, j: usize| {
        views[i].image == views[j].image
            && views[i]
                .range
                .aspect_mask
                .intersects(views[j].range.aspect_mask)
            && intersection(ranges[i], ranges[j]).is_some()
    };
    let mut general: Vec<_> = views.iter().map(|v| v.storage).collect();
    loop {
        let mut changed = false;
        for i in 0..views.len() {
            for j in 0..views.len() {
                if general[j] && !general[i] && overlaps(i, j) {
                    general[i] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut regions = Vec::new();
    for (i, view) in views.iter().enumerate() {
        let r = ranges[i];
        let mut mips = vec![r.mip0, r.end_mip()];
        let mut layers = vec![r.layer0, r.end_layer()];
        for j in 0..views.len() {
            if overlaps(i, j) {
                if let Some(hit) = intersection(r, ranges[j]) {
                    mips.extend([hit.mip0, hit.end_mip()]);
                    layers.extend([hit.layer0, hit.end_layer()]);
                }
            }
        }
        mips.sort_unstable();
        mips.dedup();
        layers.sort_unstable();
        layers.dedup();
        for bit in 0..32 {
            let aspect = vk::ImageAspectFlags::from_raw(1 << bit);
            if !view.range.aspect_mask.intersects(aspect) {
                continue;
            }
            for m in mips.windows(2) {
                for l in layers.windows(2) {
                    let hit = |j: usize| {
                        views[j].image == view.image
                            && views[j].range.aspect_mask.intersects(aspect)
                            && ranges[j].mip0 <= m[0]
                            && ranges[j].end_mip() >= m[1]
                            && ranges[j].layer0 <= l[0]
                            && ranges[j].end_layer() >= l[1]
                    };
                    if (0..i).any(hit) {
                        continue;
                    } // earliest owner emits this cell
                    let mut state = AccessState {
                        layout: if general[i] {
                            vk::ImageLayout::GENERAL
                        } else {
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                        },
                        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
                        access: vk::AccessFlags2::NONE,
                    };
                    let mut sampled = false;
                    for j in 0..views.len() {
                        if hit(j) {
                            sampled |= views[j].sampled;
                            if views[j].sampled {
                                state.access |= sampled_state().access;
                            }
                            if views[j].storage {
                                state.access |= storage_state().access;
                            }
                        }
                    }
                    let source = if sampled {
                        (0..views.len())
                            .find(|&j| hit(j) && views[j].sampled)
                            .expect("sampled region")
                    } else {
                        i
                    };
                    regions.push(ComputeRegion {
                        source,
                        sampled,
                        state,
                        range: vk::ImageSubresourceRange {
                            aspect_mask: aspect,
                            base_mip_level: m[0],
                            level_count: m[1] - m[0],
                            base_array_layer: l[0],
                            layer_count: l[1] - l[0],
                        },
                    });
                }
            }
        }
    }
    Ok(ComputePlan { general, regions })
}

/// Layouts remain coupled for depth/stencil (separateDepthStencilLayouts is not
/// enabled), while content initialization is tracked for each exact aspect.
#[derive(Clone, Default)]
pub(crate) struct ImageTracker {
    layout: SubresourceTracker,
    defined: HashMap<u32, SubresourceTracker>,
    // Lifetime follows this image tracker, including deferred lease release.
    pub(super) initial: Option<super::InitialTransfer>,
    pub(super) fresh: Option<super::FreshTarget>,
}

impl std::ops::Deref for ImageTracker {
    type Target = SubresourceTracker;
    fn deref(&self) -> &Self::Target {
        &self.layout
    }
}

/// Any write access bit (a use with one of these may change the image contents).
fn writes(access: vk::AccessFlags2) -> bool {
    access.intersects(
        vk::AccessFlags2::SHADER_WRITE
            | vk::AccessFlags2::SHADER_STORAGE_WRITE
            | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE
            | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE
            | vk::AccessFlags2::TRANSFER_WRITE
            | vk::AccessFlags2::HOST_WRITE
            | vk::AccessFlags2::MEMORY_WRITE
            | vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR
            | vk::AccessFlags2::COMMAND_PREPROCESS_WRITE_NV
            | vk::AccessFlags2::TRANSFORM_FEEDBACK_WRITE_EXT
            | vk::AccessFlags2::TRANSFORM_FEEDBACK_COUNTER_WRITE_EXT,
    )
}

impl ImageTracker {
    pub fn set_dims(&mut self, mips: u32, layers: u32) -> Result<(), TrackerError> {
        self.layout.set_dims(mips, layers)?;
        for t in self.defined.values_mut() {
            t.set_dims(mips, layers)?;
        }
        Ok(())
    }

    pub fn set_all(&mut self, state: Option<AccessState>) {
        self.initial = None;
        self.layout.set_all(state);
        self.defined.clear(); // adoption writes every aspect, seed from layout on next use
    }

    pub fn plan(
        &mut self,
        range: Option<SubRange>,
        want: Want,
        discard: bool,
        defined_aspects: vk::ImageAspectFlags,
    ) -> Result<Vec<PlannedBarrier>, TrackerError> {
        // Seed both DS aspect maps BEFORE changing the common layout. A clear
        // of depth must not make previously undefined stencil contents defined.
        for aspect in [
            vk::ImageAspectFlags::COLOR,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageAspectFlags::STENCIL,
        ] {
            self.defined
                .entry(aspect.as_raw())
                .or_insert_with(|| self.layout.clone());
        }
        let barriers = self.layout.plan(range, want, discard)?;
        // A later identical clear (or any other write, or a discard) is a different producer; a
        // read-only use keeps the contents and so the first-clear provenance (live1z: the water
        // surface history and mask, read untouched again on the next frame, lost their receipt
        // at the first read).
        if discard || !matches!(want, Want::State(s) if !writes(s.access)) {
            self.initial = None;
        }
        for (&bit, t) in &mut self.defined {
            if defined_aspects.as_raw() & bit != 0 {
                t.plan(range, want, discard)?;
            }
        }
        Ok(barriers)
    }

    pub fn missing(
        &self,
        range: SubRange,
        aspects: vk::ImageAspectFlags,
    ) -> Vec<(SubRange, vk::ImageAspectFlags)> {
        let mut out = Vec::new();
        for aspect in [
            vk::ImageAspectFlags::COLOR,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageAspectFlags::STENCIL,
        ] {
            if !aspects.intersects(aspect) {
                continue;
            }
            let t = self.defined.get(&aspect.as_raw()).unwrap_or(&self.layout);
            for Rect {
                mip0,
                mips,
                layer0,
                layers,
                value,
            } in t.runs()
            {
                if value.is_none() {
                    if let Some(r) = intersection(
                        range,
                        SubRange {
                            mip0,
                            mips,
                            layer0,
                            layers,
                            aspect: range.aspect,
                        },
                    ) {
                        out.push((r, aspect));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_use_keeps_initial_provenance_and_a_write_drops_it() {
        let mut tracker = ImageTracker::default();
        let clear = AccessState {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        let read = AccessState {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        };
        let write = AccessState {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        };
        let receipt = super::super::InitialTransfer {
            key: sv_frame::FrameGeneration::synthetic(1, 2),
            command: vk::CommandBuffer::from_raw(3),
            format: vk::Format::R16_SFLOAT,
            zero_uint: false,
        };
        tracker.set_all(Some(clear));
        tracker.initial = Some(receipt);
        tracker.plan(None, Want::State(read), false, vk::ImageAspectFlags::COLOR).unwrap();
        assert_eq!(tracker.initial, Some(receipt));
        tracker.plan(None, Want::State(read), false, vk::ImageAspectFlags::COLOR).unwrap();
        assert_eq!(tracker.initial, Some(receipt));
        tracker.plan(None, Want::OrderOnly, false, vk::ImageAspectFlags::COLOR).unwrap();
        assert!(tracker.initial.is_none());
        tracker.initial = Some(receipt);
        tracker.plan(None, Want::State(read), true, vk::ImageAspectFlags::COLOR).unwrap();
        assert!(tracker.initial.is_none());
        tracker.initial = Some(receipt);
        tracker.plan(None, Want::State(write), false, vk::ImageAspectFlags::COLOR).unwrap();
        assert!(tracker.initial.is_none());
    }

    #[test]
    fn another_identical_clear_cannot_inherit_initial_provenance() {
        let mut tracker = ImageTracker::default();
        let state = AccessState {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        let receipt = super::super::InitialTransfer {
            key: sv_frame::FrameGeneration::synthetic(1, 2),
            command: vk::CommandBuffer::from_raw(3),
            format: vk::Format::R32_UINT,
            zero_uint: true,
        };
        tracker.set_all(Some(state));
        tracker.initial = Some(receipt);
        tracker.plan(None, Want::State(state), true, vk::ImageAspectFlags::COLOR).unwrap();
        assert_eq!(tracker.uniform(), Some(state));
        assert!(tracker.initial.is_none());
        tracker.initial = Some(receipt);
        tracker.set_all(Some(state));
        assert!(tracker.initial.is_none());
    }

    fn view(mip: u32, mips: u32, layer: u32, sampled: bool) -> ViewUse {
        ViewUse {
            image: vk::Image::from_raw(1),
            range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: mip,
                level_count: mips,
                base_array_layer: layer,
                layer_count: 1,
            },
            sampled,
            storage: !sampled,
        }
    }

    #[test]
    fn compute_images_resolve_remaining_from_backing_not_view_endpoint() {
        let mut r = view(2, 1, 1, true).range;
        r.level_count = vk::REMAINING_MIP_LEVELS;
        r.layer_count = vk::REMAINING_ARRAY_LAYERS;
        let resolved = resolve_range(r, (5, 3)).unwrap();
        assert_eq!(
            (
                resolved.base_mip_level,
                resolved.level_count,
                resolved.base_array_layer,
                resolved.layer_count
            ),
            (2, 3, 1, 2)
        );
        assert!(resolve_range(r, (2, 3)).is_err());
        assert!(resolve_range(view(4, 2, 0, true).range, (5, 3)).is_err());
    }

    #[test]
    fn compute_images_disjoint_sampled_storage_mips() {
        let plan = compute_plan(&[view(0, 1, 0, true), view(1, 1, 0, false)]).unwrap();
        assert_eq!(plan.general, vec![false, true]);
        assert_eq!(plan.regions.len(), 2);
        assert_eq!(
            plan.regions[0].state.access,
            vk::AccessFlags2::SHADER_SAMPLED_READ
        );
        assert_eq!(
            plan.regions[0].state.layout,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        );
        assert!(!plan.regions[1].sampled);
    }

    #[test]
    fn compute_images_overlapping_views_union_actual_access() {
        let plan = compute_plan(&[view(0, 2, 0, true), view(1, 1, 0, false)]).unwrap();
        assert_eq!(plan.general, vec![true, true]);
        let overlap = plan
            .regions
            .iter()
            .find(|r| r.range.base_mip_level == 1)
            .unwrap();
        assert!(overlap.sampled);
        assert_eq!(
            overlap.state.access,
            vk::AccessFlags2::SHADER_SAMPLED_READ
                | vk::AccessFlags2::SHADER_STORAGE_READ
                | vk::AccessFlags2::SHADER_STORAGE_WRITE
        );
        let only_sampled = plan
            .regions
            .iter()
            .find(|r| r.range.base_mip_level == 0)
            .unwrap();
        assert_eq!(only_sampled.state.layout, vk::ImageLayout::GENERAL);
        assert_eq!(
            only_sampled.state.access,
            vk::AccessFlags2::SHADER_SAMPLED_READ
        );
    }

    #[test]
    fn compute_images_first_sampled_read_shares_image_with_write() {
        let mut tracker = ImageTracker::default();
        tracker.set_dims(4, 2).unwrap();
        let write = rect(view(1, 1, 0, false).range).unwrap();
        tracker
            .plan(
                Some(write),
                Want::State(storage_state()),
                false,
                vk::ImageAspectFlags::COLOR,
            )
            .unwrap();
        let sampled = rect(view(0, 1, 0, true).range).unwrap();
        assert_eq!(
            tracker.missing(sampled, vk::ImageAspectFlags::COLOR).len(),
            1
        );
        assert!(
            tracker
                .missing(write, vk::ImageAspectFlags::COLOR)
                .is_empty()
        );
        assert_eq!(
            tracker
                .plan(
                    Some(sampled),
                    Want::State(sampled_state()),
                    false,
                    vk::ImageAspectFlags::COLOR
                )
                .unwrap()[0]
                .old_layout,
            vk::ImageLayout::UNDEFINED
        );
    }

    #[test]
    fn compute_images_disjoint_layers_and_aspects() {
        let mut stencil = view(0, 1, 0, true);
        stencil.range.aspect_mask = vk::ImageAspectFlags::STENCIL;
        stencil.image = vk::Image::from_raw(2);
        let mut depth = view(0, 1, 0, true);
        depth.range.aspect_mask = vk::ImageAspectFlags::DEPTH;
        depth.image = vk::Image::from_raw(2);
        let plan =
            compute_plan(&[view(0, 1, 0, true), view(0, 1, 1, false), depth, stencil]).unwrap();
        assert_eq!(plan.general, vec![false, true, false, false]);
        let mut tracker = ImageTracker::default();
        tracker.set_dims(4, 2).unwrap();
        let r = rect(depth.range).unwrap();
        tracker
            .plan(
                Some(r),
                Want::State(sampled_state()),
                false,
                vk::ImageAspectFlags::DEPTH,
            )
            .unwrap();
        assert!(tracker.missing(r, vk::ImageAspectFlags::DEPTH).is_empty());
        assert_eq!(tracker.missing(r, vk::ImageAspectFlags::STENCIL).len(), 1);
    }

    #[test]
    fn compute_images_general_propagates_through_sampled_view_overlap() {
        let plan = compute_plan(&[
            view(0, 2, 0, true),
            view(1, 2, 0, true),
            view(2, 1, 0, false),
        ])
        .unwrap();
        assert_eq!(plan.general, vec![true, true, true]);
        assert!(
            plan.regions
                .iter()
                .all(|r| r.state.layout == vk::ImageLayout::GENERAL)
        );
    }

    #[test]
    fn compute_images_storage_first_overlap_still_initializes_sampled_read() {
        let plan = compute_plan(&[view(1, 1, 0, false), view(0, 2, 0, true)]).unwrap();
        let overlap = plan
            .regions
            .iter()
            .find(|r| r.range.base_mip_level == 1)
            .unwrap();
        assert_eq!(overlap.source, 1);
        assert!(overlap.sampled);
        let mut tracker = ImageTracker::default();
        tracker.set_dims(4, 2).unwrap();
        assert_eq!(
            tracker
                .missing(rect(overlap.range).unwrap(), overlap.range.aspect_mask)
                .len(),
            1
        );
        let barriers = tracker
            .plan(
                Some(rect(overlap.range).unwrap()),
                Want::State(overlap.state),
                false,
                overlap.range.aspect_mask,
            )
            .unwrap();
        assert!(
            barriers[0]
                .dst_access
                .contains(vk::AccessFlags2::SHADER_SAMPLED_READ)
        );
    }

    #[test]
    fn compute_images_first_clear_excludes_written_mips_and_other_layers() {
        let mut tracker = ImageTracker::default();
        tracker.set_dims(4, 2).unwrap();
        tracker
            .plan(
                Some(rect(view(1, 1, 0, false).range).unwrap()),
                Want::State(storage_state()),
                false,
                vk::ImageAspectFlags::COLOR,
            )
            .unwrap();
        let missing = tracker.missing(
            rect(view(0, 3, 0, true).range).unwrap(),
            vk::ImageAspectFlags::COLOR,
        );
        assert_eq!(
            missing
                .iter()
                .map(|(r, _)| (r.mip0, r.mips, r.layer0, r.layers))
                .collect::<Vec<_>>(),
            vec![(0, 1, 0, 1), (2, 1, 0, 1)]
        );
        let other_layer = rect(view(1, 1, 1, true).range).unwrap();
        assert_eq!(
            tracker
                .missing(other_layer, vk::ImageAspectFlags::COLOR)
                .len(),
            1
        );
    }

    #[test]
    fn compute_images_whole_transition_preserves_exact_prior_runs() {
        let mut tracker = ImageTracker::default();
        tracker.set_dims(4, 2).unwrap();
        let r = rect(view(1, 1, 0, false).range).unwrap();
        tracker
            .plan(
                Some(r),
                Want::State(storage_state()),
                false,
                vk::ImageAspectFlags::COLOR,
            )
            .unwrap();
        let edges = tracker
            .plan(
                None,
                Want::State(sampled_state()),
                false,
                vk::ImageAspectFlags::COLOR,
            )
            .unwrap();
        let written = edges
            .iter()
            .find(|b| b.range == Some((1, 1, 0, 1)))
            .unwrap();
        assert_eq!(written.old_layout, vk::ImageLayout::GENERAL);
        assert_eq!(written.src_access, storage_state().access);
        assert!(
            edges
                .iter()
                .any(|b| b.old_layout == vk::ImageLayout::UNDEFINED)
        );
    }
}
