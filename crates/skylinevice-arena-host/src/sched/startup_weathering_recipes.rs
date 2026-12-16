//! Catalog/device-scoped Weathering recipes. Lower stage artifacts off the draw
//! path, then prepare pipelines when the native render state is known.
#![allow(dead_code)]

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_sv_pixel_binding::binder;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
use sv_shader::{ComputeIn, DescKind, Lowered, Options, Stage, StageInput, StageKey};

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub(crate) enum Recipe {
    Accumulate,
    Classify,
    Tiled(u8),
    Mirror,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Link {
    Compute(StageId),
    Graphics(StageId, StageId),
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct StageVariant {
    id: StageId,
    links: Vec<(u32, Option<u32>)>,
}

struct RecipeStages {
    link: Link,
    stages: Vec<Arc<Lowered>>,
}

/// Catalog generation is implicit: one cache per prepared FXDB mount. There
/// are up to 128 tiled recipes, but stages are lowered once per stage id and
/// exact link map. Keeping links in the pixel key avoids cross-VS IO reuse.
pub(crate) struct Recipes {
    ready: HashMap<Recipe, Result<RecipeStages>>,
}

fn registers(bytes: &[u8]) -> Vec<(u32, u32)> {
    bytes
        .chunks_exact(8)
        .map(|p| {
            let [a, b, c, d, e, f, g, h] = *<&[u8; 8]>::try_from(p).expect("8-byte register pair");
            (
                u32::from_le_bytes([a, b, c, d]),
                u32::from_le_bytes([e, f, g, h]),
            )
        })
        .collect()
}

/// The two CS3146 mask views (`startup_weathering_compute` requires this format at bind time).
/// The lowering's component type follows it (AA3c).
pub(crate) const WEATHERING_MASK_FORMAT: vk::Format = vk::Format::R16_UINT;

/// `comps`: the bound views' component signature (AA3b); empty lowers the static default.
fn lower(db: &EffectReadiness, variant: &StageVariant, comps: &binder::CompSignature) -> Result<Lowered> {
    let id = variant.id;
    let bytes = db.catalog().bytes();
    let program = db
        .stage(id)
        .and_then(|stage| stage.program.as_ref())
        .context("skipped Weathering stage")?;
    let r = &program.reflection;
    let context = registers(&bytes[r.context_registers.clone()]);
    let reg = |address| context.iter().find(|r| r.0 == address).map_or(0, |r| r.1);
    // NGG stages carry VGT_SHADER_STAGES_EN (0x2d5) as the special pair at specials +8/+0xC, not in the
    // context table (r34-a1: all 70 menu family-0 headers). It selects the GS wave width and gates
    // `sv_shader::ngg::prove` (passthrough/primgen bits).
    let specials = &bytes[r.specials.clone()];
    let special = |at: usize| specials.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let stages_en = match (special(8), special(12)) {
        (Some(0x2d5), Some(value)) => Some(value),
        _ => None,
    };
    let (stage, wave32) = match id.family {
        0 => (
            Stage::Primitive,
            stages_en.context("Weathering NGG stage without its VGT_SHADER_STAGES_EN special pair")? & 0x0040_0000 != 0,
        ),
        1 => (Stage::Pixel, reg(0x1b6) & 0x8000 != 0),
        5 => (
            Stage::Compute,
            r.compute
                .as_ref()
                .context("missing Weathering compute metadata")?
                .dispatch_modifier
                & 0x8000
                != 0,
        ),
        _ => bail!("unexpected Weathering family {}", id.family),
    };
    let mut shader_registers = registers(&bytes[r.shader_registers.clone()]);
    // PS input registers and routing are in the context-register bank. The
    // lowerer's input list covers both; let actual shader values win aliases.
    for (address, value) in context {
        if !shader_registers.iter().any(|r| r.0 == address) {
            shader_registers.push((address, value));
        }
    }
    if let (0, Some(value)) = (id.family, stages_en) {
        if !shader_registers.iter().any(|r| r.0 == 0x2d5) {
            shader_registers.push((0x2d5, value));
        }
    }
    let compute = r.compute.as_ref().map(|m| ComputeIn {
        workgroup: m.workgroup.map(u32::from),
        lds_dwords: m.lds_dwords,
        workgroup_id: m.workgroup_id,
        workitem_id_components: m.workitem_id_components,
        scratch_dwords_per_thread: u32::from(m.scratch_dwords_per_thread),
    });
    let opts = Options::default();
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    if (id.family, id.ordinal) == (5, 3146) {
        ensure!(sv_shader::fnv1a64(&bytes[program.code.clone()]) == 0x201f_27ea_84a5_af59, "CS3146 code changed");
        // CS3146 loads the two R16_UINT masks at 0184/0190/019C.
        // 01B8..01C8 consumes their bits with AND, OR and unsigned compares.
        for byte in [0x7e0, 0x4c0] {
            hints.comp_hints.insert(sv_shader::ResourcePath::user(0, byte).key(), binder::format_component(WEATHERING_MASK_FORMAT));
        }
    }
    // The static hints above are the base variant; the bound views' signature wins per path.
    comps.apply(&mut hints, if id.family == 5 { vk::ShaderStageFlags::COMPUTE } else { vk::ShaderStageFlags::empty() });
    // r51-s9: stock options first; a refused pixel stage retries as the r49-p3
    // single-sample variant, whose contract `prepare_graphics` enforces.
    crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &StageInput {
            key: StageKey {
                family: id.family,
                ordinal: id.ordinal,
            },
            stage,
            code: &bytes[program.code.clone()],
            wave32,
            user_sgprs: r.user_data_dwords.end - r.user_data_dwords.start,
            direct_user_dwords: r.direct_user_dwords,
            srt_dwords: r.srt_dwords,
            embedded_cb_dqw: r.embedded_constant_buffer_dqw,
            inputs: r.inputs.iter().map(|s| s.0).collect(),
            outputs: r.outputs.iter().map(|s| s.0).collect(),
            interpolants: variant.links.clone(),
            shader_registers,
            compute,
        },
        &opts,
        &hints,
        Default::default(),
    )
    .with_context(|| format!("lower Weathering stage {}-{}", id.family, id.ordinal))
}

impl Recipes {
    pub(crate) fn prepare(db: &EffectReadiness) -> Result<Self> {
        let effect = db
            .effect("weathering")
            .context("Weathering FXDB effect missing")?;
        let aux = db
            .technique(effect, "Weathering")
            .context("Weathering aux technique missing")?
            .ordinal;
        let tiled = db
            .technique(effect, "TiledWeathering")
            .context("Weathering bank missing")?
            .ordinal;
        let mut ready = HashMap::new();
        let mut lowered = HashMap::new();
        let mut stage = |id, links| {
            let key = StageVariant { id, links };
            let lowered: &Result<Arc<Lowered>, String> = lowered
                .entry(key.clone())
                .or_insert_with(|| lower(db, &key, &binder::CompSignature::default()).map(Arc::new).map_err(|e| format!("{e:#}")));
            lowered
                .as_ref()
                .cloned()
                .map_err(|e| anyhow::anyhow!("{e}"))
        };
        for (recipe, technique, variation) in [
            (Recipe::Accumulate, aux, 0),
            (Recipe::Classify, aux, 3),
            (Recipe::Mirror, aux, 2),
        ]
        .into_iter()
        .chain((0..128).map(|i| (Recipe::Tiled(i), tiled, usize::from(i))))
        {
            let result = (|| {
                let pass = effect
                    .pass(technique, variation)
                    .context("Weathering recipe missing")?;
                match (&pass.stages, recipe) {
                    (PassStages::Compute(id), Recipe::Accumulate | Recipe::Classify) => {
                        let (ordinal, local) = if recipe == Recipe::Classify {
                            (3146, [16, 16, 1])
                        } else {
                            (3145, [8, 8, 1])
                        };
                        ensure!(
                            id.family == 5 && id.ordinal == ordinal,
                            "Weathering compute stage link changed"
                        );
                        let code = stage(*id, vec![])?;
                        ensure!(
                            code.workgroup == Some(local),
                            "Weathering compute workgroup changed"
                        );
                        Ok(RecipeStages {
                            link: Link::Compute(*id),
                            stages: vec![code],
                        })
                    }
                    (
                        PassStages::Graphics {
                            vertex,
                            fragment: Some(pixel),
                            interpolants,
                        },
                        Recipe::Tiled(_) | Recipe::Mirror,
                    ) => {
                        ensure!(
                            vertex.family == 0 && pixel.family == 1,
                            "Weathering graphics families changed"
                        );
                        ensure!(
                            recipe != Recipe::Mirror
                                || (vertex.ordinal, pixel.ordinal) == (303, 6977),
                            "Weathering mirror link changed"
                        );
                        let links = interpolants
                            .iter()
                            .map(|p| (p.fragment_input.0, p.vertex_output.map(|s| s.0)))
                            .collect();
                        let vs = stage(*vertex, vec![]);
                        let ps = stage(*pixel, links);
                        Ok(RecipeStages {
                            link: Link::Graphics(*vertex, *pixel),
                            stages: vec![vs?, ps?],
                        })
                    }
                    _ => bail!("unexpected Weathering recipe stage link"),
                }
            })();
            ready.insert(recipe, result);
        }
        Ok(Self { ready })
    }

    /// The compute recipe's stage lowered for `comps` (the default signature is the prepared base).
    /// The interface must match the base; `binder::specialize` re-checks every descriptor.
    pub(crate) fn lower_compute_variant(
        &self,
        db: &EffectReadiness,
        recipe: Recipe,
        comps: &binder::CompSignature,
    ) -> Result<Arc<Lowered>> {
        let stages = self.get(recipe)?;
        let Link::Compute(id) = stages.link else {
            bail!("expected a Weathering compute recipe");
        };
        let base = stages.stages.first().context("Weathering compute recipe has no stage")?;
        let lowered = lower(db, &StageVariant { id, links: vec![] }, comps)
            .with_context(|| format!("Weathering {recipe:?} component variant {comps:?}"))?;
        ensure!(
            lowered.workgroup == base.workgroup && lowered.push == base.push,
            "Weathering {recipe:?} component variant changed the stage interface"
        );
        Ok(Arc::new(lowered))
    }

    /// Mounted graphics pair for the selected TiledWeathering bank entry.
    pub(crate) fn tiled_stages(&self, slot: u8) -> Result<(StageId, StageId)> {
        ensure!(slot < 128, "Weathering tiled slot {slot} outside recipe bank");
        let Link::Graphics(vs, ps) = self.get(Recipe::Tiled(slot))?.link else {
            bail!("Weathering tiled slot {slot} requires a graphics pair");
        };
        Ok((vs, ps))
    }

    fn get(&self, recipe: Recipe) -> Result<&RecipeStages> {
        self.ready
            .get(&recipe)
            .context("unknown Weathering recipe")?
            .as_ref()
            .map_err(|e| anyhow::anyhow!("Weathering {recipe:?}: {e:#}"))
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum PipelineKey<K> {
    /// Stage and the component signature it was lowered for (empty = the base variant).
    Compute(StageId, binder::CompSignature),
    Graphics(Recipe, StageId, StageId, K),
}

/// `K` is the caller's full immutable native graphics state, not a recycled
/// guest pointer (must account for blend/depth/raster, all attachment formats,
/// samples, topology and vertex input). Publish the resulting Arc before draw.
pub(crate) struct PipelineCache<K> {
    device: Device,
    subgroup: u32,
    limits: vk::PhysicalDeviceLimits,
    recipes: Arc<Recipes>,
    pipelines: HashMap<PipelineKey<K>, Arc<Pipeline>>,
}

pub(crate) struct StageAbi {
    pub(crate) lowered: Arc<Lowered>,
    pub(crate) set: u32,
    pub(crate) push_offset: u32,
}

pub(crate) struct Pipeline {
    device: Device,
    pub(crate) recipe: Recipe,
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) sets: Vec<vk::DescriptorSetLayout>,
    pub(crate) stages: Vec<StageAbi>,
    // These are the original SPIR-V set/binding coordinates, not the shared binder's
    // relocated numbering. The handles must outlive the layouts, sets and their use.
    immutable_samplers: BTreeMap<(u32, u32), ImmutableSampler>,
}

struct ImmutableSampler {
    words: [u32; 4],
    handle: vk::Sampler,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            for &set in &self.sets {
                self.device.destroy_descriptor_set_layout(set, None);
            }
            for sampler in self.immutable_samplers.values() {
                self.device.destroy_sampler(sampler.handle, None);
            }
        }
    }
}

fn descriptor(kind: &DescKind) -> vk::DescriptorType {
    use vk::DescriptorType as T;
    match kind {
        DescKind::StorageBuffer => T::STORAGE_BUFFER,
        DescKind::UniformBuffer => T::UNIFORM_BUFFER,
        DescKind::SampledImage { .. } => T::SAMPLED_IMAGE,
        DescKind::StorageImage { .. } => T::STORAGE_IMAGE,
        DescKind::Sampler { .. } => T::SAMPLER,
        DescKind::TexelBuffer { storage: true, .. } => T::STORAGE_TEXEL_BUFFER,
        DescKind::TexelBuffer { storage: false, .. } => T::UNIFORM_TEXEL_BUFFER,
    }
}

// General lowerer emits direct OpDecorate / OpMemberDecorate and one push
// block. Isolate VS and PS set numbers and push spans so binding zero and
// user SGPR zero can represent different engine resources in each stage.
fn relocate(stage: &StageAbi) -> Result<Vec<u32>> {
    let mut code = stage.lowered.spirv.clone();
    ensure!(
        code.len() >= 5 && code[0] == 0x0723_0203,
        "Weathering SPIR-V header missing"
    );
    let mut at = 5;
    let mut instructions = Vec::new();
    let mut push_structures = BTreeMap::new();
    let mut push_ptr = None;
    while at < code.len() {
        let n = (code[at] >> 16) as usize;
        ensure!(
            n != 0 && n <= code.len() - at,
            "Weathering SPIR-V instruction truncated"
        );
        let op = code[at] & 0xffff;
        instructions.push((at, op, n));
        if op == 32 && n == 4 && code[at + 2] == 9 {
            push_structures.insert(code[at + 1], code[at + 3]);
        }
        if op == 59 && n >= 4 && code[at + 3] == 9 {
            ensure!(
                push_ptr.replace(code[at + 1]).is_none(),
                "multiple Weathering push blocks"
            );
        }
        at += n;
    }
    let push = push_ptr.and_then(|id| push_structures.get(&id).copied());
    let mut offsets = 0;
    for (at, op, n) in instructions {
        if op == 71 && n == 4 && code[at + 2] == 34 {
            ensure!(
                code[at + 3] == 0,
                "Weathering stage descriptor sets must start at zero"
            );
            code[at + 3] = stage.set;
        } else if op == 72 && n == 5 && code[at + 3] == 35 && push == Some(code[at + 1]) {
            code[at + 4] = code[at + 4]
                .checked_add(stage.push_offset)
                .context("Weathering SPIR-V push offset overflow")?;
            offsets += 1;
        }
    }
    ensure!(
        stage.lowered.push.dwords == 0 || offsets != 0,
        "Weathering push reflection has no SPIR-V member offsets"
    );
    Ok(code)
}

struct Module<'a>(&'a Device, vk::ShaderModule);
impl Drop for Module<'_> {
    fn drop(&mut self) {
        unsafe {
            self.0.destroy_shader_module(self.1, None);
        }
    }
}

impl<K: Clone + Eq + std::hash::Hash> PipelineCache<K> {
    pub(crate) fn new(
        device: &Device,
        subgroup: u32,
        limits: vk::PhysicalDeviceLimits,
        recipes: Arc<Recipes>,
    ) -> Self {
        Self {
            device: device.clone(),
            subgroup,
            limits,
            recipes,
            pipelines: HashMap::new(),
        }
    }

    /// # Safety
    /// Cache/device must retire after all command leases. Supplied subgroup
    /// properties must be from this logical device and its enabled features.
    pub(crate) unsafe fn prepare_compute(&mut self, recipe: Recipe) -> Result<Arc<Pipeline>> {
        let stages = self.recipes.get(recipe)?;
        let Link::Compute(id) = stages.link else {
            bail!("expected a Weathering compute recipe");
        };
        let local = stages.stages[0]
            .workgroup
            .context("missing Weathering local size")?;
        ensure!(
            local
                .into_iter()
                .zip(self.limits.max_compute_work_group_size)
                .all(|(n, max)| n != 0 && n <= max)
                && local.iter().product::<u32>() <= self.limits.max_compute_work_group_invocations,
            "Weathering workgroup exceeds device limits"
        );
        let key = PipelineKey::Compute(id, binder::CompSignature::default());
        if let Some(found) = self.pipelines.get(&key) {
            return Ok(found.clone());
        }
        let pipeline = self.compute_pipeline(recipe, stages)?;
        self.pipelines.insert(key, pipeline.clone());
        Ok(pipeline)
    }

    /// [`Self::prepare_compute`] for the stage lowered for `comps` (`Recipes::lower_compute_variant`).
    ///
    /// # Safety
    /// As [`Self::prepare_compute`].
    pub(crate) unsafe fn prepare_compute_variant(
        &mut self,
        recipe: Recipe,
        comps: &binder::CompSignature,
        lowered: Arc<Lowered>,
    ) -> Result<Arc<Pipeline>> {
        let base = self.recipes.get(recipe)?;
        let Link::Compute(id) = base.link else {
            bail!("expected a Weathering compute recipe");
        };
        let key = PipelineKey::Compute(id, comps.clone());
        if let Some(found) = self.pipelines.get(&key) {
            return Ok(found.clone());
        }
        let stages = RecipeStages { link: base.link, stages: vec![lowered] };
        let pipeline = self.compute_pipeline(recipe, &stages)?;
        self.pipelines.insert(key, pipeline.clone());
        Ok(pipeline)
    }

    fn compute_pipeline(&self, recipe: Recipe, stages: &RecipeStages) -> Result<Arc<Pipeline>> {
        let local = stages.stages[0]
            .workgroup
            .context("missing Weathering local size")?;
        ensure!(
            local
                .into_iter()
                .zip(self.limits.max_compute_work_group_size)
                .all(|(n, max)| n != 0 && n <= max)
                && local.iter().product::<u32>() <= self.limits.max_compute_work_group_invocations,
            "Weathering workgroup exceeds device limits"
        );
        let mut pipeline = self.layout(recipe, stages, &[vk::ShaderStageFlags::COMPUTE])?;
        let modules = pipeline.modules()?;
        let infos = [vk::ComputePipelineCreateInfo::default()
            .layout(pipeline.layout)
            .stage(shader(vk::ShaderStageFlags::COMPUTE, modules[0].1))];
        let handle = one(&self.device, unsafe {
            self.device
                .create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&self.device), &infos, None)
        })?;
        drop(modules);
        pipeline.pipeline = handle;
        Ok(Arc::new(pipeline))
    }

    /// # Safety
    /// A native state producer prepares `fixed` for dynamic rendering with the
    /// exact `state` key. All pointed-to state is valid until Vulkan returns;
    /// the attached formats and vertex input match the reflected VS/PS.
    pub(crate) unsafe fn prepare_graphics(
        &mut self,
        recipe: Recipe,
        state: K,
        fixed: vk::GraphicsPipelineCreateInfo<'_>,
    ) -> Result<Arc<Pipeline>> {
        let stages = self.recipes.get(recipe)?;
        let Link::Graphics(vs, ps) = stages.link else {
            bail!("expected a Weathering graphics recipe");
        };
        // r51-s9: a single-sample-contract module binds only to a pipeline whose
        // fixed rasterizationSamples is 1 (handoff-r49-int.md decision 2).
        let origins: Vec<_> = stages
            .stages
            .iter()
            .map(|lowered| crate::startup_sv_pixel_binding::ShaderOrigin::SvShader(lowered.clone()))
            .collect();
        unsafe { crate::startup_sv_pixel_binding::check_create_info(&origins, &fixed) }
            .with_context(|| format!("Weathering {recipe:?} pipeline sample count"))?;
        let key = PipelineKey::Graphics(recipe, vs, ps, state);
        if let Some(found) = self.pipelines.get(&key) {
            return Ok(found.clone());
        }
        let flags = [vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT];
        let mut pipeline = self.layout(recipe, stages, &flags)?;
        let modules = pipeline.modules()?;
        let stages = [
            shader(flags[0], modules[0].1),
            shader(flags[1], modules[1].1),
        ];
        let infos = [fixed.layout(pipeline.layout).stages(&stages)];
        let handle = one(&self.device, unsafe {
            self.device
                .create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&self.device), &infos, None)
        })?;
        drop(modules);
        pipeline.pipeline = handle;
        let pipeline = Arc::new(pipeline);
        self.pipelines.insert(key, pipeline.clone());
        Ok(pipeline)
    }

    fn layout(
        &self,
        recipe: Recipe,
        stages: &RecipeStages,
        flags: &[vk::ShaderStageFlags],
    ) -> Result<Pipeline> {
        let mut out = Pipeline {
            device: self.device.clone(),
            recipe,
            pipeline: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            sets: vec![],
            stages: vec![],
            immutable_samplers: BTreeMap::new(),
        };
        let mut offset = 0_u32;
        let mut pushes = Vec::new();
        for (index, (lowered, &stage)) in stages.stages.iter().zip(flags).enumerate() {
            ensure!(
                lowered
                    .required_subgroup_size
                    .is_none_or(|required| required == self.subgroup),
                "Weathering shader requires unsupported subgroup size"
            );
            let mut bindings = BTreeMap::new();
            let set = index as u32;
            for d in &lowered.descriptors {
                ensure!(
                    d.set == 0 && !bindings.contains_key(&d.binding),
                    "unsupported Weathering descriptor reflection"
                );
                bindings.insert(d.binding, d);
                // This package owns only the two compute recipes. Leave graphics admission
                // unchanged until it has the shared-slot and array owners it needs.
                if stage == vk::ShaderStageFlags::COMPUTE {
                    if let DescKind::Sampler { static_words: Some(words) } = d.kind {
                        let handle = binder::static_sampler(&self.device, words)
                            .with_context(|| format!("Weathering {recipe:?} binding {} static sampler", d.binding))?;
                        out.immutable_samplers.insert((set, d.binding), ImmutableSampler { words, handle });
                    }
                }
            }
            let bindings: Vec<_> = bindings.into_values().map(|d| {
                let mut binding = vk::DescriptorSetLayoutBinding::default()
                    .binding(d.binding)
                    .descriptor_count(1)
                    .descriptor_type(descriptor(&d.kind))
                    .stage_flags(stage);
                if let Some(sampler) = out.immutable_samplers.get(&(set, d.binding)) {
                    binding = binding.immutable_samplers(std::slice::from_ref(&sampler.handle));
                }
                binding
            }).collect();
            out.sets.push(unsafe {
                self.device.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
            }?);
            out.stages.push(StageAbi {
                lowered: lowered.clone(),
                set,
                push_offset: offset,
            });
            let size = lowered
                .push
                .dwords
                .checked_mul(4)
                .context("Weathering push size overflow")?;
            if size != 0 {
                pushes.push(
                    vk::PushConstantRange::default()
                        .stage_flags(stage)
                        .offset(offset)
                        .size(size),
                );
                offset = offset
                    .checked_add(size)
                    .context("Weathering push offset overflow")?;
            }
        }
        ensure!(
            offset <= self.limits.max_push_constants_size,
            "Weathering stages exceed push constant limit"
        );
        out.layout = unsafe {
            self.device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&out.sets)
                    .push_constant_ranges(&pushes),
                None,
            )
        }?;
        Ok(out)
    }
}

impl Pipeline {
    pub(crate) fn has_immutable_sampler(&self, set: u32, binding: u32, words: [u32; 4]) -> bool {
        self.immutable_samplers.get(&(set, binding)).is_some_and(|s| s.words == words)
    }

    pub(crate) fn immutable_sampler_count(&self, set: u32) -> u32 {
        self.immutable_samplers.range((set, 0)..=(set, u32::MAX)).count() as u32
    }

    pub(crate) fn on_device(&self, device: &Device) -> bool {
        self.device.handle() == device.handle()
    }

    fn modules(&self) -> Result<Vec<Module<'_>>> {
        self.stages
            .iter()
            .map(|stage| {
                let code = relocate(stage)?;
                let handle = unsafe {
                    self.device.create_shader_module(
                        &vk::ShaderModuleCreateInfo::default().code(&code),
                        None,
                    )
                }?;
                Ok(Module(&self.device, handle))
            })
            .collect()
    }
}

fn shader(
    stage: vk::ShaderStageFlags,
    module: vk::ShaderModule,
) -> vk::PipelineShaderStageCreateInfo<'static> {
    vk::PipelineShaderStageCreateInfo::default()
        .stage(stage)
        .module(module)
        .name(c"main")
}
fn one(
    device: &Device,
    result: std::result::Result<Vec<vk::Pipeline>, (Vec<vk::Pipeline>, vk::Result)>,
) -> Result<vk::Pipeline> {
    match result {
        Ok(p) => p.first().copied().context("missing Weathering pipeline"),
        Err((partial, error)) => {
            for p in partial {
                unsafe {
                    device.destroy_pipeline(p, None);
                }
            }
            Err(error).context("create Weathering pipeline")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::weathering_compute::join_stages;
    use super::*;
    use crate::startup_reader_draws::{SlotKey, Table};
    use crate::startup_sv_pixel_binding::binder::PassUserData;
    use sv_shader::{BindingDetail, Comp, Descriptor, ImageDim, PushField, PushLayout, ResourcePath, WaveModel};

    #[test]
    fn tiled_stages_use_the_selected_link_and_preserve_lowering_errors() {
        let vs = StageId { family: 0, ordinal: 7 };
        let ps = StageId { family: 1, ordinal: 23 };
        let ready = |link| Ok(RecipeStages { link, stages: vec![] });
        let recipes = Recipes {
            ready: HashMap::from([
                (Recipe::Tiled(0), ready(Link::Compute(StageId { family: 5, ordinal: 3145 }))),
                (Recipe::Tiled(1), Err(anyhow::anyhow!("pixel lowering refused"))),
                (Recipe::Tiled(127), ready(Link::Graphics(vs, ps))),
                (Recipe::Tiled(128), ready(Link::Graphics(vs, ps))),
            ]),
        };
        assert_eq!(recipes.tiled_stages(127).unwrap(), (vs, ps));
        assert!(recipes.tiled_stages(128).is_err());
        assert!(recipes.tiled_stages(0).is_err());
        assert!(recipes.tiled_stages(2).is_err());
        assert!(recipes.tiled_stages(1).unwrap_err().to_string().contains("pixel lowering refused"));
    }

    #[test]
    fn weathering_refuses_missing_sampler_before_submit() {
        // CS 5-3145: the mounted stage uses table 0 at USER[0] and table 1 at USER[2]
        // (native linker layout 00 02 ff ff ff ff ff 00 ff 00 ff 00). Reduce the
        // reflection to one descriptor from each side record and the two literal samplers.
        let descriptor = |binding, kind, source| Descriptor {
            set: 0, binding, kind, source, writable: false, detail: BindingDetail::Single,
        };
        let sampler = |binding, filter| {
            descriptor(binding, DescKind::Sampler {
                static_words: Some([0, 16_773_120, filter, 0]),
            }, ResourcePath { user_sgpr: u16::MAX, chain: vec![(u32::MAX, false)], byte: 0, dynamic: false })
        };
        let lowered = Lowered {
            stage: Stage::Compute,
            key: StageKey { family: 5, ordinal: 3145 },
            spirv: Vec::new(),
            workgroup: Some([8, 8, 1]),
            wave: WaveModel::Workgroup,
            required_subgroup_size: None,
            descriptors: vec![
                descriptor(1, DescKind::StorageBuffer, ResourcePath::user(0, 0x180)),
                descriptor(2, DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float }, ResourcePath::user(2, 0x40)),
                sampler(12, 173_015_040),
                sampler(13, 83_886_080),
            ],
            push: PushLayout { dwords: 4, fields: vec![PushField { name: "user".into(), at: 0, dwords: 4 }] },
            vertex_inputs: vec![], vertex_fetches: vec![], inputs: vec![], outputs: vec![],
            uses_lds_dwords: 0, fingerprint: 0, notes: vec![], single_sample_contract: false,
            requires_fragment_quad_control: false,
        };
        // Exercise the real join (the gate before recording), with no Vulkan entry points.
        // The metadata-only Pipeline cannot run its Vulkan destructor.
        let pipeline = std::mem::ManuallyDrop::new(Pipeline {
            device: unsafe { Device::load_with(|_| std::ptr::null(), vk::Device::null()) },
            recipe: Recipe::Accumulate,
            pipeline: vk::Pipeline::null(), layout: vk::PipelineLayout::null(), sets: vec![],
            stages: vec![StageAbi { lowered: Arc::new(lowered), set: 0, push_offset: 0 }],
            immutable_samplers: BTreeMap::new(),
        });
        let user = PassUserData { tables: [Some(0), Some(2), None, None], ..Default::default() };
        // Fields/classes match side records 0 and 5, respectively. Context slot numbers
        // are sentinels here: join admission doesn't dereference a context.
        let keys = [
            SlotKey { stage: 0, table: Table::A, slot: 13, dword: 0x180 / 8 },
            SlotKey { stage: 1, table: Table::B, slot: 19, dword: 0x40 / 8 },
        ];
        let error = join_stages(&pipeline, &[vk::ShaderStageFlags::COMPUTE], &user, &keys)
            .err().expect("an incomplete plan must not reach recording").to_string();
        assert!(error.contains("binding 12") && error.contains("binding 13") && error.contains("static sampler"),
            "refusal must identify both missing static samplers by shader binding: {error}");
    }
}
