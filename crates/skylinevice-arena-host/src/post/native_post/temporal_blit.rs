//! Temporal raster helper 062EA5B0. The vslot16 recipe-7 arm samples the previous
//! output history; vslot8 selects a separate caller-supplied output conversion.
//! No guest context or pipeline is accepted. See temporal_access_evidence/SEQUENCE.md.

use super::compute::{ComputeDevice, ImageFacts, TemporalMount, view_comp};
use super::frame_contract::{
    AccessRange, AccessRole, ConstantPublication, FrameKey, ResourceAccess, TargetRef,
};
use super::producer_state::{TemporalFrameState, TemporalLifecycleKey};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use crate::startup_native_pass_slots::{link_graphics_pass, semantic_class};
use crate::startup_sv_pixel_binding::{self as policy, binder};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{ffi::c_void, ops::Range, ptr, sync::Arc};
use sv_prim::native_raster::record::{self, ColorTarget, Load, Scope};
use sv_prim::native_raster::{
    self as raster, DescriptorResource, DescriptorWrite, DrawCall, DrawSpec, ImageUse, Lease,
    NativeBinding, NativeDraw, RasterPipeline,
};
use sv_prim::startup_reader_chokes::{ImageRole, Recording};
use sv_prim::startup_reader_draws::{SlotKey, Table};
use sv_shader::temporal::DeviceIdentity;
use sv_shader::{Comp, DescKind, ImageDim, ResourcePath};

const TECHNIQUE: u32 = 0x688111F6;
const SOURCE_HASH: u32 = 0x19BA74BF;
const A_HASH: u32 = 0xE4EBDC92;
const NOISE_HASH: u32 = 0x12A7C75B;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BlitRecipe {
    Spatial = 5,
    History = 7,
    Dither = 9,
}

impl BlitRecipe {
    fn pixel(self) -> StagePin {
        match self {
            Self::Spatial => StagePin(
                1,
                6032,
                0x6e3b76b896edc8f4,
                "eb511a299af76d8d9c2bffd1709f44200f950f34e8db9eef8545cd3d3ce7615c",
                "03147444eb1372e0de64a9726050e970ec691e2699019deb18d083489a5e035e",
            ),
            Self::History => StagePin(
                1,
                6033,
                0xdffd2bb6e56ff171,
                "3a7ea5bfd42c9af3d69fd17e458bb36ed3c927ce88c4f8fcbb2a9c6acfca320b",
                "2008e09c55b05d1d6dc91b854e5d5a206acb4ca78a3af218e6a75eaaade941b6",
            ),
            Self::Dither => StagePin(
                1,
                6034,
                0x65a0d46317d11f62,
                "1793586fb5c986da7fd1f35488c65eb082176b0356f0447acad64767393c577a",
                "e25e434f0a7778bae82e16aaa3f350c62bf2d97202c8f1fc6358bbdc61813fcf",
            ),
        }
    }

    fn sampler(self) -> [u32; 4] {
        [
            146,
            16773120,
            if self == Self::History {
                105906176
            } else {
                173015040
            },
            0,
        ]
    }
}

fn output_recipe(
    sharpen: u8,
    raw_hdr: u8,
    source_format: u8,
    destination_format: u8,
) -> BlitRecipe {
    if sharpen == 1 && raw_hdr == 0 && source_format == 0x18 && destination_format == 0x1c {
        BlitRecipe::Dither
    } else {
        BlitRecipe::Spatial
    }
}

fn history_destination<'a, T>(owner88: Option<&'a T>, owner58: Option<&'a T>) -> Result<&'a T> {
    owner88
        .or(owner58)
        .context("MissingPublication: temporal raster destination owner88/58")
}

/// Registry format bytes (not VkFormat) read with the vslot8 argument publications.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutputSelector {
    pub sharpen99: u8,
    pub raw_hdr: u8,
    pub source_format: u8,
    pub destination_format: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Route {
    recipe: BlitRecipe,
    owner: TemporalLifecycleKey,
    effect: &'static str,
    raw_hdr: u8,
}

/// Immutable selected inputs. Only the two stock call families can construct one.
#[derive(Clone)]
pub(crate) struct BlitRequest {
    route: Route,
    copy_route9c: Option<u32>,
    output_selector: Option<OutputSelector>,
    source: TargetRef,
    destination: TargetRef,
    noise: Option<TargetRef>,
    a: ConstantPublication<208>,
    receiver: Lease,
}

impl BlitRequest {
    /// Select the destination wrapper publication before asking its owner for
    /// the exact attachment view; an arbitrary default sampled view is not enough.
    pub(crate) fn copy_wrapper(state: &TemporalFrameState) -> Result<&TargetRef> {
        history_destination(state.tuple.g.as_ref(), state.tuple.a.as_ref())
    }

    /// Recipe 7 at 062ED38B, not the owner9c==0 transfer arm. Select the sampled
    /// prior output history (owner298[read]), not owner278 or the feedback write.
    pub(crate) fn copy_only(
        state: &TemporalFrameState,
        owner9c: u32,
        raw_hdr: u8,
        destination: &TargetRef,
    ) -> Result<Self> {
        state.validate()?;
        ensure!(
            state.input.byte(0x3c) != 0 && owner9c != 0,
            "temporal recipe 7 not selected"
        );
        let wrapper = Self::copy_wrapper(state)?;
        ensure!(
            wrapper.backing_identity == destination.backing_identity
                && wrapper.same_range(destination),
            "GenerationChanged: recipe 7 destination is not the selected owner88/58 backing/range"
        );
        ensure!(
            state.bank.output_pair.iter().all(|history| {
                history.sampled.facts.fact().image != destination.facts.fact().image
            }),
            "temporal recipe 7 destination aliases the feedback bank"
        );
        Ok(Self {
            route: Self::route(state, BlitRecipe::History, raw_hdr),
            copy_route9c: Some(owner9c),
            output_selector: None,
            source: state.bank.output_pair[state.read_index].sampled.clone(),
            destination: destination.clone(),
            noise: None,
            a: state.constants_a.clone(),
            receiver: state.bank.clone(),
        })
    }

    /// The separate 062EA570 vslot8 call, not the temporal result tuple by default.
    /// # Safety
    /// The caller attests the actual caller-supplied source registry's sampled view,
    /// the actual destination wrapper's attachment view, their registry format bytes,
    /// the receiver's byte99, raw HDR selector, and current receiver A. For recipe 9,
    /// `noise` is the current sampled array at common semantic 12A7C75B, not a fallback.
    pub(crate) unsafe fn output(
        state: &TemporalFrameState,
        select: OutputSelector,
        source: &TargetRef,
        destination: &TargetRef,
        noise: Option<&TargetRef>,
    ) -> Result<Self> {
        state.validate()?;
        let recipe = output_recipe(
            select.sharpen99,
            select.raw_hdr,
            select.source_format,
            select.destination_format,
        );
        ensure!(
            noise.is_some() == (recipe == BlitRecipe::Dither),
            "recipe 9 alone requires the selected common noise array"
        );
        Ok(Self {
            route: Self::route(state, recipe, select.raw_hdr),
            copy_route9c: None,
            output_selector: Some(select),
            source: source.clone(),
            destination: destination.clone(),
            noise: noise.cloned(),
            a: state.constants_a.clone(),
            receiver: state.bank.clone(),
        })
    }

    fn route(state: &TemporalFrameState, recipe: BlitRecipe, raw_hdr: u8) -> Route {
        let effect = if state.bank.render_extent == state.bank.output_extent {
            "TAA2"
        } else {
            "TAA2U"
        };
        Route {
            recipe,
            owner: state.bank.key,
            effect,
            raw_hdr,
        }
    }

    pub(crate) fn recipe(&self) -> BlitRecipe {
        self.route.recipe
    }

    pub(crate) fn targets(&self) -> (&TargetRef, &TargetRef, Option<&TargetRef>) {
        (&self.source, &self.destination, self.noise.as_ref())
    }

    pub(crate) fn config_cell(&self) -> Result<usize> {
        self.route
            .owner
            .engine_owner
            .checked_add(0x2a8 + 16 * self.recipe() as usize + 8 * usize::from(self.route.raw_hdr))
            .context("temporal raster configuration cell overflow")
    }

    fn verify_current(&self, current: &Self) -> Result<()> {
        ensure!(
            self.route == current.route
                && Arc::ptr_eq(&self.receiver, &current.receiver)
                && self.copy_route9c == current.copy_route9c
                && self.output_selector == current.output_selector,
            "GenerationChanged: temporal raster receiver/selector"
        );
        ensure!(
            same_target(&self.source, &current.source),
            "GenerationChanged: temporal raster exact source"
        );
        ensure!(
            same_target(&self.destination, &current.destination),
            "GenerationChanged: temporal raster exact destination"
        );
        ensure!(
            match (&self.noise, &current.noise) {
                (None, None) => true,
                (Some(a), Some(b)) => same_target(a, b),
                _ => false,
            },
            "GenerationChanged: temporal raster exact noise source"
        );
        let (a, b) = (&self.a.slice, &current.a.slice);
        ensure!(
            self.a.bytes == current.a.bytes
                && a.buffer == b.buffer
                && a.offset == b.offset
                && a.range == b.range
                && a.generation == b.generation
                && a.cpu_ptr() == b.cpu_ptr()
                && Arc::ptr_eq(&a.lease, &b.lease),
            "GenerationChanged: temporal raster exact A208"
        );
        Ok(())
    }
}

fn same_target(a: &TargetRef, b: &TargetRef) -> bool {
    let (af, bf) = (a.facts.fact(), b.facts.fact());
    let (ac, bc) = (af.components, bf.components);
    a.same_range(b)
        && a.engine_view_identity == b.engine_view_identity
        && a.backing_identity == b.backing_identity
        && af.view == bf.view
        && af.view_format == bf.view_format
        && af.image_type == bf.image_type
        && af.view_type == bf.view_type
        && af.extent == bf.extent
        && af.mips == bf.mips
        && af.layers == bf.layers
        && af.samples == bf.samples
        && af.tiling == bf.tiling
        && af.usage == bf.usage
        && af.view_usage == bf.view_usage
        && (ac.r, ac.g, ac.b, ac.a) == (bc.r, bc.g, bc.b, bc.a)
        && Arc::ptr_eq(&a.lease, &b.lease)
}

/// Decoded state of the actual selected configuration. The mounted pass selects and
/// links shaders, but is not a substitute for the live render configuration at 062EA618.
pub(crate) struct RasterConfigFacts {
    pub cell: usize,
    pub identity: usize,
    pub publication: u64,
    pub technique_ordinal: usize,
    pub source_slot34a: u16,
    pub a_slot36a: u16,
    pub color_format: vk::Format,
    pub blend: vk::PipelineColorBlendAttachmentState,
    pub blend_constants: [f32; 4],
    pub raster: raster::Raster,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
    /// The existing scope supports preserving LOAD and explicit CLEAR, not discard.
    pub load: Load<vk::ClearColorValue>,
    pub owner: Lease,
}

pub(crate) struct SelectedRasterConfig {
    request: BlitRequest,
    facts: RasterConfigFacts,
}

impl SelectedRasterConfig {
    /// # Safety
    /// `facts` is a coherent, immutable snapshot of the actual cell/configuration,
    /// technique, semantic slots and effective engine draw state, not manufactured
    /// state or a pointer to a dummy context. `owner` retains this publication. Its
    /// full state must be representable by native_raster (fill, one sample, no logic
    /// op, no depth/stencil, no extra render targets; no unmodeled nondefault state).
    /// Attest the request's actual source, exact attachment view, current A and raw
    /// selectors as one draw. `load`, viewport and scissor must be its effective
    /// state; use `Load::Clear` only for an owner-proved clear, never as discard.
    pub(crate) unsafe fn attest(
        request: &BlitRequest,
        facts: RasterConfigFacts,
    ) -> Result<Arc<Self>> {
        ensure!(
            request.route.owner.engine_owner != 0
                && facts.cell == request.config_cell()?
                && facts.identity != 0
                && facts.publication != 0,
            "MissingPublication: exact temporal raster configuration"
        );
        ensure!(
            facts.source_slot34a != 0 && facts.a_slot36a != 0,
            "MissingPublication: temporal raster owner34A/36A slots"
        );
        ensure!(
            facts.color_format == request.destination.facts.fact().view_format,
            "GenerationChanged: temporal raster configuration/destination format"
        );
        Ok(Arc::new(Self {
            request: request.clone(),
            facts,
        }))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BlitIdentity {
    pub mount: TemporalMount,
    pub effect: &'static str,
    pub technique_ordinal: usize,
    pub relative_recipe: BlitRecipe,
    pub absolute_pass: usize,
    pub raw_hdr: u8,
    pub config_identity: usize,
    pub config_publication: u64,
    pub vs_code_sha256: String,
    pub ps_code_sha256: String,
    /// Framed raw technique/pass/side and stage data plus linked StageInput metadata.
    pub pass_data_sha256: String,
    pub device: DeviceIdentity,
}

struct SamplerOwner {
    device: ash::Device,
    handle: vk::Sampler,
    _device: Lease,
}
impl Drop for SamplerOwner {
    fn drop(&mut self) {
        // SAFETY: this is our handle, all recording leases have retired and the device is held.
        unsafe { self.device.destroy_sampler(self.handle, None) };
    }
}

pub(crate) struct PreparedBlit {
    identity: BlitIdentity,
    frame: FrameKey,
    request: BlitRequest,
    config: Arc<SelectedRasterConfig>,
    readiness: Arc<EffectReadiness>,
    draw: NativeDraw,
    scope: Scope,
    accesses: Vec<ResourceAccess>,
    image_key: usize,
    device: vk::Device,
    _device_owner: Lease, // drops after draw (which owns RasterPipeline) and the scope
}

/// Actual owner dependency receipts for this exact command segment, not tracker-only readiness.
pub(crate) struct BlitReadiness {
    pub frame: FrameKey,
    pub source: super::compute::Attested<super::compute::ImageReadiness>,
    pub noise: Option<super::compute::Attested<super::compute::ImageReadiness>>,
    pub destination: Option<super::compute::Attested<super::compute::ImageReadiness>>,
    pub constants: super::compute::Attested<super::compute::BufferOrdered>,
}
impl BlitReadiness {
    fn validate(
        &self,
        frame: FrameKey,
        request: &BlitRequest,
        load: Load<vk::ClearColorValue>,
    ) -> Result<()> {
        use super::compute::Contents;
        ensure!(
            self.frame == frame,
            "GenerationChanged: temporal raster dependency segment"
        );
        let check = |target: &TargetRef,
                     proof: &super::compute::ImageReadiness,
                     stage,
                     access|
         -> Result<()> {
            let f = target.facts.fact();
            let a = f.view_range;
            let b = proof.range;
            ensure!(
                proof.frame == frame.segment.recording
                    && proof.image == f.image
                    && proof.allocation_generation == f.allocation_generation
                    && (
                        a.aspect_mask,
                        a.base_mip_level,
                        a.level_count,
                        a.base_array_layer,
                        a.layer_count
                    ) == (
                        b.aspect_mask,
                        b.base_mip_level,
                        b.level_count,
                        b.base_array_layer,
                        b.layer_count
                    )
                    && proof.contents == Contents::Initialized
                    && proof.stage.contains(stage)
                    && proof.access.contains(access),
                "UninitializedRead: temporal raster exact owner dependency/coverage"
            );
            Ok(())
        };
        check(
            &request.source,
            self.source.fact(),
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        )?;
        match (&request.noise, &self.noise) {
            (Some(t), Some(p)) => check(
                t,
                p.fact(),
                vk::PipelineStageFlags2::FRAGMENT_SHADER,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
            )?,
            (None, None) => {}
            _ => bail!("temporal raster noise dependency absent/extra"),
        };
        if matches!(load, Load::Load) {
            check(
                &request.destination,
                self.destination
                    .as_ref()
                    .context("missing temporal raster LOAD dependency")?
                    .fact(),
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            )?;
        }
        let c = self.constants.fact();
        let a = &request.a.slice;
        ensure!(
            c.frame == frame.segment.recording
                && c.buffer == a.buffer
                && c.allocation_generation == a.generation
                && c.offset == a.offset
                && c.size == 208
                && c.stage.contains(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                && c.access.contains(vk::AccessFlags2::SHADER_STORAGE_READ),
            "GenerationChanged: real temporal raster A208 dependency"
        );
        Ok(())
    }
}

pub(crate) struct BlitReceipt {
    pub identity: BlitIdentity,
    pub frame: FrameKey,
    pub site: u32,
    pub accesses: Vec<ResourceAccess>,
}

impl PreparedBlit {
    /// Resource dependencies for this exact segment, before command emission.
    pub(crate) fn accesses(&self) -> &[ResourceAccess] {
        &self.accesses
    }

    /// Resolve the selected live FXDB row, link/relocate the actual VS and PS, create the
    /// native raster pipeline from the attested state, and prepare one Auto(3) draw.
    /// # Safety
    /// The caller provides the current live mount/readiness and same-generation semantic
    /// lookup and `(frame, device, device_id)`. The real graphics device and owner meet
    /// `RasterPipeline::create`'s Vulkan/feature/lifetime contract. `request.a` is the
    /// immutable producer-owned upload, with correct usage, readable mapped bytes and
    /// flush-before-submit. Any `scalar` value requested by the shared binder is from
    /// this exact draw's owner publication, not a raw console pointer or a guessed zero.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn prepare(
        request: BlitRequest,
        config: Arc<SelectedRasterConfig>,
        readiness: Arc<EffectReadiness>,
        mount: TemporalMount,
        frame: FrameKey,
        image_key: usize,
        device: &ComputeDevice,
        device_id: &DeviceIdentity,
        semantic: &mut dyn FnMut(u8, u32) -> u16,
        scalar: impl Fn(vk::ShaderStageFlags, u16) -> Option<u32>,
    ) -> Result<Self> {
        mount.validate(&readiness)?;
        ensure!(
            image_key != 0,
            "MissingPublication: mounted temporal raster member"
        );
        config.request.verify_current(&request)?;
        ensure!(
            frame.device_epoch != 0
                && request.route.owner.publication.device_epoch == frame.device_epoch
                && request.route.owner.view_identity == frame.view_identity
                && device.epoch == frame.device_epoch
                && device_id.epoch == device.epoch,
            "GenerationChanged: temporal raster configuration/view/device"
        );
        let a = &request.a.slice;
        ensure!(
            a.buffer != vk::Buffer::null() && a.range == 208 && a.generation != 0,
            "MissingPublication: temporal raster A208 upload"
        );
        // SAFETY: prepare requires the exact immutable, live ring publication.
        ensure!(
            unsafe { a.bytes() } == request.a.bytes.as_slice(),
            "GenerationChanged: A208 upload bytes"
        );

        let state = &config.facts;
        let recipe = request.recipe();
        let effect = readiness
            .effect(request.route.effect)
            .context("mounted temporal raster effect")?;
        let bytes = readiness.catalog().bytes();
        let technique = effect
            .techniques
            .get(state.technique_ordinal)
            .context("mounted temporal raster technique")?;
        let technique_name = bytes_at(bytes, &technique.name)?;
        ensure!(
            technique.ordinal == state.technique_ordinal
                && crate::startup_effect_db::name_hash(technique_name) == TECHNIQUE,
            "SelectedShaderUnavailable: temporal raster technique hash"
        );
        let pass = effect
            .pass(state.technique_ordinal, recipe as usize)
            .context("mounted temporal raster recipe")?;
        ensure!(
            pass.ordinal == technique.passes.start + recipe as usize,
            "temporal raster pass ordinal mismatch"
        );
        let PassStages::Graphics {
            vertex,
            fragment: Some(pixel),
            ..
        } = &pass.stages
        else {
            bail!("SelectedShaderUnavailable: temporal recipe is not a mounted VS/PS pass");
        };
        let mut data = Vec::new();
        frame_bytes(&mut data, technique_name);
        frame_bytes(&mut data, &technique.word.to_le_bytes());
        frame_bytes(&mut data, bytes_at(bytes, &pass.record)?);
        for index in pass.side_indices {
            frame_bytes(&mut data, &[index.unwrap_or(u8::MAX)]);
            if let Some(i) = index {
                let side = effect
                    .side_records
                    .get(usize::from(i))
                    .context("mounted raster side index")?;
                let range = match side {
                    SideSource::Inline(range) | SideSource::Shared { bytes: range, .. } => range,
                };
                frame_bytes(&mut data, bytes_at(bytes, range)?);
            }
        }
        let vs_code_sha256 = fingerprint(&readiness, &pass.stages, *vertex, VERTEX, &mut data)?;
        let ps_code_sha256 =
            fingerprint(&readiness, &pass.stages, *pixel, recipe.pixel(), &mut data)?;
        let identity = BlitIdentity {
            mount,
            effect: request.route.effect,
            technique_ordinal: state.technique_ordinal,
            relative_recipe: recipe,
            absolute_pass: pass.ordinal,
            raw_hdr: request.route.raw_hdr,
            config_identity: state.identity,
            config_publication: state.publication,
            vs_code_sha256,
            ps_code_sha256,
            pass_data_sha256: sha256(&data)?,
            device: device_id.clone(),
        };

        let slots = [
            semantic(semantic_class(Table::B), SOURCE_HASH),
            semantic(semantic_class(Table::F), A_HASH),
            if recipe == BlitRecipe::Dither {
                semantic(semantic_class(Table::B), NOISE_HASH)
            } else {
                0
            },
        ];
        ensure!(
            slots[0] == state.source_slot34a && slots[1] == state.a_slot36a,
            "GenerationChanged: owner34A/36A versus mounted semantic slots"
        );
        let link = link_graphics_pass(&readiness, effect, identity.effect, pass.ordinal, semantic)?;
        let lowered = binder::lower_pass(&readiness, &pass.stages, device.enabled)?;
        binder::check_vertex_inputs(&lowered, &[])?;
        let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
        // SAFETY: the actual physical device belongs to this live instance (prepare contract).
        unsafe {
            device.instance.get_physical_device_properties2(
                device.physical,
                &mut vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup),
            )
        };
        for stage in &lowered {
            policy::check_enabled_features(&stage.lowered, device.enabled)?;
            ensure!(
                stage.lowered.vertex_fetches.is_empty()
                    && stage.lowered.required_subgroup_size.is_none_or(|size| {
                        size == subgroup.subgroup_size
                            && subgroup.supported_stages.contains(stage.flags)
                    }),
                "SelectedShaderUnavailable: temporal raster vertex fetch/subgroup requirement"
            );
        }
        let programs: Vec<_> = lowered.iter().map(binder::LoweredStage::program).collect();
        let plan = binder::plan(
            &binder::PassUserData::from_link_bytes(link.user)?,
            &link.keys(),
            &programs,
        )?;
        let bindings = bind_sources(&plan, &programs, recipe, slots)?;
        let modules = binder::relocated_modules(&plan, &programs)?;
        let words = |flags| {
            modules
                .iter()
                .find(|(stage, _)| *stage == flags)
                .map(|(_, words)| words.as_slice())
                .context("temporal raster relocated stage")
        };
        let push = plan
            .push(scalar)?
            .into_iter()
            .map(|(stages, offset, bytes)| raster::PushConstants {
                stages,
                offset,
                bytes,
            })
            .collect();

        let (scope, mut accesses) = scope_for(&request, &config, device)?;
        let sampler_words = recipe.sampler();
        let sampler_params =
            sv_shader::reflect::SamplerDesc::from_words(sampler_words).params(false, false);
        let filter_linear = sampler_params.mag_filter == vk::Filter::LINEAR.as_raw()
            || sampler_params.min_filter == vk::Filter::LINEAR.as_raw()
            || sampler_params.mipmap_mode == vk::SamplerMipmapMode::LINEAR.as_raw();
        sampled(&request.source, device, false, filter_linear)?;
        if let Some(noise) = &request.noise {
            sampled(noise, device, true, false)?;
        }
        let sampler = Arc::new(SamplerOwner {
            device: device.device.clone(),
            handle: binder::static_sampler(&device.device, sampler_words)?,
            _device: device.owner.clone(),
        });
        let mut layouts = Vec::new();
        let mut descriptors = Vec::new();
        for (binding, source, path) in bindings {
            layouts.push(raster::LayoutBinding {
                binding: binding.binding,
                ty: binding.ty,
                count: 1,
                stages: binding.stages,
            });
            let (resource, handle) = match source {
                BindSource::Source | BindSource::Noise => {
                    let target = if source == BindSource::Source {
                        &request.source
                    } else {
                        request
                            .noise
                            .as_ref()
                            .context("missing temporal raster noise")?
                    };
                    accesses.push(image_access(
                        target,
                        vk::PipelineStageFlags2::FRAGMENT_SHADER,
                        AccessRole::SampledRead,
                        Some(path),
                        binding.slot,
                        Some(binding.binding),
                        true,
                    ));
                    (
                        DescriptorResource::Image {
                            binding: target.descriptor_binding(),
                            layout_use: ImageUse::Sampled,
                        },
                        vk::Sampler::null(),
                    )
                }
                BindSource::A => {
                    accesses.push(ResourceAccess {
                        range: AccessRange::Buffer {
                            buffer: a.buffer,
                            allocation_generation: a.generation,
                            offset: a.offset,
                            length: a.range,
                        },
                        stage: vk::PipelineStageFlags2::FRAGMENT_SHADER,
                        slot: binding.slot,
                        original_path: Some(path),
                        descriptor_binding: Some(binding.binding),
                        role: AccessRole::StorageRead,
                        requires_initialized: true,
                    });
                    (
                        DescriptorResource::Buffer(a.buffer_slice()),
                        vk::Sampler::null(),
                    )
                }
                BindSource::Sampler => {
                    (DescriptorResource::Sampler(sampler.clone()), sampler.handle)
                }
            };
            descriptors.push(DescriptorWrite {
                set: 0,
                binding: binding.binding,
                ty: binding.ty,
                sampler: handle,
                resource,
            });
        }
        // SAFETY: exact mounted, feature-checked and relocated shaders; real selected state;
        // prepare's device contract and retained owner meet native_raster requirements.
        let pipeline = unsafe {
            RasterPipeline::create(
                &device.device,
                &raster::PipelineDesc {
                    vertex: raster::ShaderStage {
                        spirv: words(vk::ShaderStageFlags::VERTEX)?,
                        entry: c"main",
                    },
                    fragment: Some(raster::ShaderStage {
                        spirv: words(vk::ShaderStageFlags::FRAGMENT)?,
                        entry: c"main",
                    }),
                    vertex_bindings: &[],
                    vertex_attributes: &[],
                    topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                    primitive_restart: false,
                    color_formats: &[state.color_format],
                    blend: &[state.blend],
                    blend_constants: state.blend_constants,
                    depth_stencil: None,
                    raster: state.raster,
                    set_layouts: &[&layouts],
                    push_ranges: &plan.push_ranges(),
                    caps: raster::DeviceCaps::new(&device.limits, &device.core_features),
                },
            )
        }?;
        let draw = pipeline.prepare(DrawSpec {
            vertex: vec![],
            index: None,
            descriptors,
            push,
            call: DrawCall::Auto {
                vertex_count: 3,
                first_vertex: 0,
                instances: 1,
            },
            viewport: state.viewport,
            scissor: state.scissor,
            leases: vec![
                state.owner.clone(),
                request.receiver.clone(),
                a.lease.clone(),
                readiness.clone(),
            ],
        })?;
        Ok(Self {
            identity,
            frame,
            request,
            config,
            readiness,
            draw,
            scope,
            accesses,
            image_key,
            device: device.device.handle(),
            _device_owner: device.owner.clone(),
        })
    }

    /// # Safety
    /// Pass the actual CURRENT selection/configuration/mount/device, on the same
    /// graphics queue and exact `frame.segment`, outside any render scope. The
    /// owner attests initialized source/noise (and destination for LOAD), visibility,
    /// all image and constant dependencies and no memory alias with the target.
    /// The tracker under `image_key` reflects those writers and queue dependencies;
    /// a layout entry or a lease alone is not initialization. On a recorder error,
    /// the enclosing segment may contain commands and cannot be treated as untouched.
    /// A STORE receipt alone does not prove full coverage with the selected viewport,
    /// scissor and write mask; a later consumer must use the owner's coverage proof.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn record(
        self: Arc<Self>,
        rec: &mut Recording<'_>,
        frame: FrameKey,
        current: &BlitRequest,
        config: &Arc<SelectedRasterConfig>,
        readiness: &Arc<EffectReadiness>,
        mount: &TemporalMount,
        device: &DeviceIdentity,
        proofs: &BlitReadiness,
    ) -> Result<BlitReceipt> {
        ensure!(
            self.frame == frame
                && rec.key == Some(frame.segment.recording)
                && rec.device.handle() == self.device
                && !rec.dynamic_rendering
                && self.identity.device == *device,
            "GenerationChanged: temporal raster command segment/device or render scope already open"
        );
        // This immutable readiness Arc owns ALL the hashed bytes. Matching it and the
        // current mount/publication is stronger than rehashing a stale prepared row.
        ensure!(
            Arc::ptr_eq(&self.readiness, readiness)
                && self.identity.mount == *mount
                && Arc::ptr_eq(&self.config, config),
            "GenerationChanged: temporal raster mount/configuration"
        );
        self.request.verify_current(current)?;
        proofs.validate(frame, current, self.config.facts.load)?;
        (rec.retain)(self.clone())?;
        // SAFETY: exact selected bindings and owner dependencies, above; Scope owns the pass.
        unsafe {
            record::record(
                rec,
                self.image_key,
                &self.draw,
                &self.scope,
                &[self.config.facts.color_format],
                None,
            )
        }?;
        Ok(BlitReceipt {
            identity: self.identity.clone(),
            frame,
            site: 0x062EA942,
            accesses: self.accesses.clone(),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BindSource {
    Source,
    A,
    Noise,
    Sampler,
}

fn bind_sources<'a>(
    plan: &'a binder::BindPlan,
    programs: &[binder::StageProgram<'_>],
    recipe: BlitRecipe,
    slots: [u16; 3],
) -> Result<Vec<(&'a binder::PlannedBinding, BindSource, ResourcePath)>> {
    let mut output = Vec::new();
    for p in programs {
        let stage = plan.stage(p.flags)?;
        for d in &p.lowered.descriptors {
            let binding = stage
                .remap
                .iter()
                .find_map(|&(old, new)| (old == d.binding).then_some(new))
                .and_then(|id| plan.bindings.iter().find(|b| b.binding == id))
                .context("temporal raster missing relocated descriptor")?;
            ensure!(
                p.flags == vk::ShaderStageFlags::FRAGMENT && !d.writable,
                "temporal raster unexpected stage or writable descriptor"
            );
            let path = &d.source;
            let sample = |arrayed| DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed,
                ms: false,
                comp: Comp::Float,
            };
            let (source, slot) = if *path == ResourcePath::user(2, 0) && d.kind == sample(false) {
                (BindSource::Source, Some((Table::B, slots[0])))
            } else if path.user_sgpr == 2
                && path.chain.as_slice() == [(0x20, false)]
                && path.byte == 0
                && !path.dynamic
                && d.kind == DescKind::StorageBuffer
            {
                (BindSource::A, Some((Table::F, slots[1])))
            } else if recipe == BlitRecipe::Dither
                && *path == ResourcePath::user(0, 0x200)
                && d.kind == sample(true)
            {
                (BindSource::Noise, Some((Table::B, slots[2])))
            } else if d.kind
                == (DescKind::Sampler {
                    static_words: Some(recipe.sampler()),
                })
                && binding.immutable == Some(recipe.sampler())
            {
                (BindSource::Sampler, None)
            } else {
                bail!(
                    "SelectedShaderUnavailable: unexpected temporal raster binding {path:?} {:?}",
                    d.kind
                );
            };
            match (slot, binding.slot) {
                (Some((table, raw)), Some(key))
                    if raw != 0 && key.table == table && key.slot == (raw >> 2) & 0x7ff => {}
                (None, None) => {}
                _ => bail!("GenerationChanged: temporal raster linked slot for {path:?}"),
            }
            ensure!(
                !output.iter().any(
                    |(b, s, _): &(&binder::PlannedBinding, BindSource, ResourcePath)| b.binding
                        == binding.binding
                        || *s == source
                ),
                "duplicate temporal raster binding/source"
            );
            output.push((binding, source, path.clone()));
        }
    }
    ensure!(
        output.len() == plan.bindings.len()
            && output.len() == if recipe == BlitRecipe::Dither { 4 } else { 3 },
        "SelectedShaderUnavailable: incomplete temporal raster descriptor contract"
    );
    Ok(output)
}

fn image_access(
    t: &TargetRef,
    stage: vk::PipelineStageFlags2,
    role: AccessRole,
    original_path: Option<ResourcePath>,
    slot: Option<SlotKey>,
    descriptor_binding: Option<u32>,
    requires_initialized: bool,
) -> ResourceAccess {
    let f = t.facts.fact();
    ResourceAccess {
        range: AccessRange::Image {
            image: f.image,
            allocation_generation: f.allocation_generation,
            range: f.view_range,
        },
        stage,
        original_path,
        slot,
        descriptor_binding,
        role,
        requires_initialized,
    }
}

fn format_features(device: &ComputeDevice, f: &ImageFacts) -> Result<vk::FormatFeatureFlags> {
    // SAFETY: prepare verifies the live device identity; its owner supplies the live physical device.
    let properties = unsafe {
        device
            .instance
            .get_physical_device_format_properties(device.physical, f.view_format)
    };
    match f.tiling {
        vk::ImageTiling::OPTIMAL => Ok(properties.optimal_tiling_features),
        vk::ImageTiling::LINEAR => Ok(properties.linear_tiling_features),
        _ => bail!("temporal raster unsupported image tiling"),
    }
}

fn image_kind(
    target: &TargetRef,
    epoch: u64,
    arrayed: bool,
    usage: vk::ImageUsageFlags,
) -> Result<()> {
    target.validate(epoch)?;
    let f = target.facts.fact();
    let view_type = if arrayed {
        vk::ImageViewType::TYPE_2D_ARRAY
    } else {
        vk::ImageViewType::TYPE_2D
    };
    ensure!(
        f.allocation_generation != 0
            && f.image_type == vk::ImageType::TYPE_2D
            && f.view_type == view_type
            && f.samples == vk::SampleCountFlags::TYPE_1
            && f.view_range.aspect_mask == vk::ImageAspectFlags::COLOR
            && f.usage.contains(usage)
            && f.view_usage.contains(usage)
            && view_comp(f.view_format, f.view_range.aspect_mask) == Some(Comp::Float),
        "temporal raster incompatible image shape/usage/format: {:?}",
        f.view
    );
    Ok(())
}

fn sampled(t: &TargetRef, device: &ComputeDevice, arrayed: bool, linear: bool) -> Result<()> {
    image_kind(t, device.epoch, arrayed, vk::ImageUsageFlags::SAMPLED)?;
    let mut required = vk::FormatFeatureFlags::SAMPLED_IMAGE;
    if linear {
        required |= vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR;
    }
    ensure!(
        format_features(device, t.facts.fact())?.contains(required),
        "temporal raster sampled view format lacks {required:?}"
    );
    Ok(())
}

fn no_feedback(destination: vk::Image, samples: impl IntoIterator<Item = vk::Image>) -> Result<()> {
    ensure!(
        samples.into_iter().all(|sample| sample != destination),
        "temporal raster attachment feedback (including aliases)"
    );
    Ok(())
}

fn scope_for(
    request: &BlitRequest,
    config: &SelectedRasterConfig,
    device: &ComputeDevice,
) -> Result<(Scope, Vec<ResourceAccess>)> {
    let dest = &request.destination;
    let f = dest.facts.fact();
    no_feedback(
        f.image,
        std::iter::once(request.source.facts.fact().image)
            .chain(request.noise.iter().map(|t| t.facts.fact().image)),
    )?;
    image_kind(
        dest,
        device.epoch,
        false,
        vk::ImageUsageFlags::COLOR_ATTACHMENT,
    )?;
    let c = f.components;
    ensure!(
        f.mips == 1
            && f.layers == 1
            && [c.r, c.g, c.b, c.a]
                .iter()
                .all(|&x| x == vk::ComponentSwizzle::IDENTITY),
        "temporal raster destination must be one mip/layer with an identity attachment view"
    );
    let state = &config.facts;
    let mut required = vk::FormatFeatureFlags::COLOR_ATTACHMENT;
    if state.blend.blend_enable != vk::FALSE {
        required |= vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND;
    }
    ensure!(
        format_features(device, f)?.contains(required),
        "temporal raster destination lacks {required:?}"
    );
    let extent = vk::Extent2D {
        width: f.extent.width,
        height: f.extent.height,
    };
    let mut binding = dest.descriptor_binding();
    if let NativeBinding::Image { role, .. } = &mut binding {
        *role = ImageRole::Color;
    }
    let scope = Scope {
        colors: vec![Some(ColorTarget {
            binding,
            load: state.load,
        })],
        depth: None,
        extent,
    };
    scope.validate(&[state.color_format], None)?;
    let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
    let mut access = Vec::new();
    if matches!(state.load, Load::Load) {
        access.push(image_access(
            dest,
            stage,
            AccessRole::AttachmentLoad,
            None,
            None,
            None,
            true,
        ));
    }
    access.push(image_access(
        dest,
        stage,
        AccessRole::AttachmentStore,
        None,
        None,
        None,
        false,
    ));
    Ok((scope, access))
}

// Reference source pins, not local shader payloads: selected-post/source-identities.tsv
// (including VS303) and temporal_access_evidence/gpu/raster-fingerprints.json.
struct StagePin(u8, u32, u64, &'static str, &'static str);
const VERTEX: StagePin = StagePin(
    0,
    303,
    0xe3551e90bc4958a3,
    "2c37fcd07ad861060f14553d9ebd829ba9c0b1090bf6c9a09802e60b3b24fcf1",
    "3d4d131ceece1624869f52d6f780fb0df595e792cab5e2c3d4cb816ad363aead",
);

fn fingerprint(
    ready: &EffectReadiness,
    pass: &PassStages,
    id: StageId,
    pin: StagePin,
    data: &mut Vec<u8>,
) -> Result<String> {
    let stage = ready
        .stage(id)
        .context("mounted temporal raster source stage")?;
    let input = sv_shader::fxdb::pass_stage_input(ready, pass, id)?;
    let bytes = ready.catalog().bytes();
    let wrapper_sha = sha256(bytes_at(bytes, &stage.wrapper)?)?;
    let code_sha = sha256(input.code)?;
    ensure!(
        (
            id.family,
            id.ordinal,
            stage.key,
            wrapper_sha.as_str(),
            code_sha.as_str()
        ) == (pin.0, pin.1, pin.2, pin.3, pin.4),
        "SelectedShaderUnavailable: temporal raster stage {}-{} code {code_sha} wrapper {wrapper_sha}",
        id.family,
        id.ordinal
    );
    frame_bytes(data, wrapper_sha.as_bytes());
    frame_bytes(data, bytes_at(bytes, &stage.metadata)?);
    frame_bytes(data, bytes_at(bytes, &stage.extension)?);
    frame_bytes(
        data,
        sv_shader::temporal::metadata_sha256(&input).as_bytes(),
    );
    Ok(code_sha)
}

fn bytes_at<'a>(bytes: &'a [u8], range: &Range<usize>) -> Result<&'a [u8]> {
    bytes
        .get(range.clone())
        .context("temporal raster range outside mounted member")
}
fn frame_bytes(to: &mut Vec<u8>, bytes: &[u8]) {
    to.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    to.extend_from_slice(bytes);
}

// This arena module is Windows-only. Use the OS SHA-256 without a dependency/manifest edit.
#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptHash(
        algorithm: *mut c_void,
        secret: *const u8,
        secret_size: u32,
        input: *const u8,
        input_size: u32,
        output: *mut u8,
        output_size: u32,
    ) -> i32;
}
fn sha256(bytes: &[u8]) -> Result<String> {
    const BCRYPT_SHA256_ALG_HANDLE: usize = 0x41;
    let mut digest = [0u8; 32];
    // SAFETY: documented CNG pseudo-handle, no secret, checked lengths, fixed output buffer.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE as *mut c_void,
            ptr::null(),
            0,
            bytes.as_ptr(),
            u32::try_from(bytes.len())?,
            digest.as_mut_ptr(),
            32,
        )
    };
    ensure!(
        status >= 0,
        "temporal raster BCryptHash failed: {status:#x}"
    );
    Ok(digest.into_iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn selector_compares_raw_bytes_not_truthiness() {
        assert_eq!(output_recipe(1, 0, 0x18, 0x1c), BlitRecipe::Dither);
        for (sharpen, hdr, src, dst) in [
            (0, 0, 0x18, 0x1c),
            (2, 0, 0x18, 0x1c),
            (1, 1, 0x18, 0x1c),
            (1, 2, 0x18, 0x1c),
            (1, 0, 0x1c, 0x18),
            (1, 0, 0x18, 0x18),
            (1, 0, 0x1c, 0x1c),
        ] {
            assert_eq!(output_recipe(sharpen, hdr, src, dst), BlitRecipe::Spatial);
        }
        assert_ne!(BlitRecipe::History.sampler(), BlitRecipe::Dither.sampler());
    }

    #[test]
    fn copy_destination_prefers_override_and_refuses_absence() {
        assert_eq!(
            *history_destination(Some(&0x88), Some(&0x58)).unwrap(),
            0x88
        );
        assert_eq!(*history_destination(None, Some(&0x58)).unwrap(), 0x58);
        assert!(history_destination::<u32>(None, None).is_err());
    }

    #[test]
    fn feedback_checks_backing_image_not_view_identity() {
        let image = vk::Image::from_raw(1);
        let other = vk::Image::from_raw(2);
        assert!(no_feedback(image, [other]).is_ok());
        assert!(no_feedback(image, [image]).is_err());
        assert!(no_feedback(image, [other, image]).is_err());
    }

    #[test]
    fn readiness_digest_uses_sha256_and_frames_data() {
        assert_eq!(
            sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let (mut a, mut b) = (Vec::new(), Vec::new());
        frame_bytes(&mut a, b"a");
        frame_bytes(&mut a, b"bc");
        frame_bytes(&mut b, b"ab");
        frame_bytes(&mut b, b"c");
        assert_ne!(sha256(&a).unwrap(), sha256(&b).unwrap());
    }
}
