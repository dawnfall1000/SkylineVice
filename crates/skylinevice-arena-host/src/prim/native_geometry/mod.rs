//! Native scene geometry, tier T1 (wave 2-B2): S4 MD/DW/MP contracts and the MainView
//! geometry pass of command range 67, the opaque world jobs (69–71), and the type-74 G-buffer fill job.
//!
//! Interface contract (wave 2-B): every pass is an `sv_frame::frame_graph::NativePass` with
//! the S5 pass-list id; [`native_passes`] exports them to the MainView owner's registry;
//! [`native_jobs`] / [`register_job_owners`] export the job owners for the render-job facade.
//!
//! Modules:
//! * [`prim_table`]: S4 2.2 primitive codes -> topology / expansion;
//! * [`draw_ops`]: DW-1/2/3 + DS-1 entry ABIs -> [`draw_ops::GeomOp`] (pure);
//! * [`pipeline_key`]: S4 2.1 keys from technique/pass/variation + vertex declaration +
//!   fixed-state ids, lazy data-selected cache (never built on the draw path);
//! * [`vk_record`]: `GeomOp` -> Vulkan calls (dynamic rendering, synchronization2);
//! * [`mesh_draw`]: meshlet geometry (`DirectIndexAuto`, prim 4) as `VK_EXT_mesh_shader` draws;
//! * [`vis_mode`]: MP-2 visibility mode pinned to 0 (post-hook export at `0411BC0A`);
//! * [`md5`]: MD-5 whole ports `00328B00` / `0031CDE0` / `00323740`;
//! * [`model_items`]: MP-1 / MD-2 mode-0 item decisions;
//! * [`lift`] (+ generated `lift_table.rs`): MD-1..MD-4 pattern table and the entry policy;
//! * [`range67`]: MV-05;
//! * [`transient_publish`] / [`resource_access_entry`]: native owners of the console-frontier publishers
//!   and resource-access bookkeeping on the thread render state block;
//! * [`gbuffer_fill_job`]: job type 74.
//!
//! Policy (S5 D1 / AGENTS "Let the game's code run"): an op this tier cannot record yet is
//! logged once per `(owner, reason)` and skipped; nothing traps.

// Library surface for the lifted drivers and the recorder wiring of the next wave.
#![allow(dead_code)]

pub(crate) mod draw_ops;
pub(crate) mod gbuffer_fill_job;
pub(crate) mod lift;
pub(crate) mod item_entry;
pub(crate) mod inline_vertex;
mod list_run;
pub(crate) mod material_bind;
pub(crate) mod md5;
pub(crate) mod mesh_draw;
pub(crate) mod mesh_route;
pub(crate) mod model_items;
mod opaque_list_jobs;
pub(crate) mod pipeline_key;
pub(crate) mod prim_table;
pub(crate) mod range67;
pub(crate) mod resource_access_entry;
pub(crate) mod title_mem;
pub(crate) mod transient_publish;
pub(crate) mod vis_mode;
pub(crate) mod vk_record;

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use draw_ops::GeomOp;

/// Owners that log and count skipped work.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum Owner {
    Mv05,
    Job74,
    ModelPath,
}

impl Owner {
    fn index(self) -> usize {
        self as usize
    }
}

static SKIPS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static LOGGED: Mutex<Option<HashSet<(Owner, String)>>> = Mutex::new(None);

/// Logs `reason` once per owner and counts the skip.
pub(crate) fn note_skip(owner: Owner, reason: &str) {
    SKIPS[owner.index()].fetch_add(1, Ordering::Relaxed);
    let mut guard = LOGGED.lock().unwrap_or_else(|p| p.into_inner());
    if guard.get_or_insert_with(HashSet::new).insert((owner, reason.to_owned())) {
        eprintln!("SkylineVice native geometry: {owner:?}: {reason} (logged once, skipped and counted)");
    }
}

pub(crate) fn skipped(owner: Owner) -> u64 {
    SKIPS[owner.index()].load(Ordering::Relaxed)
}

/// Hands one decided op to the recorder. The pipeline (lazy cache, sv-effects/sv-shader
/// lowering) and the S3 descriptor binding of its snapshot are not wired in this wave,
/// so the op is skipped with a named reason; [`vk_record::plan`] is the path it takes
/// once they are.
pub(crate) fn submit(owner: Owner, op: &GeomOp, what: &str) {
    let kind = match op {
        GeomOp::DirectIndexAuto { .. } => "mesh pipeline (mesh_draw) + S3 bindings + meshlet header read + rendering scope not wired",
        GeomOp::Dispatch { .. } | GeomOp::DispatchIndirect { .. } => "compute pipeline + S3 compute-domain bindings not wired",
        _ => "graphics pipeline + S3 bindings + rendering scope not wired",
    };
    note_skip(owner, &format!("{what}: {kind}"));
}

/// MainView passes owned by this tier (S5 pass-list ids).
pub fn native_passes() -> Vec<Arc<dyn sv_frame::frame_graph::NativePass>> {
    vec![Arc::new(range67::Range67)]
}

/// Render-job owners of this tier: `(job function VA, owner)`.
pub fn native_jobs() -> Vec<(u32, Arc<dyn sv_frame::frame_graph::NativeJob>)> {
    std::iter::once(gbuffer_fill_job::owner()).chain(opaque_list_jobs::owners()).collect()
}

/// Registers [`native_jobs`] with the render-job facade (call before the first job pops).
#[allow(dead_code)]
pub(crate) fn register_job_owners() -> anyhow::Result<()> {
    for (fn_va, owner) in native_jobs() {
        crate::startup_frame_graph_jobs::register_job_owner(fn_va, owner)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_follow_the_interface_contract() {
        let passes = native_passes();
        assert_eq!(passes.iter().map(|p| (p.id().0, p.range())).collect::<Vec<_>>(), [("MV-05", 67)]);
        let jobs = native_jobs();
        assert_eq!(jobs.iter().map(|j| j.0).collect::<Vec<_>>(), [0x0120_59F0, 0x011F_D3C0, 0x0120_0FF0, 0x011F_C350]);
    }

    #[test]
    fn skips_are_counted_and_logged_once() {
        let before = skipped(Owner::ModelPath);
        note_skip(Owner::ModelPath, "test reason");
        note_skip(Owner::ModelPath, "test reason");
        assert_eq!(skipped(Owner::ModelPath), before + 2);
        let guard = LOGGED.lock().unwrap();
        assert!(guard.as_ref().unwrap().contains(&(Owner::ModelPath, "test reason".to_owned())));
    }
}
