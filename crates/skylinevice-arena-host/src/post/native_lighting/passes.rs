//! The T2 lighting passes as `NativePass` objects (S5 MV ids, S6b T2).
//!
//! Historical registration/planning adapter. Selected required work now fails
//! whole-plan admission rather than succeeding with missing outputs. The parent
//! calls integration::PreparedFrame at actual source sites for the coherent
//! selected owners; registering this fallback is not installed T2 rendering.

use std::sync::Arc;

use anyhow::Result;
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};

use super::decl::{self, Step as DeclStep};
use super::select::{
    CascadePrepass, ContextBlock, LaserArm, LegacyLighting, LightingPlan, ShadowResolve,
    TiledVariation, context_block_gate,
};
use super::title::{LightingSnapshot, LiveTitle, TitleRead};
use super::{bound_image, log_once};
use crate::startup_deferred_tiled_masks::NativeMaskReset;

/// Native sub-steps that exist today.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStep {
    /// `deferred_tiled` variation 2 through `startup_deferred_tiled_masks`.
    TileMaskReset,
    /// `PrepareDeferredLightingContextWork` 01984EA0: GPU timer begin
    /// (`SetCxRegisterDirect(GpuTimerBeginRegisterList)` + `EventWrite(57)`).
    /// Profiling only; nothing to record natively.
    GpuTimerBegin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    Native(NativeStep),
    /// Requires the parent-selected prepared owner; never a successful skip.
    Required(String),
    /// Stock would not run it this frame.
    Off(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepPlan {
    pub step: &'static str,
    pub action: Action,
}

fn native(step: &'static str, n: NativeStep) -> StepPlan {
    StepPlan {
        step,
        action: Action::Native(n),
    }
}
fn required(step: &'static str, why: impl Into<String>) -> StepPlan {
    StepPlan {
        step,
        action: Action::Required(why.into()),
    }
}
fn off(step: &'static str, why: impl Into<String>) -> StepPlan {
    StepPlan {
        step,
        action: Action::Off(why.into()),
    }
}

/// Executes native sub-steps (Vulkan owners live, fakes in tests).
pub trait LightingBackend {
    fn tile_mask_reset(&mut self, image: usize) -> Result<NativeMaskReset>;
}

/// The live backend: existing native owners in `post/`.
pub struct LiveBackend;

impl LightingBackend for LiveBackend {
    fn tile_mask_reset(&mut self, image: usize) -> Result<NativeMaskReset> {
        crate::startup_deferred_tiled_masks::record_native_mask_reset(image)
    }
}

/// One T2 pass.
pub trait LightingPass: Send + Sync {
    fn id(&self) -> PassId;
    fn name(&self) -> &'static str;
    fn range(&self) -> RangeId;
    fn gate(&self, _globals: &EngineGlobals) -> Gate {
        Gate::Run
    }
    fn plan(&self, globals: &EngineGlobals, snapshot: &LightingSnapshot) -> Vec<StepPlan>;
}

/// Runs a plan: native steps through `backend`, the rest logged once.
/// Returns the number of native steps that recorded GPU work.
pub fn execute(
    pass: &dyn LightingPass,
    plan: &[StepPlan],
    ctx: &mut JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    backend: &mut dyn LightingBackend,
) -> Result<u32> {
    // Default/old registry cannot claim a partial T2 success. Parent installs
    // integration::PreparedFrame hooks for the complete selected owner batch.
    for step in plan {
        if let Action::Required(why) = &step.action {
            anyhow::bail!(
                "{} {} requires selected native frame owner: {} ({why})",
                pass.id().0,
                pass.name(),
                step.step
            );
        }
    }
    let mut recorded = 0;
    for step in plan {
        match &step.action {
            Action::Off(why) => log_once(&format!("{}:{}:off", pass.name(), step.step), || {
                format!(
                    "{} {} [{}]: off: {why}",
                    pass.id().0,
                    pass.name(),
                    step.step
                )
            }),
            Action::Required(_) => unreachable!("whole-plan preflight rejects required owners"),
            Action::Native(NativeStep::GpuTimerBegin) => {
                log_once(&format!("{}:{}:timer", pass.name(), step.step), || {
                    format!(
                        "{} {} [{}]: GPU timer begin replaced by nothing (no native timer queries)",
                        pass.id().0,
                        pass.name(),
                        step.step
                    )
                });
            }
            Action::Native(NativeStep::TileMaskReset) => match backend.tile_mask_reset(image)? {
                NativeMaskReset::Recorded { groups } => {
                    anyhow::ensure!(groups > 0, "required reset has zero dispatch groups");
                    recorded += 1;
                    let declared = emit_declarations(ctx, title, image, DeclStep::TiledMaskReset);
                    log_once(&format!("{}:{}:recorded", pass.name(), step.step), || {
                        format!(
                            "{} {} [{}]: native CS_ResetTilesMask recorded ({groups} groups, {declared})",
                            pass.id().0,
                            pass.name(),
                            step.step
                        )
                    });
                }
                other => anyhow::bail!("required native reset did not record: {other:?}"),
            },
        }
    }
    Ok(recorded)
}

/// S1 declarations of a native sub-step; a missing S1 service is reported,
/// not fatal (the native owner records its own barriers).
fn emit_declarations(
    ctx: &mut JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    step: DeclStep,
) -> String {
    match decl::emit(ctx, title, image, &decl::TILED, step) {
        Ok(n) => format!("{n} title-owned declarations"),
        Err(error) => format!("declarations not emitted: {error:#}"),
    }
}

/// Adapter: a `LightingPass` as the frame graph's `NativePass`.
pub struct Native<P>(pub P);

impl<P: LightingPass> NativePass for Native<P> {
    fn id(&self) -> PassId {
        self.0.id()
    }
    fn range(&self) -> RangeId {
        self.0.range()
    }
    fn gate(&self, globals: &EngineGlobals) -> Gate {
        self.0.gate(globals)
    }
    fn record(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let image = bound_image()
            .ok_or_else(|| anyhow::anyhow!("no mapped title image for selected lighting"))?;
        let title = LiveTitle { image };
        let snapshot = LightingSnapshot::capture(&title)?;
        let plan = self.0.plan(ctx.gates, &snapshot);
        execute(&self.0, &plan, ctx, &title, image, &mut LiveBackend)?;
        Ok(())
    }
}

// ------------------------------------------------------------------ passes

/// MV-06 (range 68): `RunDeferredLightingFramePass` 019850A0. One call per
/// frame: 0369F581 and 0369F5B1 are the two arms of the profiler cell
/// `A3E9CC0` test at 0369F558. The `gBF5F4DC==1 ; gBF5F4DE==1` cells the S5
/// pass list attaches to seq 20 gate the preceding whole-range 0x83
/// declaration at 0369F553 (`[[BF69330]+8]`), not the lighting pass.
pub struct LegacyDeferredLighting;

impl LightingPass for LegacyDeferredLighting {
    fn id(&self) -> PassId {
        PassId("MV-06")
    }
    fn name(&self) -> &'static str {
        "RunDeferredLightingFramePass"
    }
    fn range(&self) -> RangeId {
        68
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).legacy {
            LegacyLighting::Run { intensity } => vec![required(
                "composition",
                format!(
                    "intensity {intensity}: DrawDeferredLightingComposition x3 + GenerateTextureMips_ImCompute \
                     (deferred_lighting 0B3EF9D0) over the main-view G-buffer; targets exist \
                     (startup_deferred_lighting_targets), no native composition pipeline"
                ),
            )],
            LegacyLighting::Off { intensity } => {
                vec![off(
                    "composition",
                    format!("[[0D7000F0]+0x60] = {intensity} <= 0 (019850D8 jbe)"),
                )]
            }
            LegacyLighting::NoSettings => {
                vec![off("composition", "settings object [0D7000F0] is null")]
            }
        }
    }
}

/// MV-07 (range 69): `RenderCascadeShadowPrepass` 0644F760 (arg `[0BED0AC8]`).
pub struct CascadeShadowPrepass;

impl LightingPass for CascadeShadowPrepass {
    fn id(&self) -> PassId {
        PassId("MV-07")
    }
    fn name(&self) -> &'static str {
        "RenderCascadeShadowPrepass"
    }
    fn range(&self) -> RangeId {
        69
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).prepass {
            CascadePrepass::NoView => vec![off("cascades", "cascade view [0BED0AC8] is null")],
            CascadePrepass::Disabled => vec![off(
                "cascades",
                "cascade enable view+0x49F8 == 0 and +0x49F7 != 1",
            )],
            CascadePrepass::Enabled { cascades } => vec![
                required(
                    "targets",
                    "SelectRenderPhaseColorTargets([0BE85BD0],[0BE85BD8]) + depth [0BE85BE0] + PrepareSelectedRenderTargets",
                ),
                required(
                    "per-cascade passes",
                    format!(
                        "{cascades} cascade(s): cascadeshadows technique row pass list via 000AF2A0 kind 1 \
                         (compute), no native cascadeshadows_processing pipeline"
                    ),
                ),
            ],
        }
    }
}

/// MV-08 (range 70, seq 86): `DeferredTiled_FrameLighting` 062F6D30 via
/// `CallRetailDeferredTiledFrameJob` 036A512C, in stock sub-pass order.
pub struct DeferredTiledFrameLighting;

impl LightingPass for DeferredTiledFrameLighting {
    fn id(&self) -> PassId {
        PassId("MV-08")
    }
    fn name(&self) -> &'static str {
        "DeferredTiled_FrameLighting"
    }
    fn range(&self) -> RangeId {
        70
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        let plan = LightingPlan::select(g, s);
        let laser = match plan.laser_if_lit {
            LaserArm::RtLaser => required(
                "laser",
                "RT laser light shadows (062F8BC2, manager 0BED1BF8 active): T3, needs the RT scene owner",
            ),
            LaserArm::Fallback | LaserArm::NoLights => required(
                "laser",
                format!(
                    "fallback variation {} (pass +{:#x}, startup_deferred_tiled_laser_fallback) needs the \
                     worklist light count [job]",
                    TiledVariation::LaserFallback as u32,
                    TiledVariation::LaserFallback.pass_offset()
                ),
            ),
        };
        vec![
            required(
                "worklists",
                "inline062F6D30 gather -> CPU-only062FBA30 sort -> native numerical/resource producer; \
                 requires the selected integration::PreparedFrame CPU snapshot",
            ),
            required(
                "copies",
                "RendererCopyRegion x3 into [0D6FF2E8]/[0B9AAB20]/[0B9AAB28] after the worklists",
            ),
            laser,
            native("mask reset", NativeStep::TileMaskReset),
            required(
                "bounds reset",
                format!(
                    "variation {} (startup_deferred_tiled_bounds) needs the light count",
                    TiledVariation::ResetScreenBounds as u32
                ),
            ),
            required(
                "clusters",
                "SelectRetailTiledDerivedLightClusters 062FA67D over the G-buffer: not native",
            ),
            required("shadow mask", "shadow-mask records: not native"),
            required(
                "portal draw",
                "062FB4BA: TiledPipeline::draw_portal exists, portal stream producer not native",
            ),
            required(
                "proxy draws",
                "4 proxy draws: TiledPipeline::draw_proxy exists, proxy instance records not native",
            ),
        ]
    }
}

/// MV-08 (range 70, seq 87): `RunCascadeShadowTileClassification` 0644AFF0.
pub struct CascadeShadowTileClassification;

impl LightingPass for CascadeShadowTileClassification {
    fn id(&self) -> PassId {
        PassId("MV-08")
    }
    fn name(&self) -> &'static str {
        "RunCascadeShadowTileClassification"
    }
    fn range(&self) -> RangeId {
        70
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        if LightingPlan::select(g, s).classification {
            vec![required(
                "classify/minmax/dilate",
                "DispatchCascadeShadowClassifierWork x3 + DispatchCascadeShadowMinMax x2 \
                 (cascadeshadows_processing 0BE85B78): no native pipelines",
            )]
        } else {
            vec![off(
                "classify/minmax/dilate",
                "aux root [0C167830] (+0x248, +8) not ready or scene state flags & 1 clear (036A5131..515D)",
            )]
        }
    }
}

/// MV-09 (range 71): `RenderCascadeShadowComposite` 0644C9C0.
pub struct CascadeShadowComposite;

impl LightingPass for CascadeShadowComposite {
    fn id(&self) -> PassId {
        PassId("MV-09")
    }
    fn name(&self) -> &'static str {
        "RenderCascadeShadowComposite"
    }
    fn range(&self) -> RangeId {
        71
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).resolve {
            ShadowResolve::Composite => vec![required(
                "composite",
                "DrawTintedCascadeShadowVariant x2 + ApplyRetailRectanglePassAndDrawState x3 \
                 (cascadeshadows_rendering 0BE85DB0): no native pipelines",
            )],
            ShadowResolve::AsyncReveal | ShadowResolve::AsyncOther => vec![off(
                "composite",
                "classifier owner [0BE846A8]+0x108 == 1: resolved by the range-82 arm (036ABC03)",
            )],
        }
    }
}

/// MV-15 (range 81): `PrepareDeferredLightingContextWork` x2 (036B7D29,
/// 036B7DB3), the `im` records, `SubmitDeferredLightingFullscreenHelper` x2
/// (036B858D, 036B8771).
pub struct DeferredLightingContextBlock;

impl LightingPass for DeferredLightingContextBlock {
    fn id(&self) -> PassId {
        PassId("MV-15")
    }
    fn name(&self) -> &'static str {
        "DeferredLightingContextBlock"
    }
    fn range(&self) -> RangeId {
        81
    }
    /// [R 036B7B6C] `cmp dword [0BDAF814], 0; je 036B9071`.
    fn gate(&self, globals: &EngineGlobals) -> Gate {
        if context_block_gate(globals) {
            Gate::Run
        } else {
            Gate::Skip
        }
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).context {
            ContextBlock::Off => vec![off("block", "dword [0BDAF814] == 0 (036B7B73)")],
            ContextBlock::Diverted => vec![required(
                "block",
                "BF0BFC0 != 1 && [0B423420] != 0 && [0B423424] != 0: 036BAC12 arm not mapped",
            )],
            ContextBlock::On { records } => vec![
                native("timer begin", NativeStep::GpuTimerBegin),
                required(
                    "im records",
                    format!(
                        "{records} im records at [0BDAF818] (stride 0x60, im effect 0BDAF828): not native"
                    ),
                ),
                native("timer begin 2", NativeStep::GpuTimerBegin),
                required(
                    "fullscreen helpers",
                    "SubmitDeferredLightingFullscreenHelper([0BF00F40]) and ([0BF00F38]): DW-2 indexed draws not native",
                ),
            ],
        }
    }
}

/// MV-16 (range 82): `DispatchShadowRevealTiles` 0643D350 (036BABDB).
pub struct ShadowRevealTiles;

impl LightingPass for ShadowRevealTiles {
    fn id(&self) -> PassId {
        PassId("MV-16")
    }
    fn name(&self) -> &'static str {
        "DispatchShadowRevealTiles"
    }
    fn range(&self) -> RangeId {
        82
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).resolve {
            ShadowResolve::AsyncReveal => vec![required(
                "reveal",
                "Compute Shadow Reveal tiles (DcbDispatchIndirectWithStateFlush, [0BF1A4A0]): not native",
            )],
            ShadowResolve::AsyncOther => {
                vec![required(
                    "reveal",
                    "async classifier without scene flag 4: 036BA9B9 arm not mapped",
                )]
            }
            ShadowResolve::Composite => vec![off("reveal", "composite path selected in range 71")],
        }
    }
}

/// The passes in S5 pass-list order (seq 20, 34, 86, 87, 147, 252, 275).
pub fn lighting_passes() -> Vec<Arc<dyn NativePass>> {
    vec![
        Arc::new(Native(LegacyDeferredLighting)),
        Arc::new(Native(CascadeShadowPrepass)),
        Arc::new(Native(DeferredTiledFrameLighting)),
        Arc::new(Native(CascadeShadowTileClassification)),
        Arc::new(Native(CascadeShadowComposite)),
        Arc::new(Native(DeferredLightingContextBlock)),
        Arc::new(Native(ShadowRevealTiles)),
    ]
}
