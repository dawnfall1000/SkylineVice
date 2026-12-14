//! Parent-facing lighting transaction. Preparation admits the WHOLE selected
//! sequence. Individual hooks are called at their actual S5 sites; this module
//! never flattens range68..82 or submits another owner's command buffer.
use super::cascade_record as shadow;
use super::integration_cpu::{CpuFrame, CpuPayload};
use super::interface::{FrameIdentity, RayPath, ShadowPath};
use super::legacy::{LegacyProducer, PreparedLegacy};
use super::record::{PreparedLighting, ProducerDependency};
use super::worklists::{LightHistory, PreparedWorklist, WorklistOutputs};
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use std::{collections::VecDeque, num::NonZeroU32, sync::Arc};
use sv_frame::startup_frame_commands::{FrameCommands, GenerationStatus};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Site {
    pub range: sv_frame::frame_graph::RangeId,
    /// Original call-site sequence and substep, NOT a guessed stage ordinal.
    pub sequence: u32,
    pub substep: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Legacy,
    Tiled,
    Initialize,
    Classify,
    Reveal,
    Directional,
    Processing,
}

/// Keep missing required owners explicit. Never turn these into OffByTitle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unsupported {
    RtLaser,
    LegacyTail,
    RasterComposite,
    CascadeRasterSetup,
    ContextImFullscreen,
    ZeroLightClassifierWithoutNumericOwner,
    ForeignQueueTransfer,
}

/// Produced from the parent's real world camera/scene row and ONE frozen gate
/// snapshot. No loading-frame values or forced-off GI/RT defaults exist here.
pub(crate) struct Selection {
    pub frame: FrameIdentity,
    pub camera: super::light_numeric::Camera,
    pub globals: sv_frame::frame_graph::EngineGlobals,
    pub title: super::title::LightingSnapshot,
    pub legacy: bool,
    pub tiled: bool,
    pub shadow: ShadowPath,
    pub ray_path: RayPath,
    pub gi_selected: bool,
    /// Complete original source-selected invocation list, including repetitions.
    pub expected: Vec<(Site, Kind)>,
    /// Any selected required service without an owner prevents preparation.
    pub unsupported: Vec<Unsupported>,
    /// Original source choice and site for each selected processing writer.
    pub processing: Vec<(Site, shadow::ProcessingSite)>,
    pub directional_source: Option<shadow::DirectionalSource>,
}

/// Reserves selected CS280 content for whole-frame preparation without claiming
/// that it exists. Only record_next's successful exact tiled owner fulfills it.
/// Shadow preflight refuses an unfulfilled reservation even on the same segment.
pub(crate) struct Scene13Plan {
    owner: Arc<PreparedLighting>,
    dependency: Arc<shadow::WrittenDependency>,
    sampling: Arc<shadow::reveal_adapter::RevealSamplingInput>,
}
impl Scene13Plan {
    pub(crate) fn prepare(
        owner: Arc<PreparedLighting>,
        rec: &Recording<'_>,
        queue_family: u32,
        source: sv_frame::startup_scene_registry::Scene13SourceLease,
        output: shadow::OutputPublication,
    ) -> Result<Self> {
        let identity = source.identity();
        owner.scene13_write(&source, output.value())?;
        let p = source.primary();
        use ash::vk::Handle;
        let dependency = Arc::new(shadow::WrittenDependency::reserve_scene13(
            rec,
            output.value(),
            queue_family,
            shadow::WrittenResource::Image {
                backing: p.backing_identity.get(),
                image: p.image.as_raw(),
            },
        )?);
        let sampling = shadow::reveal_adapter::RevealSamplingInput::from_source(
            owner.requirements().frame,
            source,
            identity,
            output.value(),
            dependency.clone(),
        )?;
        Ok(Self {
            owner,
            dependency,
            sampling,
        })
    }
    pub(crate) fn sampling(&self) -> Arc<shadow::reveal_adapter::RevealSamplingInput> {
        self.sampling.clone()
    }
}

pub(crate) enum Operation {
    Legacy(Arc<PreparedLegacy>),
    Tiled(Arc<PreparedLighting>),
    Initialize(shadow::PreparedInitialization),
    Classify(shadow::PreparedClassification),
    Reveal(shadow::PreparedReveal),
    Directional(shadow::PreparedDirectional),
    Processing(shadow::PreparedProcessing),
}
impl Operation {
    fn kind(&self) -> Kind {
        match self {
            Self::Legacy(_) => Kind::Legacy,
            Self::Tiled(_) => Kind::Tiled,
            Self::Initialize(_) => Kind::Initialize,
            Self::Classify(_) => Kind::Classify,
            Self::Reveal(_) => Kind::Reveal,
            Self::Directional(_) => Kind::Directional,
            Self::Processing(_) => Kind::Processing,
        }
    }
}

fn validate_plan(selection: &Selection, actual: &[(Site, Kind)]) -> Result<()> {
    ensure!(
        selection.frame.publication != 0 && selection.frame.selected_scene_row != 0,
        "lighting requires actual world frame and scene row identity"
    );
    ensure!(
        selection.unsupported.is_empty(),
        "selected required lighting services unadmitted: {:?}",
        selection.unsupported
    );
    ensure!(
        actual == selection.expected,
        "missing/reordered/extra selected lighting invocation"
    );
    ensure!(
        actual.windows(2).all(|p| p[0].0 < p[1].0),
        "lighting source sites not strictly ordered"
    );
    let plan = super::select::LightingPlan::select(&selection.globals, &selection.title);
    let source_legacy = match plan.legacy {
        super::select::LegacyLighting::Run { .. } => true,
        super::select::LegacyLighting::Off { .. } => false,
        super::select::LegacyLighting::NoSettings => {
            anyhow::bail!("required legacy settings unavailable")
        }
    };
    ensure!(
        selection.legacy == source_legacy,
        "legacy selection differs from captured source gate"
    );
    ensure!(
        selection.tiled,
        "mainview seq86 tiled producer is source-unconditional"
    );
    let source_shadow = match plan.resolve {
        super::select::ShadowResolve::Off => ShadowPath::OffByTitle,
        super::select::ShadowResolve::Composite => ShadowPath::RasterComposite,
        super::select::ShadowResolve::AsyncReveal => ShadowPath::AsyncReveal,
        super::select::ShadowResolve::AsyncOther => ShadowPath::AsyncOther,
    };
    ensure!(
        selection.shadow == source_shadow,
        "shadow selection differs from captured source gates"
    );
    ensure!(
        !matches!(plan.prepass, super::select::CascadePrepass::Enabled { .. }),
        "selected cascade prepass target/raster setup owner is not delivered"
    );
    ensure!(
        !matches!(plan.prepass, super::select::CascadePrepass::NoView),
        "required cascade view unavailable"
    );
    ensure!(
        matches!(plan.context, super::select::ContextBlock::Off) && !plan.horizon_prelude,
        "selected context im/fullscreen or horizon prelude native owner not delivered"
    );
    let count = |kind| actual.iter().filter(|(_, k)| *k == kind).count();
    ensure!(
        count(Kind::Classify) == usize::from(plan.classification),
        "classification selection differs from source snapshot"
    );
    ensure!(
        count(Kind::Initialize) == count(Kind::Classify),
        "classification requires exact original initialization invocation"
    );
    ensure!(
        count(Kind::Legacy) == usize::from(selection.legacy)
            && count(Kind::Tiled) == usize::from(selection.tiled),
        "independent legacy/tiled selections changed"
    );
    for (site, kind) in actual {
        ensure!(
            match kind {
                Kind::Legacy => site.range == 68 && site.sequence == 20 && site.substep == 0,
                Kind::Tiled => *site == (Site { range: 70, sequence: 86, substep: 0 }),
                Kind::Initialize => site.range == 70 && site.sequence == 86 && site.substep == 1,
                Kind::Classify => *site == (Site { range: 70, sequence: 87, substep: 0 }),
                Kind::Reveal | Kind::Directional => site.range == 82 && site.sequence == 275 && site.substep == 0,
                // No generic processing arm may occupy a source-off hook.
                // Only explicitly source-selected range82 writers are supported.
                Kind::Processing => site.range == 82 && site.sequence < 275
                    && selection.processing.iter().filter(|(s, _)| s == site).count() == 1,
            },
            "selected native operation at wrong original range"
        );
    }
    ensure!(selection.processing.len() == count(Kind::Processing), "extra/missing selected processing sites");
    if plan.classification {
        let init = actual.iter().position(|(_, k)| *k == Kind::Initialize).context("missing init")?;
        let classify = actual.iter().position(|(_, k)| *k == Kind::Classify).context("missing classifier")?;
        ensure!(init < classify, "classification before initialization");
    }
    match selection.shadow {
        ShadowPath::OffByTitle => ensure!(
            count(Kind::Initialize)
                + count(Kind::Classify)
                + count(Kind::Reveal)
                + count(Kind::Directional)
                == 0,
            "shadow work was manufactured on a title-off path"
        ),
        ShadowPath::AsyncReveal => {
            ensure!(
                count(Kind::Initialize) == 1
                    && count(Kind::Classify) == 1
                    && count(Kind::Reveal) == 1
                    && count(Kind::Directional) == 0,
                "async reveal needs real init/classification/18-slot consumption"
            );
            let index = |kind| {
                actual
                    .iter()
                    .position(|(_, k)| *k == kind)
                    .expect("count verified")
            };
            ensure!(
                index(Kind::Initialize) < index(Kind::Classify)
                    && index(Kind::Classify) < index(Kind::Reveal),
                "shadow arguments consumed before actual production"
            );
        }
        ShadowPath::AsyncOther => ensure!(
            count(Kind::Directional) == 1 && count(Kind::Reveal) == 0,
            "selected directional finalizer missing/substituted"
        ),
        ShadowPath::RasterComposite => anyhow::bail!(
            "selected cascade raster composite owner not delivered; no successful skip"
        ),
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StageReceipt {
    site: Site,
    kind: Kind,
    commands: NonZeroU32,
    completion: sv_frame::FrameGeneration,
    command: ash::vk::CommandBuffer,
}
impl StageReceipt {
    pub(crate) fn site(&self) -> Site {
        self.site
    }
    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }
    pub(crate) fn commands(&self) -> NonZeroU32 {
        self.commands
    }
    pub(crate) fn completion(&self) -> sv_frame::FrameGeneration {
        self.completion
    }
}

/// Not Clone: the pending CPU history can be committed only once.
#[derive(Default)]
pub(crate) struct AcceptedLightingState {
    identity: Arc<()>,
    version: u64,
    infinite_count: u32,
}
impl AcceptedLightingState {
    pub(crate) fn infinite_count(&self) -> u32 { self.infinite_count }
}

/// Count/parity exposed only after actual final submission/history acceptance.
/// Parent routes native consumers or publishes these exact values to surviving
/// stock CPU continuations; this object does not emulate renderer TLS/context.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AcceptedCounts {
    pub frame: FrameIdentity,
    pub count: i32,
    pub parity: u32,
    pub history_version: u64,
    pub infinite_count: u32,
}

pub(crate) struct PreparedFrame {
    selection: Selection,
    accepted_state: Arc<()>,
    accepted_version: u64,
    cpu: Option<Arc<CpuPayload>>,
    dependencies: Vec<ProducerDependency>,
    scene13: Option<Scene13Plan>,
    history: Option<PreparedWorklist>,
    operations: VecDeque<(Site, Operation)>,
    initialized: Option<shadow::ArgumentsInitialized>,
    arguments: Option<shadow::ArgumentsProduced>,
    receipts: Vec<StageReceipt>,
    shadow_outputs: Vec<shadow::ShadowResult>,
    processing_outputs: Vec<shadow::ProcessingResult>,
    legacy_outputs: Vec<super::legacy::LegacyReceipt>,
    infinite_count: Option<u32>,
    poisoned: bool,
    next_hook: usize,
}
impl PreparedFrame {
    pub(crate) fn prepare(
        selection: Selection,
        cpu: Option<CpuFrame>,
        operations: Vec<(Site, Operation)>,
        dependencies: Vec<ProducerDependency>,
        scene13: Option<Scene13Plan>,
        accepted_state: &AcceptedLightingState,
    ) -> Result<Self> {
        if let Some(plan) = &scene13 {
            ensure!(
                operations
                    .iter()
                    .filter(
                        |(_, op)| matches!(op,Operation::Tiled(p) if Arc::ptr_eq(p,&plan.owner))
                    )
                    .count()
                    == 1,
                "scene13 plan is not owned by the exact selected CS280 operation"
            );
        }
        let actual: Vec<_> = operations
            .iter()
            .map(|(site, op)| (*site, op.kind()))
            .collect();
        validate_plan(&selection, &actual)?;
        let has_cpu_reader = operations
            .iter()
            .any(|(_, op)| matches!(op, Operation::Tiled(_) | Operation::Classify(_)));
        ensure!(
            !cpu.is_some() || selection.tiled,
            "non-tiled frames cannot advance worklist history"
        );
        ensure!(
            cpu.is_some() == has_cpu_reader,
            "CPU producer must match actual selected numerical consumers"
        );
        if let Some(cpu) = &cpu {
            ensure!(
                cpu.payload.batch.frame == selection.frame
                    && super::integration_cpu::camera_equal(cpu.payload.camera, selection.camera),
                "CPU batch from another frame/scene/camera"
            );
        }
        for dependency in &dependencies {
            ensure!(
                dependency.resource.frame == selection.frame && dependency.resource.generation != 0,
                "foreign/stale selected external service publication"
            );
        }
        require_service_roles(
            selection.ray_path,
            selection.gi_selected,
            &dependencies.iter().map(|d| d.role).collect::<Vec<_>>(),
        )?;
        if let Some(cpu) = &cpu {
            for light in &cpu.payload.batch.resources {
                if let Some(super::light_resources::ResourceLease {
                    native: super::integration_cpu::LightResource::Acceleration(a),
                    ..
                }) = &light.resource2
                {
                    ensure!(
                        a.path == selection.ray_path
                            && dependencies.iter().any(|d| d.resource == a.publication
                                && d.completion == a.completion
                                && d.role == super::record::DependencyRole::RayScene(a.path)
                                && Arc::ptr_eq(&d.lease, &a.lease)),
                        "actual selected resource2 build completion absent from frame service inputs"
                    );
                }
            }
        }
        let mut readers = Vec::new();
        for (_, op) in &operations {
            match op {
                Operation::Tiled(owner) => readers.extend(owner.numeric_readers()),
                Operation::Classify(owner) => readers.push(owner.numeric_selection()),
                _ => {}
            }
        }
        if let Some(cpu) = &cpu {
            require_readers(&cpu.payload.batch.consumer_manifest, &readers)?;
        }
        let initialization = operations.iter().find_map(|(_, op)| {
            if let Operation::Initialize(p) = op {
                Some(p)
            } else {
                None
            }
        });
        let classification = operations.iter().find_map(|(_, op)| {
            if let Operation::Classify(p) = op {
                Some(p)
            } else {
                None
            }
        });
        if let Some(classification) = classification {
            let init = initialization.context("classification lacks original init owner")?;
            classification.preflight_initialization(init)?;
            ensure!(init.frame() == selection.frame, "foreign initialization frame");
            ensure!(classification.selection().ray_counts == (selection.ray_path != RayPath::OffByTitle),
                "classification ray branch differs from frozen scene selection");
            for (_, op) in &operations {
                if let Operation::Reveal(reveal) = op {
                    reveal.join_classification(classification)?;
                }
            }
        }
        // Every selected owner and cross-component numerical join is admitted
        // before publishing shared bindings or encoding the first command.
        for (site, op) in &operations {
            match op {
                Operation::Legacy(owner) => {
                    ensure!(owner.frame() == selection.frame, "foreign legacy frame")
                }
                Operation::Tiled(owner) => {
                    let requirements = owner.requirements();
                    ensure!(requirements.previous_infinite_count == accepted_state.infinite_count,
                        "previous infinite count differs from accepted persistent owner state");
                    ensure!(
                        requirements.frame == selection.frame
                            && requirements.legacy_selected == selection.legacy
                            && requirements.tiled_selected == selection.tiled
                            && requirements.ray_path == selection.ray_path
                            && requirements.gi_selected == selection.gi_selected,
                        "selected GPU gate snapshot changed"
                    );
                    let cpu = &cpu.as_ref().context("missing CPU owner")?.payload;
                    let expected_rt = matches!(
                        super::select::laser_arm(cpu.batch.numeric.len() as u32, &selection.title),
                        super::select::LaserArm::RtLaser
                    );
                    ensure!(
                        requirements.rt_laser_selected == expected_rt,
                        "laser-manager gate was replaced by global RT enable"
                    );
                    owner.join_cpu(cpu)?;
                    for d in owner.dependencies() {
                        ensure!(
                            dependencies.iter().any(|f| same_dependency(d, f)),
                            "tiled owner binds a different external service publication/completion/lease"
                        );
                    }
                }
                Operation::Classify(owner) => owner.join_cpu(
                    &cpu.as_ref()
                        .context("missing classifier CPU owner")?
                        .payload,
                )?,
                Operation::Reveal(reveal) => {
                    let plan = scene13
                        .as_ref()
                        .context("same-frame reveal needs actual selected CS280 plan")?;
                    ensure!(
                        Arc::ptr_eq(reveal.source(), &plan.sampling),
                        "reveal does not consume this selected CS280 source reservation"
                    );
                }
                Operation::Directional(owner) => owner.preflight_selection(
                    selection.frame, selection.ray_path,
                    selection.directional_source.context("missing frozen directional source choice")?,
                )?,
                Operation::Processing(owner) => {
                    let source = selection.processing.iter().find(|(s, _)| s == site)
                        .context("processing has no frozen source site")?.1;
                    owner.preflight_selection(selection.frame, source)?;
                }
                Operation::Initialize(_) => {}
            }
        }
        let (cpu, history) = match cpu {
            Some(cpu) => (Some(cpu.payload), Some(cpu.history)),
            None => (None, None),
        };
        Ok(Self {
            accepted_state: accepted_state.identity.clone(),
            accepted_version: accepted_state.version,
            selection,
            cpu,
            dependencies,
            scene13,
            history,
            operations: operations.into(),
            initialized: None,
            arguments: None,
            receipts: Vec::new(),
            shadow_outputs: Vec::new(),
            processing_outputs: Vec::new(),
            legacy_outputs: Vec::new(),
            infinite_count: None,
            poisoned: false,
            next_hook: 0,
        })
    }

    /// Runs one original MainView hook, using the parent's existing recording
    /// service. The hook order includes source-off hooks; no timer/no-op is a
    /// recorded command. No unrelated GI/RT work is moved between these hooks.
    /// # Safety
    /// Same recording/device/source-site obligations as record_next.
    pub(crate) unsafe fn record_hook(
        &mut self,
        hook: Hook,
        rec: &mut Recording<'_>,
        image_key: usize,
        family: u32,
        lighting: &mut dyn FnMut(&ProducerDependency, &Recording<'_>) -> Result<()>,
        legacy: &mut dyn FnMut(&LegacyProducer, &Recording<'_>) -> Result<()>,
    ) -> Result<HookReceipt> {
        ensure!(
            HOOKS.get(self.next_hook) == Some(&hook),
            "missing/repeated/reordered MainView lighting hook"
        );
        let selected = self.operations.iter().any(|(s, _)| hook.contains(*s));
        ensure!(selected != self.source_off(hook), "source-off hook operation mismatch before commands");
        let mut commands = 0u32;
        while self
            .operations
            .front()
            .is_some_and(|(site, _)| hook.contains(*site))
        {
            let site = self.operations.front().expect("checked front").0;
            let receipt =
                unsafe { self.record_next(site, rec, image_key, family, lighting, legacy) }?;
            commands = commands
                .checked_add(receipt.commands.get())
                .context("hook command count overflow")?;
        }
        if commands == 0 {
            ensure!(
                self.source_off(hook),
                "selected lighting hook has no actual recorded work"
            );
        }
        self.next_hook += 1;
        Ok(HookReceipt {
            hook,
            frame: self.selection.frame,
            commands: NonZeroU32::new(commands),
        })
    }
    fn source_off(&self, hook: Hook) -> bool {
        let plan =
            super::select::LightingPlan::select(&self.selection.globals, &self.selection.title);
        match hook {
            Hook::Legacy => !self.selection.legacy,
            Hook::Prepass => matches!(plan.prepass, super::select::CascadePrepass::Disabled),
            Hook::Classification => !plan.classification,
            Hook::Composite => self.selection.shadow != ShadowPath::RasterComposite,
            Hook::Context => {
                matches!(plan.context, super::select::ContextBlock::Off) && !plan.horizon_prelude
            }
            Hook::Tiled | Hook::Reveal => false,
        }
    }

    /// Optional shared-root publication, AFTER whole-sequence admission. Private
    /// recording uses the same uploads directly and need not mutate BindTables.
    pub(crate) fn publish_shared(
        &self,
        tables: &mut sv_prim::bind_tables::BindTables,
        slots: super::record::uploads::LightPublishSlots,
        actual_complete_readers: &[super::interface::SelectedPass],
        footer_readers: &[super::interface::SelectedPass],
    ) -> Result<()> {
        ensure!(
            !self.poisoned && self.receipts.is_empty(),
            "cannot publish after recording/abort"
        );
        let cpu = self.cpu.as_ref().context("no selected CPU publication")?;
        cpu.uploads
            .publish_shared(tables, slots, actual_complete_readers, footer_readers)
    }

    /// The caller queries real upstream submissions/queue dependencies against
    /// their existing owners. No fabricated ready labels are accepted here.
    /// # Safety
    /// Valid frame-owned recording, actual source site, same device/family, no
    /// active raster scope. Never rewind ring/tracker state on an encoded error.
    pub(crate) unsafe fn record_next(
        &mut self,
        site: Site,
        rec: &mut Recording<'_>,
        image_key: usize,
        queue_family: u32,
        lighting_dependency: &mut dyn FnMut(&ProducerDependency, &Recording<'_>) -> Result<()>,
        legacy_dependency: &mut dyn FnMut(&LegacyProducer, &Recording<'_>) -> Result<()>,
    ) -> Result<StageReceipt> {
        ensure!(!self.poisoned, "lighting suffix already failed/aborted");
        ensure!(
            self.operations
                .front()
                .is_some_and(|(next, _)| *next == site),
            "wrong/repeated/missing source site"
        );
        let completion = rec
            .key
            .context("lighting needs real frame completion ownership")?;
        // Protect ALL CPU-selected resources, including resource1/resource2 not
        // read by CS124. The queue retains this owner even if the suffix fails.
        if let Some(cpu) = &self.cpu {
            (rec.retain)(cpu.clone())?;
        }
        for dependency in &self.dependencies {
            (rec.retain)(dependency.lease.clone())?;
        }
        // An error may follow real commands. Consume the stage and poison the
        // suffix rather than pretending it can be replayed as a new empty batch.
        self.poisoned = true;
        let (_, operation) = self
            .operations
            .pop_front()
            .context("source operation absent")?;
        let kind = operation.kind();
        let commands = match operation {
            Operation::Legacy(owner) => {
                let output = unsafe { owner.record(rec, image_key, legacy_dependency) }?;
                ensure!(
                    output.frame == self.selection.frame && output.completion == completion,
                    "legacy receipt identity changed"
                );
                let count = output.commands;
                self.legacy_outputs.push(output);
                count
            }
            Operation::Tiled(owner) => {
                if let Some(plan) = &self.scene13 {
                    plan.dependency.preflight_scene13_family(queue_family)?;
                }
                for dependency in &self.dependencies {
                    lighting_dependency(dependency, rec)?;
                }
                let output = unsafe { owner.record(rec, image_key, lighting_dependency) }?;
                ensure!(
                    output.frame == self.selection.frame && output.completion == completion,
                    "tiled receipt identity changed"
                );
                if let Some(plan) = &self.scene13 {
                    ensure!(
                        Arc::ptr_eq(&plan.owner, &owner),
                        "scene13 promise belongs to another tiled owner"
                    );
                    plan.dependency.fulfill_scene13(rec, queue_family)?;
                }
                self.infinite_count = output.infinite_count_after;
                output.commands
            }
            Operation::Initialize(owner) => {
                self.initialized = Some(unsafe { owner.record(rec, image_key, queue_family) }?);
                NonZeroU32::new(1).expect("one actual init dispatch")
            }
            Operation::Classify(owner) => {
                let initialized = self
                    .initialized
                    .take()
                    .context("no actual initialization receipt")?;
                let output = unsafe { owner.record(rec, image_key, queue_family, initialized) }?;
                let count = output.commands;
                self.arguments = Some(output);
                count
            }
            Operation::Reveal(owner) => {
                let arguments = self
                    .arguments
                    .take()
                    .context("no actual produced indirect arguments")?;
                let output = unsafe { owner.record(rec, image_key, arguments, queue_family) }?;
                let count = output.commands;
                self.shadow_outputs.push(output);
                count
            }
            Operation::Directional(owner) => {
                let output = unsafe { owner.record(rec, image_key, queue_family) }?;
                let count = output.commands;
                self.shadow_outputs.push(output);
                count
            }
            Operation::Processing(owner) => {
                let output = unsafe { shadow::record_processing_outputs(owner, rec, image_key, queue_family) }?;
                let commands = output.commands;
                self.processing_outputs.push(output);
                commands
            }
        };
        let receipt = StageReceipt {
            site,
            kind,
            commands,
            completion,
            command: rec.command,
        };
        self.receipts.push(receipt);
        self.poisoned = false;
        Ok(receipt)
    }

    /// Scoped downstream consumption BEFORE final submit. This is explicitly
    /// pending output, not escaped readiness or global publication. Exact actual
    /// writer segment (or verified retirement for shadow) is checked first.
    /// # Safety
    /// Callback records/prepares only the next source-ordered consumers on this
    /// recording, keeps their leases, and does NOT publish output as completed.
    /// Global/escaped publication uses AcceptedFrame, never this callback.
    pub(crate) unsafe fn with_pending_outputs<T>(
        &self,
        rec: &mut Recording<'_>,
        family: u32,
        consume: impl FnOnce(
            &mut Recording<'_>,
            &[shadow::ShadowResult],
            &[super::legacy::LegacyReceipt],
            &[shadow::ProcessingResult],
        ) -> Result<T>,
    ) -> Result<T> {
        ensure!(
            !self.poisoned,
            "failed/aborted lighting cannot publish pending output"
        );
        for output in &self.shadow_outputs {
            output.written.require(
                rec,
                output.primary.publication.get(),
                family,
                output.primary.written_resource(),
            )?;
            if let Some(companion) = &output.companion {
                output
                    .companion_written
                    .as_ref()
                    .context("missing actual companion writer")?
                    .require(
                        rec,
                        companion.publication.get(),
                        family,
                        companion.written_resource(),
                    )?;
            }
        }
        for output in &self.legacy_outputs {
            ensure!(
                self.receipts.iter().any(|r| r.kind == Kind::Legacy
                    && r.completion == output.completion
                    && rec.key == Some(r.completion)
                    && rec.command == r.command),
                "legacy pending output is not on its actual writer segment"
            );
        }
        for result in &self.processing_outputs {
            for output in &result.outputs {
                output.written.require_image(rec, self.selection.frame, &output.image, family)?;
            }
        }
        consume(rec, &self.shadow_outputs, &self.legacy_outputs, &self.processing_outputs)
    }

    /// Use only when the parent actually crossed command segments and queried
    /// Retired on the original owner. Recording/Pending do not authorize a wait.
    pub(crate) fn retire_shadow_dependencies(&mut self, owner: &mut FrameCommands) -> Result<()> {
        if let Some(value) = &mut self.initialized {
            value.try_retire(owner)?;
        }
        if let Some(value) = &mut self.arguments {
            value.try_retire(owner)?;
        }
        for result in &self.processing_outputs {
            for output in &result.outputs { output.written.mark_retired(owner)?; }
        }
        if let Some(plan) = &self.scene13 {
            if plan.dependency.is_produced() {
                plan.dependency.mark_retired(owner)?;
            }
        }
        Ok(())
    }

    /// History is accepted only after every selected stage's FINAL submission.
    /// An accepted prefix stays Recording, even with the same FrameGeneration.
    /// Query errors/unknown/aborted never flip history or publish count.
    pub(crate) fn accept(
        &mut self,
        owner: &mut FrameCommands,
        history: &mut LightHistory,
        state: &mut AcceptedLightingState,
    ) -> Result<AcceptedFrame> {
        ensure!(
            !self.poisoned && self.operations.is_empty(),
            "incomplete/aborted lighting transaction"
        );
        ensure!(
            self.receipts.len() == self.selection.expected.len(),
            "not every required producer recorded"
        );
        ensure!(
            self.next_hook == 0 || self.next_hook == HOOKS.len(),
            "MainView hook transaction did not finish"
        );
        for receipt in &self.receipts {
            require_accepted(owner.generation_status(receipt.completion)?)?;
        }
        if let Some(prepared) = &self.history {
            history
                .validate_pending(prepared)
                .map_err(|e| anyhow::anyhow!("history admission: {e:?}"))?;
        }
        ensure!(Arc::ptr_eq(&state.identity, &self.accepted_state) && state.version == self.accepted_version,
            "foreign/stale accepted lighting state");
        let next_version = state.version.checked_add(1).context("accepted lighting version overflow")?;
        let worklists = self
            .history
            .take()
            .map(|p| {
                history
                    .commit(p)
                    .map_err(|e| anyhow::anyhow!("history commit: {e:?}"))
            })
            .transpose()?;
        state.infinite_count = self.infinite_count.unwrap_or(state.infinite_count);
        state.version = next_version;
        let counts = AcceptedCounts { frame: self.selection.frame, count: history.count(),
            parity: history.parity() as u32, history_version: history.version(), infinite_count: state.infinite_count };
        let accepted = AcceptedFrame {
            counts,
            frame: self.selection.frame,
            worklists,
            infinite_count: self.infinite_count,
            receipts: std::mem::take(&mut self.receipts),
            shadow_outputs: std::mem::take(&mut self.shadow_outputs),
            legacy_outputs: std::mem::take(&mut self.legacy_outputs),
            processing_outputs: std::mem::take(&mut self.processing_outputs),
        };
        self.poisoned = true; // single-use acceptance; it is not replayable
        Ok(accepted)
    }

    pub(crate) fn abort(&mut self) {
        self.poisoned = true;
        self.operations.clear();
        self.history.take();
        self.initialized.take();
        self.arguments.take();
        self.shadow_outputs.clear();
        self.legacy_outputs.clear();
        self.processing_outputs.clear();
        // Never clear the native frame owner's retained resources or tracker:
        // an already submitted prefix may still be executing.
    }
}
fn require_service_roles(
    ray: RayPath,
    gi: bool,
    roles: &[super::record::DependencyRole],
) -> Result<()> {
    if gi {
        ensure!(
            roles
                .iter()
                .any(|r| matches!(r, super::record::DependencyRole::GiOutput(_))),
            "enabled GI producer is missing; not a gate-off fallback"
        );
    }
    if ray != RayPath::OffByTitle {
        ensure!(
            roles.contains(&super::record::DependencyRole::RayScene(ray)),
            "enabled Base/Trinity scene producer missing"
        );
    }
    Ok(())
}
fn same_dependency(a: &ProducerDependency, b: &ProducerDependency) -> bool {
    a.role == b.role
        && a.resource == b.resource
        && a.completion == b.completion
        && Arc::ptr_eq(&a.lease, &b.lease)
}
fn require_readers(
    manifest: &[super::interface::SelectedPass],
    actual: &[&super::interface::SelectedPass],
) -> Result<()> {
    let key = |p: &super::interface::SelectedPass| {
        format!(
            "{}:{}:{}:{}:{:?}",
            p.effect, p.mounted_publication, p.selector, p.variation, p.stages
        )
    };
    let mut supplied: Vec<_> = manifest.iter().map(&key).collect();
    let mut recorded: Vec<_> = actual.iter().map(|p| key(p)).collect();
    supplied.sort();
    recorded.sort();
    // Repeated invocations of the same selected pass share one immutable reader
    // admission; different stages/selectors/publications do not.
    supplied.dedup();
    recorded.dedup();
    ensure!(
        supplied == recorded,
        "frozen N1 manifest does not describe complete selected GPU readers"
    );
    Ok(())
}
fn require_accepted(status: GenerationStatus) -> Result<()> {
    ensure!(
        matches!(
            status,
            GenerationStatus::Pending | GenerationStatus::Retired
        ),
        "lighting final submission is not accepted ({status:?})"
    );
    Ok(())
}

pub(crate) struct AcceptedFrame {
    pub counts: AcceptedCounts,
    pub frame: FrameIdentity,
    pub worklists: Option<WorklistOutputs>,
    pub infinite_count: Option<u32>,
    pub receipts: Vec<StageReceipt>,
    pub shadow_outputs: Vec<shadow::ShadowResult>,
    pub legacy_outputs: Vec<super::legacy::LegacyReceipt>,
    pub processing_outputs: Vec<shadow::ProcessingResult>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Hook {
    Legacy,
    Prepass,
    Tiled,
    Classification,
    Composite,
    Context,
    Reveal,
}
const HOOKS: [Hook; 7] = [
    Hook::Legacy,
    Hook::Prepass,
    Hook::Tiled,
    Hook::Classification,
    Hook::Composite,
    Hook::Context,
    Hook::Reveal,
];
impl Hook {
    fn contains(self, site: Site) -> bool {
        match self {
            Self::Legacy => site.range == 68,
            Self::Prepass => site.range == 69,
            Self::Tiled => site.range == 70 && site.sequence <= 86,
            Self::Classification => site.range == 70 && site.sequence > 86,
            Self::Composite => site.range == 71,
            Self::Context => site.range == 81,
            Self::Reveal => site.range == 82,
        }
    }
    fn pass(self) -> (&'static str, sv_frame::frame_graph::RangeId) {
        match self {
            Self::Legacy => ("MV-06", 68),
            Self::Prepass => ("MV-07", 69),
            Self::Tiled | Self::Classification => ("MV-08", 70),
            Self::Composite => ("MV-09", 71),
            Self::Context => ("MV-15", 81),
            Self::Reveal => ("MV-16", 82),
        }
    }
}
/// Issued only by real record_hook, never constructible by the parent's bridge.
/// None means source-off, not a Recorded zero-command result.
pub(crate) struct HookReceipt {
    hook: Hook,
    frame: FrameIdentity,
    commands: Option<NonZeroU32>,
}
impl HookReceipt {
    pub(crate) fn frame(&self) -> FrameIdentity {
        self.frame
    }
    pub(crate) fn commands(&self) -> Option<NonZeroU32> {
        self.commands
    }
}
/// Implement on the existing parent frame owner. It obtains that frame's
/// PreparedFrame, opens the actual ranged Recording via existing services and
/// calls record_hook. This interface stores no global frame/resource registry.
pub(crate) trait SelectedFrameHooks: Send + Sync {
    fn record_lighting(
        &self,
        hook: Hook,
        ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    ) -> Result<HookReceipt>;
}
struct HookPass {
    hook: Hook,
    owner: Arc<dyn SelectedFrameHooks>,
}
impl sv_frame::frame_graph::NativePass for HookPass {
    fn id(&self) -> sv_frame::frame_graph::PassId {
        sv_frame::frame_graph::PassId(self.hook.pass().0)
    }
    fn range(&self) -> sv_frame::frame_graph::RangeId {
        self.hook.pass().1
    }
    fn gate(&self, _: &sv_frame::frame_graph::EngineGlobals) -> sv_frame::frame_graph::Gate {
        // Source-off is verified by the frozen selected frame, not resampled.
        sv_frame::frame_graph::Gate::Run
    }
    fn record(&self, ctx: &mut sv_frame::frame_graph::JobCtx<'_>) -> Result<()> {
        let receipt = self.owner.record_lighting(self.hook, ctx)?;
        ensure!(
            receipt.hook == self.hook,
            "parent returned another lighting hook's receipt"
        );
        Ok(())
    }
}
/// Replace the old fallback vector in the EXISTING MainView registry. Parent
/// supplies its real frame bridge; this installs neither globals nor detours.
pub(crate) fn native_passes_for(
    owner: Arc<dyn SelectedFrameHooks>,
) -> Vec<Arc<dyn sv_frame::frame_graph::NativePass>> {
    HOOKS
        .into_iter()
        .map(|hook| {
            Arc::new(HookPass {
                hook,
                owner: owner.clone(),
            }) as Arc<dyn sv_frame::frame_graph::NativePass>
        })
        .collect()
}

#[cfg(test)]
#[path = "integration_tests.rs"]
mod tests;