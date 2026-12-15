//! Shared native post contract. This is not a guest context or a target registry.
//! All resource snapshots come from the existing allocation/view owners in one acquisition.
//! W0 (U3 section 6): this non-Copy record is the frame record `PostChain` hands every
//! `PostRecorder` (the former `chain::PostFrame { view, temporal }` is gone). The chain builds it
//! once per `03837D00` call from the existing owners: the selected output is the primary lease of
//! the current frame (`TargetRef` minted by `RendererOutput::primary_image_facts`); fields whose
//! owner is not established yet (post working target, camera publication, scene tuple) start
//! empty and a recorder that needs one refuses by name.
#![allow(dead_code)]

use super::compute::{
    Attested, BufferFacts, ComputeAccess, ComputeProgram, DispatchInput, ImageFacts,
    ProgramIdentity,
};
use super::producer_state::{ExposureFrameState, TemporalFrameState};
use super::temporal::Selection;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::Arc;
use sv_frame::FrameGeneration;
use sv_prim::startup_reader_chokes::{Lease, NativeBinding, Recording};
use sv_prim::startup_reader_draws::SlotKey;
use sv_frame::startup_regular_finish::RegularPrimaryWrite;
use sv_shader::ResourcePath;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PublicationKey {
    pub device_epoch: u64,
    pub owner_instance: u64,
    pub generation: u64,
}

/// Atomic allocation + view + generation + lifetime snapshot; never re-resolve its lease.
#[derive(Clone)]
pub(crate) struct TargetRef {
    pub engine_view_identity: usize,
    pub backing_identity: usize,
    pub publication: PublicationKey,
    pub facts: Attested<ImageFacts>,
    pub lease: Lease,
}
impl TargetRef {
    pub fn same_range(&self, rhs: &Self) -> bool {
        let a = self.facts.fact();
        let b = rhs.facts.fact();
        a.image == b.image
            && a.allocation_generation == b.allocation_generation
            && (
                a.view_range.aspect_mask,
                a.view_range.base_mip_level,
                a.view_range.level_count,
                a.view_range.base_array_layer,
                a.view_range.layer_count,
            ) == (
                b.view_range.aspect_mask,
                b.view_range.base_mip_level,
                b.view_range.level_count,
                b.view_range.base_array_layer,
                b.view_range.layer_count,
            )
            && self.publication == rhs.publication
    }
    /// Descriptor-only texture binding. Storage access is explicit in ComputeAccess; callers
    /// must not use this as an attachment selection or as a first-initialization receipt.
    pub fn descriptor_binding(&self) -> NativeBinding {
        let f = self.facts.fact();
        NativeBinding::Image {
            owner: "native post leased image",
            role: sv_prim::startup_reader_chokes::ImageRole::Sampled,
            image: f.image,
            view: f.view,
            format: f.view_format,
            extent: f.extent,
            usage: f.view_usage,
            range: f.view_range,
            dimensions: (f.mips, f.layers),
            clear: None,
            lease: self.lease.clone(),
        }
    }
    pub fn validate(&self, epoch: u64) -> Result<()> {
        let f = self.facts.fact();
        ensure!(
            self.publication.device_epoch == epoch,
            "GenerationChanged: post target device epoch"
        );
        ensure!(
            self.engine_view_identity != 0 && self.backing_identity != 0,
            "MissingPublication: post target engine identity"
        );
        ensure!(
            f.image != vk::Image::null() && f.view != vk::ImageView::null(),
            "MissingPublication: post target native image/view"
        );
        ensure!(
            f.view_range.level_count != 0
                && f.view_range.layer_count != 0
                && f.view_range.level_count != vk::REMAINING_MIP_LEVELS
                && f.view_range.layer_count != vk::REMAINING_ARRAY_LAYERS,
            "MissingPublication: unnormalized post image range"
        );
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct BufferRef {
    pub engine_root_identity: usize,
    pub publication: PublicationKey,
    pub facts: Attested<BufferFacts>,
    pub offset: u64,
    pub length: u64,
    pub stride: u32,
    pub lease: Lease,
}
impl BufferRef {
    pub fn binding(&self) -> NativeBinding {
        NativeBinding::Buffer {
            owner: "native post leased buffer",
            buffer: self.facts.fact().buffer,
            offset: self.offset,
            range: self.length,
            element_stride: None,
            shader_offset: 0,
            format: None,
            lease: self.lease.clone(),
        }
    }
    pub fn validate(&self, epoch: u64) -> Result<()> {
        let f = self.facts.fact();
        ensure!(
            self.publication.device_epoch == epoch,
            "GenerationChanged: post buffer device epoch"
        );
        ensure!(
            self.engine_root_identity != 0 && f.buffer != vk::Buffer::null(),
            "MissingPublication: post buffer root/storage"
        );
        ensure!(
            self.length != 0
                && self
                    .offset
                    .checked_add(self.length)
                    .is_some_and(|end| end <= f.size),
            "MissingPublication: post buffer range"
        );
        Ok(())
    }
}

/// Seven independently optional leased fields. Capacity of the caller's guest record is NOT
/// its initialized extent. G is a wrapper override, not an eighth field.
#[derive(Clone, Default)]
pub(crate) struct PostTuple {
    pub a: Option<TargetRef>,
    pub b: Option<TargetRef>,
    pub c: Option<TargetRef>,
    pub d: Option<TargetRef>,
    pub e: Option<TargetRef>,
    pub f: Option<TargetRef>,
    pub g: Option<TargetRef>,
}
impl PostTuple {
    pub fn source(&self) -> Result<&TargetRef> {
        self.g
            .as_ref()
            .or(self.a.as_ref())
            .context("MissingPublication: post tuple G/A source")
    }
    pub fn swap_triplets(&mut self) {
        std::mem::swap(&mut self.a, &mut self.d);
        std::mem::swap(&mut self.b, &mut self.e);
        std::mem::swap(&mut self.c, &mut self.f);
        self.g = None;
    }
    pub fn leases(&self) -> impl Iterator<Item = Lease> + '_ {
        [
            &self.a, &self.b, &self.c, &self.d, &self.e, &self.f, &self.g,
        ]
        .into_iter()
        .flatten()
        .map(|t| t.lease.clone())
    }
    /// Writes exactly 56 bytes; [56,64) remains caller-owned/uninitialized.
    pub fn write_initialized_guest_prefix(&self, capacity: &mut [u8]) -> Result<()> {
        ensure!(
            capacity.len() >= 56,
            "temporal result needs 56 initialized bytes"
        );
        for (i, t) in [
            &self.a, &self.b, &self.c, &self.d, &self.e, &self.f, &self.g,
        ]
        .into_iter()
        .enumerate()
        {
            capacity[8 * i..8 * i + 8].copy_from_slice(
                &(t.as_ref().map_or(0, |t| t.engine_view_identity) as u64).to_le_bytes(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SegmentKey {
    pub recording: FrameGeneration,
    /// Native command-prefix ordinal. Same FrameGeneration can contain several accepted prefixes.
    pub ordinal: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FrameKey {
    pub segment: SegmentKey,
    pub device_epoch: u64,
    pub view_identity: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct GateValue {
    pub source_site: u32,
    pub raw: u64,
    pub width: u8,
}
#[derive(Default)]
pub(crate) struct SelectedPostGates {
    pub values: BTreeMap<&'static str, GateValue>,
}

pub(crate) struct CameraPublication {
    pub title_camera_identity: usize,
    pub scheduler_index: u32,
    pub generation: u64,
    pub t_p_k: Vec<Lease>,
    pub depth_transform: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) enum AccessRange {
    Image {
        image: vk::Image,
        allocation_generation: u64,
        range: vk::ImageSubresourceRange,
    },
    Buffer {
        buffer: vk::Buffer,
        allocation_generation: u64,
        offset: u64,
        length: u64,
    },
}
#[derive(Clone, Debug)]
pub(crate) struct ResourceAccess {
    pub range: AccessRange,
    pub stage: vk::PipelineStageFlags2,
    /// None for attachments/copies, never an invented shader resource path.
    pub original_path: Option<ResourcePath>,
    pub slot: Option<SlotKey>,
    pub descriptor_binding: Option<u32>,
    pub role: AccessRole,
    /// Includes lowerer preservation reads, not only original ISA loads.
    pub requires_initialized: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AccessRole {
    SampledRead,
    UniformRead,
    StorageRead,
    StorageWrite,
    StorageReadWrite,
    Query,
    AttachmentLoad,
    AttachmentStore,
    TransferRead,
    TransferWrite,
}
impl From<ComputeAccess> for AccessRole {
    fn from(access: ComputeAccess) -> Self {
        match access {
            ComputeAccess::SampledRead => Self::SampledRead,
            ComputeAccess::UniformRead => Self::UniformRead,
            ComputeAccess::StorageRead => Self::StorageRead,
            ComputeAccess::StorageWrite => Self::StorageWrite,
            ComputeAccess::StorageReadWrite => Self::StorageReadWrite,
        }
    }
}

/// Prepared from the current mounted readiness. No numeric reference-dump stage selector is
/// accepted as a live stage. This owns the pipeline/readiness lease through each recording.
pub(crate) struct SelectedCompute {
    pub program: Arc<ComputeProgram>,
    pub input: DispatchInput,
    pub accesses: Vec<ResourceAccess>,
}

impl SelectedCompute {
    /// Extract the selected access set from the real mounted program and atomically leased
    /// snapshots. Declarations absent from the lowered stage are not fabricated accesses.
    pub fn from_mounted(program: Arc<ComputeProgram>, input: DispatchInput) -> Result<Self> {
        let mut accesses = Vec::new();
        for required in program.requirements() {
            let mut matching = input.resources.iter().filter(|(k, _)| *k == required.key);
            let (_, resource) = matching
                .next()
                .context("MissingPublication: selected compute resource")?;
            ensure!(
                matching.next().is_none(),
                "duplicate selected compute resource"
            );
            let range = match resource.owner {
                super::compute::ResourceOwner::Image { facts, .. } => {
                    let f = facts.fact();
                    AccessRange::Image {
                        image: f.image,
                        allocation_generation: f.allocation_generation,
                        range: f.view_range,
                    }
                }
                super::compute::ResourceOwner::Buffer { facts, .. } => {
                    let NativeBinding::Buffer { offset, range, .. } = &resource.binding else {
                        anyhow::bail!("MissingPublication: selected buffer binding");
                    };
                    AccessRange::Buffer {
                        buffer: facts.fact().buffer,
                        allocation_generation: facts.fact().allocation_generation,
                        offset: *offset,
                        length: *range,
                    }
                }
            };
            let paths = program
                .reflected_paths()
                .get(&required.planned.binding)
                .context("SelectedShaderUnavailable: reflected resource path absent")?;
            for path in paths {
                accesses.push(ResourceAccess {
                    range: range.clone(),
                    stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
                    original_path: Some(path.clone()),
                    slot: Some(required.key),
                    descriptor_binding: Some(required.planned.binding),
                    role: resource.access.into(),
                    requires_initialized: resource.access.reads() || required.storage_reads,
                });
            }
        }
        Ok(Self {
            program,
            input,
            accesses,
        })
    }
}

#[derive(Clone)]
pub(crate) struct ConstantPublication<const N: usize> {
    /// Source bytes retained for exact provenance; independent A/B/240 records.
    pub bytes: [u8; N],
    pub slice: sv_prim::bind_tables::ring::RingSlice,
    sealed: Arc<ConstantSeal<N>>,
}
struct ConstantSeal<const N: usize> {
    bytes: [u8; N],
    buffer: vk::Buffer,
    offset: u64,
    generation: u64,
    cpu_ptr: usize,
    lease: Lease,
}
impl<const N: usize> ConstantPublication<N> {
    pub fn validate(&self) -> Result<()> {
        let s = &self.sealed;
        let a = &self.slice;
        ensure!(
            self.bytes == s.bytes
                && a.buffer == s.buffer
                && a.offset == s.offset
                && a.range == N as u64
                && a.generation == s.generation
                && a.cpu_ptr() as usize == s.cpu_ptr
                && Arc::ptr_eq(&a.lease, &s.lease),
            "GenerationChanged: immutable constant publication changed after ring upload"
        );
        Ok(())
    }
    pub fn upload(bytes: [u8; N], ring: &mut sv_prim::bind_tables::FrameRing) -> Result<Self> {
        let slice = ring.write(&bytes, N as u64)?;
        let sealed = Arc::new(ConstantSeal {
            bytes,
            buffer: slice.buffer,
            offset: slice.offset,
            generation: slice.generation,
            cpu_ptr: slice.cpu_ptr() as usize,
            lease: slice.lease.clone(),
        });
        Ok(Self {
            bytes,
            slice,
            sealed,
        })
    }
}

pub(crate) struct PostState {
    pub scene: PostTuple,
    pub pending_scene_pair: Option<[usize; 2]>,
    pub staging: Option<PostTuple>,
    /// Post working target. No owner publishes it yet (U3 section 7 question 1: which PO
    /// targets are working targets vs the selected output); `None` until one does.
    pub working: Option<TargetRef>,
    pub selected_primary: TargetRef,
    pub selected_companion: Option<TargetRef>,
    pub selected_secondary: Option<TargetRef>,
    pub hdr_context_target: Option<TargetRef>,
    pub temporal_state: Option<TemporalFrameState>,
    pub exposure: Option<ExposureFrameState>,
    pub scratch_banks: Vec<TargetRef>,
    pub constants: Vec<Lease>,
    pub inherited_blur_bindings: BTreeMap<u32, TargetRef>,
    pub committed_events: Vec<EventReceipt>,
}

/// Only an encoded operation creates a receipt. It is not a GPU fence. The frame owner retains
/// all leases BEFORE recording and commits accepted prefixes; failure cannot erase this vector.
pub(crate) struct EventReceipt {
    pub segment: SegmentKey,
    pub site: u32,
    pub program: Option<ProgramIdentity>,
    /// Immutable actual selected module/manifest (incl. original-to-native relocation and typed
    /// accesses), not only the generic recipe metadata. Retained by accepted GPU recordings too.
    pub selected_shader: Option<Arc<ComputeProgram>>,
    pub raster_shader: Option<super::temporal_blit::BlitIdentity>,
    pub accesses: Vec<ResourceAccess>,
    pub retained: Vec<Lease>,
}

impl PostState {
    /// Empty state around the selected output lease (the only target W0 resolves).
    pub fn new(selected_primary: TargetRef) -> Self {
        Self {
            scene: PostTuple::default(),
            pending_scene_pair: None,
            staging: None,
            working: None,
            selected_primary,
            selected_companion: None,
            selected_secondary: None,
            hdr_context_target: None,
            temporal_state: None,
            exposure: None,
            scratch_banks: Vec::new(),
            constants: Vec::new(),
            inherited_blur_bindings: BTreeMap::new(),
            committed_events: Vec::new(),
        }
    }
}

/// One caller-stack CPU record a native site filled in stock order for a later consumer of the
/// same `03837D00` call (AP1: `PreparePostFxFrameConstants 064B0080` -> `rsp+610` / `rsp+D90`,
/// `RecordPostFxTonemapOverlay 062BB670` -> `rsp+5D0` / `rsp+E30`). `bytes` is the record image
/// at the stock offsets; only `defined` ranges hold stock values (the rest is caller-uninitialized
/// stack in stock). `unresolved` names lanes the native filler could not reproduce.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CpuRecord {
    pub bytes: Vec<u8>,
    pub defined: Vec<std::ops::Range<usize>>,
    pub unresolved: Vec<String>,
}

pub(crate) struct PostFrame {
    pub frame: FrameKey,
    /// Caller-stack CPU records of this call, keyed by the stock call VA that filled them.
    pub cpu_records: BTreeMap<u32, CpuRecord>,
    /// Argument of 03837D00: -1 main view, else the secondary / job-30 view index.
    pub view: i32,
    pub gates: SelectedPostGates,
    /// Latest temporal selection (after PSML -> TAA2U forcing); `None` until the chain reaches the
    /// first inlined `GetSelectedTemporalReconstructionMode` copy (PO-12).
    pub temporal: Option<Selection>,
    /// Camera publication of the view. No owner hands it to the post record yet.
    pub camera: Option<CameraPublication>,
    pub resources: Vec<Lease>,
    pub state: PostState,
    /// Latest native write onto `state.selected_primary` (the caller of the chain hands it to the
    /// frame's terminal-write owner); earlier writes are kept with their backing until then.
    output_write: Option<RegularPrimaryWrite>,
    superseded_writes: Vec<RegularPrimaryWrite>,
}
impl PostFrame {
    pub fn new(frame: FrameKey, view: i32, selected_primary: TargetRef) -> Self {
        Self {
            frame,
            cpu_records: BTreeMap::new(),
            view,
            gates: SelectedPostGates::default(),
            temporal: None,
            camera: None,
            resources: Vec::new(),
            state: PostState::new(selected_primary),
            output_write: None,
            superseded_writes: Vec::new(),
        }
    }

    /// The temporal selection a recorder needs, or a named refusal before PO-12 evaluated it.
    pub fn temporal(&self) -> Result<Selection> {
        self.temporal
            .context("SelectedShaderUnavailable: no temporal selection evaluated before this pass")
    }

    /// A recorder wrote the selected output (`state.selected_primary`) on this frame's recording.
    /// The latest write is the terminal candidate; the replaced one keeps its backing here.
    pub fn note_output_write(&mut self, write: RegularPrimaryWrite) -> Result<()> {
        ensure!(
            write.frame == self.frame.segment.recording,
            "GenerationChanged: post output write of {:?} on recording {:?}",
            write.frame,
            self.frame.segment.recording
        );
        ensure!(
            write.destination == self.state.selected_primary.facts.fact().image,
            "post output write targets {:?}, not the selected output {:?}",
            write.destination,
            self.state.selected_primary.facts.fact().image
        );
        if let Some(replaced) = self.output_write.replace(write) {
            self.superseded_writes.push(replaced);
        }
        Ok(())
    }

    /// The latest output write and the superseded ones (whose backings the caller retains).
    pub fn take_output_writes(&mut self) -> (Option<RegularPrimaryWrite>, Vec<RegularPrimaryWrite>) {
        (self.output_write.take(), std::mem::take(&mut self.superseded_writes))
    }

    pub fn check_recording(&self, rec: &Recording<'_>) -> Result<()> {
        ensure!(
            rec.key == Some(self.frame.segment.recording),
            "GenerationChanged: post recording"
        );
        if let Some(working) = &self.state.working {
            working.validate(self.frame.device_epoch)?;
        }
        self.state
            .selected_primary
            .validate(self.frame.device_epoch)?;
        Ok(())
    }
    pub fn retain(&self, rec: &mut Recording<'_>) -> Result<()> {
        self.check_recording(rec)?;
        for lease in self
            .resources
            .iter()
            .chain(self.camera.iter().flat_map(|camera| camera.t_p_k.iter()))
        {
            (rec.retain)(lease.clone())?;
        }
        for lease in self.state.scene.leases() {
            (rec.retain)(lease)?;
        }
        if let Some(tuple) = &self.state.staging {
            for lease in tuple.leases() {
                (rec.retain)(lease)?;
            }
        }
        for target in self
            .state
            .working
            .iter()
            .chain(std::iter::once(&self.state.selected_primary))
            .chain(self.state.selected_companion.iter())
            .chain(self.state.selected_secondary.iter())
            .chain(self.state.hdr_context_target.iter())
            .chain(self.state.scratch_banks.iter())
            .chain(self.state.inherited_blur_bindings.values())
        {
            (rec.retain)(target.lease.clone())?;
        }
        for lease in &self.state.constants {
            (rec.retain)(lease.clone())?;
        }
        if let Some(t) = &self.state.temporal_state {
            t.bank.require_published()?;
            t.bank.retain(rec)?;
            for lease in t.tuple.leases().chain(t.input.retained.iter().cloned()) {
                (rec.retain)(lease)?;
            }
            (rec.retain)(t.constants_a.slice.lease.clone())?;
            if let Some(b) = &t.constants_b {
                (rec.retain)(b.slice.lease.clone())?;
            }
        }
        if let Some(e) = &self.state.exposure {
            e.bank.require_published()?;
            e.bank.retain(rec)?;
            if let Some(summary) = &e.summary {
                (rec.retain)(summary.lease.clone())?;
            }
            (rec.retain)(e.constants.slice.lease.clone())?;
        }
        Ok(())
    }
}

pub(crate) struct PostResult {
    pub final_world_target: TargetRef,
    pub escaped_tuple: PostTuple,
    pub events: Vec<EventReceipt>,
    pub dependencies: Vec<SegmentKey>,
}
