//! Explicit mounted-FXDB -> native raster bridge. No guest renderer context.
//! Lower/build off the draw path; snapshot material/camera slots before prepare.
//! This service installs no title hooks and is not a live-world witness.

use super::{
    pipeline_key::{AttachSig, FixedStateIds, GeometryStage, GfxPipelineKey, PassVariantId},
    title_mem::TitleMemory,
    world_item::{ClassicVertexInput, GeometryPacket},
    world_material::{MaterialPlan, MaterialState},
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_native_pass_slots::{NativePassLink, native_pass_link};
use crate::startup_state_registry as state;
use crate::startup_sv_pixel_binding::{self as policy, binder};
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use ash::vk::Handle;
use ash::{Device, vk};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use sv_prim::bind_tables::{
    FrameRing,
    constants::UserDataShadow,
    resolve::{self, Resolution, SlotResolver},
    table::Snapshot,
};
use sv_prim::native_raster::{
    self as raster, BufferSlice, DescriptorResource, DescriptorWrite, DrawSpec, Lease,
    NativeBinding, RasterPipeline,
};
use sv_prim::startup_reader_draws::{SlotKey, SlotView};

/// Enabled features and limits of this logical device, not physical support alone.
/// `owner` must keep the actual device alive (an Arc<Device> clone is not sufficient).
pub(crate) struct DeviceInput {
    pub device: Device,
    pub instance: ash::Instance,
    pub physical: vk::PhysicalDevice,
    pub epoch: u64,
    pub owner: Lease,
    pub enabled: EnabledShaderFeatures,
    pub caps: raster::DeviceCaps,
    pub samplers: state::SamplerCaps,
}

/// Caller supplies the selected technique, not a TLS-derived selector.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Technique {
    pub index: u8,
    pub pass: u8,
}

/// IDs index the shared engine interners; none is a hardware register word.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FixedInput {
    pub raster: u16,
    pub depth: u16,
    pub color: u16,
    pub stencil_reference: u32,
    /// Four channel bits per target, slot zero in the low nibble.
    pub write_mask: u32,
    pub blend_constants: [f32; 4],
}

/// Pure seam over shared state tables. Production uses the existing registry.
pub(crate) trait FixedTables {
    fn raster(&self, id: u16) -> Result<state::RasterState>;
    fn depth(&self, id: u16) -> Result<state::DepthStencilState>;
    fn color(&self, id: u16) -> Result<state::ColorBlendState>;
}

/// Construct only while the title's CPU interner tables are live and synchronized.
pub(crate) struct TitleFixedTables {
    image: usize,
}
impl TitleFixedTables {
    /// # Safety
    /// `image` and all CPU interner key arrays must be live and externally synchronized.
    pub(crate) unsafe fn new(image: usize) -> Self {
        Self { image }
    }
}
impl FixedTables for TitleFixedTables {
    fn raster(&self, id: u16) -> Result<state::RasterState> {
        // SAFETY: established by new; no renderer object is read.
        unsafe { state::raster_state(self.image, u32::from(id)) }?
            .context("world raster: raster ID not live")
    }
    fn depth(&self, id: u16) -> Result<state::DepthStencilState> {
        // SAFETY: established by new.
        unsafe { state::depth_state(self.image, u32::from(id)) }?
            .context("world raster: depth ID not live")
    }
    fn color(&self, id: u16) -> Result<state::ColorBlendState> {
        // SAFETY: established by new.
        unsafe { state::color_state(self.image, u32::from(id)) }?
            .context("world raster: color ID not live")
    }
}

/// Default context-free resource route. No legacy resolver receives an invented ctx.
pub(crate) struct NativeSlots {
    pub image: usize,
}
impl SlotResolver for NativeSlots {
    fn owner_view(&self, _: SlotKey, _: usize) -> Option<SlotView> {
        None
    }
    fn record(&self, _: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        crate::startup_reader_chokes::resolve_binding(self.image, record)
    }
    fn inline(
        &self,
        _: SlotKey,
        buffer: &sv_prim::startup_ctx_inline_buffer::InlineBuffer,
    ) -> Result<Option<NativeBinding>> {
        crate::startup_reader_chokes::resolve_inline(self.image, buffer).map(Some)
    }
}

/// Native owner of materialized samplers. A descriptor leases this Arc through completion.
struct Samplers {
    device: Device,
    handles: Vec<vk::Sampler>,
    _device: Lease,
}
impl Drop for Samplers {
    fn drop(&mut self) {
        // SAFETY: only owned handles; recordings retain this owner until their fence.
        for &s in &self.handles {
            unsafe { self.device.destroy_sampler(s, None) };
        }
    }
}
#[derive(Clone)]
pub(crate) struct SamplerBank {
    owner: Arc<Samplers>,
    image: usize,
    epoch: u64,
    specs: Vec<state::SamplerSpec>,
}
impl SamplerBank {
    /// Snapshot published specs once under the existing registry lock, then create
    /// equivalent mutable descriptor samplers. Does not borrow registry Vk handles.
    pub(crate) fn capture(device: &DeviceInput, image: usize) -> Result<Self> {
        let specs = state::sampler_specs(image)?;
        let mut owner = Samplers {
            device: device.device.clone(),
            handles: vec![],
            _device: device.owner.clone(),
        };
        for spec in &specs {
            owner.handles.push(state::create_sampler(
                &device.device,
                &device.samplers,
                spec,
            )?);
        }
        Ok(Self {
            owner: Arc::new(owner),
            image,
            epoch: device.epoch,
            specs,
        })
    }
}

/// Typed range/index -> native buffer. Never decode a packed console pointer.
#[derive(Clone)]
pub(crate) struct InlineRoot {
    pub range: usize,
    pub index: u8,
    pub binding: NativeBinding,
}

/// An authored declaration is checked against the exact mounted VS fetches before use.
pub(crate) struct AuthoredLayout<'a> {
    pub flags: u8,
    pub words: &'a [u32],
    pub strides: &'a [u32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ResourceSource {
    Slot(SlotKey),
    Inline(usize, u8),
    Static([u32; 4]),
    Bank,
    Count,
}

pub(crate) struct WorldPass {
    image: usize,
    readiness: Arc<EffectReadiness>,
    link: Arc<NativePassLink>,
    pass: usize,
    effect: usize,
    ordinal: usize,
    technique: Technique,
    stages: Vec<binder::LoweredStage>,
    plan: binder::BindPlan,
    sources: Vec<ResourceSource>,
    modules: Vec<(vk::ShaderStageFlags, Vec<u32>)>,
    device_epoch: u64,
    device_handle: u64,
}

impl WorldPass {
    /// Lower and relocate a mounted, linked classic graphics pass off the draw path.
    pub(crate) fn lower(
        image: usize,
        material: &MaterialPlan<Arc<EffectReadiness>>,
        technique: Technique,
        device: &DeviceInput,
    ) -> Result<Self> {
        ensure!(
            device.epoch != 0,
            "world raster: missing native device epoch"
        );
        let entry = material
            .readiness
            .effect(material.name)
            .context("world raster: effect not mounted")?;
        ensure!(
            entry.ordinal == material.effect_ordinal,
            "world raster: effect ordinal mismatch"
        );
        let pass = entry
            .pass(usize::from(technique.index), usize::from(technique.pass))
            .context("world raster: technique/pass absent")?;
        ensure!(
            pass.ordinal == material.pass_ordinal,
            "world raster: technique selects another pass"
        );
        ensure!(
            matches!(pass.stages, PassStages::Graphics { .. }),
            "world raster: compute/unlowered pass outside classic raster"
        );
        require_mounted_identity(image, material)?;
        let link = native_pass_link(image, material.pass)?
            .context("world raster: no native FXDB pass link")?;
        ensure!(
            link.effect == material.name
                && link.ordinal == material.pass_ordinal
                && link.misses.is_empty(),
            "world raster: incomplete/mismatched FXDB link"
        );
        let stages = binder::lower_pass(&material.readiness, &pass.stages, device.enabled)?;
        check_stages(&stages, device.enabled)?;
        let mut subgroups = vk::PhysicalDeviceSubgroupProperties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroups);
        // SAFETY: DeviceInput carries the physical device used to create its logical device.
        unsafe {
            device
                .instance
                .get_physical_device_properties2(device.physical, &mut properties)
        };
        for stage in &stages {
            ensure!(
                stage
                    .lowered
                    .required_subgroup_size
                    .is_none_or(|size| size == subgroups.subgroup_size),
                "world raster: required subgroup size differs from the device default; explicit stage-size control is not supplied"
            );
        }
        if stages.iter().any(|s| {
            s.lowered.descriptors.iter().any(|d| {
                matches!(
                    d.kind,
                    sv_shader::DescKind::Sampler {
                        static_words: Some(_)
                    }
                )
            })
        }) {
            for stage in &stages {
                check_static_compare(&stage.lowered.spirv)?;
            }
        }
        let user = binder::PassUserData::from_link_bytes(link.user)?;
        let programs: Vec<_> = stages.iter().map(binder::LoweredStage::program).collect();
        let plan = binder::plan(&user, &link.keys(), &programs)?;
        let sources = descriptor_sources(&plan, &user, &programs)?;
        let modules = binder::relocated_modules(&plan, &programs)?;
        Ok(Self {
            image,
            readiness: material.readiness.clone(),
            link,
            pass: material.pass,
            effect: material.effect_ordinal,
            ordinal: material.pass_ordinal,
            technique,
            stages,
            plan,
            sources,
            modules,
            device_epoch: device.epoch,
            device_handle: device.device.handle().as_raw(),
        })
    }

    fn validate_material(
        &self,
        material: &MaterialPlan<Arc<EffectReadiness>>,
        state: &MaterialState,
    ) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.readiness, &material.readiness)
                && self.pass == material.pass
                && self.effect == material.effect_ordinal
                && self.ordinal == material.pass_ordinal,
            "world raster: material/readiness publication mismatch"
        );
        require_mounted_identity(self.image, material)?;
        let current = native_pass_link(self.image, self.pass)?
            .context("world raster: pass link withdrawn")?;
        ensure!(
            Arc::ptr_eq(&current, &self.link),
            "world raster: pass link publication changed"
        );
        let bound = state
            .pass
            .context("world raster: material not applied or invalidated")?;
        ensure!(
            bound.pass == self.pass
                && bound.effect_ordinal == self.effect
                && bound.pass_ordinal == self.ordinal,
            "world raster: bound material mismatch"
        );
        Ok(())
    }

    fn check_vertex(
        &self,
        input: &ClassicVertexInput<'_>,
        authored: &AuthoredLayout<'_>,
    ) -> Result<()> {
        let entry = self
            .readiness
            .effects()
            .iter()
            .find(|e| e.ordinal == self.effect)
            .context("world raster: mounted effect disappeared")?;
        let pass = entry
            .pass(self.technique.index as usize, self.technique.pass as usize)
            .context("world raster: mounted pass disappeared")?;
        let vertex = self
            .stages
            .iter()
            .find(|s| s.flags == vk::ShaderStageFlags::VERTEX)
            .context("world raster: no classic vertex stage")?;
        ensure!(
            !vertex.lowered.vertex_fetches.is_empty() && !input.attributes.is_empty(),
            "world raster: no-input/raw vertex route is outside classic raster"
        );
        // Inspect engine formats BEFORE the common mapper: 16/1A must never be
        // silently substituted by a wider format or a physical-support-only guess.
        let PassStages::Graphics { vertex: id, .. } = pass.stages else {
            bail!("world raster: not graphics")
        };
        let stage = self
            .readiness
            .stage(id)
            .context("world raster: vertex header absent")?;
        let extension = self
            .readiness
            .catalog()
            .bytes()
            .get(stage.extension.clone())
            .context("world raster: extension outside catalog")?;
        let slots = sv_shader::fetch::resolve_slots(&vertex.lowered.vertex_fetches, extension)?;
        let attrs = sv_shader::fetch::authored_attributes(
            &slots,
            authored.flags,
            authored.words,
            authored.strides,
        )?;
        for a in &attrs {
            check_engine_format(a.engine_format)?;
        }
        let expected = crate::startup_reader_pipelines::authored_vertex_inputs(
            &self.readiness,
            &pass.stages,
            &vertex.lowered,
            authored.flags,
            authored.words,
            authored.strides,
        )?;
        ensure!(
            expected.len() == input.attributes.len(),
            "world raster: vertex attribute count differs from mounted fetches"
        );
        for a in expected {
            ensure!(
                input
                    .attributes
                    .iter()
                    .any(|b| (b.location, b.binding, b.format, b.offset)
                        == (a.location, a.binding, a.format, a.offset)),
                "world raster: authored vertex attribute mismatch at {}",
                a.location
            );
            let binding = input
                .bindings
                .iter()
                .find(|b| b.description.binding == a.binding)
                .context("world raster: authored binding absent")?;
            ensure!(
                binding.description.stride == a.stride
                    && binding.description.input_rate == vk::VertexInputRate::VERTEX,
                "world raster: authored stride/rate mismatch"
            );
        }
        check_vertex_span(input)?;
        binder::check_vertex_inputs(&self.stages, input.attributes)
    }
}

fn require_mounted_identity(
    image: usize,
    material: &MaterialPlan<Arc<EffectReadiness>>,
) -> Result<()> {
    let (effect_name, effect_ready) =
        crate::startup_output::startup_row180_passtables::owned_effect_readiness(
            image,
            material.effect,
        )
        .context("world raster: material effect publication withdrawn")?;
    ensure!(
        effect_name == material.name && Arc::ptr_eq(&effect_ready, &material.readiness),
        "world raster: material effect address/readiness mismatch"
    );
    let (name, ready, effect, ordinal) =
        crate::startup_output::startup_row180_passtables::native_pass_identity(
            image,
            material.pass,
        )
        .context("world raster: pass publication withdrawn")?;
    ensure!(
        image == material.image
            && name == material.name
            && Arc::ptr_eq(&ready, &material.readiness)
            && effect == material.effect_ordinal
            && ordinal == material.pass_ordinal,
        "world raster: mounted pass/readiness generation changed"
    );
    Ok(())
}

fn check_attachment_features(
    colors: &[vk::Format],
    depth: Option<vk::Format>,
    blends: &[vk::PipelineColorBlendAttachmentState],
    properties: impl Fn(vk::Format) -> vk::FormatFeatureFlags,
) -> Result<()> {
    ensure!(
        colors.len() == blends.len(),
        "world raster: blend/target count mismatch"
    );
    for (format, blend) in colors.iter().zip(blends) {
        if *format == vk::Format::UNDEFINED {
            ensure!(
                blend.blend_enable == vk::FALSE,
                "world raster: blending on absent target"
            );
            continue;
        }
        let flags = properties(*format);
        ensure!(
            flags.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT),
            "world raster: color attachment format unsupported"
        );
        ensure!(
            blend.blend_enable == vk::FALSE
                || flags.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND),
            "world raster: color attachment format cannot blend"
        );
    }
    if let Some(format) = depth {
        ensure!(
            properties(format).contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT),
            "world raster: depth attachment format unsupported"
        );
    }
    Ok(())
}

fn check_vertex_span(input: &ClassicVertexInput<'_>) -> Result<()> {
    let bytes = u64::from(input.source.count)
        .checked_mul(u64::from(input.source.stride))
        .context("world raster: vertex span overflow")?;
    ensure!(bytes != 0, "world raster: empty source vertex span");
    for binding in input.bindings {
        ensure!(
            binding.description.stride == u32::from(input.source.stride) && binding.range >= bytes,
            "world raster: binding stride/range does not cover title count*stride"
        );
    }
    Ok(())
}

fn check_engine_format(format: u8) -> Result<()> {
    ensure!(
        !matches!(format, 0x16 | 0x1A),
        "world raster: engine vertex format {format:#x} requires an unproved enabled-feature/format contract"
    );
    Ok(())
}

fn check_stages(stages: &[binder::LoweredStage], enabled: EnabledShaderFeatures) -> Result<()> {
    ensure!(
        stages
            .iter()
            .filter(|s| s.flags == vk::ShaderStageFlags::VERTEX)
            .count()
            == 1,
        "world raster: expected exactly one classic VS"
    );
    for stage in stages {
        ensure!(
            stage.flags == vk::ShaderStageFlags::VERTEX
                || stage.flags == vk::ShaderStageFlags::FRAGMENT,
            "world raster: mesh/NGG/raw/compute stage not classic"
        );
        ensure!(
            stage.lowered.stage
                == if stage.flags == vk::ShaderStageFlags::VERTEX {
                    sv_shader::Stage::Vertex
                } else {
                    sv_shader::Stage::Pixel
                },
            "world raster: lowered stage does not match classic stage"
        );
        policy::check_enabled_features(&stage.lowered, enabled)?;
        policy::check_lowered_rasterization(&stage.lowered, vk::SampleCountFlags::TYPE_1)?;
    }
    Ok(())
}

fn descriptor_sources(
    plan: &binder::BindPlan,
    user: &binder::PassUserData,
    stages: &[binder::StageProgram<'_>],
) -> Result<Vec<ResourceSource>> {
    let mut permitted_claims = Vec::new();
    let mut out = Vec::new();
    for binding in &plan.bindings {
        let source = match &binding.source {
            binder::Source::Block { .. } => ResourceSource::Slot(
                binding
                    .slot
                    .context("world raster: planned block has no SlotKey")?,
            ),
            binder::Source::StaticSampler(words) => ResourceSource::Static(*words),
            binder::Source::GlobalSamplers => ResourceSource::Bank,
            binder::Source::GlobalSamplerCount => ResourceSource::Count,
            binder::Source::CaptureImageBank => bail!("meshlet capture is a compute-only material owner"),
            binder::Source::CascadeRippleImages(_) | binder::Source::CascadePixelImages(_) | binder::Source::CascadePixelSamplers(_) | binder::Source::CascadeMeshImage => bail!("cascade image belongs to the skinned mesh pass"),
            binder::Source::MaterialImageBank => bail!("world raster cannot supply the depth material image bank"),
            binder::Source::ShadowMeshImages => bail!("VS5146 requires the cascade mesh recorder"),
            binder::Source::FourLayerImageBank { .. } => bail!("world raster cannot supply the four-layer terrain image banks"),
            binder::Source::TerrainIndirection | binder::Source::TerrainFeedback =>
                bail!("world raster cannot supply terrain indirection or feedback views"),
            binder::Source::ModelImageBank | binder::Source::ModelCubeImageBank(_) => bail!("world raster cannot supply the model material image banks"),
            binder::Source::ProxyImageBank | binder::Source::ProxyFlatImageBank(_) | binder::Source::GrassImageBank(_) =>
                bail!("world raster cannot supply the proxy material image banks"),
            // e3ff (91105b38) classifies the reflected inline root as InlineBuffer; before it was an
            // Owner. Both resolve through the same typed inline-range reflection below.
            binder::Source::Owner(_) | binder::Source::InlineBuffer { .. } => {
                let mut found = None;
                for (p, s) in plan.stages.iter().zip(stages) {
                    for &(old, new) in &p.remap {
                        if new != binding.binding {
                            continue;
                        }
                        let d = s
                            .lowered
                            .descriptors
                            .iter()
                            .find(|d| d.binding == old)
                            .context("world raster: missing original inline reflection")?;
                        ensure!(
                            d.source.chain.as_slice() == [(u32::MAX - 1, false)]
                                && d.source.byte == 0
                                && !d.source.dynamic
                                && matches!(
                                    binding.ty,
                                    vk::DescriptorType::STORAGE_BUFFER
                                        | vk::DescriptorType::UNIFORM_BUFFER
                                ),
                            "world raster: unserved owner binding {}: {:?}",
                            binding.binding,
                            d.source
                        );
                        let k = d.source.user_sgpr;
                        let mut ranges = user.inline.iter().enumerate().filter_map(|(range, r)| {
                            r.and_then(|(first, count)| {
                                let first = u16::from(first);
                                (k >= first
                                    && (k - first) % 2 == 0
                                    && (k - first) / 2 < u16::from(count))
                                .then(|| (range, ((k - first) / 2) as u8))
                            })
                        });
                        let root = ranges
                            .next()
                            .context("world raster: inline root outside typed ranges")?;
                        ensure!(
                            ranges.next().is_none() && found.is_none_or(|v| v == root),
                            "world raster: ambiguous inline root"
                        );
                        found = Some(root);
                    }
                }
                let (range, index) = found.context("world raster: no inline reflection owner")?;
                // Claims are labelled by ORIGINAL binding and stage, not relocated binding.
                for p in &plan.stages {
                    for &(old, new) in &p.remap {
                        if new == binding.binding {
                            permitted_claims.push((p.flags, format!("binding {old}:")));
                        }
                    }
                }
                ResourceSource::Inline(range, index)
            }
        };
        out.push(source);
    }
    // Strides are supplied explicitly through the typed scalar map below; all
    // other extra fields remain refusals. Inline claims are tied to reflection above.
    for (stage, claim) in &plan.owner_claims {
        ensure!(
            claim.starts_with("push stride ")
                || permitted_claims
                    .iter()
                    .any(|(s, p)| s == stage && claim.starts_with(p)),
            "world raster: unserved {claim}"
        );
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct VertexSignature {
    bindings: Vec<(u32, u32, i32)>,
    attributes: Vec<(u32, u32, i32, u32)>,
}
fn vertex_signature(input: &ClassicVertexInput<'_>) -> VertexSignature {
    VertexSignature {
        bindings: input
            .bindings
            .iter()
            .map(|b| {
                (
                    b.description.binding,
                    b.description.stride,
                    b.description.input_rate.as_raw(),
                )
            })
            .collect(),
        attributes: input
            .attributes
            .iter()
            .map(|a| (a.location, a.binding, a.format.as_raw(), a.offset))
            .collect(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CacheKey {
    engine: GfxPipelineKey,
    device_epoch: u64,
    device: u64,
    readiness: usize,
    link: usize,
    vertex: VertexSignature,
    raster: state::RasterState,
    depth: state::DepthStencilState,
    color: state::ColorBlendState,
    write_mask: u32,
    stencil: u32,
    blend: [u32; 4],
}

struct BuiltPipeline {
    device: vk::Device,
    pipeline: Arc<RasterPipeline>,
    /// Static samplers are equivalent mutable descriptors, not omitted immutable bindings.
    static_samplers: HashMap<u32, Arc<Samplers>>,
    readiness: Arc<EffectReadiness>,
    link: Arc<NativePassLink>,
    _device: Lease,
}

/// Rust-owned pipeline/material scope; no global title-address resource cache.
/// Drop on device retirement; prepared draws keep their own old-epoch leases.
#[derive(Default)]
pub(crate) struct WorldRaster {
    pipelines: HashMap<CacheKey, Arc<BuiltPipeline>>,
    order: VecDeque<CacheKey>,
}
const MAX_PIPELINES: usize = 4096;

pub(crate) struct DrawInputs<'a> {
    pub material: &'a MaterialPlan<Arc<EffectReadiness>>,
    pub state: &'a MaterialState,
    pub fixed: FixedInput,
    pub slots: &'a Snapshot,
    pub scalars: &'a UserDataShadow,
    /// Explicit non-user stride fields, keyed by (stage, absolute push dword).
    pub strides: &'a [(vk::ShaderStageFlags, u16, u32)],
    pub inline: &'a [InlineRoot],
    pub samplers: Option<&'a SamplerBank>,
    pub geometry: &'a GeometryPacket,
    pub vertex: ClassicVertexInput<'a>,
    pub authored: AuthoredLayout<'a>,
    pub viewport: [f32; 6],
    pub scissor: [i32; 4],
    pub targets: raster::record::Scope,
}

pub(crate) struct PreparedWorld {
    pub submission: super::submission::SubmissionState,
}
impl WorldRaster {
    /// Build/cache a pipeline and prepare one geometry packet. Call off the hot draw
    /// path when a pipeline miss is possible; no GPU command is recorded here.
    /// # Safety
    /// DeviceInput describes actual enabled device state and keeps it alive. Title
    /// memory/CPU pending spans are live during this call. Indexed vertex values
    /// fit every supplied stream. All targets/resources belong to this device.
    pub(crate) unsafe fn prepare(
        &mut self,
        device: &DeviceInput,
        pass: &WorldPass,
        image: usize,
        tables: &dyn FixedTables,
        resolver: &dyn SlotResolver,
        memory: &dyn TitleMemory,
        ring: &mut FrameRing,
        inputs: DrawInputs<'_>,
    ) -> Result<PreparedWorld> {
        ensure!(
            pass.device_epoch == device.epoch
                && pass.device_handle == device.device.handle().as_raw(),
            "world raster: lowered pass belongs to another device epoch"
        );
        ensure!(
            pass.image == image,
            "world raster: image namespace mismatch"
        );
        pass.validate_material(inputs.material, inputs.state)?;
        check_fixed_selection(inputs.state, inputs.fixed)?;
        pass.check_vertex(&inputs.vertex, &inputs.authored)?;
        ensure!(
            inputs.vertex.source == inputs.geometry.vertex_source,
            "world raster: vertex publication generation mismatch"
        );
        for attribute in inputs.vertex.attributes {
            // SAFETY: DeviceInput's instance/physical identity and lifetime are
            // part of this method's explicit device-owner contract.
            let properties = unsafe {
                device
                    .instance
                    .get_physical_device_format_properties(device.physical, attribute.format)
            };
            ensure!(
                properties
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::VERTEX_BUFFER),
                "world raster: {:?} lacks VERTEX_BUFFER format support",
                attribute.format
            );
        }
        let r = tables.raster(inputs.fixed.raster)?;
        let d = tables.depth(inputs.fixed.depth)?;
        let c = tables.color(inputs.fixed.color)?;
        let (colors, depth) = target_formats(&inputs.targets)?;
        let (blend, depth_state, raster_state) =
            decode_fixed(r, d, c, inputs.fixed, &colors, depth)?;
        check_attachment_features(&colors, depth, &blend, |format| {
            // SAFETY: physical device belongs to this DeviceInput. Native target images are optimal tiled.
            unsafe {
                device
                    .instance
                    .get_physical_device_format_properties(device.physical, format)
            }
            .optimal_tiling_features
        })?;
        if pass.plan.bindings.iter().any(|b| {
            matches!(
                b.ty,
                vk::DescriptorType::UNIFORM_TEXEL_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER
            )
        }) {
            // The shared texel provider uses the startup device; never pair it with another device.
            binder::sampler_device(&device.device)
                .context("world raster: texel provider device mismatch")?;
        }
        let key = cache_key(device, pass, &inputs, r, d, c, &colors, depth)?;
        let built = if let Some(built) = self.pipelines.get(&key) {
            built.clone()
        } else {
            let bindings: Vec<_> = inputs
                .vertex
                .bindings
                .iter()
                .map(|b| b.description)
                .collect();
            let layouts: Vec<_> = pass
                .plan
                .bindings
                .iter()
                .zip(&pass.sources)
                .map(|(b, s)| raster::LayoutBinding {
                    binding: b.binding,
                    ty: b.ty,
                    count: if *s == ResourceSource::Bank {
                        state::SAMPLER_SLOTS
                    } else {
                        1
                    },
                    stages: b.stages,
                })
                .collect();
            let sets: Vec<&[raster::LayoutBinding]> = if layouts.is_empty() {
                vec![]
            } else {
                vec![&layouts]
            };
            let ranges = pass.plan.push_ranges();
            let vertex = &pass
                .modules
                .iter()
                .find(|(s, _)| *s == vk::ShaderStageFlags::VERTEX)
                .context("world raster: no relocated VS")?
                .1;
            let fragment = pass
                .modules
                .iter()
                .find(|(s, _)| *s == vk::ShaderStageFlags::FRAGMENT)
                .map(|(_, code)| raster::ShaderStage {
                    spirv: code,
                    entry: c"main",
                });
            // SAFETY: forwarded caller contract; all program bindings/push offsets relocated.
            let pipeline = unsafe {
                RasterPipeline::create(
                    &device.device,
                    &raster::PipelineDesc {
                        vertex: raster::ShaderStage {
                            spirv: vertex,
                            entry: c"main",
                        },
                        fragment,
                        vertex_bindings: &bindings,
                        vertex_attributes: inputs.vertex.attributes,
                        topology: GeometryPacket::TOPOLOGY,
                        primitive_restart: false,
                        color_formats: &colors,
                        blend: &blend,
                        blend_constants: inputs.fixed.blend_constants,
                        depth_stencil: depth_state,
                        raster: raster_state,
                        set_layouts: &sets,
                        push_ranges: &ranges,
                        caps: device.caps,
                    },
                )
            }?;
            let mut static_samplers = HashMap::new();
            for (b, s) in pass.plan.bindings.iter().zip(&pass.sources) {
                if let ResourceSource::Static(words) = s {
                    let immutable = b.immutable_sampler().with_context(|| {
                        format!("world raster: static binding {} has no immutable sampler", b.binding)
                    })?;
                    ensure!(
                        b.immutable == Some(*words),
                        "world raster: static sampler words differ from source at binding {}",
                        b.binding
                    );
                    check_static_sampler(*words, &device.samplers)?;
                    let sampler = immutable.create(&device.device, device.samplers.anisotropy)?;
                    static_samplers.insert(
                        b.binding,
                        Arc::new(Samplers {
                            device: device.device.clone(),
                            handles: vec![sampler],
                            _device: device.owner.clone(),
                        }),
                    );
                }
            }
            let built = Arc::new(BuiltPipeline {
                device: device.device.handle(),
                pipeline,
                static_samplers,
                readiness: pass.readiness.clone(),
                link: pass.link.clone(),
                _device: device.owner.clone(),
            });
            if self.pipelines.len() >= MAX_PIPELINES {
                if let Some(old) = self.order.pop_front() {
                    self.pipelines.remove(&old);
                }
            }
            self.order.push_back(key.clone());
            self.pipelines.insert(key, built.clone());
            built
        };
        let (viewport, scissor) = crate::startup_reader_pipelines::rectangles(
            inputs.viewport,
            inputs.scissor,
            inputs.targets.extent,
        )?;
        let push = push_constants(&pass.plan, inputs.scalars, inputs.strides)?;
        let descriptors = descriptor_writes(pass, &built, &inputs, resolver, memory, ring)?;
        let mut spec = DrawSpec {
            vertex: vec![],
            index: None,
            descriptors,
            push,
            call: raster::DrawCall::Indexed {
                index_count: inputs.geometry.index_count,
                first_index: 0,
                vertex_offset: 0,
                instances: 1,
            },
            viewport,
            scissor,
            leases: vec![built.clone(), built.readiness.clone(), built.link.clone()],
        };
        if let Some(bank) = inputs.samplers {
            spec.leases.push(bank.owner.clone());
        }
        inputs.geometry.fill_draw_spec(&inputs.vertex, &mut spec)?;
        // Complete contract validation now, not a synthetic success returned to a hook.
        built.pipeline.prepare(spec.clone())?;
        Ok(PreparedWorld {
            submission: super::submission::SubmissionState {
                image_key: image,
                pipeline: built.pipeline.clone(),
                template: spec,
                scope: inputs.targets,
                index_source: Some(super::draw_ops::IndexSource::Bound),
                expansion: super::prim_table::Expansion::None,
            },
        })
    }
    pub(crate) fn retire(&mut self) {
        self.pipelines.clear();
        self.order.clear();
    }
}

fn check_fixed_selection(material: &MaterialState, fixed: FixedInput) -> Result<()> {
    ensure!(
        material.fixed.raster.map(u16::from) == Some(fixed.raster)
            && material.fixed.depth == Some(fixed.depth)
            && material.fixed.color == Some(fixed.color)
            && material.fixed.stencil == Some(fixed.stencil_reference),
        "world raster: missing/mismatched committed fixed IDs/reference"
    );
    ensure!(
        fixed.blend_constants.iter().all(|v| v.is_finite()),
        "world raster: nonfinite blend constants"
    );
    Ok(())
}

fn check_static_compare(spirv: &[u32]) -> Result<()> {
    ensure!(spirv.len() >= 5, "world raster: missing SPIR-V header");
    let mut at = 5;
    while at < spirv.len() {
        let n = (spirv[at] >> 16) as usize;
        ensure!(
            n != 0 && n <= spirv.len() - at,
            "world raster: malformed SPIR-V"
        );
        ensure!(
            !matches!(
                spirv[at] & 0xFFFF,
                89 | 90 | 93 | 94 | 97 | 307 | 308 | 311 | 312 | 315
            ),
            "world raster: static sampler comparison-use contract is unproved"
        );
        at += n;
    }
    Ok(())
}

fn check_static_sampler(words: [u32; 4], caps: &state::SamplerCaps) -> Result<()> {
    let p = sv_shader::reflect::SamplerDesc::from_words(words).params(false, false);
    ensure!(
        p.mip_lod_bias.is_finite() && p.mip_lod_bias.abs() <= caps.max_lod_bias,
        "world raster: static sampler LOD bias exceeds enabled device limit"
    );
    ensure!(
        !p.address
            .contains(&vk::SamplerAddressMode::MIRROR_CLAMP_TO_EDGE.as_raw())
            || caps.mirror_clamp,
        "world raster: static sampler requires samplerMirrorClampToEdge"
    );
    Ok(())
}

fn target_formats(scope: &raster::record::Scope) -> Result<(Vec<vk::Format>, Option<vk::Format>)> {
    let format = |b: &NativeBinding| -> Result<vk::Format> {
        match b {
            NativeBinding::Image { format, .. } => Ok(*format),
            _ => bail!("world raster: target is not an image"),
        }
    };
    ensure!(
        scope.colors.len() <= 8 && scope.extent.width != 0 && scope.extent.height != 0,
        "world raster: invalid target scope"
    );
    let colors = scope
        .colors
        .iter()
        .map(|t| {
            t.as_ref()
                .map_or(Ok(vk::Format::UNDEFINED), |t| format(&t.binding))
        })
        .collect::<Result<Vec<_>>>()?;
    let depth = scope
        .depth
        .as_ref()
        .map(|t| format(&t.binding))
        .transpose()?;
    Ok((colors, depth))
}

fn decode_fixed(
    r: state::RasterState,
    d: state::DepthStencilState,
    c: state::ColorBlendState,
    input: FixedInput,
    colors: &[vk::Format],
    depth: Option<vk::Format>,
) -> Result<(
    Vec<vk::PipelineColorBlendAttachmentState>,
    Option<raster::DepthStencil>,
    raster::Raster,
)> {
    ensure!(
        r.polygon_mode == vk::PolygonMode::FILL
            && !r.depth_clamp
            && !r.conservative && !r.overestimate
            && r.opaque_flags == 0,
        "world raster: unsupported raster key state"
    );
    ensure!(
        !d.depth_bounds && d.opaque == [0; 4],
        "world raster: unsupported depth key state"
    );
    ensure!(
        c.opaque_head == 0,
        "world raster: unresolved color key flags"
    );
    let blend = colors
        .iter()
        .enumerate()
        .map(|(i, format)| {
            let mask = if *format == vk::Format::UNDEFINED {
                0
            } else {
                u32::from(c.masks[i]) & ((input.write_mask >> (4 * i)) & 15)
            };
            let state = vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::from_raw(mask));
            (if *format == vk::Format::UNDEFINED {
                None
            } else {
                c.blends[i]
            })
            .map_or(state, |b| {
                state
                    .blend_enable(true)
                    .src_color_blend_factor(b.color.src)
                    .dst_color_blend_factor(b.color.dst)
                    .color_blend_op(b.color.op)
                    .src_alpha_blend_factor(b.alpha.src)
                    .dst_alpha_blend_factor(b.alpha.dst)
                    .alpha_blend_op(b.alpha.op)
            })
        })
        .collect();
    ensure!(
        depth.is_some() || (!d.depth_test && !d.depth_write && !d.stencil_test),
        "world raster: required depth/stencil attachment absent"
    );
    let vk_depth = d.to_vk()?;
    let depth = depth.map(|format| raster::DepthStencil {
        format,
        depth_test: d.depth_test,
        depth_write: d.depth_write,
        depth_compare: d.depth_compare,
        stencil: d.stencil_test.then_some(raster::StencilState {
            front: vk_depth.front.reference(input.stencil_reference),
            back: vk_depth.back.reference(input.stencil_reference),
        }),
    });
    let bias = r.bias_enabled().then_some(raster::DepthBias {
        constant: f32::from_bits(r.bias_constant_bits),
        slope: f32::from_bits(r.bias_slope_bits),
        clamp: f32::from_bits(r.bias_clamp_bits),
    });
    Ok((
        blend,
        depth,
        raster::Raster {
            cull: r.cull_mode,
            front_face: r.front_face,
            depth_bias: bias,
        },
    ))
}

fn cache_key(
    device: &DeviceInput,
    pass: &WorldPass,
    input: &DrawInputs<'_>,
    r: state::RasterState,
    d: state::DepthStencilState,
    c: state::ColorBlendState,
    colors: &[vk::Format],
    depth: Option<vk::Format>,
) -> Result<CacheKey> {
    let mut attach = AttachSig {
        depth,
        stencil: matches!(
            depth,
            Some(
                vk::Format::D32_SFLOAT_S8_UINT
                    | vk::Format::D24_UNORM_S8_UINT
                    | vk::Format::D16_UNORM_S8_UINT
                    | vk::Format::S8_UINT
            )
        ),
        samples: vk::SampleCountFlags::TYPE_1,
        ..Default::default()
    };
    for (out, format) in attach.color.iter_mut().zip(colors) {
        *out = (*format != vk::Format::UNDEFINED).then_some(*format);
    }
    let engine = GfxPipelineKey {
        program: PassVariantId {
            effect: pass.pass,
            technique: pass.technique.index,
            row: u16::try_from(pass.ordinal)
                .context("world raster: pass ordinal outside cache identity")?,
            pass: pass.technique.pass,
        },
        variation: pass.technique.pass,
        geometry: GeometryStage::Vertex,
        vertex_decl: input.vertex.source.declaration,
        topology: GeometryPacket::TOPOLOGY,
        fixed: FixedStateIds {
            raster: input.fixed.raster,
            depth_stencil: input.fixed.depth,
            blend: input.fixed.color,
            color_mask: 0,
        },
        attach,
    };
    Ok(CacheKey {
        engine,
        device_epoch: device.epoch,
        device: device.device.handle().as_raw(),
        readiness: Arc::as_ptr(&pass.readiness) as usize,
        link: Arc::as_ptr(&pass.link) as usize,
        vertex: vertex_signature(&input.vertex),
        raster: r,
        depth: d,
        color: c,
        write_mask: input.fixed.write_mask,
        stencil: input.fixed.stencil_reference,
        blend: input.fixed.blend_constants.map(f32::to_bits),
    })
}

fn push_constants(
    plan: &binder::BindPlan,
    scalars: &UserDataShadow,
    strides: &[(vk::ShaderStageFlags, u16, u32)],
) -> Result<Vec<raster::PushConstants>> {
    for (i, (stage, at, _)) in strides.iter().enumerate() {
        ensure!(
            !strides[..i].iter().any(|(s, a, _)| s == stage && a == at),
            "world raster: duplicate typed stride"
        );
        ensure!(
            plan.stages
                .iter()
                .any(|s| s.flags == *stage && s.strides.iter().any(|(_, a)| a == &u32::from(*at))),
            "world raster: supplied stride is not reflected"
        );
    }
    plan.push(|stage, at| {
        if plan
            .stages
            .iter()
            .any(|s| s.flags == stage && s.strides.iter().any(|(_, a)| *a == u32::from(at)))
        {
            strides
                .iter()
                .find(|(s, a, _)| *s == stage && *a == at)
                .map(|(_, _, v)| *v)
        } else {
            scalars.get(u32::from(at))
        }
    })
    .map(|p| {
        p.into_iter()
            .map(|(stages, offset, bytes)| raster::PushConstants {
                stages,
                offset,
                bytes,
            })
            .collect()
    })
}

fn descriptor_writes(
    pass: &WorldPass,
    built: &BuiltPipeline,
    inputs: &DrawInputs<'_>,
    resolver: &dyn SlotResolver,
    memory: &dyn TitleMemory,
    ring: &mut FrameRing,
) -> Result<Vec<DescriptorWrite>> {
    let mut writes = Vec::new();
    for (b, source) in pass.plan.bindings.iter().zip(&pass.sources) {
        let mut sampler = vk::Sampler::null();
        let resource = match source {
            ResourceSource::Slot(key) => {
                slot_resource(b, *key, inputs.slots, resolver, memory, ring)?
            }
            ResourceSource::Inline(range, index) => {
                let mut roots = inputs
                    .inline
                    .iter()
                    .filter(|r| r.range == *range && r.index == *index);
                let root = roots
                    .next()
                    .context("world raster: typed inline root absent")?;
                ensure!(
                    roots.next().is_none(),
                    "world raster: duplicate typed inline root"
                );
                native_resource(b, &root.binding)?
            }
            ResourceSource::Static(_) => {
                let owned = built
                    .static_samplers
                    .get(&b.binding)
                    .context("world raster: static sampler not materialized")?;
                sampler = owned.handles[0];
                DescriptorResource::Sampler(owned.clone())
            }
            ResourceSource::Bank => {
                let bank = inputs
                    .samplers
                    .context("world raster: global sampler bank absent")?;
                ensure!(
                    bank.image == pass.image
                        && bank.epoch == pass.device_epoch
                        && bank.specs == state::sampler_specs(pass.image)?,
                    "world raster: sampler publication/image/epoch changed"
                );
                ensure!(
                    bank.owner.device.handle() == built.device
                        && bank.owner.handles.len() == state::SAMPLER_SLOTS as usize,
                    "world raster: sampler bank device/count mismatch"
                );
                DescriptorResource::SamplerArray(bank.owner.handles.clone().into())
            }
            ResourceSource::Count => {
                ensure!(
                    inputs.samplers.is_some(),
                    "world raster: sampler count without a bank"
                );
                DescriptorResource::Buffer(
                    ring.write(&state::SAMPLER_SLOTS.to_le_bytes(), 4)?
                        .buffer_slice(),
                )
            }
        };
        writes.push(DescriptorWrite {
            set: 0,
            binding: b.binding,
            ty: b.ty,
            sampler,
            resource,
        });
    }
    Ok(writes)
}

fn slot_resource(
    b: &binder::PlannedBinding,
    key: SlotKey,
    snapshot: &Snapshot,
    resolver: &dyn SlotResolver,
    memory: &dyn TitleMemory,
    ring: &mut FrameRing,
) -> Result<DescriptorResource> {
    let mut entries = snapshot.entries.iter().filter(|(k, _)| *k == key);
    let (_, entry) = entries
        .next()
        .with_context(|| format!("world raster: SlotKey {key:?} absent from snapshot"))?;
    ensure!(
        entries.next().is_none(),
        "world raster: duplicate snapshot SlotKey {key:?}"
    );
    let native = match resolve::resolve(resolver, key, entry.as_ref()) {
        Resolution::Native(native) => native,
        Resolution::Cpu { ptr, len } => {
            ensure!(
                ptr != 0
                    && len != 0
                    && matches!(
                        b.ty,
                        vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER
                    ),
                "world raster: pending CPU slot cannot supply {:?}",
                b.ty
            );
            let mut bytes = vec![0; len];
            memory.read(ptr, &mut bytes)?;
            let slice = ring.write(&bytes, len as u64)?.buffer_slice();
            NativeBinding::Buffer {
                owner: "world.pending",
                buffer: slice.buffer,
                offset: slice.offset,
                range: slice.range,
                element_stride: None,
                shader_offset: 0,
                format: None,
                lease: slice.lease,
            }
        }
        other => bail!("world raster: SlotKey {key:?} has no owned resource: {other:?}"),
    };
    native_resource(b, &native)
}

fn native_resource(
    b: &binder::PlannedBinding,
    native: &NativeBinding,
) -> Result<DescriptorResource> {
    binder::check_native(b, native)?;
    Ok(match (b.ty, native) {
        (
            vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER,
            NativeBinding::Buffer {
                buffer,
                offset,
                range,
                shader_offset,
                lease,
                ..
            },
        ) => {
            ensure!(
                *shader_offset == 0,
                "world raster: buffer shader offset has no scalar producer"
            );
            DescriptorResource::Buffer(BufferSlice {
                buffer: *buffer,
                offset: *offset,
                range: *range,
                lease: lease.clone(),
            })
        }
        (
            vk::DescriptorType::STORAGE_TEXEL_BUFFER | vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
            NativeBinding::Buffer { .. },
        ) => DescriptorResource::Texel(sv_prim::startup_reader_draws::texel_binding(native, b.ty)?),
        (
            vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::STORAGE_IMAGE,
            NativeBinding::Image { .. },
        ) => DescriptorResource::Image {
            binding: native.clone(),
            layout_use: if b.ty == vk::DescriptorType::STORAGE_IMAGE {
                raster::ImageUse::Storage
            } else {
                raster::ImageUse::Sampled
            },
        },
        _ => bail!("world raster: unsupported descriptor {:?}", b.ty),
    })
}

#[cfg(test)]
mod tests;
