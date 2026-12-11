//! Native post compute owner: one context-free executable program per selected FXDB compute
//! recipe of the mounted full catalogue, and the recorder that dispatches it on an exclusive
//! [`Recording`].
//!
//! Scope (diagnosed by the parent, `docs/engine/native-firstframe-lightpost-contracts/temporal-detail.md`):
//! the post recorders of `chain.rs` are `None`; the TAA2 relative recipes 6 / 0 / 8 of
//! `062EAE60` are real compute producers dispatched on `ceil(render/8)`, `ceil(output/8)`,
//! `ceil(output/8)`, and PO-27's `postfx` relative recipe 26 is `1x1x1`. This module is the
//! reusable executable owner those recorders are built on. It does **not** register any
//! `PostRecorder` and does not close any PO pass: the branch builder must enumerate every
//! selected substep of a pass (and its CPU effects) before a recorder is wired.
//!
//! Pipeline ([`ComputeProgram::prepare`], the generic form of `startup_c25_frame.rs` `build_compute`):
//! 1. the caller's `EffectReadiness` (full mounted catalogue) resolves effect name ->
//!    technique ordinal (optionally its FXDB name hash) -> relative recipe -> absolute pass,
//!    which must select `PassStages::Compute` ([`select_compute_pass`]);
//! 2. `link_compute_stage` cooks the stage's side records through the caller's semantic
//!    resolver (never a guest renderer context); unregistered semantics refuse;
//! 3. `binder::lower_pass` with the device's *enabled* features, `PassUserData::from_link_bytes`,
//!    `binder::plan`, completeness (`require_complete` over everything the caller cannot supply),
//!    `relocated_modules`, `create_layouts`, and one native compute pipeline.
//!
//! Recording ([`ComputeProgram::record`]): the caller hands producer-owned native snapshots keyed
//! by the planned [`SlotKey`]s, each with typed owner facts ([`ImageFacts`] / [`BufferFacts`] /
//! [`SamplerFacts`]: handles, size, usage, view type, samples, tiling, filtering, allocation
//! generation) and a dependency proof minted by the resource owner for the full
//! [`FrameGeneration`] of the recording ([`ImageReadiness`], [`BufferOrdering`]). Admission is
//! pure; `tracked_runs` cross-checks existing layouts (and may reap deferred removals) against the
//! attested layouts. This service records no image barrier and never calls `use_image` /
//! `apply_image_access`: the parent producer owns the reversible (abort) / committed (submit)
//! image dependency setup. Buffers get one `VkMemoryBarrier2` from the owner's aggregate
//! history (last writer + outstanding readers, carried across submissions) and a *proposed* next
//! aggregate the owner commits on submission. Then `vkCmdBindPipeline`,
//! `vkCmdBindDescriptorSets`, `vkCmdPushConstants` (when declared) and `vkCmdDispatch` through
//! the shared [`DirectCompute`] encoder. The returned [`DispatchReceipt`] states only that the
//! dispatch was encoded into that recording; it is not GPU completion.
//!
//! Integration frontier: no owner in the tree mints the attestations yet, so every real
//! dispatch refuses until the TAA2 / postfx input producers supply them. This is
//! infrastructure, not a closed PO pass.
//!
//! Unsupported frontier (explicit refusals, never a dummy binding): global sampler banks and
//! runtime descriptor arrays, texel buffers, inline-buffer and other owner claims, push stride
//! fields, depth-compare sampling, unnormalized / min-max / (without the feature) anisotropic
//! samplers, sampler uses without a proved `OpSampledImage` pairing, required subgroup sizes,
//! non-2D / arrayed / multisampled / non-optimal images, storage views over several mips,
//! storage images with a declared (non-Unknown) SPIR-V format, `REMAINING_*` view ranges,
//! buffer slices with a nonzero shader offset, and view formats outside [`format_comp`]'s table.
#![allow(dead_code)] // Consumed by the PO branch builders once every substep is enumerated.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::FrameGeneration;
use sv_frame::resource_access::{AccessState, NativeAccess};
use sv_prim::startup_direct_compute::DirectCompute;
use sv_shader::reflect::SamplerDesc as ShaderSamplerDesc;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};

use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry, PassStages, StageId};
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::{SlotKey, SlotTarget};
use crate::startup_sv_pixel_binding::binder::{
    self, BindPlan, PassUserData, PlannedBinding, Source,
};
use crate::vk_device::EnabledShaderFeatures;

/// FXDB compute stage family (`StageId::family`).
const COMPUTE_FAMILY: u8 = 5;

// ------------------------------------------------------------------ selection

/// One selected compute recipe of a mounted effect (`011DE090(effect, ctx, selector, relative)`):
/// the technique the stock selector names and the relative pass added to its pass base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ComputeSelection {
    /// Mounted effect name (full catalogue member).
    pub effect: &'static str,
    /// Technique ordinal inside the effect (the selector's technique, not a hash search).
    pub technique_ordinal: usize,
    /// FXDB name hash of that technique (`startup_effect_db::name_hash`), verified when given.
    pub technique_hash: Option<u32>,
    /// Relative recipe / pass variation inside the technique.
    pub relative_pass: usize,
}

/// What [`select_compute_pass`] resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SelectedPass {
    pub technique_hash: u32,
    pub absolute_pass: usize,
    pub stage: StageId,
}

/// Effect -> technique ordinal -> relative recipe -> compute stage, over the mounted readiness.
/// `bytes` is the catalogue the entry's ranges index (`EffectReadiness::catalog().bytes()`).
pub(crate) fn select_compute_pass(
    effect: &EffectReadinessEntry,
    bytes: &[u8],
    selection: &ComputeSelection,
) -> Result<SelectedPass> {
    let name = selection.effect;
    let ordinal = selection.technique_ordinal;
    let technique = effect.techniques.get(ordinal).with_context(|| {
        format!(
            "{name}: technique ordinal {ordinal} outside its {} techniques",
            effect.techniques.len()
        )
    })?;
    ensure!(
        technique.ordinal == ordinal,
        "{name}: technique row {ordinal} carries ordinal {}",
        technique.ordinal
    );
    let technique_name = bytes.get(technique.name.clone()).with_context(|| {
        format!(
            "{name}: technique {ordinal} name {:?} outside the catalogue",
            technique.name
        )
    })?;
    let technique_hash = crate::startup_effect_db::name_hash(technique_name);
    if let Some(expected) = selection.technique_hash {
        ensure!(
            technique_hash == expected,
            "{name}: technique ordinal {ordinal} is {technique_hash:#010x}, the selector names {expected:#010x}"
        );
    }
    let relative = selection.relative_pass;
    let count = technique.passes.len();
    ensure!(
        relative < count,
        "{name}: technique {ordinal} ({technique_hash:#010x}) has {count} passes; relative recipe {relative} is outside"
    );
    let absolute = technique
        .passes
        .start
        .checked_add(relative)
        .context("pass index overflow")?;
    let pass = effect.passes.get(absolute).with_context(|| {
        format!(
            "{name}: absolute pass {absolute} outside its {} passes",
            effect.passes.len()
        )
    })?;
    match &pass.stages {
        PassStages::Compute(id) => {
            ensure!(
                id.family == COMPUTE_FAMILY,
                "{name}: relative recipe {relative} names stage {}-{}, not a compute stage",
                id.family,
                id.ordinal
            );
            Ok(SelectedPass {
                technique_hash,
                absolute_pass: absolute,
                stage: *id,
            })
        }
        PassStages::Graphics {
            vertex, fragment, ..
        } => bail!(
            "{name}: technique {ordinal} relative recipe {relative} is a graphics pass (VS {}-{}, PS {:?}), not a compute producer",
            vertex.family,
            vertex.ordinal,
            fragment.map(|f| f.ordinal)
        ),
        PassStages::Unlowered(why) => {
            bail!("{name}: technique {ordinal} relative recipe {relative} is unlowered: {why}")
        }
    }
}

// ------------------------------------------------------------------ groups and workgroups

/// `ceil(extent / tile)` per axis (stock `(w + 7) >> 3` style dispatch sizes). An empty extent or
/// a zero tile is a refusal: a required output is never an empty no-op.
pub(crate) fn ceil_groups(extent: [u32; 3], tile: [u32; 3]) -> Result<[u32; 3]> {
    let mut out = [0; 3];
    for axis in 0..3 {
        ensure!(tile[axis] != 0, "dispatch tile {tile:?} has a zero axis");
        ensure!(
            extent[axis] != 0,
            "dispatch extent {extent:?} is empty: the selected output cannot be a no-op"
        );
        out[axis] = extent[axis].div_ceil(tile[axis]);
    }
    Ok(out)
}

/// `vkCmdDispatch` group counts: nonzero (refusal, not a no-op) and within
/// `maxComputeWorkGroupCount` (VUID-vkCmdDispatch-groupCountX-00386 .. groupCountZ-00388).
pub(crate) fn check_groups(groups: [u32; 3], max: [u32; 3]) -> Result<()> {
    ensure!(
        groups.iter().all(|&g| g != 0),
        "dispatch {groups:?} has a zero group count: a selected compute recipe with a required output is never an empty no-op"
    );
    for axis in 0..3 {
        ensure!(
            groups[axis] <= max[axis],
            "dispatch {groups:?} exceeds maxComputeWorkGroupCount {max:?} on axis {axis} (VUID-vkCmdDispatch-groupCount*-0038x)"
        );
    }
    Ok(())
}

/// Local size and shared memory of the lowered module against the device limits.
pub(crate) fn check_workgroup(
    local: [u32; 3],
    lds_dwords: u32,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<()> {
    ensure!(
        local
            .iter()
            .zip(limits.max_compute_work_group_size)
            .all(|(&n, max)| n != 0 && n <= max),
        "workgroup {local:?} exceeds maxComputeWorkGroupSize {:?}",
        limits.max_compute_work_group_size
    );
    let invocations = local
        .iter()
        .try_fold(1u32, |a, &n| a.checked_mul(n))
        .context("workgroup invocation overflow")?;
    ensure!(
        invocations <= limits.max_compute_work_group_invocations,
        "workgroup {local:?} has {invocations} invocations, maxComputeWorkGroupInvocations is {}",
        limits.max_compute_work_group_invocations
    );
    let shared = lds_dwords
        .checked_mul(4)
        .context("shared memory overflow")?;
    ensure!(
        shared <= limits.max_compute_shared_memory_size,
        "module uses {shared} bytes of workgroup memory, maxComputeSharedMemorySize is {}",
        limits.max_compute_shared_memory_size
    );
    Ok(())
}

// ------------------------------------------------------------------ access contract

/// What the dispatch does with one bound resource (caller contract, checked against reflection
/// and against the instructions of the relocated module).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ComputeAccess {
    /// Sampled image read (`SHADER_READ_ONLY_OPTIMAL`).
    SampledRead,
    /// Uniform buffer read.
    UniformRead,
    /// Storage image or buffer read only.
    StorageRead,
    /// Storage image written by a module proved write-only for that binding (no `OpImageRead`,
    /// texel pointer or other non-write use of the variable).
    StorageWrite,
    /// Storage image or buffer read and written (masked `image_store` lowers to read-modify-write).
    StorageReadWrite,
}

impl ComputeAccess {
    pub(crate) fn writes(self) -> bool {
        matches!(self, Self::StorageWrite | Self::StorageReadWrite)
    }

    pub(crate) fn reads(self) -> bool {
        self != Self::StorageWrite
    }

    /// Image layout/stage/access this dispatch needs.
    pub(crate) fn image_state(self) -> Option<AccessState> {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        Some(match self {
            Self::SampledRead => NativeAccess::ComputeSampled.state(),
            Self::StorageRead => AccessState {
                layout: L::GENERAL,
                stage: S::COMPUTE_SHADER,
                access: A::SHADER_STORAGE_READ,
            },
            Self::StorageWrite => NativeAccess::ComputeStorageWrite.state(),
            Self::StorageReadWrite => NativeAccess::ComputeStorageReadWrite.state(),
            Self::UniformRead => return None,
        })
    }

    /// Stage/access of a buffer for this access (layout unused).
    pub(crate) fn buffer_state(self) -> Option<AccessState> {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let access = match self {
            Self::UniformRead => A::UNIFORM_READ,
            Self::StorageRead => A::SHADER_STORAGE_READ,
            Self::StorageWrite => A::SHADER_STORAGE_WRITE,
            Self::StorageReadWrite => A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE,
            Self::SampledRead => return None,
        };
        Some(AccessState {
            layout: L::UNDEFINED,
            stage: S::COMPUTE_SHADER,
            access,
        })
    }
}

/// A stage/access pair (one access, or an aggregate of several).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PriorAccess {
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

impl PriorAccess {
    pub(crate) const NONE: Self = Self {
        stage: vk::PipelineStageFlags2::NONE,
        access: vk::AccessFlags2::NONE,
    };
}

// ------------------------------------------------------------------ owner attestations
//
// Nothing in this module infers a resource's shape, initialisation or ordering from a non-null
// handle, a one-layer view, a tracker layout or a default. Each fact below is a typed
// attestation only the resource owner can mint (`unsafe fn attest`), with its invariants stated
// on the constructor. NO OWNER IN THE TREE MINTS THEM YET: they are the next integration
// frontier of this service (the producers of the TAA2 / postfx inputs), not a closed chain. A
// dispatch whose owner supplies no attestation is an explicit refusal.

/// An owner-minted fact. Read-only; constructed only through the fact type's `unsafe fn attest`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Attested<T>(T);

impl<T> Attested<T> {
    pub(crate) fn fact(&self) -> &T {
        &self.0
    }
}

/// The native image and view behind an image binding, as their owner created them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ImageFacts {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub image_type: vk::ImageType,
    pub view_type: vk::ImageViewType,
    /// The view's format (the image's format unless the owner created it mutable).
    pub view_format: vk::Format,
    pub extent: vk::Extent3D,
    /// Total mips / layers of the image (`VkImageCreateInfo`).
    pub mips: u32,
    pub layers: u32,
    pub samples: vk::SampleCountFlags,
    pub tiling: vk::ImageTiling,
    pub usage: vk::ImageUsageFlags,
    /// Effective view usage (including VkImageViewUsageCreateInfo restriction).
    pub view_usage: vk::ImageUsageFlags,
    pub components: vk::ComponentMapping,
    /// The view's subresource range (`VkImageViewCreateInfo::subresourceRange`).
    pub view_range: vk::ImageSubresourceRange,
    /// The owner's publication generation of this allocation (independent of the snapshot batch;
    /// a recreated or re-bound allocation gets a new value).
    pub allocation_generation: u64,
}

impl ImageFacts {
    /// # Safety
    /// The caller is the owner of `image` and `view` and states their creation parameters
    /// exactly: `image` was created with `image_type`, `extent`, `mips`, `layers`, `samples`,
    /// `tiling` and `usage`; `view` was created from `image` with `view_type`, `view_format` and
    /// `view_range`, exact effective `view_usage` and `components`. Both stay alive while the lease handed with the same binding is held.
    /// `allocation_generation` is the owner's current publication of the backing allocation.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// Whether a subresource range holds producer-written data. No `Default`: always stated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Contents {
    /// Every texel of every subresource of the range was written by a producer whose write is
    /// ordered before the attested dependency.
    Initialized,
    /// Contents are undefined (fresh allocation, discard transition, or unknown).
    Undefined,
}

/// Owner proof that the image dependency for this dispatch has already been recorded.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ImageReadiness<F = FrameGeneration> {
    /// The exact recording (full owner / epoch / slot / generation identity).
    pub frame: F,
    pub image: vk::Image,
    pub allocation_generation: u64,
    pub range: vk::ImageSubresourceRange,
    pub layout: vk::ImageLayout,
    /// Destination scope the recorded dependency makes every earlier access available/visible to.
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
    pub contents: Contents,
}

impl<F> ImageReadiness<F> {
    /// # Safety
    /// The caller is the owner of `image` (allocation `allocation_generation`) and has already
    /// recorded, into the command buffer of exactly the recording `frame` and before this
    /// dispatch is recorded, the barriers that put every subresource of `range` in `layout` and
    /// order every earlier access of those subresources on the queue (earlier submissions and
    /// earlier commands of `frame`) before `stage` / `access`. `contents` is
    /// [`Contents::Initialized`] only when every texel of `range` holds data a producer wrote
    /// before that dependency; it is never derived from a layout or from tracker state. The
    /// owner's own image state (the shared tracker or its registry) already reflects these
    /// barriers for the exact command segment, not merely `frame`: submit_prefix keeps the
    /// same FrameGeneration. Commit accepted prefixes immediately and roll back only the
    /// never-submitted suffix on abort; already-executed prefix state must remain published.
    /// This module records no image barrier and performs no access-state transition.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// The native buffer behind a buffer binding, as its owner created it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferFacts {
    pub buffer: vk::Buffer,
    pub size: vk::DeviceSize,
    pub usage: vk::BufferUsageFlags,
    pub allocation_generation: u64,
}

impl BufferFacts {
    /// # Safety
    /// The caller owns `buffer`, created it with exactly `size` and `usage`, keeps it alive
    /// while the binding's lease is held, and `allocation_generation` is its current
    /// publication of the backing allocation.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// Aggregate access history of a buffer range on the queue, carried by its owner across
/// submissions (never reset at a submission boundary).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferHistory {
    pub buffer: vk::Buffer,
    pub allocation_generation: u64,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
    /// UNION of scopes of every prior write in this range, including disjoint unordered
    /// writers. None only after a proved quiescent reset, or if never written.
    pub writers: Option<PriorAccess>,
    /// Union of every outstanding read not yet ordered before a later write
    /// ([`PriorAccess::NONE`] when there is none).
    pub readers: PriorAccess,
}

impl BufferHistory {
    /// # Safety
    /// The caller owns the buffer range and this is its complete same-queue history: the
    /// union of ALL writers and every outstanding read of `offset..offset+size`, including accesses recorded
    /// in recordings already submitted whose completion is unknown. Accesses on another queue
    /// are not representable here (use [`BufferOrdered`]). A single chronologically latest
    /// writer is insufficient when earlier writes touch disjoint parts of the range.
    /// Commit proposed histories at each accepted command prefix, preserve those on suffix
    /// abort, and merge proposals from multiple bindings of the same range before publication.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// Owner proof that every earlier access of a buffer range is already ordered before this
/// dispatch in the recording `frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferOrdered<F = FrameGeneration> {
    pub frame: F,
    pub buffer: vk::Buffer,
    pub allocation_generation: u64,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

impl<F> BufferOrdered<F> {
    /// # Safety
    /// The caller owns the range and has already recorded into exactly `frame` (or established
    /// through a semaphore wait of `frame`'s submission) a dependency ordering every earlier
    /// access of `offset..offset+size` before `stage` / `access`; it commits its aggregate on
    /// submission of `frame` and keeps the previous one if `frame` is aborted.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// How a buffer binding is ordered after earlier accesses.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BufferOrdering<F = FrameGeneration> {
    /// The owner's aggregate; this module records the `VkMemoryBarrier2` it requires and returns
    /// a *proposed* next aggregate the owner commits on submission.
    Aggregate(Attested<BufferHistory>),
    /// The owner already ordered the range; nothing is recorded here.
    Ordered(Attested<BufferOrdered<F>>),
}

/// Creation parameters of a caller-leased sampler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SamplerFacts {
    pub sampler: vk::Sampler,
    pub mag_filter: vk::Filter,
    pub min_filter: vk::Filter,
    pub mipmap_mode: vk::SamplerMipmapMode,
    pub compare_enable: bool,
    pub unnormalized_coordinates: bool,
    pub anisotropy_enable: bool,
    /// `WEIGHTED_AVERAGE` when the sampler was created without a reduction-mode struct.
    pub reduction: vk::SamplerReductionMode,
    pub min_lod: f32,
    pub max_lod: f32,
    pub allocation_generation: u64,
}

impl SamplerFacts {
    /// # Safety
    /// The caller created `sampler` with exactly these parameters and keeps it alive while the
    /// sampler snapshot's lease is held.
    pub(crate) unsafe fn attest(self) -> Attested<Self> {
        Attested(self)
    }
}

/// Owner facts and dependency proof of one bound resource.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ResourceOwner<F = FrameGeneration> {
    /// `readiness: None` = the owner supplied no dependency proof (refused).
    Image {
        facts: Attested<ImageFacts>,
        readiness: Option<Attested<ImageReadiness<F>>>,
    },
    /// `ordering: None` = the owner supplied no ordering proof (refused).
    Buffer {
        facts: Attested<BufferFacts>,
        ordering: Option<BufferOrdering<F>>,
    },
}

/// One producer-supplied native snapshot for a planned slot.
#[derive(Clone)]
pub(crate) struct ResourceSnapshot<F = FrameGeneration> {
    /// The producer's native binding (its lease keeps the object alive).
    pub binding: NativeBinding,
    /// Snapshot batch generation; every snapshot of one dispatch carries the input's batch.
    /// Distinct from each allocation's publication generation in the owner facts.
    pub batch: u64,
    pub access: ComputeAccess,
    pub owner: ResourceOwner<F>,
}

/// A caller-leased sampler for a pass-block S# binding (no engine table writes it).
#[derive(Clone)]
pub(crate) struct SamplerSnapshot {
    pub sampler: vk::Sampler,
    pub batch: u64,
    /// `None` = no creation facts (refused: filtering cannot be validated against its image).
    pub facts: Option<Attested<SamplerFacts>>,
    pub lease: Lease,
}

/// Everything one dispatch needs; nothing is read from guest memory.
pub(crate) struct DispatchInput<F = FrameGeneration> {
    /// Full identity of the recording this dispatch is for; must equal `Recording::key`.
    pub frame: F,
    /// Must equal the program's device epoch.
    pub device_epoch: u64,
    /// Snapshot batch all snapshots belong to.
    pub batch: u64,
    pub resources: Vec<(SlotKey, ResourceSnapshot<F>)>,
    /// Planned (relocated) binding -> sampler, exactly [`ComputeProgram::dynamic_samplers`].
    pub samplers: Vec<(u32, SamplerSnapshot)>,
    /// Scalar user dword -> value, exactly [`ComputeProgram::value_dwords`].
    pub values: BTreeMap<u16, u32>,
    pub groups: [u32; 3],
}

// ------------------------------------------------------------------ contract (GPU-free admission)

/// One slot-served descriptor of the plan.
#[derive(Clone, Debug)]
pub(crate) struct RequiredBinding {
    pub key: SlotKey,
    pub planned: PlannedBinding,
    /// Any reflected alias of the binding is writable.
    pub writable: bool,
    /// Storage image declared with SPIR-V format `Unknown` (formatless load/store).
    pub formatless_storage: bool,
    /// Storage image: the relocated module reads the binding (`OpImageRead`, texel pointer, or
    /// any use not proved to be a pure write / size query). Conservatively `true` if unproved.
    pub storage_reads: bool,
}

/// A pass-block sampler the caller must supply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SamplerEntry {
    pub binding: u32,
    /// Reflected resource path (`USER[k]+0x..`).
    pub path: String,
}

/// Sampling behaviour of one sampler, from owner facts or from shader-constant S# words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SamplingMode {
    /// Any of mag / min filter or mipmap mode is LINEAR.
    pub linear: bool,
    pub compare: bool,
    pub unnormalized: bool,
    pub anisotropy: bool,
    /// Min/max reduction.
    pub minmax: bool,
    pub min_lod: f32,
    pub max_lod: f32,
}

impl SamplingMode {
    fn of_facts(f: &SamplerFacts) -> Self {
        Self {
            linear: f.mag_filter == vk::Filter::LINEAR
                || f.min_filter == vk::Filter::LINEAR
                || f.mipmap_mode == vk::SamplerMipmapMode::LINEAR,
            compare: f.compare_enable,
            unnormalized: f.unnormalized_coordinates,
            anisotropy: f.anisotropy_enable,
            minmax: f.reduction != vk::SamplerReductionMode::WEIGHTED_AVERAGE,
            min_lod: f.min_lod,
            max_lod: f.max_lod,
        }
    }

    /// The parameters `binder::static_sampler` creates from these words (same mapping).
    pub(crate) fn of_static_words(words: [u32; 4]) -> Self {
        let p = ShaderSamplerDesc::from_words(words).params(false, false);
        Self {
            linear: p.mag_filter == 1 || p.min_filter == 1 || p.mipmap_mode == 1,
            compare: false, // the binder's static sampler never enables compare
            unnormalized: p.unnormalized,
            anisotropy: p.anisotropy.is_some(),
            minmax: p.reduction != 0,
            min_lod: p.min_lod,
            max_lod: p.max_lod,
        }
    }
}

/// The record-time contract of a prepared program (pure data, testable without a GPU).
#[derive(Clone, Debug)]
pub(crate) struct Contract {
    pub required: Vec<RequiredBinding>,
    pub samplers: Vec<SamplerEntry>,
    /// `(sampled image binding, sampler binding)` pairs of every `OpSampledImage` of the module.
    pub pairs: BTreeSet<(u32, u32)>,
    /// Immutable (shader-constant) sampler binding -> its sampling mode.
    pub static_samplers: BTreeMap<u32, SamplingMode>,
    pub value_dwords: BTreeSet<u16>,
    pub limits: vk::PhysicalDeviceLimits,
    /// Enabled `shaderStorageImageReadWithoutFormat` / `...WriteWithoutFormat`.
    pub storage_read_without_format: bool,
    pub storage_write_without_format: bool,
    /// Enabled `samplerAnisotropy`.
    pub sampler_anisotropy: bool,
    pub device_epoch: u64,
}

/// `VkMemoryBarrier2` masks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarrierMasks {
    pub src_stage: vk::PipelineStageFlags2,
    pub src_access: vk::AccessFlags2,
    pub dst_stage: vk::PipelineStageFlags2,
    pub dst_access: vk::AccessFlags2,
}

impl BarrierMasks {
    fn barrier(self) -> vk::MemoryBarrier2<'static> {
        vk::MemoryBarrier2::default()
            .src_stage_mask(self.src_stage)
            .src_access_mask(self.src_access)
            .dst_stage_mask(self.dst_stage)
            .dst_access_mask(self.dst_access)
    }
}

/// What this module records / proposes for one buffer binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferPlan {
    pub barrier: Option<BarrierMasks>,
    /// Next aggregate for the owner's history range, valid only if the owner commits it when
    /// the recording is submitted (on abort the owner keeps its previous aggregate). `None` for
    /// [`BufferOrdering::Ordered`] (the owner keeps the aggregate itself).
    pub proposed: Option<BufferHistory>,
}

/// One admitted resource: (index into `Contract::required`, index into `DispatchInput::resources`,
/// the access this dispatch performs, buffer plan).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AdmittedResource {
    pub required: usize,
    pub input: usize,
    pub state: AccessState,
    pub buffer: Option<BufferPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Admitted {
    pub resources: Vec<AdmittedResource>,
    /// Indices into `DispatchInput::samplers`, in `Contract::samplers` order.
    pub samplers: Vec<usize>,
}

fn explicit(range: &vk::ImageSubresourceRange) -> bool {
    range.level_count != 0
        && range.layer_count != 0
        && range.level_count != vk::REMAINING_MIP_LEVELS
        && range.layer_count != vk::REMAINING_ARRAY_LAYERS
}

fn same_range(a: &vk::ImageSubresourceRange, b: &vk::ImageSubresourceRange) -> bool {
    a.aspect_mask == b.aspect_mask && rect(a) == rect(b)
}

/// `outer` contains every subresource of `inner` (same aspects).
fn contains_range(outer: &vk::ImageSubresourceRange, inner: &vk::ImageSubresourceRange) -> bool {
    let within = |o0: u32, on: u32, i0: u32, n: u32| {
        u64::from(o0) <= u64::from(i0)
            && u64::from(i0) + u64::from(n) <= u64::from(o0) + u64::from(on)
    };
    explicit(outer)
        && outer.aspect_mask.contains(inner.aspect_mask)
        && within(
            outer.base_mip_level,
            outer.level_count,
            inner.base_mip_level,
            inner.level_count,
        )
        && within(
            outer.base_array_layer,
            outer.layer_count,
            inner.base_array_layer,
            inner.layer_count,
        )
}

fn contains_bytes(o0: u64, on: u64, i0: u64, n: u64) -> bool {
    u128::from(o0) <= u128::from(i0)
        && u128::from(i0) + u128::from(n) <= u128::from(o0) + u128::from(on)
}

/// Numeric class a shader sees through a view of `format`. An explicit table of the colour and
/// depth formats native post targets use; any other format is `None` (refused), never guessed.
pub(crate) fn format_comp(format: vk::Format) -> Option<Comp> {
    use vk::Format as F;
    Some(match format {
        F::R8_UNORM
        | F::R8_SNORM
        | F::R8_SRGB
        | F::R8G8_UNORM
        | F::R8G8_SNORM
        | F::R8G8_SRGB
        | F::R8G8B8A8_UNORM
        | F::R8G8B8A8_SNORM
        | F::R8G8B8A8_SRGB
        | F::B8G8R8A8_UNORM
        | F::B8G8R8A8_SRGB
        | F::A2B10G10R10_UNORM_PACK32
        | F::A2R10G10B10_UNORM_PACK32
        | F::B10G11R11_UFLOAT_PACK32
        | F::E5B9G9R9_UFLOAT_PACK32
        | F::R16_UNORM
        | F::R16_SNORM
        | F::R16_SFLOAT
        | F::R16G16_UNORM
        | F::R16G16_SNORM
        | F::R16G16_SFLOAT
        | F::R16G16B16A16_UNORM
        | F::R16G16B16A16_SNORM
        | F::R16G16B16A16_SFLOAT
        | F::R32_SFLOAT
        | F::R32G32_SFLOAT
        | F::R32G32B32A32_SFLOAT
        | F::D16_UNORM
        | F::D32_SFLOAT
        | F::X8_D24_UNORM_PACK32 => Comp::Float,
        F::R8_UINT
        | F::R8G8_UINT
        | F::R8G8B8A8_UINT
        | F::A2B10G10R10_UINT_PACK32
        | F::R16_UINT
        | F::R16G16_UINT
        | F::R16G16B16A16_UINT
        | F::R32_UINT
        | F::R32G32_UINT
        | F::R32G32B32A32_UINT => Comp::Uint,
        F::R8_SINT
        | F::R8G8_SINT
        | F::R8G8B8A8_SINT
        | F::R16_SINT
        | F::R16G16_SINT
        | F::R16G16B16A16_SINT
        | F::R32_SINT
        | F::R32G32_SINT
        | F::R32G32B32A32_SINT => Comp::Sint,
        _ => return None,
    })
}

fn rect(range: &vk::ImageSubresourceRange) -> (u32, u32, u32, u32) {
    (
        range.base_mip_level,
        range.level_count,
        range.base_array_layer,
        range.layer_count,
    )
}

fn overlaps(a: (u32, u32, u32, u32), b: (u32, u32, u32, u32)) -> bool {
    let span = |s0: u32, n0: u32, s1: u32, n1: u32| {
        u64::from(s0) < u64::from(s1) + u64::from(n1)
            && u64::from(s1) < u64::from(s0) + u64::from(n0)
    };
    span(a.0, a.1, b.0, b.1) && span(a.2, a.3, b.2, b.3)
}

impl Contract {
    /// Admit one dispatch: epoch / full frame identity / batch coherence, group counts, exact
    /// value and sampler maps, exact slot coverage, per-binding owner facts and dependency
    /// proofs, sampler/image pairings and aliasing. `recording` is the recording's full key;
    /// `features(format)` answers the device's optimal-tiling `VkFormatFeatureFlags2`.
    /// Pure: no Vulkan call, no tracker access.
    pub(crate) fn admit<F: Copy + Eq + std::fmt::Debug>(
        &self,
        input: &DispatchInput<F>,
        recording: F,
        features: &dyn Fn(vk::Format) -> vk::FormatFeatureFlags2,
    ) -> Result<Admitted> {
        ensure!(
            input.device_epoch == self.device_epoch,
            "dispatch prepared for device epoch {} is recorded on device epoch {}",
            self.device_epoch,
            input.device_epoch
        );
        ensure!(
            input.frame == recording,
            "dispatch input for frame {:?} handed to recording {recording:?}",
            input.frame
        );
        check_groups(input.groups, self.limits.max_compute_work_group_count)?;
        let given: BTreeSet<u16> = input.values.keys().copied().collect();
        ensure!(
            given == self.value_dwords,
            "scalar user dwords supplied {given:?}, the linked stage reads exactly {:?}",
            self.value_dwords
        );
        let (samplers, modes) = self.admit_samplers(input)?;
        // Exact slot coverage: no duplicate, no unplanned, no missing key.
        let mut seen = std::collections::HashSet::new();
        let mut by_required = vec![None; self.required.len()];
        for (i, (key, snapshot)) in input.resources.iter().enumerate() {
            ensure!(seen.insert(*key), "{key:?} is supplied twice");
            let Some(r) = self.required.iter().position(|r| r.key == *key) else {
                if let Some(other) = self.required.iter().find(|r| {
                    (r.key.table, r.key.slot, r.key.dword) == (key.table, key.slot, key.dword)
                }) {
                    bail!(
                        "{key:?} names table stage {}, the planned slot is {:?} (wrong table stage)",
                        key.stage,
                        other.key
                    );
                }
                bail!("{key:?} is not a slot of this compute stage's plan");
            };
            ensure!(
                snapshot.batch == input.batch,
                "{key:?} snapshot is batch {}, the dispatch is batch {}",
                snapshot.batch,
                input.batch
            );
            by_required[r] = Some(i);
        }
        let missing: Vec<SlotKey> = self
            .required
            .iter()
            .zip(&by_required)
            .filter(|(_, i)| i.is_none())
            .map(|(r, _)| r.key)
            .collect();
        ensure!(
            missing.is_empty(),
            "planned slots without a native snapshot: {missing:?}"
        );
        let mut resources = Vec::with_capacity(self.required.len());
        for (r, i) in by_required.into_iter().enumerate() {
            let i = i.expect("checked complete above");
            let required = &self.required[r];
            let snapshot = &input.resources[i].1;
            let (state, buffer) = self
                .check_binding(required, snapshot, input.frame, features)
                .with_context(|| {
                    format!("binding {} {:?}", required.planned.binding, required.key)
                })?;
            resources.push(AdmittedResource {
                required: r,
                input: i,
                state,
                buffer,
            });
        }
        self.check_pairs(input, &resources, &modes, features)?;
        self.check_aliasing(input, &resources)?;
        Ok(Admitted {
            resources,
            samplers,
        })
    }

    fn admit_samplers<F>(
        &self,
        input: &DispatchInput<F>,
    ) -> Result<(Vec<usize>, BTreeMap<u32, SamplingMode>)> {
        let mut out = Vec::with_capacity(self.samplers.len());
        let mut modes = self.static_samplers.clone();
        let mut seen = BTreeSet::new();
        for (binding, _) in &input.samplers {
            ensure!(
                seen.insert(*binding),
                "sampler binding {binding} supplied twice"
            );
            ensure!(
                self.samplers.iter().any(|s| s.binding == *binding),
                "sampler binding {binding} is not a pass-block sampler of this stage"
            );
        }
        for entry in &self.samplers {
            let i = input
                .samplers
                .iter()
                .position(|(b, _)| *b == entry.binding)
                .with_context(|| {
                    format!(
                        "pass-block sampler binding {} ({}) has no leased sampler",
                        entry.binding, entry.path
                    )
                })?;
            let snapshot = &input.samplers[i].1;
            ensure!(
                snapshot.sampler != vk::Sampler::null(),
                "sampler binding {} is null",
                entry.binding
            );
            ensure!(
                snapshot.batch == input.batch,
                "sampler binding {} is batch {}, the dispatch is batch {}",
                entry.binding,
                snapshot.batch,
                input.batch
            );
            let facts = snapshot
                .facts
                .with_context(|| format!("sampler binding {} carries no owner creation facts: its filtering cannot be validated", entry.binding))?;
            let facts = facts.fact();
            ensure!(
                facts.sampler == snapshot.sampler,
                "sampler binding {}: facts describe {:?}, the snapshot is {:?}",
                entry.binding,
                facts.sampler,
                snapshot.sampler
            );
            ensure!(
                modes
                    .insert(entry.binding, SamplingMode::of_facts(facts))
                    .is_none(),
                "sampler binding {} is both static and dynamic",
                entry.binding
            );
            out.push(i);
        }
        Ok((out, modes))
    }

    /// Every `OpSampledImage` pair: the sampler's mode against the paired view's format.
    fn check_pairs<F>(
        &self,
        input: &DispatchInput<F>,
        resources: &[AdmittedResource],
        modes: &BTreeMap<u32, SamplingMode>,
        features: &dyn Fn(vk::Format) -> vk::FormatFeatureFlags2,
    ) -> Result<()> {
        for &(image_binding, sampler_binding) in &self.pairs {
            let mode = modes.get(&sampler_binding).with_context(|| format!("sampler binding {sampler_binding} (paired with image {image_binding}) has no sampler"))?;
            let a = resources
                .iter()
                .find(|a| self.required[a.required].planned.binding == image_binding)
                .with_context(|| format!("image binding {image_binding} sampled through sampler {sampler_binding} is not a slot-served binding"))?;
            let NativeBinding::Image { format, .. } = &input.resources[a.input].1.binding else {
                bail!(
                    "binding {image_binding} sampled through sampler {sampler_binding} is not an image"
                )
            };
            let what = format!("image binding {image_binding} x sampler binding {sampler_binding}");
            ensure!(
                !mode.compare,
                "{what}: depth-compare sampler (no proved compare mapping)"
            );
            ensure!(
                !mode.unnormalized,
                "{what}: unnormalized-coordinate sampler is not admitted"
            );
            ensure!(
                !mode.minmax,
                "{what}: min/max reduction sampler is not admitted"
            );
            ensure!(
                !mode.anisotropy || self.sampler_anisotropy,
                "{what}: anisotropic sampler without samplerAnisotropy enabled"
            );
            ensure!(
                mode.min_lod.is_finite()
                    && mode.max_lod.is_finite()
                    && mode.min_lod <= mode.max_lod,
                "{what}: sampler LOD clamp {}..{} is not a valid range",
                mode.min_lod,
                mode.max_lod
            );
            if mode.linear {
                ensure!(
                    format_comp(*format) == Some(Comp::Float),
                    "{what}: linear filtering of integer view format {format:?}"
                );
                ensure!(
                    features(*format)
                        .contains(vk::FormatFeatureFlags2::SAMPLED_IMAGE_FILTER_LINEAR),
                    "{what}: linear sampler over {format:?}, which lacks SAMPLED_IMAGE_FILTER_LINEAR (VUID-vkCmdDispatch-magFilter-04553)"
                );
            }
        }
        Ok(())
    }

    fn check_binding<F: Copy + Eq + std::fmt::Debug>(
        &self,
        required: &RequiredBinding,
        snapshot: &ResourceSnapshot<F>,
        frame: F,
        features: &dyn Fn(vk::Format) -> vk::FormatFeatureFlags2,
    ) -> Result<(AccessState, Option<BufferPlan>)> {
        let planned = &required.planned;
        ensure!(
            matches!(
                planned.detail,
                BindingDetail::Single | BindingDetail::AtomicImageR32Uint
            ),
            "bind contract {:?} is not lowered by the native post compute owner",
            planned.detail
        );
        binder::check_native(planned, &snapshot.binding)?;
        let access = snapshot.access;
        match (planned.ty, &snapshot.binding, &snapshot.owner) {
            (
                vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::STORAGE_IMAGE,
                NativeBinding::Image {
                    image,
                    view,
                    format,
                    extent,
                    usage,
                    range,
                    ..
                },
                ResourceOwner::Image { facts, readiness },
            ) => {
                let f = facts.fact();
                ensure!(
                    f.image == *image && f.view == *view,
                    "owner facts describe {:?}/{:?}, the binding is {image:?}/{view:?}",
                    f.image,
                    f.view
                );
                ensure!(
                    f.view_format == *format,
                    "binding format {format:?}, the owner created the view as {:?}",
                    f.view_format
                );
                ensure!(
                    (f.extent.width, f.extent.height, f.extent.depth)
                        == (extent.width, extent.height, extent.depth),
                    "binding extent {extent:?}, the owner created {:?}",
                    f.extent
                );
                ensure!(
                    f.usage == *usage && f.usage.contains(f.view_usage),
                    "binding usage {usage:?}, the owner created {:?}",
                    f.usage
                );
                ensure!(
                    same_range(&f.view_range, range),
                    "binding range {range:?}, the owner's view range is {:?}",
                    f.view_range
                );
                ensure!(
                    f.image_type == vk::ImageType::TYPE_2D,
                    "image type {:?} is not 2D",
                    f.image_type
                );
                ensure!(
                    f.samples == vk::SampleCountFlags::TYPE_1,
                    "image has {:?} samples",
                    f.samples
                );
                ensure!(
                    f.tiling == vk::ImageTiling::OPTIMAL,
                    "image tiling {:?}: format features are queried for optimal tiling",
                    f.tiling
                );
                ensure!(
                    extent.width != 0 && extent.height != 0 && extent.depth == 1,
                    "image extent {extent:?} is not a 2D image"
                );
                ensure!(
                    explicit(range),
                    "view range {range:?} is not explicit (REMAINING or empty counts)"
                );
                ensure!(
                    u64::from(range.base_mip_level) + u64::from(range.level_count)
                        <= u64::from(f.mips)
                        && u64::from(range.base_array_layer) + u64::from(range.layer_count)
                            <= u64::from(f.layers),
                    "view range {range:?} outside the image's {} mips x {} layers",
                    f.mips,
                    f.layers
                );
                let aspect = range.aspect_mask;
                ensure!(
                    aspect.as_raw().count_ones() == 1,
                    "view aspect {aspect:?} is not a single aspect"
                );
                let have = format_comp(*format).with_context(|| {
                    format!("view format {format:?} has no admitted numeric class")
                })?;
                let feats = features(*format);
                let (dim, arrayed, comp) = match &planned.kind {
                    DescKind::SampledImage {
                        dim,
                        arrayed,
                        ms,
                        comp,
                    } => {
                        ensure!(!*ms, "multisampled sampled image binding is not admitted");
                        (*dim, *arrayed, *comp)
                    }
                    DescKind::StorageImage { dim, arrayed, comp } => (*dim, *arrayed, *comp),
                    other => bail!("descriptor {other:?} on an image"),
                };
                ensure!(
                    dim == ImageDim::D2 && !arrayed,
                    "{dim:?} (arrayed {arrayed}) image binding: only non-arrayed 2D bindings are admitted"
                );
                ensure!(
                    f.view_type == vk::ImageViewType::TYPE_2D,
                    "2D binding over a {:?} view",
                    f.view_type
                );
                ensure!(
                    range.layer_count == 1,
                    "2D binding over {} layers",
                    range.layer_count
                );
                ensure!(
                    comp == have,
                    "shader reads {comp:?} texels, the view format {format:?} is {have:?}"
                );
                if planned.ty == vk::DescriptorType::SAMPLED_IMAGE {
                    ensure!(
                        access == ComputeAccess::SampledRead,
                        "sampled image declared as {access:?}"
                    );
                    ensure!(
                        f.view_usage.contains(vk::ImageUsageFlags::SAMPLED),
                        "image usage {usage:?} lacks SAMPLED"
                    );
                    ensure!(
                        feats.contains(vk::FormatFeatureFlags2::SAMPLED_IMAGE),
                        "{format:?} lacks SAMPLED_IMAGE format support"
                    );
                } else {
                    ensure!(
                        [
                            f.components.r,
                            f.components.g,
                            f.components.b,
                            f.components.a
                        ]
                        .iter()
                        .all(|c| *c == vk::ComponentSwizzle::IDENTITY),
                        "storage view has nonidentity component mapping"
                    );
                    let ok = match (required.writable, required.storage_reads) {
                        (false, _) => access == ComputeAccess::StorageRead,
                        (true, true) => access == ComputeAccess::StorageReadWrite,
                        (true, false) => matches!(
                            access,
                            ComputeAccess::StorageWrite | ComputeAccess::StorageReadWrite
                        ),
                    };
                    ensure!(
                        ok,
                        "storage image (module writes {}, reads {}) declared as {access:?}; a module that reads a written storage image (masked image_store) needs StorageReadWrite",
                        required.writable,
                        required.storage_reads
                    );
                    ensure!(
                        f.view_usage.contains(vk::ImageUsageFlags::STORAGE),
                        "image usage {usage:?} lacks STORAGE"
                    );
                    ensure!(
                        aspect == vk::ImageAspectFlags::COLOR,
                        "storage view aspect {aspect:?}"
                    );
                    ensure!(
                        range.level_count == 1,
                        "storage view over {} mips: the written subresource is not exact",
                        range.level_count
                    );
                    ensure!(
                        feats.contains(vk::FormatFeatureFlags2::STORAGE_IMAGE),
                        "{format:?} lacks STORAGE_IMAGE format support"
                    );
                    if planned.detail == BindingDetail::AtomicImageR32Uint {
                        ensure!(
                            feats.contains(vk::FormatFeatureFlags2::STORAGE_IMAGE_ATOMIC),
                            "{format:?} lacks STORAGE_IMAGE_ATOMIC format support"
                        );
                    }
                    ensure!(
                        required.formatless_storage,
                        "storage image with a declared SPIR-V format is not admitted"
                    );
                    if access.reads() {
                        ensure!(
                            self.storage_read_without_format
                                && feats
                                    .contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT),
                            "{format:?} has no formatless storage read on this device (feature {}, format bit {})",
                            self.storage_read_without_format,
                            feats.contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT)
                        );
                    }
                    if access.writes() {
                        ensure!(
                            self.storage_write_without_format
                                && feats.contains(
                                    vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT
                                ),
                            "{format:?} has no formatless storage write on this device (feature {}, format bit {})",
                            self.storage_write_without_format,
                            feats.contains(vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT)
                        );
                    }
                }
                let state = access.image_state().expect("image access");
                let r = readiness.as_ref().context("the image owner supplied no recorded dependency proof for this recording (refused)")?;
                let r = r.fact();
                ensure!(
                    r.frame == frame,
                    "dependency proof is for recording {:?}, the dispatch is for {frame:?}",
                    r.frame
                );
                ensure!(
                    r.image == *image,
                    "dependency proof names {:?}, the binding is {image:?}",
                    r.image
                );
                ensure!(
                    r.allocation_generation == f.allocation_generation,
                    "dependency proof is for allocation generation {}, the owner facts are {}",
                    r.allocation_generation,
                    f.allocation_generation
                );
                ensure!(
                    contains_range(&r.range, range),
                    "dependency proof covers {:?}, the binding reads {range:?}",
                    r.range
                );
                ensure!(
                    r.layout == state.layout,
                    "dependency proof leaves {:?}, the dispatch needs {:?}",
                    r.layout,
                    state.layout
                );
                ensure!(
                    r.stage.contains(state.stage) && r.access.contains(state.access),
                    "dependency proof orders before {:?}/{:?}, the dispatch accesses {:?}/{:?}",
                    r.stage,
                    r.access,
                    state.stage,
                    state.access
                );
                if access.reads() {
                    ensure!(
                        r.contents == Contents::Initialized,
                        "{access:?} of {range:?}, which the owner states is not initialized ({:?})",
                        r.contents
                    );
                }
                Ok((state, None))
            }
            (
                vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER,
                NativeBinding::Buffer {
                    buffer,
                    offset,
                    range,
                    shader_offset,
                    ..
                },
                ResourceOwner::Buffer { facts, ordering },
            ) => {
                let f = facts.fact();
                ensure!(
                    f.buffer == *buffer,
                    "owner facts describe {:?}, the binding is {buffer:?}",
                    f.buffer
                );
                ensure!(
                    *shader_offset == 0,
                    "buffer slice with shader offset {shader_offset}: the lowered module does not add it"
                );
                ensure!(
                    *range != 0 && *range != vk::WHOLE_SIZE,
                    "buffer range {range:#x} is not an explicit nonempty slice"
                );
                ensure!(
                    contains_bytes(0, f.size, *offset, *range),
                    "buffer slice [{offset:#x}+{range:#x}] outside the owner's {:#x}-byte buffer",
                    f.size
                );
                let (alignment, max, usage, wanted) =
                    if planned.ty == vk::DescriptorType::UNIFORM_BUFFER {
                        (
                            self.limits.min_uniform_buffer_offset_alignment,
                            u64::from(self.limits.max_uniform_buffer_range),
                            vk::BufferUsageFlags::UNIFORM_BUFFER,
                            access == ComputeAccess::UniformRead,
                        )
                    } else {
                        // A written storage buffer is conservatively read-modify-write: sub-dword and
                        // masked stores of the lowering may load the prior value.
                        let ok = if required.writable {
                            access == ComputeAccess::StorageReadWrite
                        } else {
                            access == ComputeAccess::StorageRead
                        };
                        (
                            self.limits.min_storage_buffer_offset_alignment,
                            u64::from(self.limits.max_storage_buffer_range),
                            vk::BufferUsageFlags::STORAGE_BUFFER,
                            ok,
                        )
                    };
                ensure!(
                    wanted,
                    "{:?} (writable {}) declared as {access:?}",
                    planned.ty,
                    required.writable
                );
                ensure!(
                    f.usage.contains(usage),
                    "buffer usage {:?} lacks {usage:?}",
                    f.usage
                );
                ensure!(
                    *offset % alignment.max(1) == 0,
                    "buffer offset {offset:#x} is not a multiple of {alignment:#x} (VUID-VkWriteDescriptorSet-descriptorType-00327/00328)"
                );
                ensure!(
                    *range <= max,
                    "buffer range {range:#x} exceeds the device's {max:#x}"
                );
                let state = access.buffer_state().expect("buffer access");
                let plan = match ordering.as_ref().context("the buffer owner supplied no ordering proof (aggregate history or ordered receipt): refused")? {
                    BufferOrdering::Aggregate(h) => {
                        let h = h.fact();
                        ensure!(h.buffer == *buffer && h.allocation_generation == f.allocation_generation, "buffer history is for {:?} generation {}", h.buffer, h.allocation_generation);
                        ensure!(contains_bytes(h.offset, h.size, *offset, *range), "buffer history covers [{:#x}+{:#x}], the binding is [{offset:#x}+{range:#x}]", h.offset, h.size);
                        if let Some(w) = h.writers {
                            ensure!(w.stage != vk::PipelineStageFlags2::NONE, "buffer history last writer without a stage");
                        }
                        buffer_plan(h, state)
                    }
                    BufferOrdering::Ordered(o) => {
                        let o = o.fact();
                        ensure!(o.frame == frame, "buffer ordering receipt is for recording {:?}, the dispatch is for {frame:?}", o.frame);
                        ensure!(o.buffer == *buffer && o.allocation_generation == f.allocation_generation, "buffer ordering receipt is for {:?} generation {}", o.buffer, o.allocation_generation);
                        ensure!(contains_bytes(o.offset, o.size, *offset, *range), "buffer ordering receipt covers [{:#x}+{:#x}], the binding is [{offset:#x}+{range:#x}]", o.offset, o.size);
                        ensure!(
                            o.stage.contains(state.stage) && o.access.contains(state.access),
                            "buffer ordering receipt orders before {:?}/{:?}, the dispatch accesses {:?}/{:?}",
                            o.stage,
                            o.access,
                            state.stage,
                            state.access
                        );
                        BufferPlan { barrier: None, proposed: None }
                    }
                };
                Ok((state, Some(plan)))
            }
            (ty, native, _) => bail!(
                "{ty:?} descriptor over {native:?} (or owner facts of another resource kind) is not lowered by the native post compute owner"
            ),
        }
    }

    /// Two bindings of one dispatch over the same object: only image read-after-read in one layout
    /// and buffer read/read are admitted.
    fn check_aliasing<F>(
        &self,
        input: &DispatchInput<F>,
        resources: &[AdmittedResource],
    ) -> Result<()> {
        for (i, a) in resources.iter().enumerate() {
            for b in &resources[i + 1..] {
                let (ka, sa) = (&input.resources[a.input].0, &input.resources[a.input].1);
                let (kb, sb) = (&input.resources[b.input].0, &input.resources[b.input].1);
                match (&sa.binding, &sb.binding) {
                    (
                        NativeBinding::Image {
                            image: ia,
                            range: ra,
                            ..
                        },
                        NativeBinding::Image {
                            image: ib,
                            range: rb,
                            ..
                        },
                    ) if ia == ib && overlaps(rect(ra), rect(rb)) => {
                        ensure!(
                            !sa.access.writes()
                                && !sb.access.writes()
                                && a.state.layout == b.state.layout,
                            "{ka:?} ({:?}) and {kb:?} ({:?}) access overlapping subresources of image {ia:?}",
                            sa.access,
                            sb.access
                        );
                    }
                    (
                        NativeBinding::Buffer {
                            buffer: ba,
                            offset: oa,
                            range: na,
                            ..
                        },
                        NativeBinding::Buffer {
                            buffer: bb,
                            offset: ob,
                            range: nb,
                            ..
                        },
                    ) if ba == bb
                        && u128::from(*oa) < u128::from(*ob) + u128::from(*nb)
                        && u128::from(*ob) < u128::from(*oa) + u128::from(*na) =>
                    {
                        ensure!(
                            !sa.access.writes() && !sb.access.writes(),
                            "{ka:?} ({:?}) and {kb:?} ({:?}) access overlapping ranges of buffer {ba:?}",
                            sa.access,
                            sb.access
                        );
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// Barrier and proposed next aggregate for one buffer access against the owner's aggregate.
/// Read: ordered after the union of writers (RAW). Write: ordered after all writers (WAW) and
/// every outstanding reader (WAR, execution dependency). The barrier is a global
/// `VkMemoryBarrier2`. Writer scopes stay unioned conservatively until the owner proves
/// quiescence; a dispatch may cover less than the attested historical range.
pub(crate) fn buffer_plan(history: &BufferHistory, desired: AccessState) -> BufferPlan {
    let writes = desired.is_write();
    let mut src_stage = vk::PipelineStageFlags2::NONE;
    let mut src_access = vk::AccessFlags2::NONE;
    if let Some(w) = history.writers {
        src_stage |= w.stage;
        src_access |= w.access;
    }
    if writes {
        src_stage |= history.readers.stage;
    }
    let barrier = (src_stage != vk::PipelineStageFlags2::NONE).then_some(BarrierMasks {
        src_stage,
        src_access,
        dst_stage: desired.stage,
        dst_access: desired.access,
    });
    let ours = PriorAccess {
        stage: desired.stage,
        access: desired.access,
    };
    let proposed = if writes {
        BufferHistory {
            // Preserve disjoint writers: this access may cover only a subrange of history.
            writers: Some(PriorAccess {
                stage: history
                    .writers
                    .map_or(vk::PipelineStageFlags2::NONE, |w| w.stage)
                    | desired.stage,
                access: history.writers.map_or(vk::AccessFlags2::NONE, |w| w.access)
                    | (desired.access & vk::AccessFlags2::SHADER_STORAGE_WRITE),
            }),
            readers: PriorAccess::NONE,
            ..*history
        }
    } else {
        BufferHistory {
            readers: PriorAccess {
                stage: history.readers.stage | ours.stage,
                access: history.readers.access | ours.access,
            },
            ..*history
        }
    };
    BufferPlan {
        barrier,
        proposed: Some(proposed),
    }
}

/// State of a subresource rectangle in the shared tracker's runs (`chokes::tracked_runs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RangeState {
    Untracked,
    /// Some cells tracked, some not.
    Partial,
    Uniform(vk::ImageLayout),
    Mixed,
}

/// Layout state of `range` over the tracker's runs, cell by cell (no whole-image shortcut).
pub(crate) fn range_state(
    runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)],
    range: (u32, u32, u32, u32),
) -> RangeState {
    let wanted = u64::from(range.1) * u64::from(range.3);
    let (mut covered, mut tracked) = (0u64, 0u64);
    let mut layouts = BTreeSet::new();
    for &(mip0, mips, layer0, layers, layout) in runs {
        if !overlaps((mip0, mips, layer0, layers), range) {
            continue;
        }
        let m = u64::from((mip0 + mips).min(range.0 + range.1) - mip0.max(range.0));
        let l = u64::from((layer0 + layers).min(range.2 + range.3) - layer0.max(range.2));
        covered += m * l;
        if let Some(layout) = layout {
            tracked += m * l;
            layouts.insert(layout.as_raw());
        }
    }
    if tracked == 0 {
        RangeState::Untracked
    } else if tracked < wanted || covered < wanted {
        RangeState::Partial
    } else if let [only] = layouts.into_iter().collect::<Vec<_>>().as_slice() {
        RangeState::Uniform(vk::ImageLayout::from_raw(*only))
    } else {
        RangeState::Mixed
    }
}

/// Read-only cross-check of the owner's attested layout against the shared tracker: the runs
/// must describe exactly the owner's `(mips, layers)` and `range` must be uniformly in `layout`.
/// Layout agreement is ordering bookkeeping only; initialisation comes from the owner proof.
pub(crate) fn preflight_runs(
    runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)],
    dims: (u32, u32),
    range: (u32, u32, u32, u32),
    layout: vk::ImageLayout,
) -> Result<()> {
    ensure!(
        !runs.is_empty(),
        "image is not in the shared tracker: the owner's recorded transition is not visible"
    );
    let mips = runs
        .iter()
        .map(|r| u64::from(r.0) + u64::from(r.1))
        .max()
        .unwrap_or(0);
    let layers = runs
        .iter()
        .map(|r| u64::from(r.2) + u64::from(r.3))
        .max()
        .unwrap_or(0);
    ensure!(
        (mips, layers) == (u64::from(dims.0), u64::from(dims.1)),
        "tracker covers {mips} mips x {layers} layers, the owner's image has {} x {}",
        dims.0,
        dims.1
    );
    match range_state(runs, range) {
        RangeState::Uniform(l) if l == layout => Ok(()),
        other => {
            bail!("tracker reports {other:?} for {range:?}, the attested layout is {layout:?}")
        }
    }
}

/// Read-only tracker preflight of every image binding of an admitted dispatch. Runs before any
/// retain, descriptor write or command; never calls `use_image` / `apply_image_access`.
pub(crate) fn preflight_images<F>(
    image_base: usize,
    input: &DispatchInput<F>,
    admitted: &Admitted,
) -> Result<()> {
    for a in &admitted.resources {
        let (key, snapshot) = &input.resources[a.input];
        let (NativeBinding::Image { image, range, .. }, ResourceOwner::Image { facts, .. }) =
            (&snapshot.binding, &snapshot.owner)
        else {
            continue;
        };
        let f = facts.fact();
        let runs = chokes::tracked_runs(image_base, *image)?;
        preflight_runs(&runs, (f.mips, f.layers), rect(range), a.state.layout)
            .with_context(|| format!("{key:?} image {image:?}"))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ SPIR-V scans

fn instructions(spirv: &[u32]) -> Result<Vec<(usize, u32, usize)>> {
    ensure!(
        spirv.len() >= 5 && spirv[0] == 0x0723_0203,
        "SPIR-V header missing"
    );
    let mut out = Vec::new();
    let mut at = 5;
    while at < spirv.len() {
        let n = (spirv[at] >> 16) as usize;
        ensure!(
            n != 0 && n <= spirv.len() - at,
            "SPIR-V instruction truncated at word {at}"
        );
        out.push((at, spirv[at] & 0xFFFF, n));
        at += n;
    }
    Ok(out)
}

/// `OpImageSample*Dref*` / `OpImage*Gather` Dref / sparse Dref forms (same list as the binder's
/// global-bank proof): a depth compare whose sampler mapping is not proved.
pub(crate) fn has_depth_compare(spirv: &[u32]) -> Result<bool> {
    Ok(instructions(spirv)?
        .iter()
        .any(|&(_, op, _)| matches!(op, 89 | 90 | 93 | 94 | 97 | 307 | 308 | 311 | 312 | 315)))
}

pub(crate) fn capabilities(spirv: &[u32]) -> Result<BTreeSet<u32>> {
    Ok(instructions(spirv)?
        .into_iter()
        .filter(|&(_, op, n)| op == 17 && n == 2)
        .map(|(at, _, _)| spirv[at + 1])
        .collect())
}

/// `OpVariable` id -> its `Binding` decoration, and storage image variables (pointee
/// `OpTypeImage` with Sampled = 2) -> declared SPIR-V format.
fn binding_maps(spirv: &[u32]) -> Result<(BTreeMap<u32, u32>, BTreeMap<u32, u32>)> {
    let (mut bindings, mut variables, mut pointers, mut images) = (
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
    );
    for (at, op, n) in instructions(spirv)? {
        match op {
            71 if n == 4 && spirv[at + 2] == 33 => {
                bindings.insert(spirv[at + 1], spirv[at + 3]);
            }
            59 if n >= 4 => {
                variables.insert(spirv[at + 2], spirv[at + 1]);
            }
            32 if n == 4 => {
                pointers.insert(spirv[at + 1], spirv[at + 3]);
            }
            25 if n >= 9 && spirv[at + 7] == 2 => {
                images.insert(spirv[at + 1], spirv[at + 8]);
            }
            _ => {}
        }
    }
    let var_binding: BTreeMap<u32, u32> = bindings
        .iter()
        .filter(|(id, _)| variables.contains_key(id))
        .map(|(&id, &b)| (id, b))
        .collect();
    let storage = var_binding
        .keys()
        .filter_map(|id| {
            variables
                .get(id)
                .and_then(|ty| pointers.get(ty))
                .and_then(|pointee| images.get(pointee))
                .map(|format| (*id, *format))
        })
        .collect();
    Ok((var_binding, storage))
}

/// Declared SPIR-V image format (`OpTypeImage` operand 7) of every storage image variable, by binding.
pub(crate) fn storage_image_formats(spirv: &[u32]) -> Result<BTreeMap<u32, u32>> {
    let (bindings, storage) = binding_maps(spirv)?;
    let mut out = BTreeMap::new();
    for (id, format) in storage {
        let binding = bindings[&id];
        ensure!(
            out.insert(binding, format).is_none(),
            "two storage image variables at binding {binding}"
        );
    }
    Ok(out)
}

/// Debug, annotation, type and constant instructions: they reference ids or literals but never
/// access a resource (`OpEntryPoint` interface lists included).
fn declaration_only(op: u32) -> bool {
    matches!(op, 1..=8 | 10..=17 | 19..=39 | 41..=46 | 71..=78 | 317 | 330..=332 | 5632 | 5633)
}

/// Storage image binding -> whether the module may read it. A binding is write-only only when
/// every use of its variable is an `OpLoad` whose result is used solely as the image operand of
/// `OpImageWrite` or of an image size/level/sample query. Every other use (`OpImageRead`,
/// `OpImageTexelPointer` atomics, copies, phis, function arguments, a coincident literal) counts
/// as a read, so the answer errs toward read-write.
pub(crate) fn storage_image_reads(spirv: &[u32]) -> Result<BTreeMap<u32, bool>> {
    let (bindings, storage) = binding_maps(spirv)?;
    let insts = instructions(spirv)?;
    let mut owner: BTreeMap<u32, u32> = storage.keys().map(|&v| (v, v)).collect(); // id -> variable
    for &(at, op, n) in &insts {
        if op == 61 && n >= 4 && storage.contains_key(&spirv[at + 3]) {
            owner.insert(spirv[at + 2], spirv[at + 3]);
        }
    }
    let mut reads: BTreeMap<u32, bool> = storage.keys().map(|&v| (v, false)).collect();
    for &(at, op, n) in &insts {
        if declaration_only(op) {
            continue;
        }
        let operands = &spirv[at + 1..at + n];
        // Positions (into `operands`) that are a permitted image operand of this instruction.
        let allowed: &[usize] = match op {
            59 => &[1],                                                      // OpVariable: result id
            61 if n >= 4 && storage.contains_key(&spirv[at + 3]) => &[1, 2], // OpLoad result / pointer
            99 => &[0],                    // OpImageWrite image operand
            103 | 104 | 106 | 107 => &[2], // OpImageQuerySizeLod / Size / Levels / Samples
            _ => &[],
        };
        for (i, word) in operands.iter().enumerate() {
            if let Some(var) = owner.get(word) {
                if !allowed.contains(&i) {
                    reads.insert(*var, true);
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    for (var, read) in reads {
        let binding = bindings[&var];
        ensure!(
            out.insert(binding, read).is_none(),
            "two storage image variables at binding {binding}"
        );
    }
    Ok(out)
}

/// Every `OpSampledImage` as `(image binding, sampler binding)`. Both operands must be direct
/// `OpLoad`s of decorated variables; anything else is an error (no pairing proof).
pub(crate) fn sampled_pairs(spirv: &[u32]) -> Result<BTreeSet<(u32, u32)>> {
    let (bindings, _) = binding_maps(spirv)?;
    let insts = instructions(spirv)?;
    let mut loads = BTreeMap::new();
    for &(at, op, n) in &insts {
        if op == 61 && n >= 4 && bindings.contains_key(&spirv[at + 3]) {
            loads.insert(spirv[at + 2], bindings[&spirv[at + 3]]);
        }
    }
    let mut out = BTreeSet::new();
    for &(at, op, n) in &insts {
        if op != 86 {
            continue;
        }
        ensure!(n == 5, "OpSampledImage at word {at} has {n} words");
        let image = loads.get(&spirv[at + 3]).with_context(|| format!("OpSampledImage at word {at}: image operand %{} is not a direct load of a bound variable", spirv[at + 3]))?;
        let sampler = loads.get(&spirv[at + 4]).with_context(|| format!("OpSampledImage at word {at}: sampler operand %{} is not a direct load of a bound variable", spirv[at + 4]))?;
        out.insert((*image, *sampler));
    }
    Ok(out)
}

// ------------------------------------------------------------------ device input and program

/// The logical device the program is built on, supplied by its owner.
pub(crate) struct ComputeDevice {
    pub device: ash::Device,
    pub instance: ash::Instance,
    pub physical: vk::PhysicalDevice,
    pub core_features: vk::PhysicalDeviceFeatures,
    /// `computeDerivativeGroupLinear` enabled on this device.
    pub compute_derivative_group_linear: bool,
    pub enabled: EnabledShaderFeatures,
    pub limits: vk::PhysicalDeviceLimits,
    /// Device generation; a dispatch on another epoch refuses.
    pub epoch: u64,
    /// Keeps the logical device (and instance) alive while the program or a recording using it lives.
    pub owner: Lease,
}

/// Identity of the selected recipe the program executes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProgramIdentity {
    pub effect: &'static str,
    pub technique_ordinal: usize,
    pub technique_hash: u32,
    pub relative_pass: usize,
    pub absolute_pass: usize,
    pub stage: StageId,
    pub workgroup: [u32; 3],
}

/// A prepared native compute recipe. Owned by the caller (no global cache); a recording retains it.
pub(crate) struct ComputeProgram {
    pipeline: vk::Pipeline,
    layouts: binder::Layouts,
    plan: BindPlan,
    contract: Contract,
    identity: ProgramIdentity,
    image: usize,
    device: ash::Device,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    readiness: Arc<EffectReadiness>,
    /// Actual selected original paths, keyed by relocated descriptor binding.
    reflected_paths: BTreeMap<u32, Vec<sv_shader::ResourcePath>>,
    /// Dropped last: the device outlives the pipeline and layouts above.
    owner: Lease,
}

impl Drop for ComputeProgram {
    fn drop(&mut self) {
        if self.pipeline != vk::Pipeline::null() {
            // SAFETY: the program (and every recording retaining it) is done with the pipeline;
            // `owner` keeps the device alive until after this.
            unsafe { self.device.destroy_pipeline(self.pipeline, None) };
        }
    }
}

/// The `binding <local>: <what>` owner claim the binder records for a pass-block S#.
fn block_sampler_claim(local: u32, what: &str) -> String {
    format!("binding {local}: {what}")
}

impl ComputeProgram {
    /// Resolve, link, lower, plan and build the selected compute recipe.
    ///
    /// `readiness` must come from the full mounted catalogue (`FullEffectCatalog::prepare_effect`);
    /// `image` is the live title image (tracker key and plan identity); `semantic(class, hash)`
    /// answers as `0299ADE0` does for the linked side records (0 = unregistered, refused).
    pub(crate) fn prepare(
        selection: &ComputeSelection,
        readiness: Arc<EffectReadiness>,
        image: usize,
        device: ComputeDevice,
        semantic: &mut dyn FnMut(u8, u32) -> u16,
    ) -> Result<Arc<Self>> {
        let name = selection.effect;
        ensure!(image != 0, "{name}: no title image identity");
        let effect = readiness
            .effect(name)
            .with_context(|| format!("{name} is not in the mounted catalogue"))?;
        let selected = select_compute_pass(effect, readiness.catalog().bytes(), selection)?;
        let id = selected.stage;
        let what = format!(
            "{name} technique {} recipe {} (CS {}-{})",
            selection.technique_ordinal, selection.relative_pass, id.family, id.ordinal
        );
        let link = crate::startup_native_pass_slots::link_compute_stage(
            &readiness, effect, name, id, semantic,
        )
        .with_context(|| what.clone())?;
        ensure!(
            link.misses.is_empty(),
            "{what}: unregistered slot semantics {:?}",
            link.misses
        );
        let user = PassUserData::from_link_bytes(link.user).with_context(|| what.clone())?;
        let pass = &effect.passes[selected.absolute_pass].stages;
        let stages =
            binder::lower_pass(&readiness, pass, device.enabled).with_context(|| what.clone())?;
        let [stage] = stages.as_slice() else {
            bail!("{what}: lowered to {} stages", stages.len())
        };
        ensure!(
            stage.flags == vk::ShaderStageFlags::COMPUTE,
            "{what}: lowered stage is {:?}",
            stage.flags
        );
        let lowered = &stage.lowered;
        crate::startup_sv_pixel_binding::check_enabled_features(lowered, device.enabled)?;
        lowered.check_compute_derivatives(device.compute_derivative_group_linear)?;
        ensure!(
            lowered.required_subgroup_size.is_none(),
            "{what}: requires subgroup size {:?}, not served",
            lowered.required_subgroup_size
        );
        let workgroup = lowered
            .workgroup
            .with_context(|| format!("{what}: lowered module has no workgroup size"))?;
        check_workgroup(workgroup, lowered.uses_lds_dwords, &device.limits)
            .with_context(|| what.clone())?;

        let programs = [stage.program()];
        let mut plan =
            binder::plan(&user, &link.keys(), &programs).with_context(|| what.clone())?;
        plan.set_title_image(image)?;
        let [stage_plan] = plan.stages.as_slice() else {
            bail!("{what}: plan has {} stages", plan.stages.len())
        };
        ensure!(
            stage_plan.push_offset == 0,
            "{what}: push block is not at offset 0"
        );
        ensure!(
            4 * stage_plan.push_dwords <= device.limits.max_push_constants_size,
            "{what}: {} push bytes exceed maxPushConstantsSize {}",
            4 * stage_plan.push_dwords,
            device.limits.max_push_constants_size
        );
        let remap = stage_plan.remap.clone();
        let mut reflected_paths: BTreeMap<u32, Vec<sv_shader::ResourcePath>> = BTreeMap::new();
        for descriptor in &lowered.descriptors {
            let binding = remap
                .iter()
                .find(|(local, _)| *local == descriptor.binding)
                .context("lowered descriptor absent from native relocation")?
                .1;
            let paths = reflected_paths.entry(binding).or_default();
            if !paths.contains(&descriptor.source) {
                paths.push(descriptor.source.clone());
            }
        }
        let local_of = |binding: u32| {
            remap
                .iter()
                .filter(|&&(_, b)| b == binding)
                .map(|&(l, _)| l)
                .collect::<Vec<_>>()
        };

        // Bindings the shared policy cannot serve here are explicit refusals.
        let mut samplers = Vec::new();
        let mut served_claims = Vec::new();
        for b in &plan.bindings {
            match &b.source {
                Source::GlobalSamplers | Source::GlobalSamplerCount => {
                    bail!(
                        "{what}: binding {} reads the global sampler bank (not served by the native post owner)",
                        b.binding
                    )
                }
                Source::Owner(claim)
                    if b.ty == vk::DescriptorType::SAMPLER
                        && b.kind == (DescKind::Sampler { static_words: None })
                        && b.detail == BindingDetail::Single
                        && claim.contains("S# in the pass block") =>
                {
                    let locals = local_of(b.binding);
                    let &[local] = locals.as_slice() else {
                        bail!(
                            "{what}: pass-block sampler binding {} has no single source",
                            b.binding
                        )
                    };
                    let path = claim.split(':').next().unwrap_or_default().to_string();
                    served_claims.push(block_sampler_claim(local, claim));
                    samplers.push(SamplerEntry {
                        binding: b.binding,
                        path,
                    });
                }
                _ => {}
            }
            ensure!(
                !matches!(
                    b.ty,
                    vk::DescriptorType::UNIFORM_TEXEL_BUFFER
                        | vk::DescriptorType::STORAGE_TEXEL_BUFFER
                ),
                "{what}: binding {} is a texel buffer (no native buffer view in the snapshot contract)",
                b.binding
            );
        }
        for claim in &served_claims {
            let at = plan
                .owner_claims
                .iter()
                .position(|(flags, c)| *flags == vk::ShaderStageFlags::COMPUTE && c == claim)
                .with_context(|| format!("{what}: binder recorded no claim {claim:?}"))?;
            plan.owner_claims.remove(at);
        }
        // Scalar user dwords inside the linked value range are the caller's exact map; any other
        // value dword, and every remaining owner claim, refuses.
        let value_range = user
            .value_range
            .map(|(base, count)| u16::from(base)..u16::from(base) + u16::from(count));
        let mut unsupplied = plan.clone();
        unsupplied
            .value_dwords
            .retain(|&(_, k)| !value_range.as_ref().is_some_and(|r| r.contains(&k)));
        unsupplied
            .require_complete()
            .with_context(|| what.clone())?;
        let value_dwords: BTreeSet<u16> = plan.value_dwords.iter().map(|&(_, k)| k).collect();

        let code = binder::relocated_modules(&plan, &programs)?;
        let [(_, words)] = code.as_slice() else {
            bail!("{what}: relocated to {} modules", code.len())
        };
        let sampler_bindings: BTreeSet<u32> = plan
            .bindings
            .iter()
            .filter(|b| b.ty == vk::DescriptorType::SAMPLER)
            .map(|b| b.binding)
            .collect();
        ensure!(
            !(!sampler_bindings.is_empty() && has_depth_compare(words)?),
            "{what}: depth-compare sampling has no proved sampler mapping"
        );
        // Sampler / image pairs of the module: every sampler use must be provably paired.
        let pairs = if sampler_bindings.is_empty() {
            BTreeSet::new()
        } else {
            sampled_pairs(words).with_context(|| format!("{what}: sampler pairing not proved"))?
        };
        for &(image_binding, sampler_binding) in &pairs {
            ensure!(
                sampler_bindings.contains(&sampler_binding),
                "{what}: OpSampledImage pairs binding {sampler_binding}, which is not a planned sampler"
            );
            ensure!(
                plan.bindings.iter().any(|b| b.binding == image_binding
                    && b.ty == vk::DescriptorType::SAMPLED_IMAGE
                    && b.slot.is_some()),
                "{what}: OpSampledImage samples binding {image_binding}, which is not a slot-served sampled image"
            );
        }
        let static_samplers: BTreeMap<u32, SamplingMode> = plan
            .bindings
            .iter()
            .filter_map(|b| {
                b.immutable
                    .map(|words| (b.binding, SamplingMode::of_static_words(words)))
            })
            .collect();
        let caps = capabilities(words)?;
        ensure!(
            !caps.contains(&55)
                || device
                    .core_features
                    .shader_storage_image_read_without_format
                    == vk::TRUE,
            "{what}: StorageImageReadWithoutFormat not enabled"
        );
        ensure!(
            !caps.contains(&56)
                || device
                    .core_features
                    .shader_storage_image_write_without_format
                    == vk::TRUE,
            "{what}: StorageImageWriteWithoutFormat not enabled"
        );
        let storage_formats = storage_image_formats(words)?;
        let storage_reads = storage_image_reads(words)?;

        let mut required = Vec::new();
        let mut keys = std::collections::HashSet::new();
        for (key, target) in &plan.slots {
            ensure!(keys.insert(*key), "{what}: link lists {key:?} twice");
            match target {
                SlotTarget::Descriptor { binding, ty, .. } => {
                    let planned = plan
                        .bindings
                        .iter()
                        .find(|b| b.binding == *binding)
                        .context("planned binding missing")?
                        .clone();
                    ensure!(
                        planned.ty == *ty,
                        "{what}: slot target type differs from its binding"
                    );
                    let locals = local_of(*binding);
                    let writable = lowered
                        .descriptors
                        .iter()
                        .any(|d| locals.contains(&d.binding) && d.writable);
                    let formatless_storage = *ty == vk::DescriptorType::STORAGE_IMAGE
                        && storage_formats.get(binding) == Some(&0);
                    // Unproved (no variable found) counts as a read.
                    let storage_reads = *ty == vk::DescriptorType::STORAGE_IMAGE
                        && storage_reads.get(binding).copied().unwrap_or(true);
                    required.push(RequiredBinding {
                        key: *key,
                        planned,
                        writable,
                        formatless_storage,
                        storage_reads,
                    });
                }
                SlotTarget::Unused => {}
                other => bail!("{what}: {key:?} has compute slot target {other:?}"),
            }
        }
        let slot_served = plan.bindings.iter().filter(|b| b.slot.is_some()).count();
        ensure!(
            required.len() == slot_served,
            "{what}: {slot_served} slot-served bindings, {} slot targets",
            required.len()
        );

        // SAFETY: `device.owner` keeps the device alive for the layouts' and pipeline's lifetime.
        let layouts = unsafe { binder::create_layouts(&device.device, &plan)? };
        let module = unsafe {
            device
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)?
        };
        let info = vk::ComputePipelineCreateInfo::default()
            .stage(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::COMPUTE)
                    .module(module)
                    .name(c"main"),
            )
            .layout(layouts.pipeline_layout);
        let result = unsafe {
            device.device.create_compute_pipelines(
                vk::PipelineCache::null(),
                std::slice::from_ref(&info),
                None,
            )
        };
        unsafe { device.device.destroy_shader_module(module, None) };
        let pipeline = match result {
            Ok(pipelines) => pipelines[0],
            Err((partial, error)) => {
                for p in partial.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                    unsafe { device.device.destroy_pipeline(p, None) };
                }
                bail!("{what}: compute pipeline: {error:?}");
            }
        };
        let contract = Contract {
            required,
            samplers,
            pairs,
            static_samplers,
            value_dwords,
            limits: device.limits,
            storage_read_without_format: device
                .core_features
                .shader_storage_image_read_without_format
                == vk::TRUE,
            storage_write_without_format: device
                .core_features
                .shader_storage_image_write_without_format
                == vk::TRUE,
            sampler_anisotropy: device.core_features.sampler_anisotropy == vk::TRUE,
            device_epoch: device.epoch,
        };
        let identity = ProgramIdentity {
            effect: name,
            technique_ordinal: selection.technique_ordinal,
            technique_hash: selected.technique_hash,
            relative_pass: selection.relative_pass,
            absolute_pass: selected.absolute_pass,
            stage: id,
            workgroup,
        };
        Ok(Arc::new(Self {
            pipeline,
            layouts,
            plan,
            contract,
            identity,
            image,
            device: device.device,
            instance: device.instance,
            physical: device.physical,
            readiness,
            reflected_paths,
            owner: device.owner,
        }))
    }

    pub(crate) fn identity(&self) -> ProgramIdentity {
        self.identity
    }

    /// Slots the dispatch must be given, with their planned descriptor type.
    pub(crate) fn reflected_paths(&self) -> &BTreeMap<u32, Vec<sv_shader::ResourcePath>> {
        &self.reflected_paths
    }

    pub(crate) fn requirements(&self) -> &[RequiredBinding] {
        &self.contract.required
    }

    /// Slots the dispatch must be given, with their planned descriptor type.
    pub(crate) fn slots(&self) -> impl Iterator<Item = (SlotKey, vk::DescriptorType, bool)> + '_ {
        self.contract
            .required
            .iter()
            .map(|r| (r.key, r.planned.ty, r.writable))
    }

    pub(crate) fn dynamic_samplers(&self) -> &[SamplerEntry] {
        &self.contract.samplers
    }

    pub(crate) fn value_dwords(&self) -> &BTreeSet<u16> {
        &self.contract.value_dwords
    }

    fn format_features(&self, format: vk::Format) -> vk::FormatFeatureFlags2 {
        let mut features = vk::FormatProperties3::default();
        // SAFETY: the live instance/physical pair the device was created from (kept by `owner`).
        unsafe {
            self.instance.get_physical_device_format_properties2(
                self.physical,
                format,
                &mut vk::FormatProperties2::default().push_next(&mut features),
            )
        };
        features.optimal_tiling_features
    }

    fn push_bytes(&self, values: &BTreeMap<u16, u32>) -> Result<Vec<u8>> {
        let blocks = self.plan.push(|flags, k| {
            if flags == vk::ShaderStageFlags::COMPUTE {
                values.get(&k).copied()
            } else {
                None
            }
        })?;
        match blocks.as_slice() {
            [] => Ok(Vec::new()),
            [(flags, 0, bytes)] if *flags == vk::ShaderStageFlags::COMPUTE => {
                ensure!(
                    bytes.len() as u64 <= u64::from(self.contract.limits.max_push_constants_size),
                    "push block exceeds maxPushConstantsSize"
                );
                Ok(bytes.clone())
            }
            other => bail!(
                "compute push blocks {:?} do not fit one compute range at offset 0",
                other
                    .iter()
                    .map(|(f, o, b)| (*f, *o, b.len()))
                    .collect::<Vec<_>>()
            ),
        }
    }

    /// Record one dispatch of the prepared recipe.
    ///
    /// Order: rendering / device / full-key checks, pure admission (owner facts, dependency
    /// proofs, pairings, aliasing), tracker-layout preflight of every image range (no new access-state transition), push
    /// bytes; only then the descriptor pool is created and retained, the set written, the
    /// buffer barriers derived from owner aggregates recorded and the dispatch encoded. A
    /// refusal before the pool leaves the recording and every shared state untouched.
    ///
    /// This service does not own image dependencies: the parent producer of each resource
    /// records the transitions for this exact [`FrameGeneration`] (reversible on
    /// `FrameCommands::abort`, committed on submit) and hands the proof as an
    /// [`ImageReadiness`] / [`BufferOrdering`]. Without that proof the dispatch is refused.
    ///
    /// # Safety
    /// * `rec` is the caller's exclusive, actively recording primary command buffer of the
    ///   recording `rec.key` on the program's device, outside any rendering scope, and stays
    ///   the recording identified by `rec.key` until it is submitted or aborted.
    /// * Every snapshot's binding and lease are the resource owner's current objects, and every
    ///   attestation in `input` was minted by that owner under the invariants of its
    ///   `attest` constructor for exactly `input.frame`; in particular each image dependency was
    ///   already recorded into `rec.command` before this call and no other command touching
    ///   the same resources is recorded between it and this dispatch.
    /// * For [`BufferOrdering::Aggregate`] buffers, all users of the range record into this
    ///   queue in submission order and the owner applies
    ///   [`DispatchReceipt::proposed_buffer_histories`] only after `rec.key` is submitted.
    /// * No submission happens here.
    pub(crate) unsafe fn record(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        input: &DispatchInput,
    ) -> Result<DispatchReceipt> {
        let what = format!(
            "{} technique {} recipe {}",
            self.identity.effect, self.identity.technique_ordinal, self.identity.relative_pass
        );
        ensure!(
            !rec.dynamic_rendering,
            "{what}: vkCmdDispatch inside a rendering scope is invalid"
        );
        ensure!(
            rec.command != vk::CommandBuffer::null(),
            "{what}: no command buffer"
        );
        ensure!(
            rec.device.handle() == self.device.handle(),
            "{what}: recording device is not the program's device"
        );
        let key = rec.key.with_context(|| {
            format!("{what}: recording has no full frame identity (FrameGeneration)")
        })?;
        ensure!(
            key.generation() == rec.frame,
            "{what}: recording frame {} disagrees with its key {key:?}",
            rec.frame
        );
        let admitted = self
            .contract
            .admit(input, key, &|format| self.format_features(format))
            .with_context(|| what.clone())?;
        preflight_images(self.image, input, &admitted)
            .with_context(|| format!("{what}: tracker preflight"))?;
        let push = self
            .push_bytes(&input.values)
            .with_context(|| what.clone())?;
        let static_samplers = self
            .plan
            .bindings
            .iter()
            .filter(|b| b.immutable.is_some())
            .count();
        let written = admitted.resources.len() + admitted.samplers.len() + static_samplers;
        ensure!(
            written == self.plan.bindings.len(),
            "{what}: {written} descriptors served of {}",
            self.plan.bindings.len()
        );

        // Descriptor pool: retained with the program and every lease before any command uses it.
        let mut leases: Vec<Lease> = admitted
            .resources
            .iter()
            .map(|a| match &input.resources[a.input].1.binding {
                NativeBinding::Image { lease, .. } | NativeBinding::Buffer { lease, .. } => {
                    lease.clone()
                }
            })
            .collect();
        leases.extend(
            admitted
                .samplers
                .iter()
                .map(|&i| input.samplers[i].1.lease.clone()),
        );
        let set = if self.layouts.set_layout == vk::DescriptorSetLayout::null() {
            (rec.retain)(Arc::new(Retained {
                pool: vk::DescriptorPool::null(),
                _leases: leases,
                _program: Arc::clone(self),
                device: self.device.clone(),
            }))?;
            None
        } else {
            let mut sizes: BTreeMap<i32, u32> = BTreeMap::new();
            for b in &self.plan.bindings {
                *sizes.entry(b.ty.as_raw()).or_default() += 1;
            }
            let sizes: Vec<vk::DescriptorPoolSize> = sizes
                .into_iter()
                .map(|(ty, n)| {
                    vk::DescriptorPoolSize::default()
                        .ty(vk::DescriptorType::from_raw(ty))
                        .descriptor_count(n)
                })
                .collect();
            // SAFETY: the program's device; destroyed by `Retained` after the recording retires.
            let pool = unsafe {
                self.device.create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )?
            };
            (rec.retain)(Arc::new(Retained {
                pool,
                _leases: leases,
                _program: Arc::clone(self),
                device: self.device.clone(),
            }))?;
            let layouts = [self.layouts.set_layout];
            // SAFETY: fresh pool sized for exactly this layout.
            Some(
                unsafe {
                    self.device.allocate_descriptor_sets(
                        &vk::DescriptorSetAllocateInfo::default()
                            .descriptor_pool(pool)
                            .set_layouts(&layouts),
                    )?
                }[0],
            )
        };
        let sets: Vec<vk::DescriptorSet> = set.into_iter().collect();
        let direct = DirectCompute {
            pipeline: self.pipeline,
            layout: self.layouts.pipeline_layout,
            sets: &sets,
            push: &push,
            limits: self.contract.limits.max_compute_work_group_count,
        };
        direct
            .validate(rec.command, input.groups)
            .with_context(|| what.clone())?;

        // Immutable descriptors of this recording (written once, before the bind). Image layouts
        // are the owner-attested layouts admission checked (and the tracker preflight confirmed).
        if let Some(set) = set {
            let mut image_infos = Vec::new();
            let mut buffer_infos = Vec::new();
            enum Info {
                Image(usize),
                Buffer(usize),
            }
            let mut planned = Vec::new();
            for a in &admitted.resources {
                let required = &self.contract.required[a.required];
                match &input.resources[a.input].1.binding {
                    NativeBinding::Image { view, .. } => {
                        image_infos.push([vk::DescriptorImageInfo::default()
                            .image_view(*view)
                            .image_layout(a.state.layout)]);
                        planned.push((
                            required.planned.binding,
                            required.planned.ty,
                            Info::Image(image_infos.len() - 1),
                        ));
                    }
                    NativeBinding::Buffer {
                        buffer,
                        offset,
                        range,
                        ..
                    } => {
                        buffer_infos.push([vk::DescriptorBufferInfo::default()
                            .buffer(*buffer)
                            .offset(*offset)
                            .range(*range)]);
                        planned.push((
                            required.planned.binding,
                            required.planned.ty,
                            Info::Buffer(buffer_infos.len() - 1),
                        ));
                    }
                }
            }
            for (entry, &i) in self.contract.samplers.iter().zip(&admitted.samplers) {
                image_infos.push([
                    vk::DescriptorImageInfo::default().sampler(input.samplers[i].1.sampler)
                ]);
                planned.push((
                    entry.binding,
                    vk::DescriptorType::SAMPLER,
                    Info::Image(image_infos.len() - 1),
                ));
            }
            let writes: Vec<vk::WriteDescriptorSet<'_>> = planned
                .iter()
                .map(|(binding, ty, info)| {
                    let w = vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(*binding)
                        .descriptor_type(*ty);
                    match info {
                        Info::Image(i) => w.image_info(&image_infos[*i]),
                        Info::Buffer(i) => w.buffer_info(&buffer_infos[*i]),
                    }
                })
                .collect();
            // SAFETY: the set is not bound yet; every handle is retained above.
            unsafe { self.device.update_descriptor_sets(&writes, &[]) };
        }

        // Buffer barriers from the owners' aggregates (images: the owners already recorded theirs).
        let memory: Vec<vk::MemoryBarrier2<'static>> = admitted
            .resources
            .iter()
            .filter_map(|a| a.buffer.and_then(|p| p.barrier))
            .map(BarrierMasks::barrier)
            .collect();
        if !memory.is_empty() {
            // SAFETY: recording outside rendering (checked above).
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(&memory),
                )
            };
        }

        // SAFETY: validated; outside rendering; pipeline, layout, set, bindings retained.
        unsafe { direct.encode(rec.device, rec.command, input.groups) };
        Ok(DispatchReceipt {
            key,
            device_epoch: input.device_epoch,
            batch: input.batch,
            groups: input.groups,
            identity: self.identity,
            accesses: admitted
                .resources
                .iter()
                .map(|a| (input.resources[a.input].0, a.state))
                .collect(),
            proposed_buffers: admitted
                .resources
                .iter()
                .filter_map(|a| {
                    a.buffer
                        .and_then(|p| p.proposed)
                        .map(|h| (input.resources[a.input].0, h))
                })
                .collect(),
        })
    }
}

/// Descriptor pool, every binding / sampler lease and the program, retained until the recording
/// retires. Destruction order: the pool (in `Drop`), then the leases, then the program (whose
/// device owner lease keeps the device alive), then the device handle clone. Field order is
/// the drop order; do not reorder.
struct Retained {
    pool: vk::DescriptorPool,
    _leases: Vec<Lease>,
    _program: Arc<ComputeProgram>,
    device: ash::Device,
}

impl Drop for Retained {
    fn drop(&mut self) {
        if self.pool != vk::DescriptorPool::null() {
            // SAFETY: dropped after the recording's fence (or abort); the program and its device
            // owner are still held (fields drop after this body).
            unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
        }
    }
}

/// Proof that one dispatch was encoded into the recording `key`. Not GPU completion: history or
/// first-use state may only be published from the recording's completion, keyed by `key`.
#[derive(Debug)]
pub(crate) struct DispatchReceipt {
    key: FrameGeneration,
    device_epoch: u64,
    batch: u64,
    groups: [u32; 3],
    identity: ProgramIdentity,
    accesses: Vec<(SlotKey, AccessState)>,
    proposed_buffers: Vec<(SlotKey, BufferHistory)>,
}

impl DispatchReceipt {
    pub(crate) fn key(&self) -> FrameGeneration {
        self.key
    }
    pub(crate) fn device_epoch(&self) -> u64 {
        self.device_epoch
    }
    pub(crate) fn batch(&self) -> u64 {
        self.batch
    }
    pub(crate) fn groups(&self) -> [u32; 3] {
        self.groups
    }
    pub(crate) fn identity(&self) -> ProgramIdentity {
        self.identity
    }
    /// The accesses this one dispatch performs, per slot. Per-dispatch only: NOT an aggregate
    /// state and not sufficient as any owner's next tracker / history state.
    pub(crate) fn dispatch_accesses(&self) -> &[(SlotKey, AccessState)] {
        &self.accesses
    }
    /// Proposed next aggregate for each [`BufferOrdering::Aggregate`] binding's owner range.
    /// Valid only if the owner commits it once `key` is submitted; on abort the owner keeps its
    /// previous aggregate. Two bindings over one buffer yield two proposals the owner merges.
    pub(crate) fn proposed_buffer_histories(&self) -> &[(SlotKey, BufferHistory)] {
        &self.proposed_buffers
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_readiness::{PassReadiness, TechniqueReadiness};
    use crate::startup_reader_draws::Table;

    /// Test-only recording identity: the full owner / slot / generation triple of a
    /// `FrameGeneration`, which only a live `FrameCommands` can mint.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct TestFrame {
        owner: u64,
        slot: usize,
        generation: u64,
    }

    const FRAME: TestFrame = TestFrame {
        owner: 1,
        slot: 0,
        generation: 41,
    };

    fn lease() -> Lease {
        Arc::new(())
    }

    fn compute(ordinal: u32) -> PassStages {
        PassStages::Compute(StageId {
            family: COMPUTE_FAMILY,
            ordinal,
        })
    }

    fn pass(ordinal: usize, stages: PassStages) -> PassReadiness {
        PassReadiness {
            ordinal,
            stages,
            record: 0..0,
            side_indices: [None; 4],
        }
    }

    /// Two techniques: "TAA2" with passes 0..10 (recipe 6 compute 11, recipe 3 graphics,
    /// recipe 4 unlowered), "other" with one compute pass.
    fn effect() -> (EffectReadinessEntry, Vec<u8>) {
        let bytes = b"TAA2other".to_vec();
        let mut passes: Vec<PassReadiness> =
            (0..10).map(|i| pass(i, compute(100 + i as u32))).collect();
        passes[3].stages = PassStages::Graphics {
            vertex: StageId {
                family: 0,
                ordinal: 1,
            },
            fragment: None,
            interpolants: vec![],
        };
        passes[4].stages = PassStages::Unlowered("middle family");
        passes[6].stages = compute(11);
        passes.push(pass(10, compute(12)));
        let entry = EffectReadinessEntry {
            ordinal: 0,
            name: 0..0,
            local_stages: Default::default(),
            side_records: vec![],
            techniques: vec![
                TechniqueReadiness {
                    ordinal: 0,
                    word: 0,
                    name: 0..4,
                    passes: 0..10,
                },
                TechniqueReadiness {
                    ordinal: 1,
                    word: 0,
                    name: 4..9,
                    passes: 10..11,
                },
            ],
            passes,
        };
        (entry, bytes)
    }

    fn selection(technique_ordinal: usize, relative_pass: usize) -> ComputeSelection {
        ComputeSelection {
            effect: "postfx",
            technique_ordinal,
            technique_hash: None,
            relative_pass,
        }
    }

    fn err<T: std::fmt::Debug>(r: Result<T>) -> String {
        format!("{:#}", r.unwrap_err())
    }

    #[test]
    fn selects_the_exact_relative_recipe() {
        let (entry, bytes) = effect();
        let hash = crate::startup_effect_db::name_hash(b"TAA2");
        let got = select_compute_pass(
            &entry,
            &bytes,
            &ComputeSelection {
                technique_hash: Some(hash),
                ..selection(0, 6)
            },
        )
        .unwrap();
        assert_eq!(
            got,
            SelectedPass {
                technique_hash: hash,
                absolute_pass: 6,
                stage: StageId {
                    family: COMPUTE_FAMILY,
                    ordinal: 11
                }
            }
        );
        let other = select_compute_pass(&entry, &bytes, &selection(1, 0)).unwrap();
        assert_eq!((other.absolute_pass, other.stage.ordinal), (10, 12));
        // Relative recipe is bounded by the technique, never spills into the next technique.
        assert!(select_compute_pass(&entry, &bytes, &selection(0, 10)).is_err());
        assert!(select_compute_pass(&entry, &bytes, &selection(1, 1)).is_err());
        assert!(select_compute_pass(&entry, &bytes, &selection(2, 0)).is_err());
        // Wrong selector hash, graphics and unlowered recipes refuse.
        assert!(
            select_compute_pass(
                &entry,
                &bytes,
                &ComputeSelection {
                    technique_hash: Some(hash ^ 1),
                    ..selection(0, 6)
                }
            )
            .is_err()
        );
        assert!(err(select_compute_pass(&entry, &bytes, &selection(0, 3))).contains("graphics"));
        assert!(err(select_compute_pass(&entry, &bytes, &selection(0, 4))).contains("unlowered"));
    }

    #[test]
    fn group_counts_refuse_zero_and_overflow() {
        let max = [65535, 65535, 65535];
        assert_eq!(
            ceil_groups([1920, 1080, 1], [8, 8, 1]).unwrap(),
            [240, 135, 1]
        );
        assert_eq!(
            ceil_groups([1921, 1081, 1], [8, 8, 1]).unwrap(),
            [241, 136, 1]
        );
        assert!(ceil_groups([0, 1080, 1], [8, 8, 1]).is_err());
        assert!(ceil_groups([16, 16, 1], [8, 0, 1]).is_err());
        assert!(check_groups([1, 1, 1], max).is_ok());
        assert!(check_groups([0, 1, 1], max).is_err());
        assert!(check_groups([65536, 1, 1], max).is_err());
        assert!(check_groups(ceil_groups([u32::MAX, 1, 1], [8, 1, 1]).unwrap(), max).is_err());
        let limits = vk::PhysicalDeviceLimits {
            max_compute_work_group_size: [1024, 1024, 64],
            max_compute_work_group_invocations: 1024,
            max_compute_shared_memory_size: 32768,
            ..Default::default()
        };
        assert!(check_workgroup([8, 8, 1], 1024, &limits).is_ok());
        assert!(check_workgroup([64, 32, 1], 0, &limits).is_err());
        assert!(check_workgroup([8, 8, 1], 8193, &limits).is_err());
    }

    fn key(stage: u8, table: Table, slot: u16, dword: u16) -> SlotKey {
        SlotKey {
            stage,
            table,
            slot,
            dword,
        }
    }

    fn planned(
        binding: u32,
        ty: vk::DescriptorType,
        kind: DescKind,
        key: SlotKey,
    ) -> PlannedBinding {
        PlannedBinding {
            binding,
            ty,
            stages: vk::ShaderStageFlags::COMPUTE,
            slot: Some(key),
            immutable: None,
            source: Source::Block {
                dword: 0,
                field: key.dword,
                class: binder::Class::Buffer16,
            },
            detail: BindingDetail::Single,
            kind,
        }
    }

    const SAMPLED: DescKind = DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: false,
        ms: false,
        comp: Comp::Float,
    };
    const STORAGE: DescKind = DescKind::StorageImage {
        dim: ImageDim::D2,
        arrayed: false,
        comp: Comp::Float,
    };
    const HDR: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
    const IMAGE_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
        vk::ImageUsageFlags::SAMPLED.as_raw() | vk::ImageUsageFlags::STORAGE.as_raw(),
    );

    fn required(
        k: SlotKey,
        binding: u32,
        ty: vk::DescriptorType,
        kind: DescKind,
        writable: bool,
        storage_reads: bool,
    ) -> RequiredBinding {
        let formatless_storage = ty == vk::DescriptorType::STORAGE_IMAGE;
        RequiredBinding {
            key: k,
            planned: planned(binding, ty, kind, k),
            writable,
            formatless_storage,
            storage_reads,
        }
    }

    /// Binding 0 sampled read, binding 1 write-only storage target, binding 2 uniform buffer.
    fn contract() -> Contract {
        let k = |table, dword| key(0, table, 7, dword);
        Contract {
            required: vec![
                required(
                    k(Table::D, 0),
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    SAMPLED,
                    false,
                    false,
                ),
                required(
                    k(Table::D, 4),
                    1,
                    vk::DescriptorType::STORAGE_IMAGE,
                    STORAGE,
                    true,
                    false,
                ),
                required(
                    k(Table::C, 8),
                    2,
                    vk::DescriptorType::UNIFORM_BUFFER,
                    DescKind::UniformBuffer,
                    false,
                    false,
                ),
            ],
            samplers: vec![],
            pairs: BTreeSet::new(),
            static_samplers: BTreeMap::new(),
            value_dwords: BTreeSet::from([6]),
            limits: vk::PhysicalDeviceLimits {
                max_compute_work_group_count: [65535; 3],
                min_uniform_buffer_offset_alignment: 256,
                min_storage_buffer_offset_alignment: 64,
                max_uniform_buffer_range: 65536,
                max_storage_buffer_range: 1 << 27,
                ..Default::default()
            },
            storage_read_without_format: true,
            storage_write_without_format: true,
            sampler_anisotropy: false,
            device_epoch: 3,
        }
    }

    fn view_range(mip: u32, mips: u32) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: mip,
            level_count: mips,
            base_array_layer: 0,
            layer_count: 1,
        }
    }

    fn image(raw: u64, format: vk::Format, mip: u32, mips: u32) -> NativeBinding {
        NativeBinding::Image {
            owner: "test",
            role: chokes::ImageRole::Sampled,
            image: vk::Handle::from_raw(raw),
            view: vk::Handle::from_raw(raw + 0x1000 + u64::from(mip) * 16 + u64::from(mips)),
            format,
            extent: vk::Extent3D {
                width: 1920,
                height: 1080,
                depth: 1,
            },
            usage: IMAGE_USAGE,
            range: view_range(mip, mips),
            clear: None,
            lease: lease(),
        }
    }

    fn image_facts(binding: &NativeBinding, total_mips: u32) -> ImageFacts {
        let NativeBinding::Image {
            image,
            view,
            format,
            extent,
            usage,
            range,
            ..
        } = binding
        else {
            panic!("image")
        };
        ImageFacts {
            image: *image,
            view: *view,
            image_type: vk::ImageType::TYPE_2D,
            view_type: vk::ImageViewType::TYPE_2D,
            view_format: *format,
            extent: *extent,
            mips: total_mips,
            layers: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            tiling: vk::ImageTiling::OPTIMAL,
            usage: *usage,
            view_usage: *usage,
            components: vk::ComponentMapping::default(),
            view_range: *range,
            allocation_generation: 100 + vk::Handle::as_raw(*image),
        }
    }

    fn readiness(
        facts: &ImageFacts,
        access: ComputeAccess,
        range: vk::ImageSubresourceRange,
        contents: Contents,
    ) -> ImageReadiness<TestFrame> {
        let state = access.image_state().unwrap();
        ImageReadiness {
            frame: FRAME,
            image: facts.image,
            allocation_generation: facts.allocation_generation,
            range,
            layout: state.layout,
            stage: state.stage,
            access: state.access,
            contents,
        }
    }

    /// An image snapshot whose owner attests the binding's own view and a dependency for it.
    fn image_snap(
        binding: NativeBinding,
        access: ComputeAccess,
        total_mips: u32,
        contents: Contents,
    ) -> ResourceSnapshot<TestFrame> {
        let facts = image_facts(&binding, total_mips);
        let ready = readiness(&facts, access, facts.view_range, contents);
        // SAFETY: test-only identities; no Vulkan object is touched.
        let owner = unsafe {
            ResourceOwner::Image {
                facts: facts.attest(),
                readiness: Some(ready.attest()),
            }
        };
        ResourceSnapshot {
            binding,
            batch: 9,
            access,
            owner,
        }
    }

    fn buffer_binding(offset: u64, range: u64) -> NativeBinding {
        NativeBinding::Buffer {
            owner: "test",
            buffer: vk::Handle::from_raw(0x30),
            offset,
            range,
            shader_offset: 0,
            format: None,
            lease: lease(),
        }
    }

    fn buffer_facts() -> BufferFacts {
        BufferFacts {
            buffer: vk::Handle::from_raw(0x30),
            size: 4096,
            usage: vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
            allocation_generation: 7,
        }
    }

    fn history(writers: Option<PriorAccess>, readers: PriorAccess) -> BufferHistory {
        BufferHistory {
            buffer: vk::Handle::from_raw(0x30),
            allocation_generation: 7,
            offset: 0,
            size: 4096,
            writers,
            readers,
        }
    }

    fn buffer_snap(
        binding: NativeBinding,
        access: ComputeAccess,
        facts: BufferFacts,
        ordering: Option<BufferOrdering<TestFrame>>,
    ) -> ResourceSnapshot<TestFrame> {
        // SAFETY: test-only identities.
        let owner = ResourceOwner::Buffer {
            facts: unsafe { facts.attest() },
            ordering,
        };
        ResourceSnapshot {
            binding,
            batch: 9,
            access,
            owner,
        }
    }

    fn aggregate(h: BufferHistory) -> Option<BufferOrdering<TestFrame>> {
        // SAFETY: test-only identities.
        Some(BufferOrdering::Aggregate(unsafe { h.attest() }))
    }

    fn input() -> DispatchInput<TestFrame> {
        let k = |table, dword| key(0, table, 7, dword);
        DispatchInput {
            frame: FRAME,
            device_epoch: 3,
            batch: 9,
            resources: vec![
                (
                    k(Table::D, 0),
                    image_snap(
                        image(0x10, HDR, 0, 1),
                        ComputeAccess::SampledRead,
                        1,
                        Contents::Initialized,
                    ),
                ),
                (
                    k(Table::D, 4),
                    image_snap(
                        image(0x20, HDR, 0, 1),
                        ComputeAccess::StorageWrite,
                        1,
                        Contents::Undefined,
                    ),
                ),
                (
                    k(Table::C, 8),
                    buffer_snap(
                        buffer_binding(512, 208),
                        ComputeAccess::UniformRead,
                        buffer_facts(),
                        aggregate(history(None, PriorAccess::NONE)),
                    ),
                ),
            ],
            samplers: vec![],
            values: BTreeMap::from([(6, 0x3F80_0000)]),
            groups: [240, 135, 1],
        }
    }

    fn all_features(_: vk::Format) -> vk::FormatFeatureFlags2 {
        vk::FormatFeatureFlags2::SAMPLED_IMAGE
            | vk::FormatFeatureFlags2::SAMPLED_IMAGE_FILTER_LINEAR
            | vk::FormatFeatureFlags2::STORAGE_IMAGE
            | vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT
            | vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT
    }

    fn admit(c: &Contract, i: &DispatchInput<TestFrame>) -> Result<Admitted> {
        c.admit(i, FRAME, &all_features)
    }

    #[test]
    fn admits_a_complete_coherent_dispatch() {
        let a = admit(&contract(), &input()).unwrap();
        assert_eq!(a.resources.len(), 3);
        assert_eq!(
            a.resources[0].state.layout,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        );
        assert_eq!(a.resources[1].state.layout, vk::ImageLayout::GENERAL);
        assert_eq!(a.resources[2].state.access, vk::AccessFlags2::UNIFORM_READ);
        let plan = a.resources[2].buffer.unwrap();
        assert_eq!(plan.barrier, None);
        assert_eq!(
            plan.proposed.unwrap().readers.access,
            vk::AccessFlags2::UNIFORM_READ
        );
    }

    #[test]
    fn refuses_missing_unplanned_duplicate_and_wrong_stage_keys() {
        let c = contract();
        let mut i = input();
        i.resources.pop();
        assert!(err(admit(&c, &i)).contains("without a native snapshot"));
        let mut i = input();
        i.resources[2].0.stage = 1;
        assert!(err(admit(&c, &i)).contains("wrong table stage"));
        let mut i = input();
        let dup = i.resources[0].clone();
        i.resources.push(dup);
        assert!(err(admit(&c, &i)).contains("twice"));
        let mut i = input();
        i.resources[0].0.slot = 99;
        assert!(err(admit(&c, &i)).contains("not a slot"));
    }

    #[test]
    fn refuses_mismatched_batch_epoch_frame_and_values() {
        let c = contract();
        let mut i = input();
        i.resources[1].1.batch = 8;
        assert!(err(admit(&c, &i)).contains("batch"));
        let mut i = input();
        i.device_epoch = 4;
        assert!(err(admit(&c, &i)).contains("device epoch"));
        let mut i = input();
        i.values.insert(7, 0);
        assert!(err(admit(&c, &i)).contains("scalar user dwords"));
        let mut i = input();
        i.values.clear();
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        i.groups = [0, 135, 1];
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        i.groups = [65536, 1, 1];
        assert!(admit(&c, &i).is_err());
    }

    #[test]
    fn refuses_same_generation_number_of_another_frame_owner_or_slot() {
        let c = contract();
        for other in [
            TestFrame { owner: 2, ..FRAME },
            TestFrame { slot: 1, ..FRAME },
            TestFrame {
                generation: 42,
                ..FRAME
            },
        ] {
            assert!(
                err(c.admit(&input(), other, &all_features)).contains("handed to recording"),
                "{other:?}"
            );
            // An owner proof minted for another recording with the same generation number.
            let mut i = input();
            i.frame = other;
            assert!(
                err(c.admit(&i, other, &all_features))
                    .contains("dependency proof is for recording"),
                "{other:?}"
            );
        }
    }

    #[test]
    fn allocation_generations_are_independent_of_the_snapshot_batch() {
        // Every allocation carries its own publication generation (0x110, 0x120, 7), none equal
        // to the batch (9): admitted. A proof for another allocation generation refuses.
        assert!(admit(&contract(), &input()).is_ok());
        let mut i = input();
        let facts = image_facts(&i.resources[0].1.binding, 1);
        let mut ready = readiness(
            &facts,
            ComputeAccess::SampledRead,
            facts.view_range,
            Contents::Initialized,
        );
        ready.allocation_generation += 1;
        // SAFETY: test-only identities.
        i.resources[0].1.owner = unsafe {
            ResourceOwner::Image {
                facts: facts.attest(),
                readiness: Some(ready.attest()),
            }
        };
        assert!(err(admit(&contract(), &i)).contains("allocation generation"));
    }

    #[test]
    fn refuses_missing_owner_proofs() {
        let c = contract();
        let mut i = input();
        if let ResourceOwner::Image { readiness, .. } = &mut i.resources[0].1.owner {
            *readiness = None;
        }
        assert!(err(admit(&c, &i)).contains("no recorded dependency proof"));
        let mut i = input();
        if let ResourceOwner::Buffer { ordering, .. } = &mut i.resources[2].1.owner {
            *ordering = None;
        }
        assert!(err(admit(&c, &i)).contains("no ordering proof"));
        // Owner facts for another image than the binding.
        let mut i = input();
        let other = image_snap(
            image(0x40, HDR, 0, 1),
            ComputeAccess::SampledRead,
            1,
            Contents::Initialized,
        );
        i.resources[0].1.owner = other.owner;
        assert!(err(admit(&c, &i)).contains("owner facts describe"));
    }

    #[test]
    fn refuses_partial_mask_storage_write_without_read_write() {
        // The module reads the written storage image (masked image_store): StorageWrite refuses.
        let mut c = contract();
        c.required[1].storage_reads = true;
        assert!(err(admit(&c, &input())).contains("needs StorageReadWrite"));
        // StorageReadWrite over initialized contents with formatless read support: admitted,
        // with a read access mask.
        let mut i = input();
        i.resources[1].1 = image_snap(
            image(0x20, HDR, 0, 1),
            ComputeAccess::StorageReadWrite,
            1,
            Contents::Initialized,
        );
        let a = admit(&c, &i).unwrap();
        assert!(a.resources[1].state.access.contains(
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE
        ));
        // ... but not over undefined contents,
        let mut u = input();
        u.resources[1].1 = image_snap(
            image(0x20, HDR, 0, 1),
            ComputeAccess::StorageReadWrite,
            1,
            Contents::Undefined,
        );
        assert!(err(admit(&c, &u)).contains("not initialized"));
        // ... nor without the formatless read feature or format bit.
        let mut no_read = c.clone();
        no_read.storage_read_without_format = false;
        assert!(err(admit(&no_read, &i)).contains("formatless storage read"));
        let no_bit =
            |f: vk::Format| all_features(f) & !vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT;
        assert!(err(c.admit(&i, FRAME, &no_bit)).contains("formatless storage read"));
        // A proof whose access mask lacks the read refuses.
        let facts = image_facts(&i.resources[1].1.binding, 1);
        let mut ready = readiness(
            &facts,
            ComputeAccess::StorageWrite,
            facts.view_range,
            Contents::Initialized,
        );
        ready.layout = vk::ImageLayout::GENERAL;
        // SAFETY: test-only identities.
        i.resources[1].1.owner = unsafe {
            ResourceOwner::Image {
                facts: facts.attest(),
                readiness: Some(ready.attest()),
            }
        };
        assert!(err(admit(&c, &i)).contains("orders before"));
    }

    #[test]
    fn storage_read_scan_finds_masked_store_reads() {
        // %9 storage image var (binding 1); %10 = OpLoad %5 %9; OpImageWrite %10 %3 %4.
        let head = vec![
            0x0723_0203,
            0x0001_0500,
            0,
            20,
            0,
            0x0004_0047,
            9,
            33,
            1,
            0x0009_0019,
            5,
            2,
            1,
            0,
            0,
            0,
            2,
            0,
            0x0004_0020,
            6,
            0,
            5,
            0x0004_003B,
            6,
            9,
            0,
            0x0004_003D,
            5,
            10,
            9,
        ];
        let mut write_only = head.clone();
        write_only.extend([0x0004_0063, 10, 3, 4]); // OpImageWrite
        write_only.extend([0x0004_0068, 11, 12, 10]); // OpImageQuerySize
        assert_eq!(
            storage_image_reads(&write_only).unwrap(),
            BTreeMap::from([(1, false)])
        );
        let mut masked = write_only.clone();
        masked.extend([0x0005_0062, 13, 14, 10, 3]); // OpImageRead (partial dmask)
        assert_eq!(
            storage_image_reads(&masked).unwrap(),
            BTreeMap::from([(1, true)])
        );
        let mut atomic = head.clone();
        atomic.extend([0x0006_003C, 15, 16, 9, 3, 17]); // OpImageTexelPointer on the variable
        assert_eq!(
            storage_image_reads(&atomic).unwrap(),
            BTreeMap::from([(1, true)])
        );
        let mut copied = write_only;
        copied.extend([0x0004_0053, 5, 18, 10]); // OpCopyObject: unproved, counts as a read
        assert_eq!(
            storage_image_reads(&copied).unwrap(),
            BTreeMap::from([(1, true)])
        );
    }

    #[test]
    fn refuses_uninitialized_later_mip() {
        let c = contract();
        // A sampled view over mips 0..2 whose owner proves only mip 0 initialized.
        let binding = image(0x10, HDR, 0, 2);
        let facts = image_facts(&binding, 2);
        let ready = readiness(
            &facts,
            ComputeAccess::SampledRead,
            view_range(0, 1),
            Contents::Initialized,
        );
        let mut i = input();
        // SAFETY: test-only identities.
        i.resources[0].1 = ResourceSnapshot {
            binding,
            batch: 9,
            access: ComputeAccess::SampledRead,
            owner: unsafe {
                ResourceOwner::Image {
                    facts: facts.attest(),
                    readiness: Some(ready.attest()),
                }
            },
        };
        assert!(err(admit(&c, &i)).contains("dependency proof covers"));
        // The tracker preflight independently refuses a later mip with no tracked state, and a
        // single whole-image cell never stands in for a 2-mip image.
        use vk::ImageLayout as L;
        let runs = [
            (0, 1, 0, 1, Some(L::SHADER_READ_ONLY_OPTIMAL)),
            (1, 1, 0, 1, None),
        ];
        assert!(
            err(preflight_runs(
                &runs,
                (2, 1),
                (0, 2, 0, 1),
                L::SHADER_READ_ONLY_OPTIMAL
            ))
            .contains("Partial")
        );
        assert!(preflight_runs(&runs, (2, 1), (0, 1, 0, 1), L::SHADER_READ_ONLY_OPTIMAL).is_ok());
        let one_cell = [(0, 1, 0, 1, Some(L::SHADER_READ_ONLY_OPTIMAL))];
        assert!(
            err(preflight_runs(
                &one_cell,
                (2, 1),
                (1, 1, 0, 1),
                L::SHADER_READ_ONLY_OPTIMAL
            ))
            .contains("tracker covers")
        );
        assert!(
            err(preflight_runs(&runs, (2, 1), (0, 1, 0, 1), L::GENERAL))
                .contains("attested layout")
        );
    }

    #[test]
    fn failed_preflight_does_not_create_tracker_entries() {
        // A title-image identity no other test uses; the images are not tracked.
        let base = 0x5EED_C0DE;
        let i = input();
        let a = admit(&contract(), &i).unwrap();
        let images: Vec<vk::Image> = [0x10u64, 0x20]
            .iter()
            .map(|&r| vk::Handle::from_raw(r))
            .collect();
        let before: Vec<_> = images
            .iter()
            .map(|&im| chokes::tracked_runs(base, im).unwrap())
            .collect();
        assert!(err(preflight_images(base, &i, &a)).contains("not in the shared tracker"));
        let after: Vec<_> = images
            .iter()
            .map(|&im| chokes::tracked_runs(base, im).unwrap())
            .collect();
        assert_eq!(before, after);
        assert!(
            images
                .iter()
                .all(|&im| !chokes::image_tracked(base, im).unwrap())
        );
    }

    #[test]
    fn refuses_duplicate_conflicting_accesses() {
        let mut c = contract();
        // A second sampled read of the storage target's subresource: read/write alias.
        let extra = key(0, Table::D, 7, 12);
        c.required.push(required(
            extra,
            3,
            vk::DescriptorType::SAMPLED_IMAGE,
            SAMPLED,
            false,
            false,
        ));
        let mut i = input();
        i.resources.push((
            extra,
            image_snap(
                image(0x20, HDR, 0, 1),
                ComputeAccess::SampledRead,
                1,
                Contents::Initialized,
            ),
        ));
        assert!(err(admit(&c, &i)).contains("overlapping subresources"));
        // Same image, disjoint mip: admitted.
        let mut i = input();
        i.resources[1].1 = image_snap(
            image(0x20, HDR, 0, 1),
            ComputeAccess::StorageWrite,
            2,
            Contents::Undefined,
        );
        i.resources.push((
            extra,
            image_snap(
                image(0x20, HDR, 1, 1),
                ComputeAccess::SampledRead,
                2,
                Contents::Initialized,
            ),
        ));
        assert!(admit(&c, &i).is_ok());
        // Two sampled reads of one subresource: admitted.
        let mut i = input();
        i.resources.push((
            extra,
            image_snap(
                image(0x10, HDR, 0, 1),
                ComputeAccess::SampledRead,
                1,
                Contents::Initialized,
            ),
        ));
        assert!(admit(&c, &i).is_ok());
    }

    #[test]
    fn refuses_access_contracts_that_disagree_with_reflection() {
        let c = contract();
        let mut i = input();
        i.resources[1].1.access = ComputeAccess::StorageRead; // writable storage declared read-only
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        i.resources[0].1.access = ComputeAccess::StorageRead;
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        if let NativeBinding::Buffer { offset, .. } = &mut i.resources[2].1.binding {
            *offset = 64; // not a multiple of minUniformBufferOffsetAlignment
        }
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        if let NativeBinding::Image { range, .. } = &mut i.resources[0].1.binding {
            range.layer_count = vk::REMAINING_ARRAY_LAYERS;
        }
        assert!(err(admit(&c, &i)).contains("view range"));
        // A written storage buffer must be declared read-write.
        let mut sb = contract();
        let k = sb.required[2].key;
        sb.required[2] = required(
            k,
            2,
            vk::DescriptorType::STORAGE_BUFFER,
            DescKind::StorageBuffer,
            true,
            false,
        );
        let mut i = input();
        i.resources[2].1 = buffer_snap(
            buffer_binding(512, 208),
            ComputeAccess::StorageWrite,
            buffer_facts(),
            aggregate(history(None, PriorAccess::NONE)),
        );
        assert!(err(admit(&sb, &i)).contains("declared as"));
        i.resources[2].1.access = ComputeAccess::StorageReadWrite;
        assert!(admit(&sb, &i).is_ok());
    }

    #[test]
    fn refuses_invalid_buffer_bounds_and_usage() {
        let c = contract();
        let mut i = input();
        i.resources[2].1 = buffer_snap(
            buffer_binding(3840, 512),
            ComputeAccess::UniformRead,
            buffer_facts(),
            aggregate(history(None, PriorAccess::NONE)),
        );
        assert!(err(admit(&c, &i)).contains("outside the owner's"));
        let mut i = input();
        let storage_only = BufferFacts {
            usage: vk::BufferUsageFlags::STORAGE_BUFFER,
            ..buffer_facts()
        };
        i.resources[2].1 = buffer_snap(
            buffer_binding(512, 208),
            ComputeAccess::UniformRead,
            storage_only,
            aggregate(history(None, PriorAccess::NONE)),
        );
        assert!(err(admit(&c, &i)).contains("lacks"));
        // History that does not cover the binding, and an ordered receipt of another recording.
        let mut i = input();
        let short = BufferHistory {
            size: 256,
            ..history(None, PriorAccess::NONE)
        };
        i.resources[2].1 = buffer_snap(
            buffer_binding(512, 208),
            ComputeAccess::UniformRead,
            buffer_facts(),
            aggregate(short),
        );
        assert!(err(admit(&c, &i)).contains("buffer history covers"));
        let ordered = BufferOrdered {
            frame: TestFrame { slot: 2, ..FRAME },
            buffer: vk::Handle::from_raw(0x30),
            allocation_generation: 7,
            offset: 0,
            size: 4096,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::UNIFORM_READ,
        };
        let mut i = input();
        // SAFETY: test-only identities.
        i.resources[2].1 = buffer_snap(
            buffer_binding(512, 208),
            ComputeAccess::UniformRead,
            buffer_facts(),
            Some(BufferOrdering::Ordered(unsafe { ordered.attest() })),
        );
        assert!(err(admit(&c, &i)).contains("receipt is for recording"));
        let mut i = input();
        // SAFETY: test-only identities.
        let ok = BufferOrdered {
            frame: FRAME,
            ..ordered
        };
        i.resources[2].1 = buffer_snap(
            buffer_binding(512, 208),
            ComputeAccess::UniformRead,
            buffer_facts(),
            Some(BufferOrdering::Ordered(unsafe { ok.attest() })),
        );
        assert_eq!(
            admit(&c, &i).unwrap().resources[2].buffer,
            Some(BufferPlan {
                barrier: None,
                proposed: None
            })
        );
    }

    #[test]
    fn refuses_invalid_view_type_samples_and_tiling() {
        let c = contract();
        let tweak = |edit: &dyn Fn(&mut ImageFacts)| {
            let mut i = input();
            let binding = i.resources[0].1.binding.clone();
            let mut facts = image_facts(&binding, 1);
            edit(&mut facts);
            let ready = readiness(
                &facts,
                ComputeAccess::SampledRead,
                facts.view_range,
                Contents::Initialized,
            );
            // SAFETY: test-only identities.
            i.resources[0].1.owner = unsafe {
                ResourceOwner::Image {
                    facts: facts.attest(),
                    readiness: Some(ready.attest()),
                }
            };
            err(admit(&c, &i))
        };
        assert!(tweak(&|f| f.view_type = vk::ImageViewType::TYPE_2D_ARRAY).contains("view"));
        assert!(tweak(&|f| f.samples = vk::SampleCountFlags::TYPE_4).contains("samples"));
        assert!(tweak(&|f| f.tiling = vk::ImageTiling::LINEAR).contains("tiling"));
        assert!(tweak(&|f| f.image_type = vk::ImageType::TYPE_3D).contains("not 2D"));
        assert!(tweak(&|f| f.usage = vk::ImageUsageFlags::STORAGE).contains("usage"));
        assert!(tweak(&|f| f.view_format = vk::Format::R8G8B8A8_UNORM).contains("format"));
    }

    #[test]
    fn refuses_unsupported_hdr_storage_format_and_schema() {
        let c = contract();
        // B10G11R11 storage target on a device without formatless storage write for it.
        let mut i = input();
        i.resources[1].1 = image_snap(
            image(0x20, vk::Format::B10G11R11_UFLOAT_PACK32, 0, 1),
            ComputeAccess::StorageWrite,
            1,
            Contents::Undefined,
        );
        let no_formatless = |f: vk::Format| {
            if f == vk::Format::B10G11R11_UFLOAT_PACK32 {
                vk::FormatFeatureFlags2::SAMPLED_IMAGE | vk::FormatFeatureFlags2::STORAGE_IMAGE
            } else {
                all_features(f)
            }
        };
        assert!(err(c.admit(&i, FRAME, &no_formatless)).contains("formatless storage write"));
        assert!(c.admit(&i, FRAME, &all_features).is_ok());
        // E5B9G9R9 has no storage support at all.
        let mut i = input();
        i.resources[1].1 = image_snap(
            image(0x20, vk::Format::E5B9G9R9_UFLOAT_PACK32, 0, 1),
            ComputeAccess::StorageWrite,
            1,
            Contents::Undefined,
        );
        let shared_exponent = |f: vk::Format| {
            if f == vk::Format::E5B9G9R9_UFLOAT_PACK32 {
                vk::FormatFeatureFlags2::SAMPLED_IMAGE
            } else {
                all_features(f)
            }
        };
        assert!(err(c.admit(&i, FRAME, &shared_exponent)).contains("STORAGE_IMAGE"));
        // Float shader over an integer view: schema refusal; an unlisted format refuses.
        let mut i = input();
        i.resources[0].1 = image_snap(
            image(0x10, vk::Format::R16G16B16A16_UINT, 0, 1),
            ComputeAccess::SampledRead,
            1,
            Contents::Initialized,
        );
        assert!(err(admit(&c, &i)).contains("Uint"));
        let mut i = input();
        i.resources[0].1 = image_snap(
            image(0x10, vk::Format::BC7_UNORM_BLOCK, 0, 1),
            ComputeAccess::SampledRead,
            1,
            Contents::Initialized,
        );
        assert!(err(admit(&c, &i)).contains("no admitted numeric class"));
        assert_eq!(
            format_comp(vk::Format::A2B10G10R10_UINT_PACK32),
            Some(Comp::Uint)
        );
        assert_eq!(format_comp(vk::Format::R32_SINT), Some(Comp::Sint));
        assert_eq!(format_comp(vk::Format::UNDEFINED), None);
        // Storage view over two mips, and a device without the formatless-write feature.
        let mut i = input();
        i.resources[1].1 = image_snap(
            image(0x20, HDR, 0, 2),
            ComputeAccess::StorageWrite,
            2,
            Contents::Undefined,
        );
        assert!(admit(&c, &i).is_err());
        let mut no_feature = contract();
        no_feature.storage_write_without_format = false;
        assert!(admit(&no_feature, &input()).is_err());
        // Storage image with a declared SPIR-V format.
        let mut declared = contract();
        declared.required[1].formatless_storage = false;
        assert!(err(admit(&declared, &input())).contains("declared SPIR-V format"));
    }

    fn sampler_facts(filter: vk::Filter) -> SamplerFacts {
        SamplerFacts {
            sampler: vk::Handle::from_raw(0x50),
            mag_filter: filter,
            min_filter: filter,
            mipmap_mode: vk::SamplerMipmapMode::NEAREST,
            compare_enable: false,
            unnormalized_coordinates: false,
            anisotropy_enable: false,
            reduction: vk::SamplerReductionMode::WEIGHTED_AVERAGE,
            min_lod: 0.0,
            max_lod: 16.0,
            allocation_generation: 5,
        }
    }

    fn sampler(batch: u64, facts: Option<SamplerFacts>) -> SamplerSnapshot {
        // SAFETY: test-only identities.
        SamplerSnapshot {
            sampler: vk::Handle::from_raw(0x50),
            batch,
            facts: facts.map(|f| unsafe { f.attest() }),
            lease: lease(),
        }
    }

    #[test]
    fn dynamic_samplers_are_an_exact_leased_map() {
        let mut c = contract();
        c.samplers.push(SamplerEntry {
            binding: 3,
            path: "USER[2]+0x40".into(),
        });
        c.pairs.insert((0, 3));
        assert!(err(admit(&c, &input())).contains("no leased sampler"));
        let mut i = input();
        i.samplers
            .push((3, sampler(9, Some(sampler_facts(vk::Filter::LINEAR)))));
        assert_eq!(admit(&c, &i).unwrap().samplers, vec![0]);
        i.samplers
            .push((4, sampler(9, Some(sampler_facts(vk::Filter::LINEAR)))));
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        i.samplers
            .push((3, sampler(8, Some(sampler_facts(vk::Filter::LINEAR)))));
        assert!(admit(&c, &i).is_err());
        let mut i = input();
        i.samplers.push((3, sampler(9, None)));
        assert!(err(admit(&c, &i)).contains("no owner creation facts"));
    }

    #[test]
    fn sampler_pairs_validate_filtering_against_the_view() {
        let mut c = contract();
        c.samplers.push(SamplerEntry {
            binding: 3,
            path: "USER[2]+0x40".into(),
        });
        c.pairs.insert((0, 3));
        let with = |facts: SamplerFacts| {
            let mut i = input();
            i.samplers.push((3, sampler(9, Some(facts))));
            i
        };
        let no_linear =
            |f: vk::Format| all_features(f) & !vk::FormatFeatureFlags2::SAMPLED_IMAGE_FILTER_LINEAR;
        assert!(
            err(c.admit(&with(sampler_facts(vk::Filter::LINEAR)), FRAME, &no_linear))
                .contains("SAMPLED_IMAGE_FILTER_LINEAR")
        );
        let mip_linear = SamplerFacts {
            mipmap_mode: vk::SamplerMipmapMode::LINEAR,
            ..sampler_facts(vk::Filter::NEAREST)
        };
        assert!(
            err(c.admit(&with(mip_linear), FRAME, &no_linear))
                .contains("SAMPLED_IMAGE_FILTER_LINEAR")
        );
        assert!(
            c.admit(&with(sampler_facts(vk::Filter::NEAREST)), FRAME, &no_linear)
                .is_ok()
        );
        assert!(
            err(admit(
                &c,
                &with(SamplerFacts {
                    compare_enable: true,
                    ..sampler_facts(vk::Filter::NEAREST)
                })
            ))
            .contains("depth-compare")
        );
        assert!(
            err(admit(
                &c,
                &with(SamplerFacts {
                    unnormalized_coordinates: true,
                    ..sampler_facts(vk::Filter::NEAREST)
                })
            ))
            .contains("unnormalized")
        );
        assert!(
            err(admit(
                &c,
                &with(SamplerFacts {
                    anisotropy_enable: true,
                    ..sampler_facts(vk::Filter::NEAREST)
                })
            ))
            .contains("samplerAnisotropy")
        );
        assert!(
            err(admit(
                &c,
                &with(SamplerFacts {
                    min_lod: 4.0,
                    max_lod: 1.0,
                    ..sampler_facts(vk::Filter::NEAREST)
                })
            ))
            .contains("LOD")
        );
        let wrong = SamplerFacts {
            sampler: vk::Handle::from_raw(0x51),
            ..sampler_facts(vk::Filter::NEAREST)
        };
        assert!(err(admit(&c, &with(wrong))).contains("facts describe"));
        // Linear filtering of an integer view refuses even if a feature bit were reported.
        let mut ci = c.clone();
        ci.required[0].planned.kind = DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp: Comp::Uint,
        };
        let mut i = with(sampler_facts(vk::Filter::LINEAR));
        i.resources[0].1 = image_snap(
            image(0x10, vk::Format::R16G16B16A16_UINT, 0, 1),
            ComputeAccess::SampledRead,
            1,
            Contents::Initialized,
        );
        assert!(err(admit(&ci, &i)).contains("integer view"));
        // A pair naming a sampler nobody supplies refuses.
        let mut orphan = c.clone();
        orphan.pairs.insert((0, 9));
        assert!(
            err(admit(&orphan, &with(sampler_facts(vk::Filter::NEAREST))))
                .contains("has no sampler")
        );
    }

    #[test]
    fn disjoint_writer_scopes_are_preserved_in_aggregate() {
        let transfer = PriorAccess {
            stage: vk::PipelineStageFlags2::TRANSFER,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        let first = history(Some(transfer), PriorAccess::NONE);
        let proposed = buffer_plan(
            &first,
            ComputeAccess::StorageReadWrite.buffer_state().unwrap(),
        )
        .proposed
        .unwrap();
        let barrier = buffer_plan(
            &proposed,
            ComputeAccess::UniformRead.buffer_state().unwrap(),
        )
        .barrier
        .unwrap();
        assert!(
            barrier.src_stage.contains(
                vk::PipelineStageFlags2::TRANSFER | vk::PipelineStageFlags2::COMPUTE_SHADER
            )
        );
        assert!(
            barrier.src_access.contains(
                vk::AccessFlags2::TRANSFER_WRITE | vk::AccessFlags2::SHADER_STORAGE_WRITE
            )
        );
    }

    #[test]
    fn view_usage_and_storage_swizzle_are_not_backing_usage() {
        let mut i = input();
        let mut facts = image_facts(&i.resources[1].1.binding, 1);
        facts.view_usage = vk::ImageUsageFlags::SAMPLED;
        let ready = readiness(
            &facts,
            i.resources[1].1.access,
            facts.view_range,
            Contents::Initialized,
        );
        // SAFETY: synthetic admission-only facts, never used for Vulkan commands.
        i.resources[1].1.owner = unsafe {
            ResourceOwner::Image {
                facts: facts.attest(),
                readiness: Some(ready.attest()),
            }
        };
        assert!(admit(&contract(), &i).is_err());
        let mut i = input();
        let mut facts = image_facts(&i.resources[1].1.binding, 1);
        facts.components.r = vk::ComponentSwizzle::B;
        let ready = readiness(
            &facts,
            i.resources[1].1.access,
            facts.view_range,
            Contents::Initialized,
        );
        // SAFETY: synthetic admission-only facts, never used for Vulkan commands.
        i.resources[1].1.owner = unsafe {
            ResourceOwner::Image {
                facts: facts.attest(),
                readiness: Some(ready.attest()),
            }
        };
        assert!(err(admit(&contract(), &i)).contains("component mapping"));
    }

    #[test]
    fn buffer_barriers_follow_the_owner_aggregate() {
        let read = ComputeAccess::StorageRead.buffer_state().unwrap();
        let write = ComputeAccess::StorageReadWrite.buffer_state().unwrap();
        let prior_write = PriorAccess {
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        };
        let prior_read = PriorAccess {
            stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
            access: vk::AccessFlags2::UNIFORM_READ,
        };
        // Never written, no readers: nothing to order.
        assert_eq!(
            buffer_plan(&history(None, PriorAccess::NONE), write).barrier,
            None
        );
        // Read after read: no barrier; readers accumulate in the proposal.
        let p = buffer_plan(&history(None, prior_read), read);
        assert_eq!(p.barrier, None);
        assert_eq!(
            p.proposed.unwrap().readers.stage,
            vk::PipelineStageFlags2::FRAGMENT_SHADER | vk::PipelineStageFlags2::COMPUTE_SHADER
        );
        // RAW against a writer from an earlier submission (the aggregate persists across submits).
        let raw = buffer_plan(&history(Some(prior_write), PriorAccess::NONE), read)
            .barrier
            .unwrap();
        assert_eq!(
            (raw.src_stage, raw.src_access),
            (prior_write.stage, prior_write.access)
        );
        assert_eq!(
            (raw.dst_stage, raw.dst_access),
            (
                vk::PipelineStageFlags2::COMPUTE_SHADER,
                vk::AccessFlags2::SHADER_STORAGE_READ
            )
        );
        // WAR orders every outstanding reader, WAW the writer; the proposal resets readers.
        let war = buffer_plan(&history(Some(prior_write), prior_read), write);
        let b = war.barrier.unwrap();
        assert_eq!(
            b.src_stage,
            vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER
        );
        let next = war.proposed.unwrap();
        assert_eq!(next.readers, PriorAccess::NONE);
        assert_eq!(
            next.writers.unwrap().access,
            vk::AccessFlags2::SHADER_STORAGE_WRITE
        );
    }

    #[test]
    fn range_state_reads_tracker_runs() {
        use vk::ImageLayout as L;
        assert_eq!(range_state(&[], (0, 1, 0, 1)), RangeState::Untracked);
        // No whole-image shortcut: a single cell only answers for itself.
        assert_eq!(
            range_state(&[(0, 1, 0, 1, Some(L::GENERAL))], (3, 1, 0, 1)),
            RangeState::Untracked
        );
        let runs = [(0, 1, 0, 1, Some(L::GENERAL)), (1, 3, 0, 1, None)];
        assert_eq!(
            range_state(&runs, (0, 1, 0, 1)),
            RangeState::Uniform(L::GENERAL)
        );
        assert_eq!(range_state(&runs, (0, 2, 0, 1)), RangeState::Partial);
        assert_eq!(range_state(&runs, (2, 1, 0, 1)), RangeState::Untracked);
        let mixed = [
            (0, 1, 0, 1, Some(L::GENERAL)),
            (1, 1, 0, 1, Some(L::SHADER_READ_ONLY_OPTIMAL)),
        ];
        assert_eq!(range_state(&mixed, (0, 2, 0, 1)), RangeState::Mixed);
    }

    #[test]
    fn spirv_scans_find_storage_formats_pairs_and_compares() {
        // OpCapability 56; OpDecorate %9 Binding 1; %5 = OpTypeImage %2 2D 0 0 0 2 Unknown;
        // %6 = OpTypePointer UniformConstant %5; %9 = OpVariable %6 UniformConstant.
        let words = vec![
            0x0723_0203,
            0x0001_0500,
            0,
            40,
            0,
            0x0002_0011,
            56,
            0x0004_0047,
            9,
            33,
            1,
            0x0009_0019,
            5,
            2,
            1,
            0,
            0,
            0,
            2,
            0,
            0x0004_0020,
            6,
            0,
            5,
            0x0004_003B,
            6,
            9,
            0,
        ];
        assert_eq!(capabilities(&words).unwrap(), BTreeSet::from([56]));
        assert_eq!(
            storage_image_formats(&words).unwrap(),
            BTreeMap::from([(1, 0)])
        );
        assert!(!has_depth_compare(&words).unwrap());
        let mut dref = words.clone();
        dref.extend([0x0006_0059, 1, 2, 3, 4, 5]); // OpImageSampleDrefImplicitLod
        assert!(has_depth_compare(&dref).unwrap());
        assert!(capabilities(&words[..6]).is_err());
        // Sampled image %20 (binding 0) and sampler %21 (binding 3), loaded and paired.
        let mut paired = words.clone();
        paired.extend([0x0004_0047, 20, 33, 0, 0x0004_0047, 21, 33, 3]);
        paired.extend([0x0004_003B, 30, 20, 0, 0x0004_003B, 31, 21, 0]);
        paired.extend([0x0004_003D, 32, 22, 20, 0x0004_003D, 33, 23, 21]);
        paired.extend([0x0005_0056, 34, 24, 22, 23]); // OpSampledImage
        assert_eq!(sampled_pairs(&paired).unwrap(), BTreeSet::from([(0, 3)]));
        let mut unproved = paired.clone();
        unproved.extend([0x0005_0056, 34, 25, 26, 23]); // image operand is not a direct load
        assert!(err(sampled_pairs(&unproved)).contains("not a direct load"));
    }
}
