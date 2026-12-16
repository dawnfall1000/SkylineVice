//! Native lighting, tier T2 of the first world frame (S6b section 4, wave 2-B3).
//!
//! Interface contract (wave 2-B): [`native_passes`] returns this module's
//! `NativePass` objects with `PassId` = the S5 main-view pass id, **in S5
//! execution order**. Two passes share `MV-08` (seq 86 tiled lighting, seq 87
//! cascade tile classification): the MainView registry keeps every pass of an
//! id in the returned order.
//!
//! | PassId | range | stock entry | seq |
//! |---|---|---|---|
//! | MV-06 | 68 | `RunDeferredLightingFramePass` 019850A0 (one call per frame) | 20/23 |
//! | MV-07 | 69 | `RenderCascadeShadowPrepass` 0644F760 | 34 |
//! | MV-08 | 70 | `DeferredTiled_FrameLighting` 062F6D30 | 86 |
//! | MV-08 | 70 | `RunCascadeShadowTileClassification` 0644AFF0 | 87 |
//! | MV-09 | 71 | `RenderCascadeShadowComposite` 0644C9C0 | 147 |
//! | MV-15 | 81 | horizon prelude 036BAC12 (`horizon_lights`), then `PrepareDeferredLightingContextWork` x2, im records, `SubmitDeferredLightingFullscreenHelper` x2 | 276-283, 252-257 |
//! | MV-09 | 71 | `DispatchShadowRevealTiles` 0643D350 | 275 |
//!
//! [`native_jobs`] adds the type-21 shadow-map job, whose depth draws go
//! through B2 by [`shadow_draws::ShadowDepthDraws`]. [`bind_title_image`]
//! must be called with the mapped title image before the first job.

pub mod cascade_record;
#[path = "contracts/interface.rs"]
pub mod interface;
pub(crate) mod legacy;
mod legacy_prelude;
mod legacy_items;
mod legacy_vertices;
mod cascade_access;
/// CS123 light arrays (0643B3A0) and row-88 aux state (0643AA30), brief X2.
#[allow(dead_code)]
pub(crate) mod classifier_lights;
// Row 88 decision logic. Live publication requires a completed CS130 lane.
mod classifier_feedback;
mod classifier_shared;
mod classifier_light_row;
mod classifier_receipts;
mod cascade_processing;
mod cascade_live;
pub(crate) use cascade_live::linked_stage_paths;
mod cascade_classify_live;
pub(crate) use cascade_classify_live::{PendingClassification, finish_classification};
pub(crate) mod cascade_reveal_live;
mod cascade_body;
mod caster_rows;
mod caster_array;
mod caster_billboard;
mod caster_lists;
pub(crate) mod caster;
mod cascade_storage;
pub(crate) mod cascade_route;
mod cascade_selection;
mod cascade_lists;
mod cascade_proxy;
mod cascade_model;
mod cascade_ranges;
mod cascade_instances;
mod cascade_targets;
mod weathering_inputs;
pub(crate) use weathering_inputs::inherited_classifier_sample;
mod legacy_live;
mod legacy_link;
mod legacy_raster;
mod legacy_uniforms;
mod light_live;
pub(crate) use light_live::{LiveLighting, tile_bank};
mod proxy_rows;
mod derived_clusters;
mod shadow_offsets;
mod infinite_rr;
mod portal_stream;
mod portal_draw;
mod proxy_portals;
mod portal_selection;
mod proxy_extent;
mod proxy_access;
mod proxy_specialize;
mod proxy_pixel;
mod light_environment;
pub mod light_numeric;
pub mod light_resources;
pub(crate) mod record;
/// MV-15 im records (K2): entry `im_records::record_im_records`.
pub(crate) mod im_records;
/// MV-15 raster draws on the range-81 attachments (brief O3).
pub(crate) mod range81_raster;
pub mod shadow_arguments;
pub mod shadow_quads;
pub mod shadow_payload;
pub(crate) mod stage_transform;
pub mod worklists;

pub(crate) mod integration;
pub(crate) mod integration_cpu;
pub(crate) use integration::{SelectedFrameHooks, native_passes_for};

pub mod decl;
pub mod horizon_lights;
pub mod passes;

pub mod select;
pub mod shadow_draws;
pub mod title;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use sv_frame::frame_graph::{NativeJob, NativePass};

/// B2 implements and registers these (`prim/native_geometry`).
#[allow(unused_imports)]
pub use shadow_draws::{
    DepthDrawOutcome, ShadowDepthDraws, ShadowPhase, register_shadow_depth_draws,
};

/// Wave 2-B registry entry point (B1 `sched/native_mainview`).
pub fn native_passes() -> Vec<Arc<dyn NativePass>> {
    passes::lighting_passes()
}

/// `(job fn VA, owner)` for `register_job_owner` (see `shadow_draws`).
pub fn native_jobs() -> Vec<(u32, Arc<dyn NativeJob>)> {
    shadow_draws::native_jobs()
}

static IMAGE: AtomicUsize = AtomicUsize::new(0);

/// The mapped title image the passes read their snapshot from (the facade's
/// `image` argument of `skylinevice_dispatch_render_job`).
pub fn bind_title_image(image: usize) {
    IMAGE.store(image, Ordering::Release);
}

pub(crate) fn bound_image() -> Option<usize> {
    match IMAGE.load(Ordering::Acquire) {
        0 => None,
        image => Some(image),
    }
}

static LOGGED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// One stderr line per key for the process lifetime.
pub(crate) fn log_once(key: &str, line: impl FnOnce() -> String) {
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if logged.insert(key.to_owned()) {
        eprintln!("SkylineVice native lighting: {}", line());
    }
}
