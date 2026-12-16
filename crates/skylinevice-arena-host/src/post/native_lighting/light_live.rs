//! Inline 062F6D30 producer, before the register and heap encoding.
use super::{
    interface::FrameIdentity,
    light_environment,
    light_numeric::{Camera, LightBytes},
    light_resources::*,
    record::{Access, Publication},
    title,
    worklists::{self, GatherInputs, LightHistory, ProducerBorrow, cpu_helpers::*},
};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services,
    startup_reader_chokes::{self, NativeBinding},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::ptr::NonNull;
use std::sync::Arc;

// Keep unresolved acceleration selections out of the GPU payload type.
#[path = "tile_bank.rs"]
pub(crate) mod tile_bank;

#[derive(Clone)]
enum CpuSource {
    Sampled(Access, Option<vk::ImageViewType>),
    PendingAcceleration,
}

/// Scoped to the actual frame owner. Keep unresolved resource provenance
/// separate from the numeric upload. An untyped common slot cannot convey it.
struct PendingLights {
    key: sv_frame::FrameGeneration,
    cluster_sample: NativeBinding,
    infinite_output: Option<super::infinite_rr::Output>,
    batch:
        super::interface::PreparedLightBatch<ResourceLease<CpuSource>, worklists::PreparedWorklist>,
    _uploads: super::record::uploads::LightUploads,
    /// CS124 inputs from the same ring epoch as `_uploads`, or the named
    /// reason row 99 has none this frame.
    classifier: Result<Cs124Inputs, String>,
}

#[derive(Clone)]
struct Cs124Inputs {
    n1: Arc<ClassifierN1>,
    selection: Arc<super::interface::SelectedPass>,
}

use super::record::{SelectedPipeline, n1::ClassifierN1};

#[derive(Default)]
pub(crate) struct LiveLighting {
    pub(crate) tiled: crate::native_mainview::tile_cache::Cache,
    history: LightHistory,
    infinite_count: Option<u32>,
    pending: Option<PendingLights>,
}

impl LiveLighting {
    pub(crate) fn discard(&mut self) {
        self.pending = None;
    }

    fn cs124(&self, key: sv_frame::FrameGeneration) -> Result<&Cs124Inputs> {
        let p = self
            .pending
            .as_ref()
            .context("CS124 N1 not produced this frame: no pending MV-08 lighting")?;
        ensure!(p.key == key, "CS124 N1 not produced this frame: lighting key changed");
        p.classifier
            .as_ref()
            .map_err(|why| anyhow::anyhow!("CS124 N1 not produced this frame: {why}"))
    }

    /// The private CS124 N1 (remap, count, unique textures) uploaded at seq 86
    /// with the sorted 738C9838 records. Row 99 binds it with `n1.frame`.
    pub(crate) fn classifier(&self, key: sv_frame::FrameGeneration) -> Result<Arc<ClassifierN1>> {
        Ok(self.cs124(key)?.n1.clone())
    }

    /// 512C3DD2 at CS124 USER[4]+D0 inherits the CS2712 sampled input.
    pub(crate) fn cluster_sample(&self, key: sv_frame::FrameGeneration) -> Result<NativeBinding> {
        let p = self.pending.as_ref().context("no pending MV-08 cluster sample")?;
        ensure!(p.key == key, "CS2712 cluster sample belongs to another frame");
        Ok(p.cluster_sample.clone())
    }

    /// The CS124 selection admitted into this frame's `consumer_manifest`;
    /// `prepare_balance` and [`balance_pipeline`] must use exactly this one.
    pub(crate) fn classifier_selection(
        &self,
        key: sv_frame::FrameGeneration,
    ) -> Result<Arc<super::interface::SelectedPass>> {
        Ok(self.cs124(key)?.selection.clone())
    }

    pub(crate) fn accept(&mut self, key: sv_frame::FrameGeneration) -> Result<()> {
        if let Some(p) = self.pending.take() {
            ensure!(p.key == key, "lighting submission changed");
            let count = u32::try_from(p.batch.numeric.len())?;
            self.history
                .commit(p.batch.history)
                .map_err(|e| anyhow::anyhow!("lighting commit {e:?}"))?;
            self.infinite_count = Some(count);
        }
        Ok(())
    }
}

struct Sources<'a> {
    m: &'a dyn TitleMemory,
    image: usize,
    frame: FrameIdentity,
    mode: u8,
}

impl SourceResources<CpuSource> for Sources<'_> {
    fn lookup_resident(&mut self, key: u32, tree: u64) -> Result<bool, ResourceError> {
        // 062F70C8..710C uses the return solely as a presence test.
        let lookup: unsafe extern "sysv64" fn(u32, u64) -> usize =
            unsafe { std::mem::transmute(self.m.global(0x697b90)) };
        Ok(unsafe { lookup(key, tree) } != 0)
    }
    fn resolve_view(&mut self, object: u64) -> Result<ObjectView<CpuSource>, ResourceError> {
        let missing = ResourceError::SelectedResourceUnavailable { object };
        let m = self.m;
        let result = (|| -> Result<_> {
            let p = usize::try_from(object)?;
            let record = m.u64_at(p + 0x28)? as usize;
            ensure!(record != 0, "missing light view");
            use sv_prim::startup_prim_texfamily as tex;
            let (binding, shape) = startup_reader_chokes::resolve_binding_with_view_type(self.image, record)?
                .with_context(|| {
                    format!(
                        "missing sampled binding {record:#x} {:?}",
                        tex::streamed_view_diagnostic(self.image, record)
                    )
                })?;
            let NativeBinding::Image {
                view,
                dimensions,
                image,
                owner,
                role,
                lease,
                ..
            } = &binding
            else {
                anyhow::bail!("light texture is a buffer")
            };
            ensure!(
                *role == startup_reader_chokes::ImageRole::Sampled
                    && *owner != tex::PLACEHOLDER_OWNER,
                "light view {record:#x} owner={owner} {:?}",
                tex::streamed_view_diagnostic(self.image, record)
            );
            let publication = if *owner == tex::STREAMED_OWNER {
                // Streamed objects embed the view instead of publishing a
                // normal record. Its retained image pins the allocation.
                let backing = tex::resolve_backing(self.image, p)
                    .context("missing streamed light backing")?;
                let expected: startup_reader_chokes::Lease = backing.image.clone();
                ensure!(
                    backing.image.image == *image && Arc::ptr_eq(lease, &expected),
                    "streamed light backing changed"
                );
                backing.generation
            } else {
                let sampled = tex::acquire_sampled_view(self.image, record, None)
                    .with_context(|| format!("light view {record:#x} owner={owner}"))?;
                ensure!(
                    *view == sampled.view() && sampled.image().image == *image,
                    "light view changed"
                );
                sampled.view_generation()
            };
            let dimensions = [dimensions.0, dimensions.1];
            let access = Access::Image {
                publication: Publication {
                    frame: self.frame,
                    generation: publication,
                },
                binding,
                dimensions,
                stage: vk::PipelineStageFlags2::COMPUTE_SHADER
                    | vk::PipelineStageFlags2::FRAGMENT_SHADER,
                access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                reads_old: true,
            };
            access.validate(self.frame)?;
            Ok(ObjectView {
                resource: ResourceLease {
                    engine_object: object,
                    publication,
                    domain: ResourceDomain::SampledView,
                    resource2: None,
                    native: CpuSource::Sampled(access, shape),
                },
                source_dimensions: [m.u16_at(p + 0x38)?, m.u16_at(p + 0x3a)?],
                source_mode_byte: m.u8_at(p + 0x42)?,
            })
        })();
        result.map_err(|e| {
            sv_core::startup_guard_log::log_now(&format!("MV-08 light texture {object:#x}: {e:#}"));
            missing
        })
    }
    fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<CpuSource>, ResourceError> {
        use super::light_numeric::numeric_api::{Resource2Override, Resource2Slot};
        let m = self.m;
        let root = m
            .global_ptr(0xbe779f8)
            .map_err(|_| ResourceError::InvalidRoot)?;
        let mut scene = Resource2Snapshot {
            frame: self.frame,
            scene_identity: root as u64,
            scene_publication: self.frame.publication,
            enabled_bits: self.mode,
            scene_present: root != 0,
            base_published: false,
            scheduler_buffer_indices: [0; 2],
            override_rows: vec![],
            slots: vec![],
        };
        if root == 0 || self.mode & 1 == 0 {
            return Ok(scene);
        }
        let ptr = |p| m.u64_at(p).map_err(|_| ResourceError::InvalidRoot);
        let word = |p| m.u32_at(p).map_err(|_| ResourceError::InvalidRoot);
        let array = ptr(root + 8)? as usize;
        if array == 0 {
            return Err(ResourceError::InvalidRoot);
        }
        scene.base_published = ptr(array)? != 0;
        if !scene.base_published {
            return Ok(scene);
        }
        let count = (word(m.global(0xbe779f0))? as i32).max(0) as usize;
        if count > 0 {
            if count > 30 {
                return Err(ResourceError::RangeOutOfBounds);
            }
            scene.scheduler_buffer_indices = [
                word(m.global(0xe6b6fe8))? as i32,
                word(m.global(0xe6b6fec))? as i32,
            ];
            for i in 0..count {
                let row = m.global(0xbe77810) + 16 * i;
                scene.override_rows.push(Resource2Override {
                    active: [word(row)?, word(row + 4)?],
                    light_key: ptr(row + 8)?,
                });
            }
        }
        // The factory allocates one pointer per scene layer. Only the
        // engine identity survives this read. No console descriptor access.
        let layers = word(root + 0x10c)? as usize;
        for i in 0..layers.min(3 + count) {
            let slot = match i {
                0 => Resource2Slot::Base,
                1 => Resource2Slot::Profile100,
                2 => Resource2Slot::Profile80,
                n => Resource2Slot::LightOverride((n - 3) as u32),
            };
            let object = ptr(array + 8 * i)?;
            scene.slots.push((object != 0).then_some(ResourceLease {
                engine_object: object,
                publication: self.frame.publication,
                domain: ResourceDomain::AccelerationPointer16,
                resource2: Some(Resource2Provenance {
                    scene_identity: scene.scene_identity,
                    scene_publication: scene.scene_publication,
                    slot,
                }),
                native: CpuSource::PendingAcceleration,
            }));
        }
        Ok(scene)
    }
}

fn words(m: &dyn TitleMemory, base: usize, len: usize) -> Result<Vec<u32>> {
    (0..len).map(|i| m.u32_at(base + 4 * i)).collect()
}

fn camera(m: &dyn TitleMemory, tls: usize) -> Result<(usize, Camera)> {
    let p = m.u64_at(tls - 0x20)? as usize;
    ensure!(p != 0, "missing active light camera");
    let sign = m.u32_at(m.global(0x9c7be20))?;
    let mut camera = Camera {
        axis: [0.; 4],
        origin: [0.; 4],
    };
    for i in 0..4 {
        camera.axis[i] = f32::from_bits(m.u32_at(p + 0xe0 + i * 4)? ^ sign);
        camera.origin[i] = m.f32_at(p + 0xf0 + i * 4)?;
    }
    Ok((p, camera))
}

fn selected_indices(m: &dyn TitleMemory, bank: usize) -> Result<Vec<u16>> {
    let n = m.u32_at(m.global(0xb536d20) + 4 * bank)? as usize;
    ensure!(n <= 384, "light index list exceeds 768-byte bank: {n}");
    let base = m.global(0xb536720) + 768 * bank;
    (0..n).map(|i| m.u16_at(base + 2 * i)).collect()
}

// Base tables shared by VS154/156/158/160 and PS344. Frame-local
// bindings carry the owner lease through descriptor creation and retirement.
fn proxy_buffers(
    pipeline: &super::record::SelectedPipeline,
    stage: usize,
    instances: &crate::startup_reader_draws::BufferSlice,
    numeric: &crate::startup_reader_draws::BufferSlice,
    root: &crate::startup_reader_draws::BufferSlice,
    projection: &crate::startup_reader_draws::BufferSlice,
    camera: &crate::startup_reader_draws::BufferSlice,
) -> Result<Vec<crate::startup_deferred_tiled_vk::Binding>> {
    use crate::startup_deferred_tiled_vk::{Binding, Resource};
    let mut result = Vec::new();
    for d in pipeline.descriptors(stage) {
        let path = &d.source;
        let slice = match (path.user_sgpr, path.chain.as_slice(), path.byte) {
            (2, [], 0) => instances,                // CFF11CA5, stride 88h
            (0, [], 0x40) => root,                  // 6E8725E4
            (2, [], 0x30) => projection,            // 314B8C17
            (2, [(0xb0, false)], 0) => camera,      // 07487391
            (0, [], 0x50) if stage == 1 => numeric, // 738C9838
            _ => continue,
        };
        ensure!(
            !path.dynamic && d.kind == sv_shader::DescKind::StorageBuffer && !d.writable,
            "light proxy input contract changed {d:?}"
        );
        result.push(Binding {
            source: path.clone(),
            binding: d.binding,
            resource: Resource::Buffer(vk::DescriptorBufferInfo {
                buffer: slice.buffer,
                offset: slice.offset,
                range: slice.range,
            }),
            lease: slice.lease.clone(),
        });
    }
    Ok(result)
}

/// Bound views that are not Float, by stage index (0 vertex, 1 pixel) and resource path
/// (VUID-vkCmdDrawIndexed-format-07753: the declared component must follow the bound format).
pub(super) fn proxy_signature(
    stages: &[(Vec<crate::startup_deferred_tiled_vk::Binding>, Vec<u32>)],
) -> crate::startup_sv_pixel_binding::binder::CompSignature {
    use crate::startup_deferred_tiled_vk::Resource;
    use crate::startup_sv_pixel_binding::binder::{self, CompHint, CompSignature};
    let mut hints = Vec::new();
    for (stage, (bindings, _)) in stages.iter().enumerate() {
        for b in bindings {
            let (format, storage) = match &b.resource {
                Resource::Image { format, storage, .. } => (*format, *storage),
                Resource::Texel { format, .. } => (*format, false),
                _ => continue,
            };
            let comp = binder::format_component(format);
            if format == vk::Format::UNDEFINED || comp == sv_shader::Comp::Float {
                continue;
            }
            let typed = storage && !b.source.dynamic && binder::storage_image_format(format).is_some();
            hints.push(CompHint {
                stage: stage as u32,
                path: b.source.key(),
                comp,
                storage: typed.then_some(format),
            });
        }
    }
    hints.sort_by(|a, b| (a.stage, &a.path).cmp(&(b.stage, &b.path)));
    hints.dedup();
    CompSignature(hints)
}

/// Every stage of the selected pass lowers with the same hints, keyed by resource path.
pub(super) fn proxy_hints(
    comps: &crate::startup_sv_pixel_binding::binder::CompSignature,
) -> Result<sv_shader::reflect::ReflectOptions> {
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    for hint in &comps.0 {
        if let Some(previous) = hints.comp_hints.insert(hint.path.clone(), hint.comp) {
            ensure!(previous == hint.comp, "MV-08 proxy {} bound as {previous:?} and {:?}", hint.path, hint.comp);
        }
        if let Some(format) = hint
            .storage
            .and_then(crate::startup_sv_pixel_binding::binder::storage_image_format)
        {
            hints.storage_formats.insert(hint.path.clone(), format);
        }
    }
    Ok(hints)
}

/// The shared component refusal for the proxy's resolved bindings, all mismatches together.
pub(super) fn proxy_component_refusals(
    variation: u16,
    stages: &[(Vec<crate::startup_deferred_tiled_vk::Binding>, Vec<u32>)],
) -> Vec<String> {
    use crate::startup_deferred_tiled_vk::Resource;
    let mut refused = Vec::new();
    for (stage, (bindings, _)) in stages.iter().enumerate() {
        for b in bindings {
            let (format, declared) = match &b.resource {
                Resource::Image { format, comp, .. } | Resource::Texel { format, comp, .. } => (*format, *comp),
                _ => continue,
            };
            let bound = crate::startup_sv_pixel_binding::binder::format_component(format);
            if format != vk::Format::UNDEFINED && bound != declared {
                refused.push(format!(
                    "MV-08 proxy variation={variation} stage={stage} binding {} {}: component type refusal, declares {declared:?}, bound view {format:?} is {bound:?}",
                    b.binding,
                    b.source.key()
                ));
            }
        }
    }
    refused
}

type ProxyVariantKey = (u64, u16, u16, bool, crate::startup_sv_pixel_binding::binder::CompSignature);
type ProxyVariants = std::collections::HashMap<ProxyVariantKey, Arc<SelectedPipeline>>;
static PROXY_VARIANTS: std::sync::Mutex<Option<ProxyVariants>> = std::sync::Mutex::new(None);

/// The proxy pipeline lowered for one component signature, built on first use and cached.
fn proxy_variant(
    image: usize,
    db: &crate::startup_effect_readiness::EffectReadiness,
    pass: &super::interface::SelectedPass,
    without_volumes: bool,
    comps: crate::startup_sv_pixel_binding::binder::CompSignature,
) -> Result<Arc<SelectedPipeline>> {
    let key = (pass.mounted_publication, pass.selector, pass.variation, without_volumes, comps);
    let cached = PROXY_VARIANTS
        .lock()
        .map_err(|_| anyhow::anyhow!("MV-08 proxy variant cache poisoned"))?
        .get_or_insert_with(Default::default)
        .get(&key)
        .cloned();
    if let Some(pipeline) = cached {
        return Ok(pipeline);
    }
    let hints = proxy_hints(&key.4)?;
    let built = build_proxy_with(image, db, pass, without_volumes, &hints)?;
    let mut cache = PROXY_VARIANTS
        .lock()
        .map_err(|_| anyhow::anyhow!("MV-08 proxy variant cache poisoned"))?;
    Ok(cache.get_or_insert_with(Default::default).entry(key).or_insert(built).clone())
}

fn build_proxy(
    image: usize,
    db: &crate::startup_effect_readiness::EffectReadiness,
    pass: &super::interface::SelectedPass,
    without_volumes: bool,
) -> Result<std::sync::Arc<super::record::SelectedPipeline>> {
    build_proxy_with(image, db, pass, without_volumes, &Default::default())
}

fn build_proxy_with(
    image: usize,
    db: &crate::startup_effect_readiness::EffectReadiness,
    pass: &super::interface::SelectedPass,
    without_volumes: bool,
    hints: &sv_shader::reflect::ReflectOptions,
) -> Result<std::sync::Arc<super::record::SelectedPipeline>> {
    use crate::{
        startup_deferred_cpu_recipes::FixedDescriptor, startup_deferred_tiled_cpu,
        startup_deferred_tiled_vk::ProxyRaster,
    };
    use sv_prim::startup_state_registry::{DepthStencilState, RasterState};
    // 062FA3B4..A424 supply the one-based PSO slot to 062FCF77.
    let slot = match pass.variation {
        1 => 1,
        5 => 2,
        7 => 3,
        3 => 4,
        v => anyhow::bail!("unknown light proxy variation {v}"),
    };
    let recipe = startup_deferred_tiled_cpu::tiled_recipe(image, 0xb3efc60 + 8 * slot)?
        .context("missing mounted proxy recipe")?;
    let fixed = &recipe.startup.fixed;
    ensure!(
        u16::from(recipe.selector) == pass.selector
            && u16::from(recipe.variation) == pass.variation
            && recipe.state.layout == 0
            && recipe.state.depth_stencil == fixed[0].id
            && recipe.state.rasterizer == fixed[2].id as u8,
        "proxy recipe selection changed"
    );
    let FixedDescriptor::DepthStencil(d) = &fixed[0].descriptor else {
        anyhow::bail!("proxy depth key")
    };
    let FixedDescriptor::Rasterizer(r) = &fixed[2].descriptor else {
        anyhow::bail!("proxy raster key")
    };
    let mut depth = DepthStencilState::from_key(d)?;
    // Depth compare ALWAYS with no writes has no observable depth effect.
    if depth.depth_compare == vk::CompareOp::ALWAYS && !depth.depth_write {
        depth.depth_test = false;
    }
    let raster = RasterState::from_key(r)?;
    ensure!(
        !depth.depth_test && !depth.depth_write && !depth.stencil_test && !depth.depth_bounds,
        "attachmentless light proxy depth {d:x?}"
    );
    ensure!(
        !raster.conservative
            && !raster.bias_enabled()
            && raster.polygon_mode == vk::PolygonMode::FILL
            && raster.overestimate
            && raster.opaque_flags == 0,
        "unsupported light proxy raster {r:x?}"
    );
    let state = ProxyRaster {
        formats: &[],
        depth_format: vk::Format::UNDEFINED,
        stencil_format: vk::Format::UNDEFINED,
        vertex_bindings: &[],
        vertex_attributes: &[],
        overestimate: raster.overestimate,
        raster: raster.to_vk(),
        depth: depth.to_vk()?,
        blend: &[],
        sample_mask: u32::MAX,
    };
    super::record::SelectedPipeline::build(
        db,
        std::sync::Arc::new(pass.clone()),
        hints,
        &Default::default(),
        Some(&state),
        without_volumes,
    )
}

pub(super) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    image: usize,
    parity: u32,
    manager: title::LaserManager,
    classifier: bool,
    backend: &mut dyn super::passes::LightingBackend,
    live: &dyn title::TitleRead,
) -> Result<u32> {
    use super::{
        select::{LaserArm, laser_arm},
        stage_transform,
    };
    use crate::{
        startup_deferred_tiled_bounds as bounds, startup_deferred_tiled_laser_fallback as laser,
        startup_deferred_tiled_masks as masks,
    };

    let env = services::job_env()?;
    let m = &ImageMemory::live()?;
    let packed = m.u64_at(m.global(0xe6b6fe8))? as i64;
    let bank = usize::try_from(packed >> 32)?;
    let indices = selected_indices(m, bank)?;
    let (active, camera) =
        camera(m, env.tls).with_context(|| format!("bank={bank} lights={}", indices.len()))?;
    let mut epoch = None;
    services::with_job_recording(&mut |rec| {
        epoch = rec.key;
        Ok(())
    })?;
    let epoch = epoch.context("lighting frame")?;
    let frame = FrameIdentity {
        view: u32::try_from(sv_frame::renderer_context::thread_context_id())?,
        selected_scene_row: m.global(title::SCENE_STATE) as u64
            + u64::from(parity ^ 1) * title::SCENE_STATE_STRIDE,
        publication: u64::from(epoch.epoch()),
    };
    let root = m.global_ptr(0xa918c50)?;
    let count = indices.iter().max().map_or(0, |i| usize::from(*i) + 1);
    let mut lights = Vec::with_capacity(count);
    ensure!(count == 0 || root != 0, "missing light array");
    for i in 0..count {
        let mut bytes = Box::new([0; 976]);
        m.read_gpu_input(root + i * 976, &mut *bytes)?;
        lights.push(LightBytes(bytes));
    }
    let table = m.global(0xb3efb80) + 16 * bank;
    let gate = m.u32_at(table + 4)?;
    let mode = m.u8_at(m.global(0xb9aaea0))?;
    let flags = if count != 0 && (gate != 0 || mode == 1) {
        let data = m.u64_at(table + 8)? as usize;
        ensure!(data != 0, "missing flag table");
        words(m, data, count)?
    } else {
        vec![]
    };
    let override_mode = m.u8_at(m.global(0xbe77800))?;
    let bits = |va| words(m, m.global(va) + 48 * bank, 12);
    let aux = (0..count)
        .map(|i| {
            m.u16_at(m.global(0xbe77100) + 768 * bank + i * 2)
                .map(|v| v as i16)
        })
        .collect::<Result<Vec<_>>>()?;
    let inputs = GatherInputs {
        frame,
        update_thread_buffer_index: packed,
        buffered_bank: bank as i32,
        reverse_indices: &indices,
        lights: &lights,
        source_bit_a: &bits(0xb536d30)?,
        source_bit_b: &bits(0xb536d90)?,
        flags_gate_u32: gate,
        source_flags: &flags,
        flags_mode_byte: mode,
        override_mode_byte: override_mode,
        override_bits: &bits(0xbe77700)?,
        separate_flag_bits: &bits(0xbe77760)?,
        aux_words: &aux,
        camera,
        numeric_environment: light_environment::capture(m, env.tls, camera.origin)?,
    };
    let mut sources = Sources {
        m,
        image,
        frame,
        mode: override_mode,
    };
    let mut scope = ();
    // The executing MainView job retains the original CPU array through the
    // helper calls and sort. Only semantic records leave this interval.
    let mut borrow = unsafe {
        ProducerBorrow::new(
            std::mem::transmute(m.global(0x62fba30)),
            &inputs,
            &mut scope,
        )
    };
    let symbols = unsafe {
        CpuSymbols {
            engine_slot: std::mem::transmute(m.global(0xe414f0)),
            proxy_radius: std::mem::transmute(m.global(0x1fa93a0)),
            sincos: std::mem::transmute(m.global(0x8f68980)),
        }
    };
    let lanes = ProxyRuntimeLanes {
        angle_scale: m.f32_at(m.global(0x9c7a850))?,
        viewport_default_lane1: m.f32_at(m.global(0x9abeee4))?,
    };
    let root = NonNull::new(root as *mut u8).unwrap_or_else(NonNull::dangling);
    let mut helpers = unsafe { OriginalCpuHelpers::new(root, &lights, symbols, lanes) }
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let sorted=worklists::gather_and_sort(&mut borrow,&mut sources,&mut helpers)
        .map_err(|e|anyhow::anyhow!("bank={bank} lights={} gate={gate} mode={mode} override={override_mode} gather {e:?}",indices.len()))?;
    let (mut batch, previous) = crate::startup_output::with_lighting(epoch, |owner| {
        ensure!(owner.pending.is_none(), "unretired lighting producer");
        let batch = worklists::prepare_batch(sorted, &owner.history, vec![])
            .map_err(|e| anyhow::anyhow!("numeric light records: {e:?}"))?;
        Ok((batch, owner.infinite_count))
    })?;
    let previous = match previous {
        Some(n) => n,
        None => m.u32_at(m.global(0xcc56940))?,
    };
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 camera={active:#x} bank={bank} source={} sorted={} proxies={:?} bins={} max={:?}",
        indices.len(),
        batch.numeric.len(),
        batch.proxies.each_ref().map(Vec::len),
        batch.depth_bins_and_footer.len(),
        f32::from_bits(batch.max_depth_bits)
    ));
    let mut pending = std::collections::BTreeSet::new();
    for r in &batch.resources {
        for resource in [&r.texture0, &r.texture1, &r.resource2]
            .into_iter()
            .flatten()
        {
            match &resource.native {
                CpuSource::Sampled(access, _) => access.validate(frame)?,
                CpuSource::PendingAcceleration => {
                    let provenance = resource
                        .resource2
                        .context("missing acceleration provenance")?;
                    pending.insert((provenance.scene_identity, resource.engine_object));
                }
            }
        }
    }
    // PS344 has no heap read of the resource2 word. Keep the unresolved
    // selections with this batch, never in the shared light table.
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let counts = batch.proxies.each_ref().map(Vec::len);
    let readers = stage_transform::proxy_readers(&db, std::sync::Arc::as_ptr(&db) as u64, counts)?;
    let count = u32::try_from(batch.numeric.len())?;
    let proxy_count = readers.len();
    batch.consumer_manifest = readers;
    if count != 0 {
        let lighting = crate::startup_post_services::effect_readiness("deferred_lighting")?;
        let pass = lighting
            .effect("deferred_lighting")
            .context("missing lighting")?
            .pass(11, 1)
            .context("infiniteRR shade")?;
        let crate::startup_effect_readiness::PassStages::Compute(id) = pass.stages else {
            anyhow::bail!("missing infiniteRR compute")
        };
        batch
            .consumer_manifest
            .push(super::interface::SelectedPass {
                effect: "deferred_lighting".into(),
                mounted_publication: std::sync::Arc::as_ptr(&lighting) as u64,
                selector: 11,
                variation: 1,
                stages: vec![stage_transform::checked_stage(&lighting, id)?],
            });
    }
    // Row 99 CS124 reads the same sorted records; it joins the reader set
    // before the upload freezes the manifest. A refusal only drops CS124.
    let cs124_reader = if !classifier {
        Err("row 99 arm off (scene_flags&1, classifier owner, owner+0x108 == 1)".to_owned())
    } else if count == 0 {
        // A.2.7: stock CS124 reads the last published 738C9838; no native
        // retained numeric slice of this frame identity exists to bind.
        Err("no sorted lights: 738C9838 has no numeric publication this frame".to_owned())
    } else {
        classifier_selection_live(live).map_err(|e| format!("{e:#}"))
    };
    match &cs124_reader {
        Ok(reader) => batch.consumer_manifest.push((**reader).clone()),
        Err(why) => sv_core::startup_guard_log::observe_once(
            "MV-08 CS124 reader refused",
            u64::from(classifier) | u64::from(count != 0) << 1,
            || format!("MV-08 CS124 reader refused: {why}"),
        ),
    }
    let readers = &batch.consumer_manifest[..proxy_count];
    // 062F7A7F..7AC7 publishes job+28, used at 062F9B54 independently of job+0.
    let slots = u32::try_from(batch.history.next_count())?;
    let arm = laser_arm(
        count,
        &title::LightingSnapshot {
            laser: manager,
            ..Default::default()
        },
    );
    let (_, ring) = crate::native_mainview::job::services(ctx).context("MV-08 frame ring")?;
    ring.enter_frame(epoch);
    let upload = super::record::uploads::upload(
        &mut ring.ring,
        &batch,
        &batch.consumer_manifest,
        stage_transform::NumericVisibility::RecorderPrivate,
    );
    // Same ring epoch as the numeric slice, written before the flush and
    // before any command references these pages.
    let cs124 = match (&upload, cs124_reader) {
        (Ok(u), Ok(selection)) => classifier_n1(&mut ring.ring, u, &batch)
            .map(|n1| Cs124Inputs {
                n1: Arc::new(n1),
                selection,
            })
            .map_err(|e| format!("{e:#}")),
        (Err(e), Ok(_)) => Err(format!("numeric upload failed: {e:#}")),
        (_, Err(why)) => Err(why),
    };
    ring.flush()?;
    let upload = upload.context("MV-08 private proxy upload")?;
    match &cs124 {
        Ok(c) => sv_core::startup_guard_log::observe_once(
            "MV-08 CS124 N1",
            c.n1.textures.len() as u64,
            || {
                format!(
                    "MV-08 CS124 N1 selector={} lights={count} unique textures={} remap bytes={}",
                    c.selection.selector,
                    c.n1.textures.len(),
                    c.n1.remap.as_ref().map_or(0, |r| r.range)
                )
            },
        ),
        Err(why) if classifier && count != 0 => sv_core::startup_guard_log::observe_once(
            "MV-08 CS124 N1 refused",
            0,
            || format!("MV-08 CS124 N1 refused: {why}"),
        ),
        Err(_) => (),
    }
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 private N1 bytes={} variations={:?} slots={slots} laser={arm:?} {:?} pending AS={pending:x?}",
        upload.numeric.as_ref().map_or(0, |slice| slice.range),
        readers.iter().map(|r| r.variation).collect::<Vec<_>>(),
        manager
    ));
    let mut failures = Vec::new();
    let mut dependencies = Vec::new();
    let extent = super::proxy_extent::extent(m)?;
    let cluster_sample = crate::native_mainview::tiled_clusters::record(m, image, extent);
    if let Err(e) = &cluster_sample {
        dependencies.push(format!("062F822A {e:#}"));
    }
    let infinite = super::infinite_rr::record(ctx, m, image, active, count, previous, &upload);
    match arm {
        LaserArm::NoLights => (),
        LaserArm::RtLaser => {
            let extended = m.u8_at(m.global(0xe7c2180))?;
            let code = stage_transform::inactive_laser(&db, extended, &batch.flags_b)?;
            match laser::record_empty_laser_wavefronts(image, count, &batch.flags_b, code)? {
                laser::NativeLaserFallback::Recorded { groups } if groups > 0 => {
                    sv_core::startup_guard_log::log_now(&format!(
                        "MV-08 laser CS{} AB28 empty recorded groups={groups}",
                        283u32 + 2 * u32::from(extended)
                    ))
                }
                status => anyhow::bail!("MV-08 laser inactive lanes {status:?}"),
            }
        }
        LaserArm::Fallback => match laser::record_native_laser_fallback(image, count)? {
            laser::NativeLaserFallback::Recorded { groups } if groups > 0 => {
                sv_core::startup_guard_log::log_now(&format!(
                    "MV-08 laser CS282 recorded groups={groups}"
                ))
            }
            status => anyhow::bail!("MV-08 laser fallback {status:?}"),
        },
    }
    match backend.tile_mask_reset(image)? {
        masks::NativeMaskReset::Recorded { groups } if groups > 0 => {
            super::passes::emit_declarations(ctx, live, image, super::decl::Step::TiledMaskReset);
            sv_core::startup_guard_log::log_now(&format!(
                "MV-08 mask reset recorded groups={groups}"
            ))
        }
        status => anyhow::bail!("MV-08 mask reset {status:?}"),
    }
    // 062F92EC..9324 precedes the bounds reset and the four bucket draws.
    let candidates = super::proxy_portals::candidates(m, bank, count)?;
    let mut selected = Vec::new();
    for &base in &candidates {
        if super::portal_selection::selected(
            m,
            base,
            camera.origin,
            &batch.title_light_ids,
            &lights,
        )? {
            selected.push(base);
        }
    }
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 enabled portal candidates={} selected={}",
        candidates.len(),
        selected.len()
    ));
    if !selected.is_empty() {
        match record_portals(ctx, m, image, frame, epoch, env.tls, active, extent, &selected) {
            Ok(0) => (),
            Ok(n) => sv_core::startup_guard_log::log_now(&format!(
                "MV-08 portal draws recorded portals={n} vertices={}",
                n * super::portal_draw::VERTICES
            )),
            Err(e) => dependencies.push(format!("062FB4BA portal draws: {e:#}")),
        }
    }
    match bounds::record_native_bounds_reset(image, slots)? {
        bounds::NativeBoundsReset::Recorded { groups } if groups > 0 => {
            sv_core::startup_guard_log::log_now(&format!(
                "MV-08 bounds CS278 recorded groups={groups}"
            ))
        }
        bounds::NativeBoundsReset::NoWork if slots == 0 => (),
        status => anyhow::bail!("MV-08 bounds reset {status:?}"),
    }
    let mut programs = Vec::new();

    let mut streams = Vec::new();
    for pass in readers {
        let (bucket, root, size) = match pass.variation {
            1 => (0, 0xbe45c58, 36),
            5 => (1, 0xbe45c58, 36),
            7 => (2, 0xbe45c58, 36),
            3 => (3, 0xb3efc88, 42),
            v => anyhow::bail!("unexpected variation {v}"),
        };
        let index = m
            .global_ptr(root)
            .and_then(|object| crate::startup_row181_indices::proxy_index(image, object, size));
        match index {
            Ok((indices, max)) => {
                let instances = upload.proxies[bucket]
                    .as_ref()
                    .context("missing proxy stream")?;
                ensure!(
                    instances.range == 136 * counts[bucket] as u64,
                    "proxy stream stride"
                );
                streams.push((bucket, indices, max, instances));
            }
            Err(e) => failures.push(format!("root {root:x}: {e:#}")),
        }
        let flags = batch.proxies[bucket]
            .iter()
            .fold(0u32, |acc, p| acc | p.words[11]);
        sv_core::startup_guard_log::log_now(&format!(
            "MV-08 proxy bucket={bucket} flags={flags:#x}"
        ));
        match build_proxy(image, &db, pass, flags & 0x0ffc_0000 == 0) {
            Ok(pipeline) => programs.push(pipeline),
            Err(e) => failures.push(format!("variation {}: {e:#}", pass.variation)),
        }
    }
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 Vulkan proxy pipelines built={:?} errors={failures:?}",
        programs
            .iter()
            .map(|p| (
                p.selection.variation,
                p.descriptors(0).len(),
                p.descriptors(1).len()
            ))
            .collect::<Vec<_>>()
    ));
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 proxy streams bucket/index count/max/instance bytes={:?}",
        streams
            .iter()
            .map(|(b, i, m, s)| (*b, i.range / 2, *m, s.range))
            .collect::<Vec<_>>()
    ));
    if !programs.is_empty() {
        use crate::native_geometry::depth_lists;
        use crate::native_mainview::camera as view;
        let root = depth_lists::acquire_first_root(m);
        let row = depth_lists::projection_row(m, env.tls);
        let mut bytes = [0; view::SNAPSHOT_BYTES];
        let camera = m
            .read(active, &mut bytes)
            .and_then(|_| view::CameraSnapshot::from_bytes(&bytes));
        if let Err(e) = &root {
            failures.push(format!("A146 {e:#}"));
        }
        if let Err(e) = &row {
            failures.push(format!("A286 {e:#}"));
        }
        if let Err(e) = &camera {
            failures.push(format!("07487391 {e:#}"));
        }
        if let (Ok(root), Ok(row), Ok(camera)) = (root, row, camera) {
            let (binds, ring) =
                crate::native_mainview::job::services(ctx).context("proxy frame ring")?;
            let projection = ring.ring.write(&row, row.len() as u64)?.buffer_slice();
            let (_, p) = view::transform_and_projection(&camera);
            let cam = ring.ring.write(&p, p.len() as u64)?.buffer_slice();
            let rows = super::proxy_rows::capture(m, bank)?
                .map(|(vectors, constants)| -> Result<_> {
                    Ok(super::proxy_pixel::LightRows {
                        vectors: ring.ring.write(&vectors, vectors.len() as u64)?,
                        constants: ring.ring.write(&constants, 128)?,
                    })
                })
                .transpose()?;
            ring.flush()?;
            let device = crate::vk_device::lock_renderer_pool()?
                .as_ref()
                .context("proxy renderer")?
                .device
                .clone();
            let pixel = super::proxy_pixel::PixelInputs {
                image,
                m,
                device: &device,
                uploads: &upload,
                tables: &binds.tables,
                rows: rows.as_ref(),
            };
            let numeric = upload
                .numeric
                .as_ref()
                .context("missing proxy N1")?
                .buffer_slice();
            use super::record::{PreparedProxy, ProxyKind};
            use crate::startup_deferred_tiled_vk::StageBindings;

            let mut draws = Vec::new();
            for base in &programs {
                let Some((bucket, indices, max, instances)) = streams
                    .iter()
                    .find(|(b, _, _, _)| [1, 5, 7, 3][*b] == base.selection.variation)
                else {
                    continue;
                };
                // Resolve on the default pipeline; a non-Float bound view selects the variant
                // lowered for the draw's component signature and resolves again against it.
                let mut current = base.clone();
                let mut specialized = false;
                let (accesses, stages) = loop {
                let pipeline = &current;
                let mark = failures.len();
                let mut accesses = Vec::new();
                let mut stages = Vec::new();
                for stage in 0..2 {
                    let mut bindings = proxy_buffers(
                        pipeline,
                        stage,
                        &instances.buffer_slice(),
                        &numeric,
                        &root,
                        &projection,
                        &cam,
                    )?;
                    let layout = pipeline.push_layout(stage);
                    let mut push = vec![0; layout.dwords as usize];
                    let mut strides = std::collections::BTreeMap::new();
                    for d in pipeline.descriptors(stage) {
                        let mut resolve = || -> Result<_> {
                            let (bound, native, stride) =
                                if let Some(b) = bindings.iter().find(|b| b.binding == d.binding) {
                                    let stride = match (d.source.user_sgpr, d.source.byte) {
                                        (2, 0) if d.source.chain.is_empty() => Some(136),
                                        (0, 0x50) => Some(512),
                                        _ => None,
                                    };
                                    (b, None, stride)
                                } else {
                                    ensure!(stage == 1, "unknown vertex input");
                                    let (b, native, stride) = pixel.resolve(d)?;
                                    bindings.push(b);
                                    (bindings.last().unwrap(), native, stride)
                                };
                            let publication = Publication {
                                frame,
                                generation: frame.publication,
                            };
                            let access = super::proxy_access::access(
                                publication,
                                stage,
                                d,
                                bound,
                                &pixel,
                                native,
                            )?;
                            accesses.push(access);
                            if let Some(stride) = stride {
                                strides.insert(d.binding, stride);
                            }
                            Ok(())
                        };
                        if let Err(e) = resolve() {
                            let why = format!("{}: {e:#}", d.source.key());
                            if !failures.contains(&why) {
                                failures.push(why);
                            }
                        }
                    }
                    // USER table pointers are consumed by descriptor resolution.
                    for field in &layout.fields {
                        if field.name == "user" {
                            continue;
                        }
                        let id = field
                            .name
                            .strip_prefix("buffer_stride_")
                            .and_then(|v| v.parse::<u32>().ok());
                        if let Some(&stride) = id
                            .and_then(|i| strides.get(&i))
                            .filter(|&&s| s != 0 && field.dwords == 1)
                        {
                            push[field.at as usize] = stride;
                        } else {
                            let d = pipeline
                                .descriptors(stage)
                                .iter()
                                .find(|d| Some(d.binding) == id);
                            failures.push(format!(
                                "missing scalar {field:?} source={:?}",
                                d.map(|d| d.source.key())
                            ));
                        }
                    }
                    sv_core::startup_guard_log::log_now(&format!(
                        "MV-08 proxy variation={} stage={stage} resolved={} push={push:?} strides={strides:?}",
                        pipeline.selection.variation,
                        bindings.len()
                    ));
                    stages.push((bindings, push));
                }
                let comps = proxy_signature(&stages);
                if !specialized && failures.len() == mark && !comps.is_empty() {
                    specialized = true;
                    let flags = batch.proxies[*bucket]
                        .iter()
                        .fold(0u32, |acc, p| acc | p.words[11]);
                    match proxy_variant(image, &db, &base.selection, flags & 0x0ffc_0000 == 0, comps.clone()) {
                        Ok(variant) => {
                            sv_core::startup_guard_log::observe_once(
                                "MV-08 proxy component variant",
                                u64::from(base.selection.variation),
                                || format!("MV-08 proxy variation={} signature {comps:?}", base.selection.variation),
                            );
                            current = variant;
                            continue;
                        }
                        Err(e) => failures.push(format!(
                            "MV-08 proxy variation={} component variant {comps:?}: {e:#}",
                            base.selection.variation
                        )),
                    }
                }
                break (accesses, stages);
                };
                let pipeline = &current;
                failures.extend(proxy_component_refusals(pipeline.selection.variation, &stages));
                if !failures.is_empty() {
                    continue;
                }
                let sets = [0, 1].map(|i| StageBindings {
                    bindings: &stages[i].0,
                    push: &stages[i].1,
                });
                // Row181 validates every immutable index. VS154 reads the 136-byte
                // records by instance ID from the same bucket used for specialization.
                let prepared = unsafe {
                    PreparedProxy::prepare(
                        frame,
                        ProxyKind::Bucket(*bucket as u8),
                        pipeline.clone(),
                        &sets,
                        &[],
                        accesses,
                        Vec::new(),
                        Some(indices.clone()),
                        *max,
                        u32::try_from(counts[*bucket])?,
                        extent,
                    )
                };
                match prepared {
                    Ok(draw) => draws.push(draw),
                    Err(e) => {
                        failures.push(format!("proxy {}: {e:#}", pipeline.selection.variation))
                    }
                }
            }
            if failures.is_empty() && dependencies.is_empty() {
                ensure!(draws.len() == readers.len(), "incomplete proxy batch");
                services::with_job_recording(&mut |rec| {
                    ensure!(rec.key == Some(epoch), "stale proxy frame");
                    PreparedProxy::record_buckets(&draws, rec, image)
                })?;
                sv_core::startup_guard_log::log_now(&format!(
                    "MV-08 proxy draws recorded={} instances={counts:?} extent={extent:?}",
                    draws.len()
                ));
            }
        }
    }
    failures.extend(dependencies);
    ensure!(failures.is_empty(), "proxy input preparation {failures:?}");
    super::derived_clusters::record(m, image, &upload).context("062FA67D derived masks")?;
    let offsets = super::shadow_offsets::record(m, image, slots);
    let infinite_output = infinite.unwrap_or_else(|e| {
        failures.push(format!("infiniteRR {e:#}"));
        None
    });
    if let Err(e) = offsets {
        failures.push(format!("shadow offsets {e:#}"));
    }
    ensure!(failures.is_empty(), "tiled publications {failures:?}");
    let cluster_sample = cluster_sample?;
    crate::startup_output::with_lighting(epoch, |owner| {
        owner
            .history
            .validate_pending(&batch.history)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        owner.pending = Some(PendingLights {
            key: epoch,
            cluster_sample,
            infinite_output,
            batch,
            _uploads: upload,
            classifier: cs124,
        });
        Ok(())
    })?;
    // Clustering, tile reset, derived masks, shadow offsets, and selected work.
    let commands = 4
        + u32::from(count != 0 || previous != 0)
        + u32::from(arm != LaserArm::NoLights)
        + u32::from(slots != 0)
        + u32::try_from(proxy_count)?;
    sv_core::startup_guard_log::log_now(&format!(
        "MV-08 lighting recorded commands={commands} key={epoch:?}"
    ));
    Ok(commands)
}

/// 062FADC0..062FB4BF for the selected portal records, after the mask reset and
/// before the bounds reset. Every record first gets the 06557440 CPU publication
/// (title-visible, stock order); records that still have `+0x9F == 1` (062FB0F0)
/// then draw VS161/PS345 natively, one `vkCmdDraw(60, 1, first, 0)` each.
/// Returns the number of recorded draws; missing native inputs are one named
/// refusal listing all of them.
#[allow(clippy::too_many_arguments)]
fn record_portals(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    m: &dyn TitleMemory,
    image: usize,
    frame: FrameIdentity,
    epoch: sv_frame::FrameGeneration,
    tls: usize,
    active: usize,
    extent: vk::Extent2D,
    selected: &[usize],
) -> Result<u32> {
    use super::portal_draw as portal;
    use crate::native_mainview::camera as view;
    let constants = portal::TransformConstants::read(m)?;
    let broadcast = m.u32_at(m.global(portal::MASK_VALUE))?;
    let mut title = ImageMemory::live()?;
    let mut draws = Vec::new();
    for &base in selected {
        let record = portal::PortalRecord::read(m, base)?;
        let rows = portal::transform(&record, &constants);
        portal::publish(&mut title, tls, &rows, broadcast)?;
        // 062FB0F0: the recheck gates the stream and draw, not the publication.
        if m.u8_at(base + 0x9f)? != 1 {
            continue;
        }
        let stream = super::portal_stream::vertices(m, active, base)?;
        // The draw consumes the selected row as patched for this record.
        draws.push((stream, portal::row_snapshot(m, tls)));
    }
    if draws.is_empty() {
        return Ok(0);
    }
    let mut missing = Vec::new();
    for (i, (_, row)) in draws.iter().enumerate() {
        if let Err(e) = row {
            missing.push(format!("portal {i} A96F368C: {e:#}"));
        }
    }
    let targets = portal::targets(m, image, &mut missing);
    let projection = crate::native_geometry::depth_lists::projection_row(m, tls);
    let mut bytes = [0; view::SNAPSHOT_BYTES];
    let camera = m
        .read(active, &mut bytes)
        .and_then(|_| view::CameraSnapshot::from_bytes(&bytes));
    if let Err(e) = &projection {
        missing.push(format!("314B8C17 A286: {e:#}"));
    }
    if let Err(e) = &camera {
        missing.push(format!("07487391 camera: {e:#}"));
    }
    let format = |b: &crate::startup_reader_chokes::NativeBinding| match b {
        crate::startup_reader_chokes::NativeBinding::Image { format, .. } => *format,
        _ => vk::Format::UNDEFINED,
    };
    let db = crate::startup_post_services::effect_readiness("deferred_tiled")?;
    let formats = targets
        .as_ref()
        .map(|t| (t.color.as_ref().map(format), format(&t.depth)));
    let pipeline = formats.and_then(|(color, depth)| {
        portal::pipeline(image, &db, color, depth, Default::default())
            .map_err(|e| missing.push(format!("VS161/PS345 pipeline: {e:#}")))
            .ok()
    });
    let (Some(targets), Some(mut current), Ok(projection), Ok(camera), Some((color, depth)), true) =
        (targets, pipeline, projection, camera, formats, missing.is_empty())
    else {
        anyhow::bail!("missing native portal inputs {missing:?}")
    };
    let (_, ring) = crate::native_mainview::job::services(ctx).context("portal frame ring")?;
    let mut vertices = Vec::with_capacity(draws.len() * 960);
    for (stream, _) in &draws {
        for value in stream.iter().flatten() {
            vertices.extend_from_slice(&value.to_bits().to_le_bytes());
        }
    }
    let stream = ring.ring.write(&vertices, vertices.len() as u64)?.buffer_slice();
    let projection = ring.ring.write(&projection, projection.len() as u64)?.buffer_slice();
    let (_, p) = view::transform_and_projection(&camera);
    let camera = ring.ring.write(&p, p.len() as u64)?.buffer_slice();
    let mut rows = Vec::with_capacity(draws.len());
    for (_, row) in &draws {
        let row = row.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        rows.push(ring.ring.write(row, row.len() as u64)?.buffer_slice());
    }
    ring.flush()?;
    let buffers = portal::PortalBuffers { projection, camera };
    // Resolve on the default pipeline; a non-Float bound view selects the variant
    // lowered for the draw's component signature (AA3b) and resolves again.
    let mut specialized = false;
    let stages = loop {
        let mut failures = Vec::new();
        let stages: Vec<_> = rows
            .iter()
            .map(|row| portal::bindings(&current, &targets, &buffers, row, &mut failures))
            .collect();
        let comps = proxy_signature(&stages[0]);
        if !specialized && failures.is_empty() && !comps.is_empty() {
            specialized = true;
            sv_core::startup_guard_log::observe_once("MV-08 portal component variant", 8, || {
                format!("MV-08 portal signature {comps:?}")
            });
            current = portal::pipeline(image, &db, color, depth, comps)?;
            continue;
        }
        for s in &stages {
            for why in proxy_component_refusals(8, s) {
                if !failures.contains(&why) {
                    failures.push(why);
                }
            }
        }
        ensure!(failures.is_empty(), "portal bindings {failures:?}");
        break stages;
    };
    let mut prepared = Vec::with_capacity(stages.len());
    for (i, s) in stages.iter().enumerate() {
        // Stock order: draw i uses the i-th 60-vertex reserve of the frame stream.
        let first = u32::try_from(i)? * portal::VERTICES;
        prepared.push(portal::prepare(frame, &current, s, first)?);
    }
    let batch = portal::PortalBatch {
        image,
        targets: &targets,
        stream,
        extent,
        draws: prepared,
    };
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(epoch), "stale portal frame");
        batch.record(rec)
    })?;
    Ok(u32::try_from(batch.draws.len())?)
}

/// 0643BEE0 reads its technique byte at `owner+0x84` (`movzx [rdi+0x84]`,
/// pass record `+24` = variation 1), not the CS121/122 byte at `owner+0x86`.
const CS124_SELECTOR: u64 = 0x84;

fn classifier_selection_live(live: &dyn title::TitleRead) -> Result<Arc<super::interface::SelectedPass>> {
    use title::Addr;
    let owner = live.u64(Addr::Global(title::CLASSIFIER_OWNER_CELL))?;
    ensure!(owner != 0, "classifier owner 0BE846A8 is null");
    let selector = live.u8(Addr::Ptr(owner + CS124_SELECTOR))?;
    let arm = live.u8(Addr::Ptr(owner + title::CLASSIFIER_ASYNC))?;
    sv_core::startup_guard_log::observe_once(
        "MV-08 CS124 selector",
        u64::from(selector) | u64::from(arm) << 8,
        || format!("MV-08 CS124 owner={owner:#x} selector[+0x84]={selector} owner+0x108={arm}"),
    );
    let db = crate::startup_post_services::effect_readiness("cascadeshadows_classify")?;
    let reader = super::stage_transform::classifier_reader(
        &db,
        Arc::as_ptr(&db) as u64,
        u16::from(selector),
    )?;
    Ok(Arc::new(reader))
}

/// Texture0 of each sorted light, aligned with `batch.numeric`.
fn classifier_n1(
    ring: &mut sv_prim::bind_tables::FrameRing,
    upload: &super::record::uploads::LightUploads,
    batch: &super::interface::PreparedLightBatch<
        ResourceLease<CpuSource>,
        worklists::PreparedWorklist,
    >,
) -> Result<ClassifierN1> {
    ensure!(
        batch.resources.len() == batch.numeric.len(),
        "CS124 texture0 rows differ from the sorted numeric records"
    );
    let texture0 = batch
        .resources
        .iter()
        .map(|r| match r.texture0.as_ref().map(|t| &t.native) {
            None => Ok(None),
            Some(CpuSource::Sampled(a, shape)) => Ok(Some((a.clone(), *shape))),
            // Only resource2 carries acceleration selections (Sources above).
            Some(CpuSource::PendingAcceleration) => {
                anyhow::bail!("CS124 texture0 is an unresolved acceleration selection")
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let classifier = ClassifierN1::upload(ring, upload, &texture0, &batch.numeric)?;
    if texture0.iter().any(|t| matches!(t, Some((_, Some(vk::ImageViewType::CUBE))))) {
        sv_core::startup_guard_log::observe_once("MV-08 CS124 cube rows", 0, || {
            let mut rows = [0usize; 4];
            let mut cubes = Vec::new();
            for (i, (source, row)) in texture0.iter().zip(&batch.numeric).enumerate() {
                let kind = (row.words_00_2f[6] >> 30) as usize;
                if let Some((_, shape)) = source {
                    rows[kind] += 1;
                    if *shape == Some(vk::ImageViewType::CUBE) {
                        cubes.push((i, kind));
                    }
                }
            }
            format!("CS124 sorted texture0 rows by type={rows:?} cube (row,type)={cubes:?} selected views={}",
                classifier.textures.len())
        });
    }
    Ok(classifier)
}

/// CS124 reads the classifier list, C98A8B9B and B95E05A2 as unsigned integers.
const BALANCE_HINTS_VERSION: u32 = 3;
fn balance_hints() -> sv_shader::reflect::ReflectOptions {
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    hints.comp_hints.insert(
        sv_shader::ResourcePath::user(2, 0x620).key(),
        sv_shader::Comp::Uint,
    );
    // C98A8B9B at 09E1B0E8 links B9AAA4C to BF6DFC0 at 036A7729,
    // the same full-resolution R32_UINT primary as CS2706 plane 0.
    hints.comp_hints.insert(
        sv_shader::ResourcePath::user(4, 0x90).key(),
        sv_shader::Comp::Uint,
    );
    // 041FD97D creates key 00500046 at B9AAB60 with format 2A (R32_UINT).
    hints.comp_hints.insert(
        sv_shader::ResourcePath::user(4, 0x150).key(),
        sv_shader::Comp::Uint,
    );
    hints
}

type BalanceKey = (u64, u16, u16, [u8; 32], [u8; 32], u32, u32);
type BalanceCache = std::collections::HashMap<BalanceKey, Arc<SelectedPipeline>>;
static BALANCE: std::sync::Mutex<Option<BalanceCache>> = std::sync::Mutex::new(None);

fn balance_cache<T>(f: impl FnOnce(&mut BalanceCache) -> T) -> Result<T> {
    let mut slot = BALANCE
        .lock()
        .map_err(|_| anyhow::anyhow!("CS124 pipeline cache poisoned"))?;
    Ok(f(slot.get_or_insert_with(Default::default)))
}

/// The CS124 pipeline for this N1, built on first use of each unique-texture
/// count (`ClassifierN1::validate` requires exact capacity). `selection` is
/// [`LiveLighting::classifier_selection`]; `db` is its mounted readiness.
/// A failure is logged once with the pass identity; the caller refuses
/// CS124..130 by name and still checks their independent inputs.
pub(crate) fn balance_pipeline(
    db: &crate::startup_effect_readiness::EffectReadiness,
    n1: &ClassifierN1,
    selection: &Arc<super::interface::SelectedPass>,
) -> Result<Arc<SelectedPipeline>> {
    let result = (|| -> Result<Arc<SelectedPipeline>> {
        ensure!(
            std::ptr::eq(db, selection.mounted_publication as *const _),
            "CS124 selection belongs to a different mounted publication"
        );
        let [stage] = selection.stages.as_slice() else {
            anyhow::bail!("CS124 selection stage count {}", selection.stages.len())
        };
        let textures = u32::try_from(n1.textures.len())?;
        let key = (
            selection.mounted_publication,
            selection.selector,
            selection.variation,
            stage.header_sha256,
            stage.code_sha256,
            textures,
            BALANCE_HINTS_VERSION,
        );
        if let Some(p) = balance_cache(|c| c.get(&key).cloned())? {
            return Ok(p);
        }
        let hints = balance_hints();
        let mut arrays = std::collections::BTreeMap::new();
        if textures != 0 {
            let features = crate::vk_device::lock_renderer_pool()?
                .as_ref()
                .context("CS124 renderer is absent")?
                .enabled_shader_features;
            let probe = super::stage_transform::lower_selected_variant(
                db, selection, &hints, features, false, false,
            )?;
            let binding = probe
                .first()
                .and_then(|code| {
                    code.descriptors.iter().find(|d| {
                        matches!(
                            d.detail,
                            sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                        )
                    })
                })
                .context("CS124 transformed sampled table missing")?
                .binding;
            arrays.insert((0usize, binding), textures);
        }
        // Empty `arrays` selects the proved textureless variant.
        let built = SelectedPipeline::build(db, selection.clone(), &hints, &arrays, None, false)?;
        balance_cache(|c| c.entry(key).or_insert(built).clone())
    })();
    if let Err(e) = &result {
        sv_core::startup_guard_log::observe_once(
            "MV-08 CS124 pipeline",
            n1.textures.len() as u64,
            || {
                format!(
                    "MV-08 CS124 pipeline {} selector={} variation={} textures={} refused: {e:#}",
                    selection.effect,
                    selection.selector,
                    selection.variation,
                    n1.textures.len()
                )
            },
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn cs124_uint_hints_cover_only_the_list_c98a8b9b_and_b95e05a2() {
        let hints = balance_hints();
        assert_eq!(hints.comp_hints.len(), 3);
        for path in [
            sv_shader::ResourcePath::user(2, 0x620),
            sv_shader::ResourcePath::user(4, 0x90),
            sv_shader::ResourcePath::user(4, 0x150),
        ] {
            assert_eq!(hints.comp_hints.get(&path.key()), Some(&sv_shader::Comp::Uint));
        }
    }

    #[test]
    fn proxy_raster_selects_overestimate_independently_of_secondary_state() -> Result<()> {
        use sv_prim::startup_state_registry::RasterState;
        // 0394C276..2D1 builds both keys from the same scratch block.
        let mut key = [3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 2];
        let proxy = RasterState::from_key(&key)?;
        assert!(proxy.overestimate && proxy.depth_clamp && !proxy.conservative);
        assert_eq!(proxy.cull_mode, vk::CullModeFlags::FRONT);
        key[15] = 4;
        let other = RasterState::from_key(&key)?;
        assert!(!other.overestimate && other.conservative);
        Ok(())
    }

    #[test]
    fn scene_slots_follow_the_published_table_and_keep_missing_entries() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0xbe779f8), 0x30000)?;
        m.put_u64(0x30008, 0x40000)?;
        m.put_u32(0x3010c, 4)?;
        m.put_u64(0x40000, 0x50000)?;
        m.put_u64(0x40018, 0x60000)?;
        m.put_u32(m.g(0xbe779f0), 1)?;
        m.put_u32(m.g(0xbe77814), 1)?;
        m.put_u64(m.g(0xbe77818), 0x1234)?;
        m.put_u32(m.g(0xe6b6fec), 1)?;
        let frame = FrameIdentity {
            view: 0,
            selected_scene_row: 1,
            publication: 2,
        };
        let mut sources = Sources {
            m: &m,
            image: 0,
            frame,
            mode: 1,
        };
        let scene = sources.resource2_snapshot().unwrap();
        assert_eq!(scene.scheduler_buffer_indices, [0, 1]);
        assert_eq!(scene.override_rows[0].active, [0, 1]);
        assert_eq!(scene.override_rows[0].light_key, 0x1234);
        assert!(scene.slots[1].is_none());
        let last = scene.slots[3].as_ref().unwrap();
        assert_eq!(last.engine_object, 0x60000);
        assert_eq!(last.resource2.unwrap().scene_identity, 0x30000);
        assert!(matches!(last.native, CpuSource::PendingAcceleration));
        Ok(())
    }

    #[test]
    fn buffered_indices_preserve_order_and_duplicates() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0xb536d20) + 4, 3)?;
        m.write(m.g(0xb536720) + 768, &[5, 0, 2, 0, 5, 0])?;
        assert!(selected_indices(&m, 0)?.is_empty());
        assert_eq!(selected_indices(&m, 1)?, [5, 2, 5]);
        Ok(())
    }

    #[test]
    fn camera_axis_uses_bitwise_sign_and_preserves_origin() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10000 - 0x20, 0x30000)?;
        m.put_u32(m.g(0x9c7be20), 0x80000000)?;
        m.put_u32(0x300e4, 0xffc01234)?;
        m.put_f32(0x300f8, -2.5)?;
        let (_, c) = camera(&m, 0x10000)?;
        assert_eq!(c.axis[0].to_bits(), 0x80000000);
        assert_eq!(c.axis[1].to_bits(), 0x7fc01234);
        assert_eq!(c.origin[2], -2.5);
        Ok(())
    }
}
