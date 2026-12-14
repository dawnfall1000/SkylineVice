//! The T2 lighting passes as `NativePass` objects (S5 MV ids, S6b T2).
//!
//! Each pass turns the frame's gate snapshot and title snapshot into an
//! ordered list of stock sub-steps ([`StepPlan`]) and executes it: a native
//! sub-step records Vulkan work through its existing owner. A selected missing
//! owner is an error, never successful no-work: later title consumers still
//! require those outputs even when those consumers are not implemented here.
//! Inactive arms are distinct. `plan` is pure and GPU-free.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};
use sv_frame::recording_scope::Domain;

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
    /// 019850A0 resolves the remaining list gates from its live child.
    LegacyFrame,
    CascadeFrame { view: u64, cascades: u32, alternate: bool, wait: bool },
    CascadeWait,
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
    /// Selected work without a native owner. Historical variant name retained
    /// for planner compatibility; execution refuses it before any GPU work.
    Skip(String),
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
fn skip(step: &'static str, why: impl Into<String>) -> StepPlan {
    StepPlan {
        step,
        action: Action::Skip(why.into()),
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
    fn prepare_inputs(&self, _image: usize, _s: &LightingSnapshot) -> Result<()> {
        Ok(())
    }
    fn plan(&self, globals: &EngineGlobals, snapshot: &LightingSnapshot) -> Vec<StepPlan>;
    /// Renderer domain of the stock work the pass replaces (recording scope, t_9035cb1c).
    /// `Unspecified` only for a genuinely mixed pass, with the mixed branches named at the impl.
    fn domain(&self) -> Domain;
}

/// Refuse the entire selected plan before recording any of its substeps.
/// Registration or a reset alone is not the required lighting publication.
pub fn preflight(plan: &[StepPlan]) -> Result<()> {
    if let Some(step) = plan
        .iter()
        .find(|step| matches!(step.action, Action::Skip(_)))
    {
        if let Action::Skip(why) = &step.action {
            bail!(
                "required lighting step {} has no native owner: {why}",
                step.step
            );
        }
    }
    Ok(())
}

/// Runs a fully supported plan: native steps through `backend`, off arms logged.
/// Returns the number of native steps that recorded GPU work.
pub fn execute(
    pass: &dyn LightingPass,
    plan: &[StepPlan],
    ctx: &mut JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    backend: &mut dyn LightingBackend,
) -> Result<u32> {
    preflight(plan).with_context(|| format!("{} {}", pass.id().0, pass.name()))?;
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
            Action::Skip(why) => bail!(
                "required lighting step {} has no native owner: {why}",
                step.step
            ),
            Action::Native(NativeStep::CascadeWait) => super::cascade_access::record(title)?,
            Action::Native(NativeStep::CascadeFrame { view, cascades, alternate, wait }) => {
                super::cascade_targets::record(ctx, title, image, *view, *cascades, *alternate, *wait)
                    .context("MV-07 cascade prepass")?;
            }
            Action::Native(NativeStep::LegacyFrame) => {
                super::legacy_live::record(ctx, image).context("MV-06 legacy frame")?;
            }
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
                other => bail!(
                    "{} {} [{}]: required native reset not recorded: {other:?}",
                    pass.id().0,
                    pass.name(),
                    step.step
                ),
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
    fn domain(&self) -> Domain {
        self.0.domain()
    }
    fn gate(&self, globals: &EngineGlobals) -> Gate {
        self.0.gate(globals)
    }
    fn record(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let image = bound_image().context("required lighting pass has no bound title image")?;
        let title = LiveTitle { image };
        let snapshot = LightingSnapshot::capture(&title)
            .with_context(|| format!("{}: required lighting snapshot unreadable", self.0.name()))?;
        let plan = self.0.plan(ctx.gates, &snapshot);
        self.0.prepare_inputs(image, &snapshot).with_context(|| format!("{} inputs", self.0.name()))?;
        if self.0.id() == PassId("MV-06") {
            log_once("weathering-inputs", || {
                format!("MV-06 weathering preflight {}", super::weathering_inputs::inspect(&title))
            });
        }
        execute(&self.0, &plan, ctx, &title, image, &mut LiveBackend)?;
        if self.0.id() == PassId("MV-06") {
            super::weathering_inputs::accumulate(ctx, &title, image)
                .context("0369F586 weathering accumulation")?;
            super::weathering_inputs::classify(ctx, &title, image)
                .context("0369F58B weathering classification")?;
            // MainView passes a13=0 at 0633B5A8. This arm consumes
            // the classified flags and publishes the C09 indirect arguments.
            crate::startup_output::startup_row180_weathering3::weathering_driver::record_generator(image)
                .context("0633CA6A weathering tile generation")?;
            super::log_once("weathering-generator", || {
                "Weathering CS3147 recorded and published indirect arguments".into()
            });
        }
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
    /// Mixed: DrawDeferredLightingComposition x3 (graphics draws) and
    /// GenerateTextureMips_ImCompute (compute) over the G-buffer.
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).legacy {
            LegacyLighting::Run { .. } => vec![native("composition", NativeStep::LegacyFrame)],
            LegacyLighting::Off { intensity } if intensity > 0. => {
                vec![native("settings", NativeStep::LegacyFrame)]
            }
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
    /// Mixed: SelectRenderPhaseColorTargets + depth target + PrepareSelectedRenderTargets
    /// (graphics targets) and the per-cascade calls via 000AF2A0.
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).prepass {
            CascadePrepass::NoView => vec![off("cascades", "cascade view [0BED0AC8] is null")],
            CascadePrepass::Disabled if s.scene_flags & 2 != 0 => {
                vec![native("cascade wait", NativeStep::CascadeWait)]
            }
            CascadePrepass::Disabled => vec![off(
                "cascades",
                "cascade enable view+0x49F8 == 0 and +0x49F7 != 1",
            )],
            CascadePrepass::Enabled { cascades } => vec![native(
                "cascade frame",
                NativeStep::CascadeFrame {
                    view: s.cascade_view, cascades, alternate: s.cascade_enable_alt == 1,
                    wait: s.scene_flags & 2 != 0,
                },
            )],
        }
    }
}

/// MV-08 (range 70, seq 86): `DeferredTiled_FrameLighting` 062F6D30 via
/// `CallRetailDeferredTiledFrameJob` 036A512C, in stock sub-pass order.
pub struct DeferredTiledFrameLighting;

impl LightingPass for DeferredTiledFrameLighting {
    fn prepare_inputs(&self, image: usize, s: &LightingSnapshot) -> Result<()> {
        super::light_live::prepare(image, s.scene_parity)
    }
    fn id(&self) -> PassId {
        PassId("MV-08")
    }
    fn name(&self) -> &'static str {
        "DeferredTiled_FrameLighting"
    }
    fn range(&self) -> RangeId {
        70
    }
    /// Mixed: CS_ResetTilesMask / bounds reset / cluster selection (compute) and the
    /// RendererCopyRegion copies, portal draw 062FB4BA and four proxy draws (graphics).
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        let plan = LightingPlan::select(g, s);
        let laser = match plan.laser_if_lit {
            LaserArm::RtLaser => skip(
                "laser",
                "RT laser light shadows (062F8BC2, manager 0BED1BF8 active): T3, needs the RT scene owner",
            ),
            LaserArm::Fallback | LaserArm::NoLights => skip(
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
            skip(
                "worklists",
                "pending native light record uploads and selected tiled shader bindings",
            ),
            skip(
                "copies",
                "D6FF2F0 count*512 mapped light records; separate D6FF2E8 0x1002-byte bins/footer and two 0x30-byte masks",
            ),
            laser,
            native("mask reset", NativeStep::TileMaskReset),
            skip(
                "bounds reset",
                format!(
                    "variation {} (startup_deferred_tiled_bounds) needs the light count",
                    TiledVariation::ResetScreenBounds as u32
                ),
            ),
            skip(
                "clusters",
                "SelectRetailTiledDerivedLightClusters 062FA67D over the G-buffer: not native",
            ),
            skip("shadow mask", "shadow-mask records: not native"),
            skip(
                "portal draw",
                "062FB4BA: TiledPipeline::draw_portal exists, portal stream producer not native",
            ),
            skip(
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
    /// DispatchCascadeShadowClassifierWork x3 + DispatchCascadeShadowMinMax x2: compute only.
    fn domain(&self) -> Domain {
        Domain::Compute
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        if LightingPlan::select(g, s).classification {
            vec![skip(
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
    /// DrawTintedCascadeShadowVariant x2 + ApplyRetailRectanglePassAndDrawState x3: draws only.
    fn domain(&self) -> Domain {
        Domain::Graphics
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).resolve {
            ShadowResolve::Composite => vec![skip(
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
    /// im records + SubmitDeferredLightingFullscreenHelper x2 (DW-2 indexed draws); the GPU
    /// timer writes record nothing natively.
    fn domain(&self) -> Domain {
        Domain::Graphics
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
            ContextBlock::Diverted => vec![skip(
                "block",
                "BF0BFC0 != 1 && [0B423420] != 0 && [0B423424] != 0: 036BAC12 arm not mapped",
            )],
            ContextBlock::On { records } => vec![
                native("timer begin", NativeStep::GpuTimerBegin),
                skip(
                    "im records",
                    format!(
                        "{records} im records at [0BDAF818] (stride 0x60, im effect 0BDAF828): not native"
                    ),
                ),
                native("timer begin 2", NativeStep::GpuTimerBegin),
                skip(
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
    /// Compute Shadow Reveal tiles (DcbDispatchIndirectWithStateFlush): compute only.
    fn domain(&self) -> Domain {
        Domain::Compute
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).resolve {
            ShadowResolve::AsyncReveal => vec![skip(
                "reveal",
                "Compute Shadow Reveal tiles (DcbDispatchIndirectWithStateFlush, [0BF1A4A0]): not native",
            )],
            ShadowResolve::AsyncOther => {
                vec![skip(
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
