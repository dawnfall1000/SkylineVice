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
use super::horizon_lights::{self, HorizonOutcome, HorizonRecorder, HorizonRequest};
use super::select::{
    CascadePrepass, ContextBlock, LegacyLighting, LightingPlan, ShadowResolve,
    context_block_gate,
};
use super::title::{LightingSnapshot, LiveTitle, TitleRead};
use super::{bound_image, log_once};
use crate::startup_deferred_tiled_masks::NativeMaskReset;

/// Native sub-steps that exist today.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStep {
    /// 019850A0 resolves the remaining list gates from its live child.
    LegacyFrame,
    /// `classifier`: the range-70 row 99 arm (`0643BEE0` at 036A7BC9, CS124) runs this
    /// frame, so CS124 is a private reader of the sorted 738C9838 upload.
    TiledFrame { parity: u32, laser: super::title::LaserManager, classifier: bool },
    CascadeFrame { view: u64, cascades: u32, alternate: bool, wait: bool },
    CascadeWait,
    CascadeTiles { parity: u32, flags: u32, owner: u64, asynchronous: u8 },
    /// `deferred_tiled` variation 2 through `startup_deferred_tiled_masks`.
    TileMaskReset,
    /// `PrepareDeferredLightingContextWork` 01984EA0: GPU timer begin
    /// (`SetCxRegisterDirect(GpuTimerBeginRegisterList)` + `EventWrite(57)`).
    /// Profiling only; nothing to record natively.
    GpuTimerBegin,
    /// Range-81 horizon prelude 036BAC12..036BB601 (`horizon_lights`): DistantObjects cull
    /// compute + indirect draw, in front of the im block.
    HorizonPrelude,
    /// Range-81 im records (036B7D81 loop) through K2's recorder; see
    /// [`IM_RECORDS_INTEGRATION_POINT`].
    ImRecords { records: u32 },
    /// Out-of-line `DispatchShadowRevealTiles` 0643D350 (036BABDB) through
    /// `cascade_reveal_live`: 18 indirect dispatches CS137..CS154.
    ShadowReveal { parity: u32, owner: u64 },
}

/// K2 integration point (`K2-mv15-decisions.md`): the im-record recorder lives in K2's
/// `post/native_lighting` module and is not on this branch. To integrate, implement
/// [`record_im_records`] as a call to K2's `record_im_records(ctx, records)` and replace the
/// `skip("im records", ..)` in `DeferredLightingContextBlock::plan` by
/// `native("im records", NativeStep::ImRecords { records })`.
pub const IM_RECORDS_INTEGRATION_POINT: &str =
    "im records: K2 recorder `record_im_records(ctx, records)` not integrated on this branch \
     (passes.rs IM_RECORDS_INTEGRATION_POINT)";

/// The K2 entry, called once per frame for the whole `[0BDAF818]` array in stock order
/// (per-record query begin, pass-93 select, shape switch 09D2F714, draw, camera restore, query
/// end). Returns the number of draws recorded.
pub(super) fn record_im_records(ctx: &mut JobCtx<'_>, records: u32) -> Result<u32> {
    // Selected world draws whose native inputs are not owned yet are omitted and logged by
    // name (AGENTS: record independent ready draws, log skipped draws with the reason); the
    // stock continuation (036B8D8B) still runs. Nothing is reported as recorded.
    match super::im_records::record_im_records(ctx, records) {
        Ok(receipt) => {
            if !receipt.skipped.is_empty() {
                log_once("mv15-im-records-skipped", || {
                    format!(
                        "MV-15 im records: {} of {} draws not recorded (CPU camera stores and row 258 ran in stock order): {}",
                        receipt.skipped.len(),
                        receipt.summary.records,
                        receipt.skipped.join("; ")
                    )
                });
            }
            Ok(receipt.recorded)
        }
        Err(error) => {
            log_once("mv15-im-records-omitted", || {
                format!("MV-15 im records: {records} selected records omitted (draws not recorded): {error:#}")
            });
            Ok(0)
        }
    }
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
    /// MV-15 horizon prelude recorder (`horizon_lights::LiveRecorder` live).
    fn horizon_lights(
        &mut self,
        ctx: &mut JobCtx<'_>,
        image: usize,
        request: &HorizonRequest,
        ops: &[horizon_lights::HorizonOp],
    ) -> Result<HorizonOutcome> {
        horizon_lights::LiveRecorder.record(ctx, image, request, ops)
    }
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
            Action::Native(NativeStep::TiledFrame { parity, laser, classifier }) => {
                recorded += super::light_live::record(
                    ctx, image, *parity, *laser, *classifier, backend, title,
                )
                    .context("DeferredTiled_FrameLighting")?;
            }
            Action::Native(NativeStep::CascadeTiles { parity, flags, owner, asynchronous }) => {
                // cascade_live records every ready step and publishes per-output receipts; a
                // refused step (e.g. CS131 without a complete range-54 atlas receipt when a caster
                // was skipped by name) is omitted by name and its consumers see no receipt. The
                // frame continues in stock order; nothing partial is published as complete.
                match super::cascade_live::record(ctx, title, image, *parity, *flags, *owner, *asynchronous) {
                    Ok(n) => recorded += n,
                    Err(error) => log_once("mv08-cascade-omitted", || {
                        format!("MV-08 cascade tiles: refused steps OMITTED (not recorded): {error:#}")
                    }),
                }
            }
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
            Action::Native(NativeStep::HorizonPrelude) => {
                let request = HorizonRequest::capture(title).context("MV-15 horizon prelude")?;
                let ops = horizon_lights::sequence(&request);
                log_once(&format!("{}:{}:request", pass.name(), step.step), || {
                    format!(
                        "{} {} [{}]: gate BF0BFC0 != 1, B423420 {}, B423424 {}: {}",
                        pass.id().0,
                        pass.name(),
                        step.step,
                        request.lights,
                        request.capacity,
                        horizon_lights::describe(&request)
                    )
                });
                match backend.horizon_lights(ctx, image, &request, &ops)? {
                    HorizonOutcome::Recorded { dispatches, draws } => {
                        anyhow::ensure!(
                            dispatches == 1 && draws == 1,
                            "horizon prelude recorded {dispatches} dispatches / {draws} draws, stock records 1/1"
                        );
                        recorded += 1;
                    }
                    // Independent world draws that only blend into the main colour target; no CPU
                    // consumer reads their outputs. Logged as omitted (never as recorded) and the
                    // im block continues, as stock rejoins it at 036B7B6C.
                    HorizonOutcome::Omitted { reasons } => {
                        log_once(&format!("{}:{}:omitted", pass.name(), step.step), || {
                            format!(
                                "{} {} [{}]: OMITTED, not recorded ({} ops): {}",
                                pass.id().0,
                                pass.name(),
                                step.step,
                                ops.len(),
                                reasons.join("; ")
                            )
                        })
                    }
                }
            }
            Action::Native(NativeStep::ImRecords { records }) => {
                recorded += record_im_records(ctx, *records).context("MV-15 im records")?;
            }
            Action::Native(NativeStep::ShadowReveal { parity, owner }) => {
                // The reveal's inputs are not all native yet (classifier CS123..130, ~30 reveal
                // bindings, scene13 / A4A0 receipts). Omit it by name and continue with the stock
                // order: the resolve target keeps only the CS121 unified clear this frame. Never
                // counted as recorded.
                match super::cascade_reveal_live::record(ctx, title, image, *parity, *owner) {
                    Ok(n) => recorded += n,
                    Err(error) => log_once("mv09-reveal-omitted", || {
                        format!("MV-09 shadow reveal OMITTED before tile reads: {error:#}")
                    }),
                }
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
pub(super) fn emit_declarations(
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
            // Selection evidence only. No graphics attachment/state handoff yet.
            use crate::startup_output::startup_row180_weathering3::weathering_driver as driver;
            let flags = driver::tiled_flags(image);
            let key = match flags.as_ref().map(|f| f & 1) {
                Ok(0) => "weathering-bank-low",
                Ok(_) => "weathering-bank-high",
                Err(_) => "weathering-bank-unreadable",
            };
            super::log_once(key, || {
                let selected = flags.and_then(|f| driver::select_tiles(image, f));
                let tiles = match selected {
                    Ok(t) => t,
                    Err(e) => return format!("Weathering tiled draws skipped: {e:#}"),
                };
                let mut missing = Vec::new();
                let mut ready = Vec::new();
                for tile in tiles {
                    match tile {
                        Ok(t) => ready.push(format!("{}:{}@{:#x}=VS{}/PS{}", t.bin, t.slot, t.pass,
                            t.vertex.ordinal, t.pixel.ordinal)),
                        Err(e) => missing.push(format!("{e:#}")),
                    }
                }
                format!("Weathering tiled draws skipped pending graphics state and attachments: {key} selected={} [{}] missing={missing:?}",
                    ready.len(), ready.join(","))
            });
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
    fn plan(&self, _: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        vec![native("tiled frame", NativeStep::TiledFrame {
            parity: s.scene_parity, laser: s.laser, classifier: classifier_arm(s),
        })]
    }
}

/// Row 99 (`0643BEE0` at 036A7BC9, CS124) runs only when `owner+0x108 == 1`
/// (036A7BA2) on an enabled scene with a classifier owner: the async arms of
/// [`super::select::shadow_resolve`]. Bank bit 2 only picks reveal versus the
/// directional finalizer; it does not gate CS124.
pub(super) fn classifier_arm(s: &LightingSnapshot) -> bool {
    s.scene_flags & 1 != 0 && s.classifier_owner != 0 && s.classifier_async == 1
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
    /// The early and tail branches share one classifier.
    fn domain(&self) -> Domain {
        Domain::Compute
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        if LightingPlan::select(g, s).classification {
            vec![native("classify/minmax/dilate", NativeStep::CascadeTiles {
                parity: s.scene_parity, flags: s.scene_flags,
                owner: s.classifier_owner, asynchronous: s.classifier_async,
            })]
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
            ShadowResolve::Off => vec![off(
                "composite",
                "bank flag +0x61B0 bit 0 clear (036ABBAD je 036ABC96): 036ABC5A not reached",
            )],
            ShadowResolve::Composite => vec![skip(
                "composite",
                "DrawTintedCascadeShadowVariant x2 + ApplyRetailRectanglePassAndDrawState x3 \
                 (cascadeshadows_rendering 0BE85DB0): no native pipelines",
            )],
            ShadowResolve::AsyncReveal | ShadowResolve::AsyncOther => vec![off(
                "composite",
                "classifier owner [0BE846A8]+0x108 == 1: resolved by the out-of-line arm (036ABC03)",
            )],
        }
    }
}

/// MV-15 (range 81): the horizon prelude (036BAC12, `horizon_lights`), then the im block
/// (`PrepareDeferredLightingContextWork` 036B7D29, the `im` records with their per-record timer
/// 036B7DB3 and `SubmitDeferredLightingFullscreenHelper` meshes 036B858D / 036B8771).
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
    /// Mixed: the horizon prelude is a compute cull + indirect draw; the im records are indexed
    /// draws; the GPU timer writes record nothing natively.
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
    /// [R 036B7B3C..036B7B6C] prelude gate, then `cmp dword [0BDAF814], 0; je 036B9071`.
    fn gate(&self, globals: &EngineGlobals) -> Gate {
        if context_block_gate(globals) {
            Gate::Run
        } else {
            Gate::Skip
        }
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        let plan = LightingPlan::select(g, s);
        let mut steps = vec![if plan.horizon_prelude {
            native("horizon lights", NativeStep::HorizonPrelude)
        } else {
            off(
                "horizon lights",
                "BF0BFC0 == 1, [0B423420] == 0 or [0B423424] == 0 (036B7B3C..036B7B66)",
            )
        }];
        match plan.context {
            ContextBlock::Off => steps.push(off("block", "dword [0BDAF814] == 0 (036B7B73)")),
            ContextBlock::On { records } => {
                steps.push(native("timer begin", NativeStep::GpuTimerBegin));
                steps.push(native("im records", NativeStep::ImRecords { records }));
            }
        }
        steps
    }
}

/// MV-09 (range 71): `DispatchShadowRevealTiles` 0643D350 (036BABDB).
pub struct ShadowRevealTiles;

impl LightingPass for ShadowRevealTiles {
    fn id(&self) -> PassId {
        PassId("MV-09")
    }
    fn name(&self) -> &'static str {
        "DispatchShadowRevealTiles"
    }
    fn range(&self) -> RangeId {
        71
    }
    /// Compute Shadow Reveal tiles (DcbDispatchIndirectWithStateFlush): compute only.
    fn domain(&self) -> Domain {
        Domain::Compute
    }
    fn plan(&self, g: &EngineGlobals, s: &LightingSnapshot) -> Vec<StepPlan> {
        match LightingPlan::select(g, s).resolve {
            ShadowResolve::Off => vec![off(
                "reveal",
                "bank flag +0x61B0 bit 0 clear (036ABBAD je 036ABC96): out-of-line arm skipped",
            )],
            ShadowResolve::AsyncReveal => vec![native(
                "reveal",
                NativeStep::ShadowReveal { parity: s.scene_parity, owner: s.classifier_owner },
            )],
            // Named refusal: contract N maps only the branch (036BA9B9 binds, pass record,
            // then 06439800), not the finalizer's inputs; PreparedDirectional has no live caller.
            ShadowResolve::AsyncOther => vec![skip(
                "directional finalizer",
                "owner+0x108 == 1, bank flag bit 2 clear: inline directional finalizer 036BA9B9 + \
                 06439800 (PreparedDirectional) not mapped by contract N",
            )],
            ShadowResolve::Composite => vec![off(
                "reveal",
                "owner null or +0x108 != 1: 036ABC5A calls RenderCascadeShadowComposite 0644C9C0, \
                 owned by MV-09",
            )],
        }
    }
}

/// The passes in S5 execution order (seq 20, 34, 86, 87, 147 or 275, 252).
pub fn lighting_passes() -> Vec<Arc<dyn NativePass>> {
    vec![
        Arc::new(Native(LegacyDeferredLighting)),
        Arc::new(Native(CascadeShadowPrepass)),
        Arc::new(Native(DeferredTiledFrameLighting)),
        Arc::new(Native(CascadeShadowTileClassification)),
        Arc::new(Native(CascadeShadowComposite)),
        Arc::new(Native(ShadowRevealTiles)),
        Arc::new(Native(DeferredLightingContextBlock)),
    ]
}
