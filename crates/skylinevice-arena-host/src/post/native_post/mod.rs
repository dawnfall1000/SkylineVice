//! Native post tier T5 (spec S5 section 6, S6b T5): the native owner of
//! `RenderFrameWithTemporalReconstruction` 03837D00 and its pass list
//! PO-01..PO-28 (`passlist_post_03837D00.tsv`).
//!
//! - `table`: the 28 passes over the 214 tsv rows, ranges, gates, policy;
//! - `temporal`: the nine inlined `GetSelectedTemporalReconstructionMode`
//!   copies (18 `g_TemporalReconstructionCapabilityFlags` stores) and the
//!   PSML -> TAA2U forcing;
//! - `chain`: `PostChain::run(view)`, the `NativePass` objects and the
//!   per-pass recorder registry;
//! - `entry`: the 03837D00 entry export (`SKYLINEVICE_NATIVE_POST`);
//! - `output_select`: job 30 body step 4 output selection and the post frame record lease;
//! - `job15`: the native owner of job 15 `011F5B30` (the in-game post chain call, AN);
//! - `job30`: the native owner of job 30 `02DA4F70` (U3 W0 scaffolding);
//! - `job30_ui`: its UI half (AD5: Scaleform target override, fade/QR gates, gate logging);
//! - `rec_blur`: the shared BlurFilters recorder (AB3) and its row sites (PO-18, PO-28);
//! - `ordered_hdr`: the native body of `CompositeRetailOrderedUiHdrOutput` 018E4F80 (AI2);
//! - `live_env`: the recorders' live recording environment from the frame-graph services (AL2);
//! - `lut_bake`: the shared `RecordPostFxLutBake 06492830` owner of PO-16 row 94 and PO-25 row 172 (AS2);
//! - `po16`: the row sites of PO-16, seq 90-98 (AP1).
//! - `po25`: the PO-25 row sites (rows 166-180, AP2).
//! - `po20_27`: the row sites of the output passes PO-20 and PO-27 (AP3).
//!
//! Interface contract (wave 2-B): `native_passes()` returns one
//! `NativePass` per PO id; the MainView owner's registry looks them up by
//! `PassId`.

pub(crate) mod bloom_route;
pub(crate) mod chain;
pub(crate) mod compute;
pub(crate) mod entry;
pub(crate) mod exposure_owner;
pub(crate) mod exposure_record;
pub(crate) mod frame_contract;
pub(crate) mod job15;
pub(crate) mod job30;
pub(crate) mod job30_ui;
pub(crate) mod live_env;
pub(crate) mod lut_bake;
pub(crate) mod ordered_hdr;
pub(crate) mod output_select;
mod composite_select;
mod po19;
pub(crate) mod po16;
pub(crate) mod po25;
pub(crate) mod po20_27;
pub(crate) mod producer_state;
pub(crate) mod rec_blur;
mod blur_camera;
mod blur_level;
mod blur_mode_two;
mod staging_seed;
mod staging_suffix;
mod scene_tail;
mod scene_pair;
mod scene_alias;
mod scene_seed;
mod rsf_camera;
mod rsf_colour;
mod rsf_depth;
pub(crate) mod rsf_evidence;
mod rsf_inputs;
mod rsf_motion;
mod rsf_transform;
pub(crate) mod rec_postfx;
pub(crate) mod rec_postfx_ops;
pub(crate) mod table;
pub(crate) mod temporal;
pub(crate) mod temporal_cpu;
pub(crate) mod temporal_record;
pub(crate) mod temporal_blit;

#[cfg(test)]
mod producer_regressions;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod job15_tests;

#[cfg(test)]
mod job30_tests;

#[cfg(test)]
mod po16_tests;

/// Row sites of the output passes (AP: PO-16, PO-25, PO-20/27), registered once by the chain's
/// builtin-site hook before the first native run. Each output-pass owner adds its line here.
pub(crate) fn register_output_sites() -> anyhow::Result<()> {
    po16::register_sites()?;
    po17::register_sites()?;
    po19::register()?;
    po25::register_po25_sites()?;
    po20_27::register_sites()?;
    Ok(())
}

/// The post passes PO-01..PO-28 in code order (one per `PassId`).
#[allow(dead_code)] // Consumed by the wave 2-B MainView pass registry (B1).
pub fn native_passes() -> Vec<std::sync::Arc<dyn sv_frame::frame_graph::NativePass>> {
    chain::passes()
}


mod blur_taps;
mod exposure_pair;
mod grid_constants;
mod grid_exposure;
mod grid_images;
mod grid_program;
mod po17;
