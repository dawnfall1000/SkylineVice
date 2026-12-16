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
//! * [`submission`]: consume a decided draw with scoped Rust-owned raster state;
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
//! skipped and counted, with bounded log-once diagnostics; nothing traps.

// Library surface for the lifted drivers and the recorder wiring of the next wave.
#![allow(dead_code)]

pub(crate) mod draw_ops;
pub(crate) mod ambient_bank;
pub(crate) mod eye_cap;
pub(crate) mod gbuffer_fill_job;
pub(crate) mod hair_tiles;
mod hair_selection;
pub(crate) mod lift;
pub(crate) mod item_entry;
pub(crate) mod inline_vertex;
pub(crate) mod list_run;
pub(crate) mod material_bind;
pub(crate) mod md5;
mod meshlet_capture;
mod meshlet_inputs;
mod meshlet_constants;
pub(crate) mod meshlet_slots;
pub(crate) mod mesh_draw;
pub(crate) mod mesh_route;
pub(crate) mod model_items;
mod model_pass;
mod model_work;
mod model_cull;
mod model_pipeline;
pub(crate) mod depth_lists;
mod opaque_list_jobs;
pub(crate) mod pipeline_key;
pub(crate) mod prim_table;
pub(crate) mod range67;
pub(crate) mod submission;
pub(crate) mod resource_access_entry;
mod terrain_item;
mod terrain_pair;
mod terrain_banks;
pub(crate) mod title_mem;
pub(crate) mod transient_publish;
pub(crate) mod vis_mode;
pub(crate) mod vk_record;
pub(crate) use depth_lists::dictionary_image;
mod water_frame;
pub(crate) use water_frame::{compute_frame_buffer, water_frame_buffer};
pub(crate) mod world_item;
pub(crate) mod world_list;
pub(crate) mod world_material;
pub(crate) mod world_proxy;
pub(crate) mod world_raster;
pub(crate) mod world_scissor;
pub(crate) mod world_select;

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use draw_ops::GeomOp;

/// Owners that count recorded draws and skipped work separately.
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
static SUBMITTED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
const MAX_SKIP_REASONS: usize = 256;
const MAX_SKIP_REASON_BYTES: usize = 1024;

#[derive(Default)]
struct SkipLog {
    seen: HashSet<(Owner, String)>,
    full_reported: bool,
    oversized_reported: bool,
}

static LOGGED: Mutex<Option<SkipLog>> = Mutex::new(None);

/// Counts every skip. Deduplication retains at most 256 reasons of at most
/// 1024 bytes each; oversized and over-capacity reasons are not retained.
pub(crate) fn note_skip(owner: Owner, reason: &str) {
    SKIPS[owner.index()].fetch_add(1, Ordering::Relaxed);
    let mut guard = LOGGED.lock().unwrap_or_else(|p| p.into_inner());
    let log = guard.get_or_insert_with(SkipLog::default);
    if reason.len() > MAX_SKIP_REASON_BYTES {
        if !std::mem::replace(&mut log.oversized_reported, true) {
            eprintln!("SkylineVice native geometry: oversized skip reasons suppressed (still counted)");
        }
        return;
    }
    if log.full_reported {
        return;
    }
    let entry = (owner, reason.to_owned());
    if log.seen.len() == MAX_SKIP_REASONS {
        if !log.seen.contains(&entry) {
            log.full_reported = true;
            eprintln!("SkylineVice native geometry: further skip reasons suppressed (still counted)");
        }
    } else if log.seen.insert(entry) {
        eprintln!("SkylineVice native geometry: {owner:?}: {reason} (logged once, skipped and counted)");
    }
}

pub(crate) fn skipped(owner: Owner) -> u64 {
    SKIPS[owner.index()].load(Ordering::Relaxed)
}

/// Draws successfully recorded on the active command buffer, not fence completions.
pub(crate) fn submitted(owner: Owner) -> u64 {
    SUBMITTED[owner.index()].load(Ordering::Relaxed)
}

/// Hand one decided op to the scoped native recorder. Callers without a
/// typed producer still take the named skip path.
pub(crate) fn submit(owner: Owner, op: &GeomOp, what: &str) {
    match submission::try_submit(op) {
        Ok(true) => { SUBMITTED[owner.index()].fetch_add(1, Ordering::Relaxed); }
        Ok(false) => note_skip(owner, &format!("{what}: no scoped native submission state")),
        Err(error) => note_skip(owner, &format!("{what}: {error:#}")),
    }
}

/// MainView passes owned by this tier (S5 pass-list ids).
pub fn native_passes() -> Vec<Arc<dyn sv_frame::frame_graph::NativePass>> {
    vec![Arc::new(range67::Range67)]
}

/// Render-job owners of this tier: `(job function VA, owner)`.
pub fn native_jobs() -> Vec<(u32, Arc<dyn sv_frame::frame_graph::NativeJob>)> {
    [gbuffer_fill_job::owner(), hair_tiles::owner()].into_iter().chain(opaque_list_jobs::owners()).collect()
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
        assert_eq!(jobs.iter().map(|j| j.0).collect::<Vec<_>>(), [0x0120_59F0, 0x011E_9820, 0x011F_D3C0, 0x0120_0FF0, 0x011F_C350]);
    }

    #[test]
    fn skips_are_counted_and_logged_once() {
        let before = skipped(Owner::ModelPath);
        note_skip(Owner::ModelPath, "test reason");
        note_skip(Owner::ModelPath, "test reason");
        assert_eq!(skipped(Owner::ModelPath), before + 2);
        let guard = LOGGED.lock().unwrap();
        assert!(guard.as_ref().unwrap().seen.contains(&(Owner::ModelPath, "test reason".to_owned())));
    }
}
