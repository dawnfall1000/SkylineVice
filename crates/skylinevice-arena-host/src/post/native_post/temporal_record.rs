//! Ordered native temporal events. Uses the real mounted ComputeProgram and existing image
//! owners, not a console context, guessed shader or second resource registry.
//!
//! The caller asks `requirements` BEFORE obtaining per-dispatch owner snapshots/dependencies,
//! then hands the resulting selected dispatch to `record`. Every binding is joined back to the
//! source-selected lease below. ImageReadiness is minted by the existing resource owner after
//! its actual segment barrier; this module never turns a layout or CPU callback into contents.
#![allow(dead_code)]
use super::compute::{DispatchReceipt, ResourceOwner, TemporalConstants};
use super::frame_contract::{
    ConstantPublication, EventReceipt, PostFrame, PublicationKey, SelectedCompute, TargetRef,
};
use super::producer_state::{HistoryImage, TemporalFrameState, TemporalProducer};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use sv_prim::startup_reader_chokes::{Lease, NativeBinding, Recording};
use sv_shader::{
    ResourcePath,
    temporal::{
        DeviceIdentity, MountedTemporalLease, PackedHistoryBinding, TemporalBindingPublication,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TemporalStep {
    Prepare,
    Resolve,
    Sharpen,
    Pack,
    Unpack,
}
impl TemporalStep {
    pub fn recipe(self) -> usize {
        match self {
            Self::Prepare => 6,
            Self::Resolve => 0,
            Self::Sharpen => 8,
            Self::Pack => 1,
            Self::Unpack => 2,
        }
    }
    pub fn tile(self) -> [u32; 3] {
        match self {
            Self::Pack | Self::Unpack => [16, 16, 1],
            _ => [8, 8, 1],
        }
    }
    pub fn site(self) -> u32 {
        match self {
            Self::Prepare => 0x062EBA61, // original normal.asm:616 call00920B80
            Self::Resolve => 0x062EC649,
            Self::Sharpen => 0x062ECA4E, // original normal.asm:1516 call00920B80
            Self::Pack => 0x062ECB0F,
            Self::Unpack => 0x03842D51,
        }
    }
}

/// Separate physical owners/generations. The packed pair is NOT indexed by temporal parity.
/// `display` belongs to the regular output owner, not the nested creator; no resource is allocated
/// or republished under a fabricated title identity here.
pub(crate) struct NestedResources {
    pub key: PublicationKey,
    pub published: AtomicBool,
    pub render_extent: [u32; 2],
    pub output_extent: [u32; 2],
    pub packed: [HistoryImage; 2],
    pub mismatch: Option<[HistoryImage; 2]>,
    pub display: [HistoryImage; 2],
}
impl NestedResources {
    pub fn validate(&self, epoch: u64) -> Result<()> {
        ensure!(
            self.published.load(Ordering::Acquire),
            "MissingPublication: nested resources withdrawn"
        );
        ensure!(
            self.key.device_epoch == epoch,
            "GenerationChanged: nested owner device"
        );
        ensure!(
            self.render_extent
                .into_iter()
                .chain(self.output_extent)
                .all(|n| n > 0),
            "nested extent zero"
        );
        let check = |h: &HistoryImage, wh: [u32; 2], format: vk::Format| -> Result<()> {
            // Every alias must retain its OWN creator's publication; display is independently owned.
            h.validate(h.sampled.publication)?;
            h.sampled.validate(epoch)?;
            let f = h.sampled.facts.fact();
            let r = f.view_range;
            ensure!(
                f.mips == 1
                    && f.layers == 1
                    && r.aspect_mask == vk::ImageAspectFlags::COLOR
                    && r.base_mip_level == 0
                    && r.level_count == 1
                    && r.base_array_layer == 0
                    && r.layer_count == 1,
                "nested factory whole single-mip/layer contract"
            );
            ensure!(
                h.sampled.facts.fact().view_format == format
                    && h.storage.facts.fact().view_format == format,
                "GenerationChanged: nested format"
            );
            ensure!(
                [
                    h.sampled.facts.fact().extent.width,
                    h.sampled.facts.fact().extent.height
                ] == wh,
                "GenerationChanged: nested extent"
            );
            Ok(())
        };
        for h in self.packed.iter().chain(self.mismatch.iter().flatten()) {
            ensure!(
                h.sampled.publication == self.key && h.storage.publication == self.key,
                "GenerationChanged: nested creator resource set"
            );
        }
        let mut native_images = std::collections::BTreeSet::new();
        use ash::vk::Handle;
        for h in self
            .packed
            .iter()
            .chain(self.mismatch.iter().flatten())
            .chain(self.display.iter())
        {
            ensure!(
                native_images.insert(h.sampled.facts.fact().image.as_raw()),
                "nested independent outputs alias one image"
            );
        }
        check(&self.packed[0], self.render_extent, vk::Format::R16_UINT)?;
        check(&self.packed[1], self.render_extent, vk::Format::R8_UINT)?;
        for (pair, wh) in std::iter::once((&self.display, self.output_extent))
            .chain(self.mismatch.iter().map(|p| (p, self.render_extent)))
        {
            check(&pair[0], wh, vk::Format::R8G8B8A8_UNORM)?;
            check(&pair[1], wh, vk::Format::R8G8_UNORM)?;
        }
        ensure!(
            self.render_extent == self.output_extent || self.mismatch.is_some(),
            "MissingPublication: actual unequal-extent scratch creator"
        );
        Ok(())
    }
    fn resolve_pair(&self) -> Result<&[HistoryImage; 2]> {
        if self.render_extent == self.output_extent {
            Ok(&self.display)
        } else {
            self.mismatch
                .as_ref()
                .context("MissingPublication: mismatch scratch pair")
        }
    }
    pub fn withdraw(&self) {
        self.published.store(false, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LastBinder {
    SetupA,
    OuterUnpack,
    NativePolicyAdoption,
}
/// A source-selected binding publication, including inherited no-setup state. A64 alone is NOT
/// proof that black was actually bound: only setup A with raw input60==1 refreshes these slots.
#[derive(Clone)]
pub(crate) struct NestedBindingState {
    pub serial: u64,
    pub binder: LastBinder,
    pub nested_publication: PublicationKey,
    pub outputs: [TargetRef; 2],
    pub packed_binding: PackedHistoryBinding,
    pub current_colour: Option<TargetRef>,
    pub current_motion: Option<TargetRef>,
    pub stencil: Option<TargetRef>,
    pub owners: Vec<Lease>,
}

/// Per-semantic last binder: setupA and outer2 both mutate 3146/3150. This object never
/// reconstructs an inherited binding from dimensions. Legacy title PSML is never executed;
/// migration may adopt the real existing native publication with `adopt`.
#[derive(Default)]
pub(crate) struct NestedBindingOwner {
    state: Option<NestedBindingState>,
    serial: u64,
}
impl NestedBindingOwner {
    fn next_serial(&mut self) -> Result<u64> {
        self.serial = self
            .serial
            .checked_add(1)
            .context("binding serial exhausted")?;
        Ok(self.serial)
    }
    pub fn state(&self) -> Result<&NestedBindingState> {
        self.state
            .as_ref()
            .context("MissingPublication: actual nested last binder")
    }
    pub fn withdraw(&mut self) {
        self.state = None;
    }
    /// # Safety
    /// State was acquired atomically from the actual native semantic owner at the recorded
    /// binder event, including source resources and leases; not inferred from current extents.
    pub unsafe fn adopt(&mut self, mut state: NestedBindingState) -> Result<()> {
        state.serial = self.next_serial()?;
        state.binder = LastBinder::NativePolicyAdoption;
        self.state = Some(state);
        Ok(())
    }
    pub fn setup_a(
        &mut self,
        temporal: &TemporalFrameState,
        nested: &Arc<NestedResources>,
        sources: &TemporalSources,
    ) -> Result<()> {
        if temporal.input.byte(0x60) != 1 {
            return Ok(());
        }
        nested.validate(temporal.bank.key.publication.device_epoch)?;
        // Stock setup dereferences these even when the selected shader prunes their accesses.
        let current_colour = sources
            .current_colour
            .clone()
            .context("MissingPublication: setupA input68")?;
        let current_motion = sources
            .current_motion
            .clone()
            .context("MissingPublication: setupA input80")?;
        let stencil = sources
            .stencil
            .clone()
            .context("MissingPublication: setupA input98")?;
        for (offset, t) in [
            (0x68, &current_colour),
            (0x80, &current_motion),
            (0x98, &stencil),
        ] {
            input_identity(temporal, offset, t, sources)?;
        }
        let pair = nested.resolve_pair()?;
        let state = NestedBindingState {
            serial: self.next_serial()?,
            binder: LastBinder::SetupA,
            nested_publication: nested.key,
            outputs: [pair[0].storage.clone(), pair[1].storage.clone()],
            packed_binding: if temporal.input.byte(0x3d) != 0 {
                PackedHistoryBinding::ExistingFloatBlack
            } else {
                PackedHistoryBinding::RealUintPair
            },
            current_colour: Some(current_colour),
            current_motion: Some(current_motion),
            stencil: Some(stencil),
            owners: vec![nested.clone()],
        };
        self.state = Some(state);
        Ok(())
    }
    pub fn outer_unpack(&mut self, nested: &Arc<NestedResources>) -> Result<()> {
        nested.validate(nested.key.device_epoch)?;
        let serial = self.next_serial()?;
        let old = self.state.as_ref();
        self.state = Some(NestedBindingState {
            serial,
            binder: LastBinder::OuterUnpack,
            nested_publication: nested.key,
            outputs: [
                nested.display[0].storage.clone(),
                nested.display[1].storage.clone(),
            ],
            // The outer bind also replaces packed samples with the actual pair (never black).
            packed_binding: PackedHistoryBinding::RealUintPair,
            current_colour: old.and_then(|s| s.current_colour.clone()),
            current_motion: old.and_then(|s| s.current_motion.clone()),
            stencil: old.and_then(|s| s.stencil.clone()),
            owners: vec![nested.clone()],
        });
        Ok(())
    }
}

/// Real frame/source selections. Optional fields remain absent when not selected; a selected
/// missing dependency refuses instead of creating dummy content. Existing black is a real
/// default-texture owner publication, not an allocated placeholder.
#[derive(Clone)]
pub(crate) struct TemporalSources {
    pub colour: TargetRef,                 // input00 wrapper default
    pub depth: TargetRef,                  // input08 wrapper default
    pub motion: TargetRef,                 // input28 wrapper default
    pub previous_registry: TargetRef,      // input30 / registry or selected existing black
    pub scene_r8: TargetRef,               // FE319E4D / misleading Uint name is R8_UNORM
    pub prepare_scene: Option<TargetRef>,  // raw B3D1808==1 scene else existing opaque black
    pub current_colour: Option<TargetRef>, // input68 registry
    pub current_motion: Option<TargetRef>, // input80 registry
    pub stencil: Option<TargetRef>,        // input98 exact sampled view
    pub existing_black: Option<TargetRef>, // actual selected default texture, optional history reset
    /// Actual selected common bindings (USER0), acquired by their existing owners.
    /// They stay in DispatchInput for full BufferOrdering/ImageReadiness checks, not an address cache.
    pub common: Vec<(ResourcePath, NativeBinding)>,
    /// Real input object -> atomic sampled-view owner links. Wrapper/registry identity is NOT
    /// TargetRef.backing_identity and is never reconstructed from a native view address.
    pub input_links: Vec<InputImageLink>,
}
#[derive(Clone)]
pub(crate) struct InputImageLink {
    offset: usize,
    engine_input: u64,
    target: TargetRef,
}
impl InputImageLink {
    /// # Safety
    /// Owner snapshot resolves precisely input+offset's wrapper/registry to this leased default
    /// view (or the exact supplied view at98), in the same source-selection capture.
    pub unsafe fn attest(offset: usize, engine_input: u64, target: TargetRef) -> Self {
        Self {
            offset,
            engine_input,
            target,
        }
    }
}
fn input_identity(
    t: &TemporalFrameState,
    offset: usize,
    target: &TargetRef,
    sources: &TemporalSources,
) -> Result<()> {
    let raw = u64::from_le_bytes(
        t.input.bytes()[offset..offset + 8]
            .try_into()
            .expect("fixed input qword"),
    );
    let links: Vec<_> = sources
        .input_links
        .iter()
        .filter(|l| l.offset == offset)
        .collect();
    ensure!(
        links.len() == 1,
        "MissingPublication: exact input{offset:x} owner link"
    );
    let link = links[0];
    let f = target.facts.fact();
    let g = link.target.facts.fact();
    ensure!(
        raw == link.engine_input
            && raw != 0
            && f.image == g.image
            && f.view == g.view
            && f.allocation_generation == g.allocation_generation
            && target.publication == link.target.publication,
        "GenerationChanged: temporal input{offset:x} source publication"
    );
    let origin = t
        .input
        .provenance
        .iter()
        .find(|p| p.offset == offset)
        .context("input source provenance")?;
    ensure!(
        origin.generation == target.publication,
        "GenerationChanged: input/view source generation"
    );
    Ok(())
}

#[derive(Clone)]
pub(crate) enum ExpectedResource {
    Image(TargetRef),
    Constant(ConstantPublication<208>),
    Common(NativeBinding),
}
#[derive(Clone)]
pub(crate) struct TemporalRequirement {
    pub path: ResourcePath,
    pub resource: ExpectedResource,
}
fn user(byte: u32) -> ResourcePath {
    ResourcePath::user(2, byte)
}
fn constants(byte: u32) -> ResourcePath {
    ResourcePath {
        user_sgpr: 2,
        chain: vec![(byte, false)],
        byte: 0,
        dynamic: false,
    }
}

/// One atomic non-renderer CPU/source-owner capture, not a freely mutable collection of GPU
/// handles. Construction is unsafe because it asserts the real version-bound producer event.
pub(crate) struct TemporalOwnerEvent {
    key: super::frame_contract::FrameKey,
    receiver: super::producer_state::TemporalLifecycleKey,
    owner9c: u32,
    raw_b3d1808: u8,
    nested_constant_slot: u16,
    render_global: [i32; 2],
    output_global: [i32; 2],
    sources: TemporalSources,
}
impl TemporalOwnerEvent {
    /// # Safety
    /// All fields were sampled at the actual selected native producer event with its current
    /// source-generation lease; owner9c is from this receiver, and globals/slot are the actual
    /// nested publisher values (B3D3156, D6FABB0/B4, D6FF360/364), not policy guesses.
    /// `sources` was acquired by the same real owner event: scene_r8 is the owner348 FE319E4D
    /// publication, prepare_scene is B3D1878, and existing_black is E769EF0's actual immutable
    /// default texture (RGBA8 opaque-black initialized by its owner). InputImageLinks and every
    /// common USER0 binding resolve actual current native source owners, with leases acquired
    /// atomically; none may be synthesized from a title integer or detached generation label.
    pub unsafe fn attest(
        key: super::frame_contract::FrameKey,
        receiver: super::producer_state::TemporalLifecycleKey,
        owner9c: u32,
        raw_b3d1808: u8,
        nested_constant_slot: u16,
        render_global: [i32; 2],
        output_global: [i32; 2],
        sources: TemporalSources,
    ) -> Self {
        Self {
            key,
            receiver,
            owner9c,
            raw_b3d1808,
            nested_constant_slot,
            render_global,
            output_global,
            sources,
        }
    }
}

/// One selected call. It may span accepted prefixes; `PostFrame` retains each encoded receipt
/// immediately. Owner deps must be refreshed between steps, not minted once for the whole call.
pub(crate) struct TemporalCall {
    state: TemporalFrameState,
    nested: Arc<NestedResources>,
    sources: TemporalSources,
    sharpen: bool,
    copy_only: bool,
    outer_unpack: bool,
    expected: Vec<TemporalStep>,
    cursor: usize,
    normal_tail_done: bool,
    copy_recorded: bool,
    owner_event: TemporalOwnerEvent,
    bindings: Option<NestedBindingState>,
}
impl TemporalCall {
    /// `state` is frozen after native CPU record_normal and ring publication; copy-only uses the
    /// retained existing A. It must not call record_normal/normal_tail or regenerate A.
    pub fn begin(
        state: TemporalFrameState,
        nested: Arc<NestedResources>,
        sharpen_byte: u8,
        raw_b3d2140: u8,
        owner_event: TemporalOwnerEvent,
    ) -> Result<Self> {
        state.validate()?;
        let sources = owner_event.sources.clone();
        sources
            .scene_r8
            .validate(state.bank.key.publication.device_epoch)?;
        ensure!(
            sources.scene_r8.facts.fact().view_format == vk::Format::R8_UNORM,
            "native scene-R8 effective format"
        );
        if let Some(black) = &sources.existing_black {
            black.validate(state.bank.key.publication.device_epoch)?;
            ensure!(
                black.facts.fact().view_format == vk::Format::R8G8B8A8_UNORM,
                "existing opaque-black default format"
            );
        }
        ensure!(
            owner_event.receiver == state.bank.key
                && owner_event.key.view_identity == state.bank.key.view_identity
                && owner_event.key.device_epoch == state.bank.key.publication.device_epoch,
            "GenerationChanged: temporal owner CPU capture"
        );
        nested.validate(state.bank.key.publication.device_epoch)?;
        ensure!(
            nested.render_extent == state.bank.render_extent
                && nested.output_extent == state.bank.output_extent,
            "GenerationChanged: nested/receiver extent publications"
        );
        ensure!(
            state.bank.key.view_identity != 0,
            "MissingPublication: temporal view identity"
        );
        let copy_only = state.input.byte(0x3c) != 0;
        ensure!(
            raw_b3d2140 == state.input.byte(0x3c),
            "GenerationChanged: outer copy flag publication"
        );
        let sharpen = sharpen_byte == 1;
        let outer_unpack = raw_b3d2140 != 0 || state.input.byte(0x3e) == 1;
        let expected = selected_steps(
            state.input.byte(0x3c),
            state.input.byte(0x3e),
            state.input.byte(0x60),
            sharpen_byte,
        );
        ensure!(
            !copy_only || outer_unpack,
            "copy-only outer unpack predicate"
        );
        for (off, target) in [
            (0, &sources.colour),
            (8, &sources.depth),
            (0x28, &sources.motion),
            (0x30, &sources.previous_registry),
        ] {
            input_identity(&state, off, target, &sources)?;
        }
        for (off, target) in [
            (0x70, &nested.display[0].sampled),
            (0x78, &nested.display[0].storage),
            (0x88, &nested.display[1].sampled),
            (0x90, &nested.display[1].storage),
        ] {
            input_identity(&state, off, target, &sources)?;
        }
        let a = &state.constants_a.bytes;
        let integer = read32(a, 0x68) != 0;
        ensure!(
            owner_event.owner9c <= 2,
            "SelectedResourceUnavailable: unmapped temporal primary format index"
        );
        let storage_format = match owner_event.owner9c {
            0 => vk::Format::R16G16B16A16_SFLOAT,
            1 => vk::Format::B10G11R11_UFLOAT_PACK32,
            _ => vk::Format::R32_UINT,
        };
        ensure!(
            integer == (owner_event.owner9c == 2),
            "GenerationChanged: receiver9c/integer history switch"
        );
        for h in &state.bank.output_pair {
            let storage = h.storage.facts.fact().view_format;
            let sampled = h.sampled.facts.fact().view_format;
            ensure!(
                storage == storage_format,
                "GenerationChanged: owner9c selected primary storage format"
            );
            ensure!(
                if integer {
                    storage == vk::Format::R32_UINT && sampled == vk::Format::E5B9G9R9_UFLOAT_PACK32
                } else {
                    storage == sampled
                        && matches!(
                            storage,
                            vk::Format::R16G16B16A16_SFLOAT | vk::Format::B10G11R11_UFLOAT_PACK32
                        )
                },
                "GenerationChanged: actual primary sampled/storage mode and alias format"
            );
        }
        if !copy_only {
            ensure!(
                read32(a, 0x48) == u32::from(state.input.byte(0x60))
                    && read32(a, 0x60) == u32::from(state.input.byte(0x3e))
                    && read32(a, 0x64) == u32::from(state.input.byte(0x3d)),
                "GenerationChanged: CPU constantA/input snapshot"
            );
        }
        if outer_unpack {
            let b = state
                .constants_b
                .as_ref()
                .context("MissingPublication: distinct outer B208")?;
            ensure!(
                owner_event.nested_constant_slot != 0,
                "MissingPublication: real outer B208 semantic slot"
            );
            ensure!(
                b.bytes
                    == super::temporal_cpu::nested_b208(
                        owner_event.render_global,
                        owner_event.output_global
                    ),
                "GenerationChanged: actual outer nested B208 producer"
            );
        }
        Ok(Self {
            state,
            nested,
            sources,
            sharpen,
            copy_only,
            outer_unpack,
            expected,
            cursor: 0,
            normal_tail_done: false,
            copy_recorded: false,
            owner_event,
            bindings: None,
        })
    }
    pub fn state(&self) -> &TemporalFrameState {
        &self.state
    }
    pub fn source_event_frame(&self) -> super::frame_contract::FrameKey {
        self.owner_event.key
    }
    pub fn next_step(&self) -> Option<TemporalStep> {
        self.expected.get(self.cursor).copied()
    }
    /// Apply actual setup A at its source position, AFTER prepare/sampler refresh and BEFORE resolve.
    /// A sampler owner must consume the native sampler row publication before this call's resolve.
    pub fn setup_a(&mut self, owner: &mut NestedBindingOwner) -> Result<()> {
        ensure!(
            self.next_step() == Some(TemporalStep::Resolve),
            "temporal setupA ordering"
        );
        owner.setup_a(&self.state, &self.nested, &self.sources)?;
        let current = owner.state()?;
        ensure!(
            current.nested_publication == self.nested.key,
            "GenerationChanged: inherited nested binding owner"
        );
        self.bindings = Some(current.clone());
        Ok(())
    }
    pub fn requirements(&self, step: TemporalStep) -> Result<Vec<TemporalRequirement>> {
        ensure!(
            self.next_step() == Some(step),
            "temporal selected event order"
        );
        if step == TemporalStep::Unpack {
            ensure!(
                !self.copy_only || self.copy_recorded,
                "outer unpack before required copy-only operation"
            );
            ensure!(
                self.copy_only || self.normal_tail_done,
                "outer unpack before normal tail"
            );
        }
        let t = &self.state;
        let b = &t.bank;
        let r = t.read_index;
        let w = t.write_index;
        let mut out = Vec::new();
        let mut image = |byte, target: TargetRef| {
            out.push(TemporalRequirement {
                path: user(byte),
                resource: ExpectedResource::Image(target),
            })
        };
        match step {
            TemporalStep::Prepare => {
                image(0x20, self.sources.depth.clone());
                image(0x40, self.sources.motion.clone());
                image(
                    0x60,
                    if self.owner_event.raw_b3d1808 == 1 {
                        self.sources
                            .prepare_scene
                            .clone()
                            .context("MissingPublication: real B3D1878 scene publication")?
                    } else {
                        self.sources
                            .existing_black
                            .clone()
                            .context("MissingPublication: actual opaque-black owner")?
                    },
                );
                image(0x80, b.render_pair[r].sampled.clone());
                image(0xa0, b.scratch.storage.clone());
                image(0xc0, b.render_pair[w].storage.clone());
            }
            TemporalStep::Resolve => {
                let binding = self
                    .bindings
                    .as_ref()
                    .context("MissingPublication: setupA/inherited binding snapshot")?;
                image(0xd0, self.sources.colour.clone());
                image(0x70, self.sources.depth.clone());
                image(0x130, self.sources.motion.clone());
                image(0x110, self.sources.previous_registry.clone());
                image(0x150, self.sources.scene_r8.clone());
                image(0x90, b.scratch.sampled.clone());
                image(0x190, b.render_pair[w].sampled.clone());
                let reset = t.input.byte(0x3d) != 0;
                image(
                    0x1b0,
                    if reset {
                        self.sources.colour.clone()
                    } else {
                        b.output_pair[r].sampled.clone()
                    },
                );
                if read32(&t.constants_a.bytes, 0xa4) != 0 {
                    let pair = b
                        .optional_pair
                        .as_ref()
                        .context("MissingPublication: optional history creator")?;
                    image(
                        0x50,
                        if reset {
                            self.sources
                                .existing_black
                                .clone()
                                .context("MissingPublication: actual default black")?
                        } else {
                            pair[r].sampled.clone()
                        },
                    );
                    image(0x230, pair[w].storage.clone());
                }
                let target = t
                    .tuple
                    .b
                    .as_ref()
                    .context("MissingPublication: transient owner60 storage")?;
                image(0x270, target.clone());
                image(
                    if read32(&t.constants_a.bytes, 0x68) != 0 {
                        0x250
                    } else {
                        0x210
                    },
                    b.output_pair[w].storage.clone(),
                );
                image(0x1d0, binding.outputs[0].clone());
                image(0x1f0, binding.outputs[1].clone());
                if read32(&t.constants_a.bytes, 0x48) != 0 {
                    image(
                        0x10,
                        binding
                            .stencil
                            .clone()
                            .context("MissingPublication: inherited stencil98")?,
                    );
                    if binding.packed_binding == PackedHistoryBinding::RealUintPair {
                        image(0x30, self.nested.packed[0].sampled.clone());
                        image(0xf0, self.nested.packed[1].sampled.clone());
                    }
                    if read32(&t.constants_a.bytes, 0x60) == 0 {
                        image(
                            0x170,
                            binding
                                .current_colour
                                .clone()
                                .context("MissingPublication: inherited input68")?,
                        );
                        image(
                            0xb0,
                            binding
                                .current_motion
                                .clone()
                                .context("MissingPublication: inherited input80")?,
                        );
                    }
                }
            }
            TemporalStep::Sharpen => {
                image(0x20, self.sources.previous_registry.clone());
                // G override, then C sampled alias, then A wrapper's default; no guessed history.
                image(
                    0,
                    self.state
                        .tuple
                        .g
                        .as_ref()
                        .or(self.state.tuple.c.as_ref())
                        .or(self.state.tuple.a.as_ref())
                        .context("MissingPublication: actual sharpen source")?
                        .clone(),
                );
                image(
                    0x40,
                    t.tuple
                        .e
                        .as_ref()
                        .context("MissingPublication: transient owner78 storage")?
                        .clone(),
                );
            }
            TemporalStep::Pack => {
                let pair = self.nested.resolve_pair()?;
                image(0, pair[0].sampled.clone());
                image(0x20, pair[1].sampled.clone());
                image(0x40, self.nested.packed[0].storage.clone());
                image(0x60, self.nested.packed[1].storage.clone());
            }
            TemporalStep::Unpack => {
                image(0, self.nested.packed[0].sampled.clone());
                image(0x20, self.nested.packed[1].sampled.clone());
                image(0x40, self.nested.display[0].storage.clone());
                image(0x60, self.nested.display[1].storage.clone());
            }
        }
        let c = if step == TemporalStep::Unpack {
            t.constants_b.clone().context("MissingPublication: B208")?
        } else {
            t.constants_a.clone()
        };
        out.push(TemporalRequirement {
            path: constants(match step {
                TemporalStep::Prepare => 0xe0,
                TemporalStep::Resolve => 0x298,
                TemporalStep::Sharpen => 0x60,
                TemporalStep::Pack | TemporalStep::Unpack => 0x80,
            }),
            resource: ExpectedResource::Constant(c),
        });
        for (path, binding) in &self.sources.common {
            ensure!(
                path.user_sgpr == 0,
                "UnprovenPublication: pass-specific temporal scalar buffer is not common USER0"
            );
            out.push(TemporalRequirement {
                path: path.clone(),
                resource: ExpectedResource::Common(binding.clone()),
            });
        }
        Ok(out)
    }
    /// # Safety
    /// Existing resource owners have encoded dependencies for EXACTLY this command segment and
    /// supplied truthful atomically acquired snapshots, including initialized coverage and no
    /// intervening image users. `rec` is exclusive on that same native queue. On a partial error
    /// keep accepted prefixes; never resubmit a call whose earlier steps were accepted as a fresh call.
    pub unsafe fn record(
        &mut self,
        frame: &mut PostFrame,
        rec: &mut Recording<'_>,
        step: TemporalStep,
        selected: SelectedCompute,
        current_mount: &MountedTemporalLease,
        device: &DeviceIdentity,
        bindings: &mut NestedBindingOwner,
    ) -> Result<DispatchReceipt> {
        frame.check_recording(rec)?;
        ensure!(
            frame.temporal()?.native_mode == 6
                && frame.frame.device_epoch == self.owner_event.key.device_epoch
                && frame.frame.view_identity == self.owner_event.key.view_identity
                && frame.frame.segment.recording == self.owner_event.key.segment.recording
                && frame.frame.segment.ordinal >= self.owner_event.key.segment.ordinal,
            "GenerationChanged: temporal native selection/current CPU source event"
        );
        self.state.validate()?;
        self.nested.validate(frame.frame.device_epoch)?;
        ensure!(
            frame.temporal()?.native_mode == 6,
            "SelectedShaderUnavailable: native temporal policy is not mode6"
        );
        ensure!(
            self.state.bank.key.view_identity == frame.frame.view_identity,
            "GenerationChanged: temporal selected view"
        );
        let wants = self.requirements(step)?;
        if step == TemporalStep::Resolve {
            let saved = self.bindings.as_ref().context("missing frozen binder")?;
            ensure!(
                bindings.state()?.serial == saved.serial,
                "GenerationChanged: temporal last binder changed before resolve"
            );
        }
        if step == TemporalStep::Unpack {
            ensure!(
                bindings.serial != u64::MAX,
                "nested binding serial exhausted"
            );
        }
        let id = selected.program.identity();
        let effect = if matches!(step, TemporalStep::Pack | TemporalStep::Unpack)
            || self.state.bank.render_extent == self.state.bank.output_extent
        {
            "TAA2"
        } else {
            "TAA2U"
        };
        ensure!(
            id.effect == effect
                && id.technique_hash == 0x688111f6
                && id.relative_pass == step.recipe(),
            "SelectedShaderUnavailable: temporal effect/recipe selection"
        );
        let wh = if matches!(step, TemporalStep::Prepare | TemporalStep::Pack) {
            self.state.bank.render_extent
        } else {
            self.state.bank.output_extent
        };
        let groups = super::compute::ceil_groups([wh[0], wh[1], 1], step.tile())?;
        ensure!(
            id.workgroup == step.tile() && selected.input.groups == groups,
            "temporal dispatch grid/workgroup mismatch"
        );
        ensure!(
            selected.input.frame == frame.frame.segment.recording
                && selected.input.device_epoch == frame.frame.device_epoch,
            "GenerationChanged: temporal dispatch segment/device"
        );
        validate_selected(&selected, &wants, frame.frame.device_epoch)?;
        let cpu_binding = if step == TemporalStep::Resolve {
            let b = self
                .bindings
                .as_ref()
                .context("MissingPublication: actual last binder")?;
            Some(TemporalBindingPublication::new(
                b.serial,
                &self.state.constants_a.bytes,
                if read32(&self.state.constants_a.bytes, 0x48) == 0 {
                    PackedHistoryBinding::Unused
                } else {
                    b.packed_binding
                },
            )?)
        } else {
            None
        };
        // Retain every state owner BEFORE any command. The concrete program recorder retains the
        // actual selected pipeline, descriptors and views to the native completion fence too.
        frame.retain(rec)?;
        self.state.bank.retain(rec)?;
        (rec.retain)(self.nested.clone())?;
        for lease in self
            .state
            .tuple
            .leases()
            .chain(self.state.input.retained.iter().cloned())
        {
            (rec.retain)(lease)?;
        }
        if let Some(b) = &self.bindings {
            for lease in &b.owners {
                (rec.retain)(lease.clone())?;
            }
        }
        let proof = if let Some(publication) = &cpu_binding {
            TemporalConstants::Cached {
                a: &self.state.constants_a.bytes,
                publication,
            }
        } else {
            TemporalConstants::NotMain
        };
        let receipt = unsafe {
            selected.program.record_temporal(
                rec,
                &selected.input,
                current_mount,
                device,
                proof,
                if step == TemporalStep::Unpack {
                    self.state.constants_b.as_ref().context("missing B208")?
                } else {
                    &self.state.constants_a
                },
            )?
        };
        frame.state.committed_events.push(EventReceipt {
            segment: frame.frame.segment,
            site: step.site(),
            program: Some(id),
            selected_shader: Some(selected.program.clone()),
            raster_shader: None,
            accesses: selected.accesses,
            retained: vec![self.state.bank.clone(), self.nested.clone()],
        });
        self.cursor += 1;
        if step == TemporalStep::Sharpen {
            self.state.tuple.swap_triplets();
        }
        if step == TemporalStep::Unpack {
            bindings.outer_unpack(&self.nested)?;
        }
        Ok(receipt)
    }
    /// Record the owner9c==0 arm of062ED320: previous output root -> actual output88/58.
    /// No feedback bank, rotation or sequence update occurs. Real dependencies/contents come
    /// from the existing owner; allocation and a tracked layout are never treated as initialization.
    /// # Safety
    /// `proofs` were minted for this exact segment after both actual transfer dependencies,
    /// on the serialized native queue with no intervening users. Source is fully initialized.
    pub unsafe fn record_copy_transfer(
        &mut self,
        frame: &mut PostFrame,
        rec: &mut Recording<'_>,
        owner9c: u32,
        image_key: usize,
        destination: &TargetRef,
        proofs: [super::compute::Attested<super::compute::ImageReadiness>; 2],
    ) -> Result<()> {
        ensure!(
            owner9c == self.owner_event.owner9c,
            "GenerationChanged: copy owner9c capture"
        );
        use super::compute::{Contents, preflight_runs};
        use super::frame_contract::{AccessRange, AccessRole, ResourceAccess};
        ensure!(
            self.copy_only && !self.copy_recorded && self.cursor == 0 && owner9c == 0,
            "temporal transfer copy not selected/already encoded"
        );
        frame.check_recording(rec)?;
        ensure!(
            frame.temporal()?.native_mode == 6
                && frame.frame.device_epoch == self.owner_event.key.device_epoch
                && frame.frame.view_identity == self.owner_event.key.view_identity
                && frame.frame.segment.recording == self.owner_event.key.segment.recording
                && frame.frame.segment.ordinal >= self.owner_event.key.segment.ordinal,
            "GenerationChanged: temporal native selection/current CPU source event"
        );
        self.state.validate()?;
        let source = &self.state.bank.output_pair[self.state.read_index].storage;
        let wrapper = self
            .state
            .tuple
            .g
            .as_ref()
            .or(self.state.tuple.a.as_ref())
            .context("copy output88/58")?;
        ensure!(
            wrapper.same_range(destination),
            "GenerationChanged: transfer copy destination wrapper"
        );
        let sf = source.facts.fact();
        let df = destination.facts.fact();
        ensure!(
            sf.image != df.image
                && self
                    .state
                    .bank
                    .output_pair
                    .iter()
                    .all(|h| h.storage.facts.fact().image != df.image),
            "temporal copy destination aliases feedback history"
        );
        ensure!(
            !rec.dynamic_rendering && rec.command != vk::CommandBuffer::null(),
            "temporal copy inside rendering/no recorder"
        );
        ensure!(
            sf.view_format == df.view_format
                && (sf.extent.width, sf.extent.height, sf.extent.depth)
                    == (df.extent.width, df.extent.height, df.extent.depth),
            "temporal transfer format/extent mismatch"
        );
        let mut accesses = Vec::new();
        for (i, t) in [source, destination].into_iter().enumerate() {
            t.validate(frame.frame.device_epoch)?;
            let f = t.facts.fact();
            let p = proofs[i].fact();
            let layout = if i == 0 {
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL
            } else {
                vk::ImageLayout::TRANSFER_DST_OPTIMAL
            };
            let access = if i == 0 {
                vk::AccessFlags2::TRANSFER_READ
            } else {
                vk::AccessFlags2::TRANSFER_WRITE
            };
            let usage = if i == 0 {
                vk::ImageUsageFlags::TRANSFER_SRC
            } else {
                vk::ImageUsageFlags::TRANSFER_DST
            };
            ensure!(
                f.mips == 1
                    && f.layers == 1
                    && f.view_range.base_mip_level == 0
                    && f.view_range.base_array_layer == 0
                    && f.view_range.aspect_mask == vk::ImageAspectFlags::COLOR
                    && f.view_range.level_count == 1
                    && f.view_range.layer_count == 1
                    && f.samples == vk::SampleCountFlags::TYPE_1
                    && f.usage.contains(usage),
                "temporal copy image shape/usage"
            );
            ensure!(
                p.frame == frame.frame.segment.recording
                    && p.image == f.image
                    && p.allocation_generation == f.allocation_generation
                    && p.range.aspect_mask == f.view_range.aspect_mask
                    && p.range.base_mip_level == f.view_range.base_mip_level
                    && p.range.base_array_layer == f.view_range.base_array_layer
                    && p.range.level_count == 1
                    && p.range.layer_count == 1
                    && p.layout == layout
                    && p.stage.contains(vk::PipelineStageFlags2::COPY)
                    && p.access.contains(access),
                "GenerationChanged: temporal transfer exact owner dependency"
            );
            ensure!(
                i != 0 || p.contents == Contents::Initialized,
                "UninitializedRead: prior primary copy history"
            );
            let runs = sv_prim::startup_reader_chokes::tracked_runs(image_key, f.image)?;
            preflight_runs(
                &runs,
                (f.mips, f.layers),
                (
                    f.view_range.base_mip_level,
                    1,
                    f.view_range.base_array_layer,
                    1,
                ),
                layout,
            )?;
            accesses.push(ResourceAccess {
                range: AccessRange::Image {
                    image: f.image,
                    allocation_generation: f.allocation_generation,
                    range: f.view_range,
                },
                stage: vk::PipelineStageFlags2::COPY,
                original_path: None,
                slot: None,
                descriptor_binding: None,
                role: if i == 0 {
                    AccessRole::TransferRead
                } else {
                    AccessRole::TransferWrite
                },
                requires_initialized: i == 0,
            });
        }
        // Preflight is complete before retaining and recording. No read can touch unknown content.
        (rec.retain)(source.lease.clone())?;
        (rec.retain)(destination.lease.clone())?;
        let range = |t: &TargetRef| {
            let r = t.facts.fact().view_range;
            vk::ImageSubresourceLayers::default()
                .aspect_mask(r.aspect_mask)
                .mip_level(r.base_mip_level)
                .base_array_layer(r.base_array_layer)
                .layer_count(1)
        };
        let copies = [vk::ImageCopy::default()
            .src_subresource(range(source))
            .dst_subresource(range(destination))
            .extent(sf.extent)];
        unsafe {
            rec.device.cmd_copy_image(
                rec.command,
                sf.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                df.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &copies,
            )
        };
        frame.state.committed_events.push(EventReceipt {
            segment: frame.frame.segment,
            site: 0x062ED320,
            program: None,
            selected_shader: None,
            raster_shader: None,
            accesses,
            retained: vec![source.lease.clone(), destination.lease.clone()],
        });
        self.copy_recorded = true;
        Ok(())
    }

    /// Real recipe7 raster on the existing mounted/native-raster service. The helper validates
    /// exact current source/history/destination/A/configuration and records DrawAuto3.
    /// # Safety
    /// Same owner/queue/initialization and selected-configuration obligations as PreparedBlit::record.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn record_copy_raster(
        &mut self,
        frame: &mut PostFrame,
        rec: &mut Recording<'_>,
        owner9c: u32,
        raw_hdr: u8,
        destination: &TargetRef,
        prepared: Arc<super::temporal_blit::PreparedBlit>,
        config: &Arc<super::temporal_blit::SelectedRasterConfig>,
        readiness: &Arc<sv_effects::startup_effect_readiness::EffectReadiness>,
        mount: &super::compute::TemporalMount,
        device: &DeviceIdentity,
        proofs: &super::temporal_blit::BlitReadiness,
    ) -> Result<()> {
        ensure!(
            self.copy_only && !self.copy_recorded && self.cursor == 0,
            "temporal raster copy order"
        );
        frame.check_recording(rec)?;
        ensure!(
            owner9c == self.owner_event.owner9c
                && frame.temporal()?.native_mode == 6
                && frame.frame.device_epoch == self.owner_event.key.device_epoch
                && frame.frame.view_identity == self.owner_event.key.view_identity
                && frame.frame.segment.recording == self.owner_event.key.segment.recording
                && frame.frame.segment.ordinal >= self.owner_event.key.segment.ordinal,
            "GenerationChanged: raster copy CPU owner/view/mode capture"
        );
        let request = super::temporal_blit::BlitRequest::copy_only(
            &self.state,
            owner9c,
            raw_hdr,
            destination,
        )?;
        let result = unsafe {
            prepared.record(
                rec,
                frame.frame,
                &request,
                config,
                readiness,
                mount,
                device,
                proofs,
            )?
        };
        ensure!(
            result.identity.relative_recipe == super::temporal_blit::BlitRecipe::History,
            "copy shader recipe mismatch"
        );
        frame.state.committed_events.push(EventReceipt {
            segment: frame.frame.segment,
            site: 0x062ED320,
            program: None,
            selected_shader: None,
            raster_shader: Some(result.identity),
            accesses: result.accesses,
            retained: vec![self.state.bank.clone()],
        });
        self.copy_recorded = true;
        Ok(())
    }

    /// CPU normal tail occurs BEFORE outer unpack and exactly once, never on a copy-only call.
    /// Caller publishes returned modulo slot through the actual native scheduler CPU owner.
    pub fn normal_tail(
        &mut self,
        producer: &mut TemporalProducer,
        modulus: u32,
    ) -> Result<(u32, u64)> {
        ensure!(
            !self.copy_only && !self.normal_tail_done,
            "temporal normal tail on copy/duplicate"
        );
        ensure!(
            self.next_step().is_none_or(|s| s == TemporalStep::Unpack),
            "temporal normal tail before selected normal events"
        );
        let result = producer.normal_tail(
            self.state.bank.key,
            self.state.normal_sequence_before,
            modulus,
        )?;
        self.normal_tail_done = true;
        Ok(result)
    }
    /// Publish exactly seven original fields. Nested images remain separate leased publications.
    pub fn finish(self, frame: &mut PostFrame, result_capacity: &mut [u8]) -> Result<()> {
        ensure!(
            self.next_step().is_none(),
            "temporal selected chain incomplete"
        );
        ensure!(
            !self.copy_only || self.copy_recorded,
            "required copy-only producer absent"
        );
        ensure!(
            self.copy_only || self.normal_tail_done,
            "temporal normal tail absent"
        );
        self.state
            .tuple
            .write_initialized_guest_prefix(result_capacity)?;
        frame.state.scene = self.state.tuple.clone();
        frame.state.temporal_state = Some(self.state);
        Ok(())
    }
}
fn selected_steps(copy: u8, outer3e: u8, entity60: u8, sharpen98: u8) -> Vec<TemporalStep> {
    let mut out = Vec::new();
    if copy == 0 {
        out.extend([TemporalStep::Prepare, TemporalStep::Resolve]);
        if sharpen98 == 1 {
            out.push(TemporalStep::Sharpen);
        }
        if outer3e == 0 && entity60 == 1 {
            out.push(TemporalStep::Pack);
        }
    }
    if copy != 0 || outer3e == 1 {
        out.push(TemporalStep::Unpack);
    }
    out
}
fn read32(a: &[u8; 208], off: usize) -> u32 {
    u32::from_le_bytes(a[off..off + 4].try_into().expect("fixed A field"))
}

/// Pure preflight: every ACTUAL final emitted descriptor has exactly one source-selected join.
/// Side-record declarations pruned by the adapter are not manufactured requirements or resources.
fn validate_selected(
    selected: &SelectedCompute,
    wants: &[TemporalRequirement],
    epoch: u64,
) -> Result<()> {
    for r in selected.program.requirements() {
        let paths = selected
            .program
            .reflected_paths()
            .get(&r.planned.binding)
            .context("temporal native relocation path")?;
        let (_, snap) = selected
            .input
            .resources
            .iter()
            .find(|(k, _)| *k == r.key)
            .context("temporal selected resource absent")?;
        for path in paths {
            let matching: Vec<_> = wants.iter().filter(|w| w.path == *path).collect();
            ensure!(
                matching.len() == 1,
                "MissingPublication: exact temporal path {path:?} ({} sources)",
                matching.len()
            );
            match &matching[0].resource {
                ExpectedResource::Image(target) => {
                    target.validate(epoch)?;
                    let (
                        NativeBinding::Image {
                            image, view, lease, ..
                        },
                        ResourceOwner::Image { facts, .. },
                    ) = (&snap.binding, &snap.owner)
                    else {
                        anyhow::bail!("temporal path {path:?} not an image");
                    };
                    ensure!(
                        *image == target.facts.fact().image
                            && *view == target.facts.fact().view
                            && facts.fact().allocation_generation
                                == target.facts.fact().allocation_generation
                            && Arc::ptr_eq(lease, &target.lease),
                        "GenerationChanged: temporal source for {path:?}"
                    );
                }
                ExpectedResource::Constant(c) => {
                    let NativeBinding::Buffer {
                        buffer,
                        offset,
                        range,
                        ..
                    } = &snap.binding
                    else {
                        anyhow::bail!("temporal constants not buffer");
                    };
                    ensure!(
                        *buffer == c.slice.buffer
                            && *offset == c.slice.offset
                            && *range == 208
                            && c.slice.range == 208
                            && snap.access.reads()
                            && !snap.access.writes(),
                        "GenerationChanged: immutable temporal A/B208 binding"
                    );
                }
                ExpectedResource::Common(expected) => ensure!(
                    same_binding(expected, &snap.binding),
                    "GenerationChanged: actual common temporal publication {path:?}"
                ),
            }
        }
    }
    Ok(())
}
fn same_binding(a: &NativeBinding, b: &NativeBinding) -> bool {
    match (a, b) {
        (
            NativeBinding::Image {
                image: ai,
                view: av,
                lease: al,
                ..
            },
            NativeBinding::Image {
                image: bi,
                view: bv,
                lease: bl,
                ..
            },
        ) => ai == bi && av == bv && Arc::ptr_eq(al, bl),
        (
            NativeBinding::Buffer {
                buffer: ab,
                offset: ao,
                range: ar,
                lease: al,
                ..
            },
            NativeBinding::Buffer {
                buffer: bb,
                offset: bo,
                range: br,
                lease: bl,
                ..
            },
        ) => ab == bb && ao == bo && ar == br && Arc::ptr_eq(al, bl),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_recipe_and_workgroup_contract() {
        assert_eq!(
            [
                TemporalStep::Prepare,
                TemporalStep::Resolve,
                TemporalStep::Sharpen,
                TemporalStep::Pack,
                TemporalStep::Unpack
            ]
            .map(TemporalStep::recipe),
            [6, 0, 8, 1, 2]
        );
        assert_eq!(TemporalStep::Prepare.site(), 0x062eba61);
        assert_eq!(TemporalStep::Resolve.site(), 0x062ec649);
        assert_eq!(TemporalStep::Sharpen.site(), 0x062eca4e);
        assert_eq!(TemporalStep::Pack.tile(), [16, 16, 1]);
        assert_eq!(TemporalStep::Resolve.tile(), [8, 8, 1]);
    }
    #[test]
    fn original_raw_gate_sequence_matrix() {
        for copy in [0, 1, 7] {
            for outer in [0, 1, 2] {
                for entity in [0, 1, 2] {
                    for sharp in [0, 1, 2] {
                        let chain = selected_steps(copy, outer, entity, sharp);
                        assert_eq!(chain.contains(&TemporalStep::Prepare), copy == 0);
                        assert_eq!(chain.contains(&TemporalStep::Resolve), copy == 0);
                        assert_eq!(
                            chain.contains(&TemporalStep::Sharpen),
                            copy == 0 && sharp == 1
                        );
                        assert_eq!(
                            chain.contains(&TemporalStep::Pack),
                            copy == 0 && outer == 0 && entity == 1
                        );
                        assert_eq!(
                            chain.contains(&TemporalStep::Unpack),
                            copy != 0 || outer == 1
                        );
                        assert!(
                            !(chain.contains(&TemporalStep::Pack)
                                && chain.contains(&TemporalStep::Unpack))
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn uninitialized_last_binder_refuses() {
        assert!(NestedBindingOwner::default().state().is_err());
    }
    #[test]
    fn raw_a_lanes_are_not_normalized() {
        let mut a = [0u8; 208];
        a[0x60..0x64].copy_from_slice(&7u32.to_le_bytes());
        assert_eq!(read32(&a, 0x60), 7);
    }
}
