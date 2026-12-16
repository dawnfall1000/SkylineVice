//! Context-free selected lighting recording, not an installed pass registry.
//! Every prepared step owns its descriptor allocations and resource leases.
//! The integrator supplies the complete title-selected sequence and current
//! BindTables/ring publications, then records it once on the frame owner.
use super::interface::{FrameIdentity, RayPath, SelectedPass};
use super::stage_transform::{self, NumericVisibility};
use crate::startup_deferred_tiled_vk::{
    Binding, PreparedTiledBindings, ProxyRaster, Resource, StageBindings, TiledPipeline,
};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording};
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, num::NonZeroU32, sync::Arc};
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
#[path = "record_n1.rs"]
pub(crate) mod n1;
#[path = "record_uploads.rs"]
pub(crate) mod uploads;

pub(crate) struct SelectedPipeline {
    pub selection: Arc<SelectedPass>,
    native: Arc<TiledPipeline>,
    pub numeric_identity: Vec<stage_transform::NumericPipelineKey>,
}
impl SelectedPipeline {
    /// Existing mounted FXDB, shared lowerer and shared Vulkan pipeline owner.
    /// The caller caches this returned owner by the complete selected identity,
    /// hints, arrays and fixed recipe, not by the effect name alone.
    pub(crate) fn build(
        db: &EffectReadiness,
        selection: Arc<SelectedPass>,
        hints: &sv_shader::reflect::ReflectOptions,
        arrays: &BTreeMap<(usize, u32), u32>,
        proxy: Option<&ProxyRaster<'_>>,
        without_volumes: bool,
    ) -> Result<Arc<Self>> {
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool
            .as_ref()
            .context("native lighting renderer is absent")?;
        if selection
            .stages
            .iter()
            .any(|s| s.family == 1 && matches!(s.ordinal, 344 | 345))
        {
            let state = proxy.context("proxy/portal selection requires actual raster recipe")?;
            ensure!(state.raster.depth_clamp_enable == 0 || pool.core_features.depth_clamp != 0,
                "light proxy requires enabled depth clamp");
            // PS344 light proxies render attachmentless. PS345 portals (062F9151/917D)
            // select colour [0C042D10] (or none) and the read-only depth11 view.
            if selection.stages.iter().any(|s| (s.family, s.ordinal) == (1, 344)) {
                ensure!(
                    state.formats.is_empty()
                        && state.depth_format == vk::Format::UNDEFINED
                        && state.stencil_format == vk::Format::UNDEFINED,
                    "stock tiled proxy scope has no attachments"
                );
            } else {
                ensure!(
                    state.formats.len() <= 1
                        && state.depth_format != vk::Format::UNDEFINED
                        && !state.overestimate
                        && state.depth.depth_write_enable == 0,
                    "stock tiled portal scope has colour0 or none and a read-only depth/stencil"
                );
            }
        }
        let code = stage_transform::lower_selected_variant(
            db,
            &selection,
            hints,
            pool.enabled_shader_features,
            selection
                .stages
                .iter()
                .any(|s| (s.family, s.ordinal) == (5, 124))
                && arrays.is_empty(),
            without_volumes,
        )?;
        let native = TiledPipeline::build_with_arrays(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            pool.enabled_shader_features,
            &code,
            proxy,
            arrays,
        )?;
        let mut numeric_identity = Vec::new();
        for (index, s) in selection.stages.iter().enumerate() {
            if !matches!((s.family, s.ordinal), (1, 344) | (5, 273) | (5, 124)) {
                continue;
            }
            let classifier = (s.family, s.ordinal) == (5, 124);
            let capacity = if classifier && !arrays.is_empty() {
                let binding = code[index]
                    .descriptors
                    .iter()
                    .find(|d| {
                        matches!(
                            d.detail,
                            sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                        )
                    })
                    .context("CS124 remap array missing")?
                    .binding;
                *arrays
                    .get(&(index, binding))
                    .context("CS124 array capacity missing")?
            } else {
                0
            };
            numeric_identity.push(stage_transform::NumericPipelineKey {
                source: *s,
                numeric_abi: stage_transform::NUMERIC_ABI,
                remap_transform: if classifier {
                    if arrays.is_empty() {
                        stage_transform::cs124_n1::TEXTURELESS_VERSION
                    } else {
                        stage_transform::cs124_n1::VERSION
                    }
                } else if without_volumes && (s.family, s.ordinal) == (1, 344) {
                    1
                } else {
                    0
                },
                sampled_array_capacity: capacity,
                transformed_fingerprint: code[index].fingerprint,
            });
        }
        Ok(Arc::new(Self {
            selection,
            native,
            numeric_identity,
        }))
    }

    /// Shared preparation hook for cascade/async owners. It returns the existing
    /// TiledPipeline prepared owner, not a second backend or effect loader.
    /// # Safety
    /// Views/usage facts and immutable ring proofs come from the same frozen
    /// frame snapshot. The caller preflights all resource accesses and retains
    /// the returned owner before encoding commands.
    pub(crate) unsafe fn prepare_bindings(
        self: &Arc<Self>,
        frame: FrameIdentity,
        updates: &[StageBindings<'_>],
        proofs: &[crate::startup_deferred_tiled_vk::SampledArrayProof],
        classifier: Option<&n1::ClassifierN1>,
    ) -> Result<Arc<PreparedTiledBindings>> {
        if self
            .selection
            .stages
            .iter()
            .any(|s| (s.family, s.ordinal) == (5, 124))
        {
            let classifier =
                classifier.context("CS124 requires source-derived N1 remap publication")?;
            ensure!(
                classifier.frame == frame,
                "CS124 numerical publication is from a different frame/scene row"
            );
            classifier.validate(self, updates, proofs)?;
        } else {
            ensure!(
                classifier.is_none(),
                "classifier remap supplied to different selected program"
            );
        }
        unsafe { self.native.prepare_array_bindings(updates, proofs) }
    }

    pub(crate) fn descriptors(&self, stage: usize) -> &[sv_shader::Descriptor] {
        self.native.descriptors(stage)
    }
    pub(crate) fn push_layout(&self, stage: usize) -> &sv_shader::PushLayout {
        self.native.push_layout(stage)
    }
}

/// Generation facts travel with a single registry acquisition. No relookup by
/// an address is allowed between this value's creation and completion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Publication {
    pub frame: FrameIdentity,
    pub generation: u64,
}

#[derive(Clone)]
pub(crate) enum Access {
    Buffer {
        publication: Publication,
        info: vk::DescriptorBufferInfo,
        usage: vk::BufferUsageFlags,
        /// Exact typed view from this same owner snapshot, if texel-bound.
        texel_view: Option<vk::BufferView>,
        stage: vk::PipelineStageFlags2,
        access: vk::AccessFlags2,
        lease: Lease,
    },
    Image {
        publication: Publication,
        binding: NativeBinding,
        /// Whole-image dimensions from the same owner snapshot, not view dims.
        dimensions: [u32; 2],
        stage: vk::PipelineStageFlags2,
        access: vk::AccessFlags2,
        layout: vk::ImageLayout,
        /// True only when the selected shader reads old content.
        reads_old: bool,
    },
}

impl Access {
    fn publication(&self) -> Publication {
        match self {
            Self::Buffer { publication, .. } | Self::Image { publication, .. } => *publication,
        }
    }
    fn lease(&self) -> &Lease {
        match self {
            Self::Buffer { lease, .. } => lease,
            Self::Image {
                binding: NativeBinding::Image { lease, .. },
                ..
            } => lease,
            Self::Image {
                binding: NativeBinding::Buffer { lease, .. },
                ..
            } => lease,
        }
    }
    pub(crate) fn validate(&self, frame: FrameIdentity) -> Result<()> {
        ensure!(
            self.publication().frame == frame && self.publication().generation != 0,
            "foreign/stale lighting publication"
        );
        match self {
            Self::Buffer {
                info,
                usage,
                stage,
                access,
                ..
            } => {
                ensure!(
                    info.buffer != vk::Buffer::null()
                        && info.range != 0
                        && info.range != vk::WHOLE_SIZE
                        && info.offset.checked_add(info.range).is_some(),
                    "invalid explicit lighting byte range"
                );
                ensure!(
                    !stage.is_empty() && !access.is_empty(),
                    "missing buffer stage/access contract"
                );
                if access.intersects(
                    vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
                ) {
                    let required = if matches!(
                        self,
                        Self::Buffer {
                            texel_view: Some(_),
                            ..
                        }
                    ) {
                        vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    } else {
                        vk::BufferUsageFlags::STORAGE_BUFFER
                    };
                    ensure!(
                        usage.contains(required),
                        "storage access without buffer usage"
                    );
                }
                if access.contains(vk::AccessFlags2::INDIRECT_COMMAND_READ) {
                    ensure!(
                        usage.contains(vk::BufferUsageFlags::INDIRECT_BUFFER),
                        "indirect access without usage"
                    );
                }
            }
            Self::Image {
                binding,
                dimensions,
                stage,
                access,
                layout,
                ..
            } => {
                let NativeBinding::Image {
                    image,
                    view,
                    range,
                    usage,
                    extent,
                    format,
                    ..
                } = binding
                else {
                    bail!("image access carries a buffer binding")
                };
                ensure!(
                    *image != vk::Image::null()
                        && *view != vk::ImageView::null()
                        && *format != vk::Format::UNDEFINED
                        && extent.width > 0
                        && extent.height > 0,
                    "invalid lighting image facts"
                );
                let aspects = match *format {
                    vk::Format::D16_UNORM
                    | vk::Format::X8_D24_UNORM_PACK32
                    | vk::Format::D32_SFLOAT => vk::ImageAspectFlags::DEPTH,
                    vk::Format::D16_UNORM_S8_UINT
                    | vk::Format::D24_UNORM_S8_UINT
                    | vk::Format::D32_SFLOAT_S8_UINT => {
                        vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
                    }
                    vk::Format::S8_UINT => vk::ImageAspectFlags::STENCIL,
                    _ => vk::ImageAspectFlags::COLOR,
                };
                ensure!(
                    !range.aspect_mask.is_empty() && aspects.contains(range.aspect_mask),
                    "view aspects do not match actual native format"
                );
                ensure!(
                    !stage.is_empty()
                        && !access.is_empty()
                        && range.level_count > 0
                        && range.layer_count > 0
                        && range
                            .base_mip_level
                            .checked_add(range.level_count)
                            .is_some_and(|end| end <= dimensions[0])
                        && range
                            .base_array_layer
                            .checked_add(range.layer_count)
                            .is_some_and(|end| end <= dimensions[1]),
                    "invalid normalized lighting subresource range"
                );
                if access.intersects(
                    vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
                ) {
                    ensure!(
                        usage.contains(vk::ImageUsageFlags::STORAGE)
                            && *layout == vk::ImageLayout::GENERAL,
                        "storage view lacks effective STORAGE usage/GENERAL layout"
                    );
                }
                if access.intersects(
                    vk::AccessFlags2::SHADER_SAMPLED_READ | vk::AccessFlags2::SHADER_STORAGE_READ,
                ) {
                    ensure!(
                        matches!(
                            self,
                            Self::Image {
                                reads_old: true,
                                ..
                            }
                        ),
                        "shader read cannot be declared as an initializing write"
                    );
                }
                if access.contains(vk::AccessFlags2::SHADER_SAMPLED_READ) {
                    ensure!(
                        usage.contains(vk::ImageUsageFlags::SAMPLED)
                            && matches!(
                                *layout,
                                vk::ImageLayout::GENERAL
                                    | vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                                    | vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
                                    | vk::ImageLayout::DEPTH_READ_ONLY_OPTIMAL
                            ),
                        "sampled view lacks effective SAMPLED usage/read layout"
                    );
                }
            }
        }
        Ok(())
    }

    fn covers(
        &self,
        binding: &Binding,
        descriptor: &sv_shader::Descriptor,
        expected_stage: vk::PipelineStageFlags2,
    ) -> bool {
        let (stage, access) = match self {
            Self::Buffer { stage, access, .. } | Self::Image { stage, access, .. } => {
                (*stage, *access)
            }
        };
        let required = match descriptor.kind {
            sv_shader::DescKind::UniformBuffer => vk::AccessFlags2::UNIFORM_READ,
            sv_shader::DescKind::SampledImage { .. } => vk::AccessFlags2::SHADER_SAMPLED_READ,
            sv_shader::DescKind::TexelBuffer { storage: false, .. } => {
                vk::AccessFlags2::SHADER_SAMPLED_READ
            }
            _ if descriptor.writable => vk::AccessFlags2::SHADER_STORAGE_WRITE,
            _ => vk::AccessFlags2::SHADER_STORAGE_READ,
        };
        if !stage.contains(expected_stage) || !access.contains(required) {
            return false;
        }
        match (self, binding.resource) {
            (Self::Buffer { info, lease, .. }, Resource::Buffer(bound)) => {
                info.buffer == bound.buffer
                    && info.offset <= bound.offset
                    && bound
                        .offset
                        .checked_add(bound.range)
                        .zip(info.offset.checked_add(info.range))
                        .is_some_and(|(b, a)| b <= a)
                    && Arc::ptr_eq(lease, &binding.lease)
            }
            // A typed texel view has an opaque handle; its exact buffer range and
            // view must be supplied in the same leased owner. The explicit view
            // identity is checked by the owner at acquisition, see safety below.
            (
                Self::Buffer {
                    lease,
                    texel_view: Some(expected),
                    ..
                },
                Resource::Texel { view, .. },
            ) => *expected == view && Arc::ptr_eq(lease, &binding.lease),
            (
                Self::Image {
                    binding:
                        NativeBinding::Image {
                            view,
                            format,
                            range,
                            lease,
                            ..
                        },
                    layout,
                    ..
                },
                Resource::Image {
                    info,
                    format: f,
                    mip_count,
                    ..
                },
            ) => {
                *view == info.image_view
                    && *format == f
                    && *layout == info.image_layout
                    && range.level_count == mip_count
                    && Arc::ptr_eq(lease, &binding.lease)
            }
            _ => false,
        }
    }

    fn preflight_read(&self, image_key: usize, earlier: &[&Access]) -> Result<()> {
        if let Self::Image {
            binding:
                NativeBinding::Image {
                    image,
                    range,
                    owner,
                    dimensions,
                    ..
                },
            reads_old: true,
            ..
        } = self
        {
            if *owner == crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER {
                return Ok(());
            }
            // Do not let the generic reader initialise a required producer with a clear.
            let runs = chokes::tracked_image_runs(image_key, *image, *dimensions)?;
            let planned = |mip: u32, layer: u32| {
                earlier.iter().any(|a| {
                    matches!(a,
                Access::Image { binding:NativeBinding::Image {image:i,range:r,..},access,.. }
                if i==image && access.contains(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    && r.base_mip_level<=mip && mip<r.base_mip_level+r.level_count
                    && r.base_array_layer<=layer && layer<r.base_array_layer+r.layer_count)
                })
            };
            for mip in range.base_mip_level..range.base_mip_level + range.level_count {
                for layer in range.base_array_layer..range.base_array_layer + range.layer_count {
                    ensure!(
                        planned(mip, layer)
                            || runs.iter().any(|(m, mc, l, lc, state)| {
                                *m <= mip
                                    && mip < *m + *mc
                                    && *l <= layer
                                    && layer < *l + *lc
                                    && state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
                            }),
                        "selected image read has no produced contents at mip {mip}, layer {layer} owner={owner} image={image:?} dimensions={dimensions:?} range={range:?} tracked={runs:?}"
                    );
                }
            }
        }
        Ok(())
    }

    fn apply(&self, rec: &mut Recording<'_>, image_key: usize) -> Result<()> {
        match self {
            Self::Buffer {
                info,
                stage,
                access,
                ..
            } => {
                let barrier = vk::BufferMemoryBarrier2::default()
                    .buffer(info.buffer)
                    .offset(info.offset)
                    .size(info.range)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .src_stage_mask(
                        vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST,
                    )
                    .src_access_mask(
                        vk::AccessFlags2::MEMORY_WRITE
                            | vk::AccessFlags2::MEMORY_READ
                            | vk::AccessFlags2::HOST_WRITE,
                    )
                    .dst_stage_mask(*stage)
                    .dst_access_mask(*access);
                unsafe {
                    rec.device.cmd_pipeline_barrier2(
                        rec.command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
                    )
                };
            }
            Self::Image {
                binding:
                    NativeBinding::Image {
                        image,
                        format,
                        range,
                        owner,
                        ..
                    },
                dimensions,
                stage,
                access,
                layout,
                ..
            } => {
                if *owner == crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER {
                    ensure!(
                        *access == vk::AccessFlags2::SHADER_SAMPLED_READ,
                        "immutable texture requested writable"
                    );
                    return Ok(());
                }
                let aspect = if range
                    .aspect_mask
                    .intersects(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                {
                    AspectClass::DepthStencil
                } else {
                    AspectClass::Color
                };
                chokes::apply_image_access(
                    rec,
                    image_key,
                    *image,
                    *format,
                    Some((dimensions[0], dimensions[1])),
                    Some(SubRange {
                        mip0: range.base_mip_level,
                        mips: range.level_count,
                        layer0: range.base_array_layer,
                        layers: range.layer_count,
                        aspect,
                    }),
                    Want::State(AccessState {
                        layout: *layout,
                        stage: *stage,
                        access: *access,
                    }),
                    self.lease(),
                )?;
            }
            _ => bail!("invalid image access"),
        }
        Ok(())
    }
}

/// CS124 reads the resident suffix captured with the light. A partial upload
/// retains its own layout evidence outside the regular image tracker.
#[derive(Clone)]
pub(crate) struct StreamedLightSample {
    access: Access,
    family: u32,
}

impl StreamedLightSample {
    pub(crate) fn new(frame: FrameIdentity, access: &Access, family: u32) -> Result<Self> {
        access.validate(frame)?;
        ensure!(
            !matches!(family, vk::QUEUE_FAMILY_IGNORED | vk::QUEUE_FAMILY_EXTERNAL | vk::QUEUE_FAMILY_FOREIGN_EXT),
            "CS124 streamed sample needs a local queue family"
        );
        let Access::Image {
            binding: NativeBinding::Image {
                owner,
                role: chokes::ImageRole::Sampled,
                extent,
                range,
                dimensions: native,
                ..
            },
            dimensions,
            stage,
            access: mask,
            layout,
            reads_old: true,
            ..
        } = access else {
            bail!("CS124 streamed sample needs a sampled image with prior contents")
        };
        // Access::validate checked effective usage, handles and normalized
        // range bounds against dimensions. Tie those bounds to this lease.
        ensure!(
            *owner == sv_prim::startup_prim_texfamily::STREAMED_OWNER
                && extent.depth == 1
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_array_layer == 0
                && range.layer_count == 1 && native.1 == 1
                && range.level_count != vk::REMAINING_MIP_LEVELS
                && range.base_mip_level.checked_add(range.level_count) == Some(native.0)
                && *dimensions == [native.0, native.1],
            "CS124 streamed sample requires the resident color 2D mip suffix and matching backing dimensions"
        );
        ensure!(
            *stage == vk::PipelineStageFlags2::COMPUTE_SHADER
                && *mask == vk::AccessFlags2::SHADER_SAMPLED_READ
                && *layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            "CS124 streamed sample requires a compute-only sampled read"
        );
        Ok(Self { access: access.clone(), family })
    }

    pub(crate) fn access(&self) -> &Access {
        &self.access
    }

    pub(crate) fn lease(&self) -> &Lease {
        self.access.lease()
    }

    fn partial_binding(&self, image_key: usize) -> Result<Option<&NativeBinding>> {
        let Access::Image { binding: binding @ NativeBinding::Image { image, .. }, .. } = &self.access
        else { bail!("missing CS124 streamed image") };
        Ok(chokes::partial_compute_views(image_key, [*image])?[0].then_some(binding))
    }

    pub(crate) fn preflight(&self, image_key: usize, family: u32) -> Result<()> {
        ensure!(family == self.family, "CS124 streamed sample queue family changed");
        if self.partial_binding(image_key)?.is_some() {
            return Ok(());
        }
        self.access.preflight_read(image_key, &[])
    }

    pub(crate) fn apply(&self, rec: &mut Recording<'_>, image_key: usize) -> Result<()> {
        if let Some(binding) = self.partial_binding(image_key)? {
            return chokes::use_image(rec, image_key, binding, chokes::ImageUse::ComputeSampled);
        }
        self.access.preflight_read(image_key, &[])?;
        self.access.apply(rec, image_key)
    }
}

fn validate_accesses(frame: FrameIdentity, accesses: &[Access]) -> Result<()> {
    for access in accesses {
        access.validate(frame)?;
    }
    for (i, a) in accesses.iter().enumerate() {
        for b in &accesses[i + 1..] {
            if let (
                Access::Image {
                    binding:
                        NativeBinding::Image {
                            image: a,
                            range: ar,
                            ..
                        },
                    layout: al,
                    ..
                },
                Access::Image {
                    binding:
                        NativeBinding::Image {
                            image: b,
                            range: br,
                            ..
                        },
                    layout: bl,
                    ..
                },
            ) = (a, b)
            {
                let overlap = ar.base_mip_level < br.base_mip_level + br.level_count
                    && br.base_mip_level < ar.base_mip_level + ar.level_count
                    && ar.base_array_layer < br.base_array_layer + br.layer_count
                    && br.base_array_layer < ar.base_array_layer + ar.layer_count;
                ensure!(
                    a != b || !overlap || al == bl,
                    "overlapping aliases require one descriptor-compatible image layout within a shader step"
                );
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kernel {
    DepthPrefix(u8),
    InfiniteClear,
    InfiniteShade,
    LaserFallback,
    TileMaskReset,
    BoundsReset,
    DerivedClusters(u8),
}
impl Kernel {
    fn expected(&self) -> (&'static str, u32) {
        match *self {
            Self::DepthPrefix(v) => ("deferred_tiled", 275 + u32::from(v)),
            Self::InfiniteClear => ("deferred_lighting", 272),
            Self::InfiniteShade => ("deferred_lighting", 273),
            Self::LaserFallback => ("deferred_tiled", 282),
            Self::TileMaskReset => ("deferred_tiled", 277),
            Self::BoundsReset => ("deferred_tiled", 278),
            Self::DerivedClusters(v) => ("deferred_tiled", 275 + u32::from(v)),
        }
    }
    fn check(&self, selected: &SelectedPass) -> Result<()> {
        if let Self::DepthPrefix(v) = self {
            ensure!(
                [0, 1, 5, 12, 13, 14].contains(v),
                "unadmitted depth-prefix selection"
            );
        }
        if let Self::DerivedClusters(v) = self {
            ensure!([4, 6].contains(v), "unadmitted cluster selection");
        }
        let (effect, ordinal) = self.expected();
        ensure!(
            selected.effect == effect
                && selected.stages.len() == 1
                && (selected.stages[0].family, selected.stages[0].ordinal) == (5, ordinal),
            "kernel {self:?} does not match actual selected stages"
        );
        Ok(())
    }
}

pub(crate) struct CountConstant {
    /// Reflected path joined to the original CC56944 constant publication by
    /// the semantic binder. This is not a guessed binding number.
    pub source: sv_shader::ResourcePath,
    pub slice: sv_prim::bind_tables::RingSlice,
}

pub(crate) struct PreparedCompute {
    pub kernel: Kernel,
    pipeline: Arc<SelectedPipeline>,
    bindings: Arc<PreparedTiledBindings>,
    groups: [u32; 3],
    count_constant: Option<u32>,
    accesses: Vec<Access>,
}
impl PreparedCompute {
    /// # Safety
    /// Each texel resource is the typed view of the same Access buffer span and
    /// lease. Image effective usages/component mappings are actual view facts.
    /// Push values are packed from the complete selected BindTables/ring inputs,
    /// never read out of a console context or descriptor heap.
    pub(crate) unsafe fn prepare(
        frame: FrameIdentity,
        kernel: Kernel,
        pipeline: Arc<SelectedPipeline>,
        stage: &StageBindings<'_>,
        array_proofs: &[crate::startup_deferred_tiled_vk::SampledArrayProof],
        groups: [u32; 3],
        light_count: Option<CountConstant>,
        accesses: Vec<Access>,
    ) -> Result<Self> {
        kernel.check(&pipeline.selection)?;
        if kernel == Kernel::InfiniteShade {
            require_numeric_stride(
                &pipeline,
                0,
                stage,
                &sv_shader::ResourcePath::user(2, 0x1b0),
            )?;
        }
        let count_constant = if let Some(constant) = &light_count {
            ensure!(
                constant.slice.range == 32,
                "infiniteRR light constant block must be source32 bytes"
            );
            let bytes = unsafe { constant.slice.bytes() };
            let count = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
            if kernel == Kernel::InfiniteShade {
                ensure!(stage.bindings.iter().any(|b|b.source==constant.source && Arc::ptr_eq(&b.lease,&constant.slice.lease)
                    && matches!(b.resource,Resource::Buffer(info) if info.buffer==constant.slice.buffer
                        && info.offset==constant.slice.offset && info.range==constant.slice.range)),
                    "actual source light-count constant block is not bound to selected shade path");
            }
            Some(count)
        } else {
            None
        };
        if kernel == Kernel::InfiniteShade {
            ensure!(
                count_constant.is_some(),
                "infiniteRR shade requires actual source light-count constants"
            );
        }
        validate_accesses(frame, &accesses)?;
        ensure!(
            accesses.iter().any(|a| match a {
                Access::Buffer { access, .. } | Access::Image { access, .. } =>
                    access.intersects(vk::AccessFlags2::SHADER_STORAGE_WRITE),
            }),
            "selected compute has no real output"
        );
        for descriptor in pipeline.descriptors(0) {
            if matches!(
                descriptor.kind,
                sv_shader::DescKind::Sampler {
                    static_words: Some(_)
                }
            ) {
                continue;
            }
            for binding in stage
                .bindings
                .iter()
                .filter(|b| b.binding == descriptor.binding && b.source == descriptor.source)
            {
                ensure!(
                    accesses.iter().any(|a| a.covers(
                        binding,
                        descriptor,
                        vk::PipelineStageFlags2::COMPUTE_SHADER
                    )),
                    "missing exact access contract for {}",
                    descriptor.source.key()
                );
            }
        }
        let bindings = unsafe {
            pipeline
                .native
                .prepare_array_bindings(std::slice::from_ref(stage), array_proofs)
        }?;
        bindings.validate_grid(groups)?;
        Ok(Self {
            kernel,
            pipeline,
            bindings,
            groups,
            count_constant,
            accesses,
        })
    }
}

fn require_numeric_stride(
    pipeline: &SelectedPipeline,
    stage: usize,
    bindings: &StageBindings<'_>,
    path: &sv_shader::ResourcePath,
) -> Result<()> {
    let d = pipeline
        .descriptors(stage)
        .iter()
        .find(|d| &d.source == path)
        .context("selected N1 resource reflection missing")?;
    let name = format!("buffer_stride_{}", d.binding);
    let field = pipeline
        .push_layout(stage)
        .field(&name)
        .context("selected N1 stride push field missing")?;
    ensure!(
        field.dwords == 1 && bindings.push.get(field.at as usize) == Some(&512),
        "selected N1 numerical stride is not512"
    );
    Ok(())
}

/// Source selection remains independent for legacy and tiled. Enabled GI/RT
/// dependencies must be joined to real producers before preparing this batch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    Compute(usize),
    Raster(usize),
}
fn validate_sequence(sequence: &[Operation], compute: usize, raster: usize) -> Result<()> {
    ensure!(
        sequence.len()
            == compute
                .checked_add(raster)
                .context("lighting operation count overflow")?,
        "selected operation sequence incomplete"
    );
    ensure!(
        sequence
            .iter()
            .filter_map(|s| if let Operation::Compute(i) = s {
                Some(*i)
            } else {
                None
            })
            .eq(0..compute)
            && sequence
                .iter()
                .filter_map(|s| if let Operation::Raster(i) = s {
                    Some(*i)
                } else {
                    None
                })
                .eq(0..raster),
        "selected operations duplicated, omitted or reordered within source producer lists"
    );
    Ok(())
}

fn infinite_kernel(current: u32, previous: u32) -> Option<Kernel> {
    if current > 0 {
        Some(Kernel::InfiniteShade)
    } else if previous > 0 {
        Some(Kernel::InfiniteClear)
    } else {
        None
    }
}

pub(super) fn require_bounds_reset(selected: bool, count: u32, kernels: &[Kernel]) -> Result<()> {
    ensure!(kernels.iter().filter(|k| **k == Kernel::BoundsReset).count()
        == usize::from(selected && count > 0), "source-selected bounds reset missing/extra");
    Ok(())
}

fn same_access(a: &Access, b: &Access) -> bool {
    if a.publication() != b.publication() || !Arc::ptr_eq(a.lease(), b.lease()) { return false; }
    match (a, b) {
        (Access::Buffer { info:a, stage:sa, access:aa, texel_view:va, .. },
         Access::Buffer { info:b, stage:sb, access:ab, texel_view:vb, .. }) =>
            a.buffer == b.buffer && a.offset == b.offset && a.range == b.range && sa == sb && aa == ab && va == vb,
        (Access::Image { binding: NativeBinding::Image { image:a, view:va, range:ra, .. }, stage:sa, access:aa, layout:la, reads_old:oa, .. },
         Access::Image { binding: NativeBinding::Image { image:b, view:vb, range:rb, .. }, stage:sb, access:ab, layout:lb, reads_old:ob, .. }) =>
            a == b && va == vb && ra.aspect_mask == rb.aspect_mask && ra.base_mip_level == rb.base_mip_level
            && ra.level_count == rb.level_count && ra.base_array_layer == rb.base_array_layer && ra.layer_count == rb.layer_count
            && sa == sb && aa == ab && la == lb && oa == ob,
        _ => false,
    }
}
fn validate_service_reads(r: &FrameRequirements, steps: &[PreparedCompute], rasters: &[PreparedProxy], deps: &[ProducerDependency]) -> Result<()> {
    if r.gi_selected { ensure!(r.service_reads.iter().any(|u| matches!(u.role, DependencyRole::GiOutput(_))), "selected GI has no recovered GPU read contract"); }
    if r.ray_path != RayPath::OffByTitle { ensure!(r.service_reads.iter().any(|u| u.role == DependencyRole::RayScene(r.ray_path)), "selected ray scene has no supported actual GPU read contract"); }
    for dep in deps {
        ensure!(r.service_reads.iter().any(|u| u.role == dep.role && u.access.publication() == dep.resource
            && Arc::ptr_eq(u.access.lease(), &dep.lease)), "role-only/unused service receipt");
    }
    for read in &r.service_reads {
        read.access.validate(r.frame)?;
        let flags = match &read.access { Access::Buffer { access, .. } | Access::Image { access, .. } => *access };
        ensure!(flags.intersects(vk::AccessFlags2::UNIFORM_READ | vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_SAMPLED_READ), "service contract is not a GPU read");
        ensure!(deps.iter().any(|d| d.role == read.role && d.resource == read.access.publication()
            && Arc::ptr_eq(&d.lease, read.access.lease())), "selected service read lacks exact producer receipt");
        let (pipeline, bindings, accesses) = match read.operation {
            Operation::Compute(i) => { let s = steps.get(i).context("service compute index absent")?; (&s.pipeline, &s.bindings, &s.accesses) },
            Operation::Raster(i) => { let s = rasters.get(i).context("service raster index absent")?; (&s.pipeline, &s.bindings, &s.accesses) },
        };
        ensure!(accesses.iter().any(|a| same_access(a, &read.access)), "service range/publication/lease is not an actual step access");
        ensure!(read.stage < pipeline.selection.stages.len(), "service shader stage absent");
        let descriptor = pipeline.descriptors(read.stage).iter().find(|d| d.source == read.path && !d.writable)
            .context("service path is not a reflected read binding")?;
        let stage = match pipeline.selection.stages[read.stage].family { 5 => vk::PipelineStageFlags2::COMPUTE_SHADER, 0 => vk::PipelineStageFlags2::VERTEX_SHADER, 1 => vk::PipelineStageFlags2::FRAGMENT_SHADER, _ => anyhow::bail!("unsupported service shader stage") };
        ensure!(bindings.resources(read.stage).iter().any(|b| b.source == read.path && b.binding == descriptor.binding
            && read.access.covers(b, descriptor, stage)), "service receipt is retained but not bound/read by selected step");
    }
    Ok(())
}

pub(crate) struct FrameRequirements {
    pub frame: FrameIdentity,
    pub legacy_selected: bool,
    pub tiled_selected: bool,
    pub ray_path: RayPath,
    pub gi_selected: bool,
    /// Independent original laser-manager selection, not global scene RT enable.
    pub rt_laser_selected: bool,
    /// All original selected dispatches in original order, including repeated mips.
    pub selected_kernels: Vec<Kernel>,
    /// Original cross-kind order. Compute after a proxy is not moved earlier.
    pub sequence: Vec<Operation>,
    pub light_count: u32,
    /// Frozen original CC56940 state before this frame; commit new count only
    /// after the selected recording's submission is accepted. Aborts keep it.
    pub previous_infinite_count: u32,
    /// Original job+0x28 domain; not the sorted light count.
    pub bounds_count: u32,
    pub proxy_counts: [u32; 4],
    pub portal_instances: u32,
    /// Independent frozen source-selected service reads, not receipt role tags.
    pub service_reads: Vec<ServiceRead>,
}

/// A real dependency receipt from the existing producer/frame owner. A label
/// boolean or a resource address is not a completion proof. Validation invokes
/// the supplied existing owner's receipt query before any encoded commands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DependencyRole {
    RayScene(RayPath),
    GiOutput(u32),
}
/// Actual GPU read expected by the recovered source-selected consumer.
/// Source path/operation must come from the parent source plan, never inferred
/// from whatever receipt happened to be available.
pub(crate) struct ServiceRead {
    pub role: DependencyRole,
    pub operation: Operation,
    pub stage: usize,
    pub path: sv_shader::ResourcePath,
    pub access: Access,
}

pub(crate) struct ProducerDependency {
    pub role: DependencyRole,
    pub resource: Publication,
    pub completion: sv_frame::FrameGeneration,
    pub lease: Lease,
}

pub(crate) struct PreparedLighting {
    requirements: FrameRequirements,
    steps: Vec<PreparedCompute>,
    dependencies: Vec<ProducerDependency>,
    rasters: Vec<PreparedProxy>,
}
impl PreparedLighting {
    pub(crate) fn prepare(
        requirements: FrameRequirements,
        steps: Vec<PreparedCompute>,
        dependencies: Vec<ProducerDependency>,
        rasters: Vec<PreparedProxy>,
        actual_n1_readers: &[SelectedPass],
        visibility: NumericVisibility,
    ) -> Result<Self> {
        ensure!(
            requirements.light_count <= 384,
            "light batch exceeds source capacity"
        );
        ensure!(
            requirements.tiled_selected || (steps.is_empty() && rasters.is_empty()),
            "GPU tiled work without title selection"
        );
        ensure!(
            steps
                .iter()
                .map(|s| s.kernel)
                .eq(requirements.selected_kernels.iter().copied()),
            "incomplete/reordered selected lighting sequence"
        );
        validate_sequence(&requirements.sequence, steps.len(), rasters.len())?;
        stage_transform::preflight_numeric_readers(visibility, actual_n1_readers)?;
        let same = |a: &SelectedPass, b: &SelectedPass| {
            a.effect == b.effect
                && a.mounted_publication == b.mounted_publication
                && a.selector == b.selector
                && a.variation == b.variation
                && a.stages == b.stages
        };
        for selected in steps
            .iter()
            .map(|s| &s.pipeline.selection)
            .chain(rasters.iter().map(|r| &r.pipeline.selection))
        {
            if selected
                .stages
                .iter()
                .any(|s| matches!((s.family, s.ordinal), (5, 273) | (1, 344)))
            {
                ensure!(
                    actual_n1_readers.iter().any(|r| same(r, selected)),
                    "N1-consuming selected pipeline missing from complete reader manifest"
                );
            }
        }
        validate_service_reads(&requirements, &steps, &rasters, &dependencies)?;
        let kernels = &requirements.selected_kernels;
        require_bounds_reset(requirements.tiled_selected, requirements.bounds_count, kernels)?;
        if requirements.tiled_selected {
            ensure!(
                kernels
                    .first()
                    .is_some_and(|k| matches!(k, Kernel::DepthPrefix(_))),
                "source-unconditional selected depth prefix missing"
            );
            ensure!(
                kernels.contains(&Kernel::TileMaskReset),
                "source-unconditional tile mask reset missing"
            );
            ensure!(
                requirements.previous_infinite_count <= 384,
                "previous infinite count exceeds source capacity"
            );
            let expected = infinite_kernel(
                requirements.light_count,
                requirements.previous_infinite_count,
            );
            ensure!(
                kernels
                    .iter()
                    .copied()
                    .filter(|k| matches!(k, Kernel::InfiniteClear | Kernel::InfiniteShade))
                    .eq(expected.into_iter()),
                "infiniteRR shade/transition-clear source branch differs"
            );
        }
        for dependency in &dependencies {
            ensure!(
                dependency.resource.frame == requirements.frame
                    && dependency.resource.generation > 0,
                "foreign/stale external producer publication"
            );
        }
        // These are independently typed external hook requirements, not gates
        // to be forced off. Caller supplies an owner receipt for each enabled service.
        if requirements.gi_selected {
            ensure!(
                dependencies
                    .iter()
                    .any(|d| matches!(d.role, DependencyRole::GiOutput(_))),
                "enabled GI output/completion is missing"
            );
        }
        if requirements.ray_path != RayPath::OffByTitle {
            ensure!(
                dependencies
                    .iter()
                    .any(|d| d.role == DependencyRole::RayScene(requirements.ray_path)),
                "enabled Base/Trinity scene completion is missing"
            );
        }
        if requirements.rt_laser_selected {
            ensure!(
                requirements.ray_path != RayPath::OffByTitle,
                "RT laser lacks selected native scene path"
            );
            ensure!(
                !kernels.contains(&Kernel::LaserFallback),
                "RT selection cannot use non-RT fallback"
            );
            if requirements.tiled_selected && requirements.light_count > 0 {
                bail!(
                    "selected RT laser requires native scene service recorder; not substituted with CS282"
                );
            }
        }
        ensure!(
            requirements
                .proxy_counts
                .iter()
                .try_fold(0u32, |n, c| n.checked_add(*c))
                == Some(requirements.light_count),
            "proxy bucket counts do not cover the sorted-light namespace"
        );
        if requirements.tiled_selected
            && requirements.light_count > 0
            && !requirements.rt_laser_selected
        {
            ensure!(
                kernels.contains(&Kernel::LaserFallback),
                "source-selected non-RT laser fallback missing"
            );
        }
        if requirements.light_count == 0 {
            ensure!(
                !kernels
                    .iter()
                    .any(|k| matches!(k, Kernel::InfiniteShade | Kernel::LaserFallback)),
                "source-empty light list must not execute nonempty-only lighting work"
            );
        }
        for step in &steps {
            for access in &step.accesses {
                access.validate(requirements.frame)?;
            }
            if matches!(step.kernel, Kernel::InfiniteClear | Kernel::InfiniteShade) {
                ensure!(
                    step.groups == [1, 1, 1]
                        && (step.kernel == Kernel::InfiniteClear
                            || step.count_constant == Some(requirements.light_count)),
                    "source infiniteRR grid/count constants differ from selected light count"
                );
            }
            if step.kernel == Kernel::BoundsReset {
                ensure!(
                    requirements.bounds_count > 0
                        && step.groups == [requirements.bounds_count.div_ceil(64), 1, 1],
                    "bounds grid must use original job+0x28 count, not light count"
                );
            }
            if step.kernel == Kernel::LaserFallback {
                ensure!(
                    requirements.light_count > 0
                        && step.groups == [requirements.light_count.div_ceil(32), 1, 1],
                    "fallback grid must use selected light count"
                );
            }
        }
        let expected_rasters: Vec<_> =
            std::iter::once((ProxyKind::Portal, requirements.portal_instances))
                .chain(
                    requirements
                        .proxy_counts
                        .into_iter()
                        .enumerate()
                        .map(|(i, n)| (ProxyKind::Bucket(i as u8), n)),
                )
                .filter(|(_, count)| *count > 0)
                .collect();
        ensure!(
            rasters
                .iter()
                .map(|r| (r.kind, r.instances))
                .eq(expected_rasters),
            "missing/reordered portal or proxy bucket commands"
        );
        for raster in &rasters {
            for access in &raster.accesses {
                access.validate(requirements.frame)?;
            }
        }
        Ok(Self {
            requirements,
            steps,
            dependencies,
            rasters,
        })
    }

    /// The final CPU/GPU join is performed before any shared publication or commands.
    pub(crate) fn join_cpu(&self, cpu: &super::integration_cpu::CpuPayload) -> Result<()> {
        use super::integration_cpu::{require_buffer, require_texel};
        let n = cpu.batch.numeric.len() as u32;
        ensure!(
            self.requirements.frame == cpu.batch.frame
                && self.requirements.light_count == n
                && self.requirements.proxy_counts
                    == cpu.batch.proxies.each_ref().map(|p| p.len() as u32),
            "selected GPU counts/frame disagree with actual CPU producer"
        );
        for step in &self.steps {
            if step.kernel == Kernel::InfiniteShade {
                require_buffer(
                    step.bindings.resources(0),
                    &sv_shader::ResourcePath::user(2, 0x1b0),
                    cpu.uploads
                        .numeric
                        .as_ref()
                        .context("missing nonempty N1 upload")?,
                )?;
            }
        }
        for raster in &self.rasters {
            if let ProxyKind::Bucket(bucket) = raster.kind {
                require_buffer(
                    raster.bindings.resources(1),
                    &sv_shader::ResourcePath::user(0, 0x50),
                    cpu.uploads
                        .numeric
                        .as_ref()
                        .context("missing proxy N1 upload")?,
                )?;
                require_texel(
                    raster.bindings.resources(1),
                    &raster.accesses,
                    &sv_shader::ResourcePath::user(0, 0x20),
                    &cpu.uploads.bins,
                )?;
                let upload = cpu
                    .uploads
                    .proxies
                    .get(usize::from(bucket))
                    .and_then(Option::as_ref)
                    .context("missing actual proxy bucket upload")?;
                ensure!(
                    raster
                        .streams
                        .iter()
                        .any(|(_, stream)| stream.buffer == upload.buffer
                            && stream.offset == upload.offset
                            && stream.range == upload.range
                            && Arc::ptr_eq(&stream.lease, &upload.lease))
                        || (0..2).any(|stage| raster
                            .bindings
                            .resources(stage)
                            .iter()
                            .any(|b| super::integration_cpu::buffer_is_slice(b, upload))),
                    "proxy instance stream does not use actual CPU136-byte records"
                );
            }
        }
        Ok(())
    }

    pub(crate) fn scene13_write(
        &self,
        source: &sv_frame::startup_scene_registry::Scene13SourceLease,
        content: std::num::NonZeroU64,
    ) -> Result<()> {
        let expected = source.storage();
        let lease: Lease = source.lease();
        let path = sv_shader::ResourcePath::user(2, 0x130); // CEB1404A, pinned CS280 stores F18..10B4
        let mut producers = self
            .steps
            .iter()
            .filter(|p| p.kernel == Kernel::DepthPrefix(5));
        let producer = producers.next().context("missing actual CS280 writer")?;
        ensure!(
            producers.next().is_none(),
            "ambiguous repeated CS280 scene13 publication"
        );
        let mut after_producer = false;
        let producer_index = self
            .steps
            .iter()
            .position(|p| std::ptr::eq(p, producer))
            .expect("member of steps");
        for operation in &self.requirements.sequence {
            let accesses = match *operation {
                Operation::Compute(i) if i == producer_index => {
                    after_producer = true;
                    continue;
                }
                Operation::Compute(i) => &self.steps[i].accesses,
                Operation::Raster(i) => &self.rasters[i].accesses,
            };
            if after_producer {
                ensure!(
                    !accesses.iter().any(|a| matches!(a,Access::Image {
                binding:NativeBinding::Image {image,..},access,..
            } if *image==expected.image&&access.contains(vk::AccessFlags2::SHADER_STORAGE_WRITE))),
                    "later tiled operation overwrites reserved CS280 scene13 content"
                );
            }
        }
        let descriptor = producer
            .pipeline
            .descriptors(0)
            .iter()
            .find(|d| {
                d.source == path
                    && d.writable
                    && matches!(d.kind, sv_shader::DescKind::StorageImage { .. })
            })
            .context("CS280 scene13 output reflection missing")?;
        let mut bindings = producer
            .bindings
            .resources(0)
            .iter()
            .filter(|b| b.source == path && b.binding == descriptor.binding);
        let binding = bindings
            .next()
            .context("CS280 actual scene13 storage binding missing")?;
        ensure!(bindings.next().is_none(), "duplicate CS280 output binding");
        let mut writes=producer.accesses.iter().filter(|a|a.covers(binding,descriptor,vk::PipelineStageFlags2::COMPUTE_SHADER)
            && matches!(a,Access::Image {
                publication, binding:NativeBinding::Image { image,view,range,lease:actual,.. },access,..
            } if *image==expected.image && *view==expected.view
                && publication.generation==content.get() && access.contains(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                && range.aspect_mask==expected.range.aspect_mask && range.base_mip_level==expected.range.base_mip_level
                && range.level_count==expected.range.level_count && range.base_array_layer==expected.range.base_array_layer
                && range.layer_count==expected.range.layer_count && Arc::ptr_eq(actual,&lease)));
        ensure!(
            writes.next().is_some() && writes.next().is_none(),
            "actual selected CS280 does not uniquely write this scene13 backing/view/range/content/lease"
        );
        Ok(())
    }
    pub(crate) fn requirements(&self) -> &FrameRequirements {
        &self.requirements
    }
    pub(crate) fn dependencies(&self) -> &[ProducerDependency] {
        &self.dependencies
    }
    pub(crate) fn numeric_readers(&self) -> Vec<&SelectedPass> {
        self.steps
            .iter()
            .map(|p| p.pipeline.selection.as_ref())
            .chain(self.rasters.iter().map(|p| p.pipeline.selection.as_ref()))
            .filter(|p| {
                p.stages
                    .iter()
                    .any(|s| matches!((s.family, s.ordinal), (1, 344) | (5, 273)))
            })
            .collect()
    }

    /// # Safety
    /// The command buffer is outside a rendering scope and owned by this frame.
    /// External producers are on this queue, or the existing owner query has
    /// verified their real semaphore dependency before this suffix. Never rewind
    /// ring slices after an error: all leases are retained before any command.
    /// This does not install passes.rs hooks or commit CPU history.
    pub(crate) unsafe fn record(
        self: &Arc<Self>,
        rec: &mut Recording<'_>,
        image_key: usize,
        validate_dependency: &mut dyn FnMut(&ProducerDependency, &Recording<'_>) -> Result<()>,
    ) -> Result<LightingReceipt> {
        let key = rec
            .key
            .context("selected lighting requires frame-owned completion")?;
        for dependency in &self.dependencies {
            validate_dependency(dependency, rec)?;
        }
        // Complete sequence preflight, including resources of the last step.
        let mut earlier = Vec::<&Access>::new();
        for operation in &self.requirements.sequence {
            let accesses = match *operation {
                Operation::Compute(i) => {
                    let step = &self.steps[i];
                    step.bindings.validate_recording(rec, false)?;
                    step.bindings.validate_grid(step.groups)?;
                    &step.accesses
                }
                Operation::Raster(i) => {
                    let raster = &self.rasters[i];
                    raster.bindings.validate_recording(rec, true)?;
                    &raster.accesses
                }
            };
            for access in accesses {
                access.preflight_read(image_key, &earlier)?;
            }
            earlier.extend(accesses);
        }
        // One retained parent owner holds every prepared set/pipeline, upload
        // and image even if a subsequent tracker call reports an error.
        (rec.retain)(self.clone())?;
        for dependency in &self.dependencies {
            (rec.retain)(dependency.lease.clone())?;
        }
        let mut count = 0u32;
        for operation in &self.requirements.sequence {
            match *operation {
                Operation::Compute(i) => {
                    let step = &self.steps[i];
                    for access in &step.accesses {
                        access.apply(rec, image_key)?;
                    }
                    unsafe {
                        step.bindings.dispatch(rec, step.groups)?;
                    }
                }
                Operation::Raster(i) => {
                    let raster = &self.rasters[i];
                    for access in &raster.accesses {
                        access.apply(rec, image_key)?;
                    }
                    unsafe {
                        raster.encode(rec)?;
                    }
                }
            }
            count = count
                .checked_add(1)
                .context("lighting command count overflow")?;
        }
        // Make the last native buffer writes available to later selected
        // classification/lighting consumers, even when they are outside this
        // range. Image access state remains in the shared ranged tracker.
        for access in self
            .steps
            .iter()
            .flat_map(|s| &s.accesses)
            .chain(self.rasters.iter().flat_map(|r| &r.accesses))
        {
            if let Access::Buffer {
                info,
                stage,
                access,
                ..
            } = access
            {
                if access.contains(vk::AccessFlags2::SHADER_STORAGE_WRITE) {
                    let barrier = vk::BufferMemoryBarrier2::default()
                        .buffer(info.buffer)
                        .offset(info.offset)
                        .size(info.range)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .src_stage_mask(*stage)
                        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                        .dst_access_mask(
                            vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
                        );
                    unsafe {
                        rec.device.cmd_pipeline_barrier2(
                            rec.command,
                            &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
                        )
                    };
                }
            }
        }
        let commands = NonZeroU32::new(count)
            .context("empty source sequence is NoWorkBySource, not Recorded")?;
        Ok(LightingReceipt {
            frame: self.requirements.frame,
            completion: key,
            infinite_count_after: self
                .requirements
                .tiled_selected
                .then_some(self.requirements.light_count),
            commands,
            uses: self
                .steps
                .iter()
                .flat_map(|s| s.accesses.iter())
                .chain(self.rasters.iter().flat_map(|r| r.accesses.iter()))
                .cloned()
                .collect(),
        })
    }
}

pub(crate) struct LightingReceipt {
    pub frame: FrameIdentity,
    pub completion: sv_frame::FrameGeneration,
    pub infinite_count_after: Option<u32>,
    /// Dispatch commands only, not barriers/timers or successful no-op helpers.
    pub commands: NonZeroU32,
    pub uses: Vec<Access>,
}

/// Validate the exact independently sized numeric publications before upload.
/// The caller uses the existing ring to upload these prefixes; no shared N1
/// publication is allowed until `preflight_numeric_readers` succeeds.
pub(crate) fn validate_upload_contract(
    count: usize,
    records: u64,
    bins: u64,
    flags_a: u64,
    flags_b: u64,
) -> Result<()> {
    ensure!(
        count <= 384
            && records == (count as u64) * 512
            && bins == 0x1002
            && flags_a == 0x30
            && flags_b == 0x30,
        "light/bin/flag publication ranges differ from source ABI"
    );
    Ok(())
}

/// Padded dispatch domains used by the existing laser and bounds owners.
pub(crate) fn reset_grid(count: u32, capacity: u32, local: u32) -> Result<Option<[u32; 3]>> {
    ensure!(local > 0, "zero workgroup width");
    if count == 0 {
        return Ok(None);
    }
    let groups = count.div_ceil(local);
    ensure!(
        u64::from(groups) * u64::from(local) <= u64::from(capacity),
        "rounded reset grid exceeds actual leased owner capacity"
    );
    Ok(Some([groups, 1, 1]))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProxyKind {
    Portal,
    Bucket(u8),
}
impl ProxyKind {
    fn variation(self) -> Result<u16> {
        Ok(match self {
            Self::Portal => 8,
            Self::Bucket(0) => 1,
            Self::Bucket(1) => 5,
            Self::Bucket(2) => 7,
            Self::Bucket(3) => 3,
            _ => bail!("unknown source proxy bucket"),
        })
    }
    fn indices(self) -> u32 {
        if self == Self::Bucket(3) { 42 } else { 36 }
    }
}

pub(crate) struct PreparedProxy {
    kind: ProxyKind,
    pipeline: Arc<SelectedPipeline>,
    bindings: Arc<PreparedTiledBindings>,
    accesses: Vec<Access>,
    streams: Vec<(u32, BufferSlice)>,
    index: Option<BufferSlice>,
    instances: u32,
    extent: vk::Extent2D,
}
impl PreparedProxy {
    /// Check every bucket before starting the first attachmentless scope.
    pub(super) fn record_buckets(draws: &[Self], rec: &mut Recording<'_>, image: usize) -> Result<()> {
        let mut earlier = Vec::new();
        for draw in draws {
            draw.bindings.validate_recording(rec, true)?;
            for input in &draw.accesses {
                input.preflight_read(image, &earlier).with_context(|| match input {
                    Access::Image { binding, .. } => format!("proxy {:?} image {binding:?}", draw.kind),
                    _ => "proxy buffer".into(),
                })?;
            }
            earlier.extend(&draw.accesses);
        }
        for draw in draws {
            for input in &draw.accesses {
                (rec.retain)(input.lease().clone())?;
                input.apply(rec, image)?;
            }
            // The same recording and validated bindings remain live throughout this call.
            unsafe { draw.encode(rec)? };
        }
        Ok(())
    }

    /// # Safety
    /// Source-selected vertex arithmetic and all stream data are supplied by
    /// their real producer. `max_vertex` is verified against the actual immutable
    /// UINT16 index contents, not inferred from the number of indices.
    pub(crate) unsafe fn prepare(
        frame: FrameIdentity,
        kind: ProxyKind,
        pipeline: Arc<SelectedPipeline>,
        stages: &[StageBindings<'_>; 2],
        array_proofs: &[crate::startup_deferred_tiled_vk::SampledArrayProof],
        accesses: Vec<Access>,
        streams: Vec<(u32, BufferSlice)>,
        index: Option<BufferSlice>,
        max_vertex: u32,
        instances: u32,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        ensure!(
            instances > 0 && extent.width > 0 && extent.height > 0,
            "zero source proxy count/extent is not a recorded draw"
        );
        ensure!(
            pipeline.selection.effect == "deferred_tiled"
                && pipeline.selection.selector == 0
                && pipeline.selection.variation == kind.variation()?,
            "proxy kind differs from selected mounted pass"
        );
        if matches!(kind, ProxyKind::Bucket(_)) {
            require_numeric_stride(
                &pipeline,
                1,
                &stages[1],
                &sv_shader::ResourcePath::user(0, 0x50),
            )?;
        }
        validate_accesses(frame, &accesses)?;
        ensure!(
            accesses.iter().any(|a| match a {
                Access::Buffer { access, .. } | Access::Image { access, .. } =>
                    access.contains(vk::AccessFlags2::SHADER_STORAGE_WRITE),
            }),
            "proxy has no storage output"
        );
        for (stage_id, stage) in stages.iter().enumerate() {
            for descriptor in pipeline.descriptors(stage_id) {
                if matches!(
                    descriptor.kind,
                    sv_shader::DescKind::Sampler {
                        static_words: Some(_)
                    }
                ) {
                    continue;
                }
                for binding in stage
                    .bindings
                    .iter()
                    .filter(|b| b.binding == descriptor.binding && b.source == descriptor.source)
                {
                    ensure!(
                        accesses.iter().any(|a| a.covers(
                            binding,
                            descriptor,
                            if stage_id == 0 {
                                vk::PipelineStageFlags2::VERTEX_SHADER
                            } else {
                                vk::PipelineStageFlags2::FRAGMENT_SHADER
                            }
                        )),
                        "proxy resource lacks exact access range"
                    );
                }
            }
        }
        ensure!(
            streams.len() == pipeline.native.vertex_bindings().len(),
            "incomplete proxy vertex stream set"
        );
        for declaration in pipeline.native.vertex_bindings() {
            let mut matching = streams
                .iter()
                .filter(|(binding, _)| *binding == declaration.binding);
            let (_, stream) = matching.next().context("missing proxy vertex stream")?;
            ensure!(matching.next().is_none(), "duplicate proxy vertex stream");
            let elements = if declaration.input_rate == vk::VertexInputRate::INSTANCE {
                instances
            } else if kind == ProxyKind::Portal {
                60
            } else {
                max_vertex
                    .checked_add(1)
                    .context("proxy index bound overflow")?
            };
            ensure!(
                stream.buffer != vk::Buffer::null()
                    && declaration.stride > 0
                    && stream.range >= u64::from(elements) * u64::from(declaration.stride),
                "proxy stream range is too short"
            );
        }
        if kind == ProxyKind::Portal {
            ensure!(index.is_none(), "portal source is nonindexed");
        } else {
            let index = index.as_ref().context("proxy source index root missing")?;
            ensure!(
                index.buffer != vk::Buffer::null()
                    && index.offset.is_multiple_of(2)
                    && index.range >= u64::from(kind.indices()) * 2,
                "proxy index root range differs from source"
            );
        }
        let bindings = unsafe { pipeline.native.prepare_array_bindings(stages, array_proofs) }?;
        Ok(Self {
            kind,
            pipeline,
            bindings,
            accesses,
            streams,
            index,
            instances,
            extent,
        })
    }

    unsafe fn encode(&self, rec: &mut Recording<'_>) -> Result<()> {
        // Retain every stream before opening the attachmentless scope. A failed
        // retain never leaves a half-open Vulkan rendering scope.
        for (_, stream) in &self.streams {
            (rec.retain)(stream.lease.clone())?;
        }
        if let Some(index) = &self.index {
            (rec.retain)(index.lease.clone())?;
        }
        (rec.retain)(self.bindings.clone())?;
        let memory = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::HOST_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_INPUT)
            .dst_access_mask(
                vk::AccessFlags2::VERTEX_ATTRIBUTE_READ | vk::AccessFlags2::INDEX_READ,
            );
        let area = vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: self.extent,
        };
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                rec.command,
                &vk::DependencyInfo::default().memory_barriers(&[memory]),
            );
            rec.device.cmd_begin_rendering(
                rec.command,
                &vk::RenderingInfo::default()
                    .render_area(area)
                    .layer_count(1),
            );
            rec.device.cmd_set_viewport(
                rec.command,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: self.extent.width as f32,
                    height: self.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            rec.device.cmd_set_scissor(rec.command, 0, &[area]);
            for (slot, stream) in &self.streams {
                rec.device.cmd_bind_vertex_buffers(
                    rec.command,
                    *slot,
                    &[stream.buffer],
                    &[stream.offset],
                );
            }
        }
        let result = if let Some(index) = &self.index {
            unsafe {
                self.bindings
                    .draw_indexed(rec, index.clone(), self.kind.indices(), self.instances)
            }
        } else {
            unsafe { self.bindings.draw_vertices(rec, 60, self.instances) }
        };
        unsafe { rec.device.cmd_end_rendering(rec.command) };
        result
    }
}

#[cfg(test)]
#[path = "record_gpu_fixture.rs"]
mod gpu_fixture;

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;

#[cfg(test)]
mod streamed_light_tests {
    use super::*;
    use ash::vk::Handle;
    use sv_prim::startup_prim_texfamily as tex;

    const FRAME: FrameIdentity = FrameIdentity { view: 3, selected_scene_row: 19, publication: 41 };

    fn resident_suffix() -> Access {
        Access::Image {
            publication: Publication { frame: FRAME, generation: 7 },
            binding: NativeBinding::Image {
                owner: tex::STREAMED_OWNER,
                role: chokes::ImageRole::Sampled,
                image: vk::Image::from_raw(1),
                view: vk::ImageView::from_raw(2),
                format: vk::Format::R8G8B8A8_UNORM,
                extent: vk::Extent3D { width: 32, height: 32, depth: 1 },
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .base_mip_level(2)
                    .level_count(4)
                    .layer_count(1),
                dimensions: (6, 1),
                clear: None,
                lease: Arc::new(1u8),
            },
            dimensions: [6, 1],
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            reads_old: true,
        }
    }

    #[test]
    fn streamed_suffix_preserves_publication_lease_and_exact_range() -> Result<()> {
        let access = resident_suffix();
        let sample = StreamedLightSample::new(FRAME, &access, 0)?;
        assert!(Arc::ptr_eq(access.lease(), sample.lease()));
        assert_eq!(access.publication(), sample.access().publication());
        let Access::Image { binding: NativeBinding::Image { range, .. }, .. } = sample.access()
        else { unreachable!() };
        assert_eq!((range.base_mip_level, range.level_count), (2, 4));
        assert!(sample.preflight(0, 1).is_err());
        for family in [vk::QUEUE_FAMILY_IGNORED, vk::QUEUE_FAMILY_EXTERNAL, vk::QUEUE_FAMILY_FOREIGN_EXT] {
            assert!(StreamedLightSample::new(FRAME, &access, family).is_err());
        }
        Ok(())
    }

    #[test]
    fn streamed_sample_rejects_stale_publication_or_non_compute_read() {
        let mut a = resident_suffix();
        assert!(StreamedLightSample::new(FrameIdentity { publication: 42, ..FRAME }, &a, 0).is_err());
        let Access::Image { publication, .. } = &mut a else { unreachable!() };
        publication.generation = 0;
        assert!(StreamedLightSample::new(FRAME, &a, 0).is_err());
        for case in 0..4 {
            let mut a = resident_suffix();
            let Access::Image { stage, access, layout, reads_old, .. } = &mut a else { unreachable!() };
            match case {
                0 => *stage |= vk::PipelineStageFlags2::FRAGMENT_SHADER,
                1 => *access |= vk::AccessFlags2::SHADER_WRITE,
                2 => *layout = vk::ImageLayout::GENERAL,
                _ => *reads_old = false,
            }
            assert!(StreamedLightSample::new(FRAME, &a, 0).is_err(), "case {case}");
        }
    }

    #[test]
    fn streamed_sample_requires_real_color_2d_view_and_native_bounds() {
        for case in 0..13 {
            let mut a = resident_suffix();
            let Access::Image {
                binding: NativeBinding::Image {
                    owner, role, view, extent, usage, range, dimensions: native, ..
                },
                dimensions,
                ..
            } = &mut a else { unreachable!() };
            match case {
                0 => *owner = tex::PLACEHOLDER_OWNER,
                1 => *owner = crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER,
                2 => *role = chokes::ImageRole::Color,
                3 => *view = vk::ImageView::null(),
                4 => extent.depth = 2,
                5 => *usage = vk::ImageUsageFlags::TRANSFER_DST,
                6 => range.level_count = 5,
                7 => range.aspect_mask = vk::ImageAspectFlags::DEPTH,
                8 => native.0 = 5,
                9 => {
                    native.1 = 2;
                    dimensions[1] = 2;
                    range.layer_count = 2;
                }
                10 => range.level_count = 3,
                11 => {
                    native.1 = 2;
                    dimensions[1] = 2;
                }
                _ => range.base_array_layer = 1,
            }
            assert!(StreamedLightSample::new(FRAME, &a, 0).is_err(), "case {case}");
        }
    }

    #[test]
    fn adopted_whole_image_covers_a_resident_suffix_before_first_barrier() -> Result<()> {
        let key = 0x1240_1171;
        let handle = vk::Image::from_raw(0x1240_1171_0517);
        let mut a = resident_suffix();
        let Access::Image { binding: NativeBinding::Image { image, .. }, .. } = &mut a
        else { unreachable!() };
        *image = handle;
        let sample = StreamedLightSample::new(FRAME, &a, 3)?;
        assert!(sample.preflight(key, 3).is_err());
        chokes::adopt_layout(
            key, handle, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::SHADER_SAMPLED_READ,
        )?;
        let admitted = sample.preflight(key, 3);
        chokes::forget_vk_image(key, handle)?;
        admitted?;
        assert!(sample.preflight(key, 3).is_err());
        Ok(())
    }

    #[test]
    fn partial_upload_is_the_only_untracked_suffix_admitted() -> Result<()> {
        let key = 0x1240_1170;
        let handle = vk::Image::from_raw(0x1240_1170_0517);
        let mut a = resident_suffix();
        let Access::Image { binding: NativeBinding::Image { image, .. }, .. } = &mut a
        else { unreachable!() };
        *image = handle;
        let sample = StreamedLightSample::new(FRAME, &a, 3)?;
        assert!(sample.preflight(key, 3).is_err());
        chokes::adopt_partial_upload(key, handle)?;
        let admitted = sample.preflight(key, 3);
        let foreign = sample.preflight(key, 4);
        chokes::forget_vk_image(key, handle)?;
        admitted?;
        assert!(foreign.is_err());
        assert!(sample.preflight(key, 3).is_err());
        Ok(())
    }
}
