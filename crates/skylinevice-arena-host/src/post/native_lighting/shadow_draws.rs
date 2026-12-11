//! Cascade/shadow depth draws: the contract B2 (`prim/native_geometry`)
//! implements, and the shadow-map job that calls it.
//!
//! Static finding (r374, retail ELF): the main-view `RenderCascadeShadowPrepass`
//! 0644F760 (MV-07, range 69) does not draw geometry. Per cascade it binds the
//! `cascadeshadows` technique row `dword_D4B61A8[338*thread + 130 + 6*view] + 8
//! + 40*k` and runs the DS-3 pass-list runner `000AF2A0` with kind 1 (compute)
//! and the trivial run callback `sub_6452660`. The cascade *depth* draws are
//! recorded by the shadow phase jobs (S5 job table, ranges 53/54):
//! `ShadowMapRenderPhase_ExecuteJob` 011F8700 (type 21), `sub_11F3450`
//! (type 27: prepass + composite of the shadow phase), `sub_11D8740` (28),
//! `RenderPhaseType22_ExecuteJobAlt` 011E5B70 (48). Their geometry goes
//! through the scene draw path B2 owns (011F8700 -> `sub_11F9700` x2 ->
//! draw-list replay; `sub_309760` meshlet indirect loop).
//!
//! So B3 depends on B2 through [`ShadowDepthDraws`] (defined here, implemented
//! by B2) rather than through S4 functions B2 has not exposed yet.

use std::sync::{Arc, RwLock};

use anyhow::Result;
use sv_frame::frame_graph::{JobCtx, NativeJob, RangeId};

use super::log_once;

/// One shadow phase job the depth draws belong to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShadowPhase {
    /// Title job type (21, 27, 28 or 48).
    pub job_type: u32,
    /// Job body ELF VA.
    pub job_fn: u32,
    /// Phase object (`rdi` of the job body).
    pub phase_object: u64,
    /// Legacy command range selected before the draws (53 or 54).
    pub range: RangeId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DepthDrawOutcome {
    /// Depth draws recorded into the job's range.
    Recorded { draws: u32 },
    /// The geometry path for this phase is not native yet (logged once by B3).
    NotNative(&'static str),
}

/// Implemented by B2's geometry module. Records the depth-only draws of one
/// shadow phase (all cascades of the phase object) through the native model
/// draw path, into depth targets resolved from the phase object.
pub trait ShadowDepthDraws: Send + Sync {
    fn record_shadow_depth(&self, ctx: &mut JobCtx<'_>, phase: &ShadowPhase) -> Result<DepthDrawOutcome>;
}

static DRAWS: RwLock<Option<Arc<dyn ShadowDepthDraws>>> = RwLock::new(None);

/// B2 registers its implementation at init (before the first job).
pub fn register_shadow_depth_draws(draws: Arc<dyn ShadowDepthDraws>) {
    *DRAWS.write().unwrap_or_else(|e| e.into_inner()) = Some(draws);
}

pub fn shadow_depth_draws() -> Option<Arc<dyn ShadowDepthDraws>> {
    DRAWS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `ShadowMapRenderPhase_ExecuteJob` 011F8700 (type 21, range 53).
pub const SHADOW_MAP_JOB_FN: u32 = 0x011F_8700;
pub const SHADOW_MAP_JOB_TYPE: u32 = 21;
pub const SHADOW_MAP_RANGE: RangeId = 53;

/// Native owner of the type-21 shadow-map job: selects range 53 and hands the
/// depth draws to B2. The job's CPU half (shadow cache map at 0BE4CB0C /
/// 0BE4E990, TLS allocator traffic, `CopyShadowCacheTargetDepth`) is not
/// ported: register this owner only together with a B2 implementation, and
/// note that `SKYLINEVICE_NATIVE_JOBS=1` already skips the unowned body today.
pub struct ShadowMapJob;

impl NativeJob for ShadowMapJob {
    fn name(&self) -> &'static str {
        "B3 ShadowMapRenderPhase (type 21): depth draws via B2 ShadowDepthDraws"
    }

    /// Type 21 records the shadow depth draws of range 53 only (t_9035cb1c).
    fn domain(&self) -> sv_frame::recording_scope::Domain {
        sv_frame::recording_scope::Domain::Graphics
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        ctx.select_range(SHADOW_MAP_RANGE)?;
        let phase = ShadowPhase {
            job_type: ctx.job.job_type,
            job_fn: ctx.job.fn_va,
            phase_object: ctx.job.argument,
            range: SHADOW_MAP_RANGE,
        };
        record_phase_depth(ctx, &phase)?;
        ctx.end_job();
        Ok(())
    }
}

/// Calls the registered B2 draws, or logs the gap once.
pub fn record_phase_depth(ctx: &mut JobCtx<'_>, phase: &ShadowPhase) -> Result<DepthDrawOutcome> {
    let Some(draws) = shadow_depth_draws() else {
        log_once("shadow-depth-unregistered", || {
            format!(
                "shadow phase type {} ({:08X}) range {}: no ShadowDepthDraws registered (B2 geometry), depth draws skipped",
                phase.job_type, phase.job_fn, phase.range
            )
        });
        return Ok(DepthDrawOutcome::NotNative("no ShadowDepthDraws implementation registered"));
    };
    let outcome = draws.record_shadow_depth(ctx, phase)?;
    if let DepthDrawOutcome::NotNative(why) = outcome {
        log_once("shadow-depth-not-native", || {
            format!("shadow phase type {} range {}: B2 depth draws not native: {why}", phase.job_type, phase.range)
        });
    }
    Ok(outcome)
}

/// `(job fn VA, owner)` pairs for `register_job_owner`.
pub fn native_jobs() -> Vec<(u32, Arc<dyn NativeJob>)> {
    vec![(SHADOW_MAP_JOB_FN, Arc::new(ShadowMapJob) as Arc<dyn NativeJob>)]
}
