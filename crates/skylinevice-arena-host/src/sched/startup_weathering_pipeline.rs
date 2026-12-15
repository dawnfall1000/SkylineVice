//! Before-use Vulkan pipeline for the Weathering indirect-argument generator.
//! No descriptor allocation, recording, or guest publication on this path.

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_row180_weathering3::{
    indirect_args,
    weathering_recipes::{Pipeline, PipelineCache, Recipe, Recipes},
};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use crate::startup_sv_pixel_binding::binder::CompSignature;
use std::{collections::HashMap, sync::{Arc, Mutex}};

#[path = "startup_weathering_fullscreen.rs"]
mod fullscreen;

pub(crate) struct PreparedShaders {
    generator: Result<Arc<GeneratorPipeline>>,
    common_vs: Result<Arc<[u32]>>,
    recipes: Result<Arc<Recipes>>,
    compute: [Result<Arc<Pipeline>>; 2],
    /// `CS_ResetTiles` command records (engine vertex count 3, `0315DCEF`), built where the
    /// payload hash is checked so the frame path never touches the readiness.
    reset: Result<Arc<indirect_args::ArgsReset>>,
}

/// Vertex count of the reset's command records: the dword at ELF `09C7B9B0` that
/// `0315DCEF` loads (`03 00 00 00`, byte-checked in `r54_p9_cut_liveness` notes).
pub(crate) const RESET_VERTEX_COUNT: u32 = 3;

static PREPARED: Mutex<Option<(usize, PreparedShaders)>> = Mutex::new(None);

/// Compute pipelines of a non-default component signature (AA3b), keyed by title image, recipe and
/// the bound views' signature. The default signature is the prepared base in `PreparedShaders`.
type VariantKey = (usize, Recipe, CompSignature);
static VARIANTS: Mutex<Option<HashMap<VariantKey, Result<Arc<Pipeline>, String>>>> = Mutex::new(None);

#[allow(dead_code)] // fields are the renderer-facing ABI for the unarmed Weathering driver
pub(crate) struct GeneratorPipeline {
    device: Device,
    pub(crate) set_layout: vk::DescriptorSetLayout,
    pub(crate) layout: vk::PipelineLayout,
    pub(crate) pipeline: vk::Pipeline,
    pub(crate) max_groups: [u32; 3],
}

impl Drop for GeneratorPipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

impl GeneratorPipeline {
    fn create(device: &Device, limits: &vk::PhysicalDeviceLimits, code: &[u32]) -> Result<Self> {
        let local = indirect_args::LOCAL;
        ensure!(
            local
                .into_iter()
                .zip(limits.max_compute_work_group_size)
                .all(|(n, max)| n <= max)
                && local.iter().product::<u32>() <= limits.max_compute_work_group_invocations,
            "device cannot run the Weathering generator's {local:?} workgroup"
        );
        let mut out = Self {
            device: device.clone(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            max_groups: limits.max_compute_work_group_count,
        };
        let bindings = [
            vk::DescriptorType::SAMPLED_IMAGE, // unsigned tile flags (OpImageFetch)
            vk::DescriptorType::STORAGE_BUFFER, // C09 args, write/atomic
            vk::DescriptorType::STORAGE_BUFFER, // bin-major tile list, write
        ]
        .map(|ty| {
            vk::DescriptorSetLayoutBinding::default()
                .descriptor_type(ty)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let bindings = [
            bindings[0].binding(0),
            bindings[1].binding(1),
            bindings[2].binding(2),
        ];
        unsafe {
            out.set_layout = device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                )
                .context("Weathering generator descriptor layout")?;
            let sets = [out.set_layout];
            let push = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(8)];
            out.layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&sets)
                        .push_constant_ranges(&push),
                    None,
                )
                .context("Weathering generator pipeline layout")?;
            let shader = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
                .context("Weathering generator shader module")?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(shader)
                .name(c"main");
            let info = [vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(out.layout)];
            let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &info, None);
            device.destroy_shader_module(shader, None);
            out.pipeline = match result {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(error).context("Weathering generator compute pipeline");
                }
            };
        }
        Ok(out)
    }
}

fn prebuild_generator(readiness: &EffectReadiness) -> Result<Arc<GeneratorPipeline>> {
    let code = indirect_args::lower(readiness)?;
    crate::vk_device::with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        Ok(Arc::new(GeneratorPipeline::create(device, &limits, &code)?))
    })
}

const COMPUTE_RECIPES: [Recipe; 2] = [Recipe::Accumulate, Recipe::Classify];

fn prebuild_compute(recipes: &Result<Arc<Recipes>>) -> [Result<Arc<Pipeline>>; 2] {
    let builds = crate::vk_device::with_startup_device(|instance, physical, device| {
        let recipes = recipes.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup);
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        let limits = properties.properties.limits;
        let mut cache =
            PipelineCache::<()>::new(device, subgroup.subgroup_size, limits, recipes.clone());
        Ok(COMPUTE_RECIPES.map(|recipe| unsafe { cache.prepare_compute(recipe) }))
    });
    match builds {
        Ok(builds) => builds,
        Err(error) => COMPUTE_RECIPES.map(|_| Err(anyhow::anyhow!("{error:#}"))),
    }
}

/// Invoked on the full FXDB path before publication and outside its lock.
/// Compute failures are retained independently of the graphics stage bank.
pub(crate) fn prepare(readiness: &EffectReadiness) -> PreparedShaders {
    let common_vs = fullscreen::lower(readiness).map(Arc::from);
    let generator = prebuild_generator(readiness);
    for (stage, failure) in [
        ("common vertex stage 0-303", common_vs.as_ref().err()),
        (
            "argument-generator pipeline 5-3147",
            generator.as_ref().err(),
        ),
    ] {
        if let Some(error) = failure {
            eprintln!("SkylineVice Weathering {stage} prebuild refused: {error:#}");
        } else {
            eprintln!("SkylineVice prepared Weathering {stage}");
        }
    }
    let recipes = Recipes::prepare(readiness).map(Arc::new);
    let compute = prebuild_compute(&recipes);
    let reset = indirect_args::ArgsReset::prepare(
        readiness,
        RESET_VERTEX_COUNT,
        [1, 1, indirect_args::BINS],
    )
    .map(Arc::new);
    if let Err(error) = &reset {
        eprintln!("SkylineVice Weathering reset records prebuild refused: {error:#}");
    }
    PreparedShaders {
        generator,
        common_vs,
        recipes,
        compute,
        reset,
    }
}

/// Publish only after the mount has revalidated its owner and ready bit.
pub(crate) fn publish(image: usize, prepared: &mut Option<PreparedShaders>) -> Result<()> {
    ensure!(image != 0, "missing Weathering title image");
    let mut slot = PREPARED
        .lock()
        .ok()
        .context("Weathering shader lock poisoned")?;
    ensure!(slot.is_none(), "Weathering shaders already prebuilt");
    *slot = Some((
        image,
        prepared.take().context("missing Weathering shaders")?,
    ));
    drop(slot);
    // r54-p9: the 128 tiled recipes are now preparable; claim their linked passes.
    #[cfg(not(reader_chokes_fixture))]
    crate::startup_weathering_tiled_draw::provider::register()?;
    Ok(())
}

fn with_prepared<T>(image: usize, f: impl FnOnce(&PreparedShaders) -> Result<T>) -> Result<T> {
    let slot = PREPARED
        .lock()
        .ok()
        .context("Weathering shader lock poisoned")?;
    let (owner, shaders) = slot
        .as_ref()
        .context("Weathering shaders were not prepared")?;
    ensure!(*owner == image, "Weathering title changed");
    f(shaders)
}

/// Does not build on a miss. The driver must retain this Arc alongside the
/// descriptor and resource leases in `PreparedCompute` until fence retirement.
#[allow(dead_code)] // consumed when the pass driver owns the same-frame resources
pub(crate) fn generator(image: usize, device: &Device) -> Result<Arc<GeneratorPipeline>> {
    with_prepared(image, |shaders| {
        let pipeline = shaders
            .generator
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error:#}"))?;
        ensure!(
            pipeline.device.handle() == device.handle(),
            "Weathering generator device changed"
        );
        Ok(Arc::clone(pipeline))
    })
}

/// CPU-ready VS-only words; not a prepared graphics pipeline or draw claim.
#[allow(dead_code)] // paired with the specific auxiliary fragment once it is lowered
pub(crate) fn common_vs(image: usize) -> Result<Arc<[u32]>> {
    with_prepared(image, |shaders| {
        shaders
            .common_vs
            .as_ref()
            .cloned()
            .map_err(|error| anyhow::anyhow!("{error:#}"))
    })
}

#[allow(dead_code)] // requested by the native configuration producer before recording
pub(crate) fn recipes(image: usize) -> Result<Arc<Recipes>> {
    with_prepared(image, |shaders| {
        shaders
            .recipes
            .as_ref()
            .cloned()
            .map_err(|error| anyhow::anyhow!("{error:#}"))
    })
}

pub(crate) fn compute(image: usize, device: &Device, recipe: Recipe) -> Result<Arc<Pipeline>> {
    let index = COMPUTE_RECIPES
        .iter()
        .position(|&r| r == recipe)
        .context("not a Weathering compute recipe")?;
    with_prepared(image, |shaders| {
        let pipeline = shaders.compute[index]
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error:#}"))?;
        ensure!(
            pipeline.on_device(device),
            "Weathering compute device changed"
        );
        Ok(pipeline.clone())
    })
}

/// [`compute`] for the stage lowered for the bound views' component signature `comps`
/// (`binder::component_signature`). The empty signature is the prepared base pipeline; any other is
/// lowered and built on first use, then cached by (recipe, signature) until the device retires.
pub(crate) fn compute_variant(
    image: usize,
    device: &Device,
    recipe: Recipe,
    readiness: &EffectReadiness,
    comps: &CompSignature,
) -> Result<Arc<Pipeline>> {
    if comps.is_empty() {
        return compute(image, device, recipe);
    }
    let key = (image, recipe, comps.clone());
    {
        let variants = VARIANTS.lock().ok().context("Weathering variant lock poisoned")?;
        if let Some(known) = variants.as_ref().and_then(|m| m.get(&key)) {
            let pipeline = known.clone().map_err(anyhow::Error::msg)?;
            ensure!(pipeline.on_device(device), "Weathering compute device changed");
            return Ok(pipeline);
        }
    }
    let recipes = recipes(image)?;
    let built = (|| {
        let lowered = recipes.lower_compute_variant(readiness, recipe, comps)?;
        crate::vk_device::with_startup_device(|instance, physical, startup| {
            ensure!(startup.handle() == device.handle(), "Weathering compute device changed");
            let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
            let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup);
            unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
            let limits = properties.properties.limits;
            let mut cache = PipelineCache::<()>::new(startup, subgroup.subgroup_size, limits, recipes.clone());
            unsafe { cache.prepare_compute_variant(recipe, comps, lowered) }
        })
    })()
    .map_err(|e| format!("{e:#}"));
    let mut variants = VARIANTS.lock().ok().context("Weathering variant lock poisoned")?;
    variants.get_or_insert_with(HashMap::new).insert(key, built.clone());
    built.map_err(anyhow::Error::msg)
}

/// Prebuilt `CS_ResetTiles` command records for the stage-one reset owner.
#[allow(dead_code)] // consumed by the reset owner once its window is admitted (r54-p9)
pub(crate) fn reset_args(image: usize) -> Result<Arc<indirect_args::ArgsReset>> {
    with_prepared(image, |shaders| {
        shaders
            .reset
            .as_ref()
            .cloned()
            .map_err(|error| anyhow::anyhow!("{error:#}"))
    })
}

pub(crate) fn retire_device() -> bool {
    let prepared = PREPARED.lock().unwrap_or_else(|e| e.into_inner()).take();
    let variants = VARIANTS.lock().unwrap_or_else(|e| e.into_inner()).take().is_some_and(|m| !m.is_empty());
    // r54-p9: the captured pixel extents belong to the retiring title image.
    #[cfg(not(reader_chokes_fixture))]
    let tiled = crate::startup_weathering_tiled_draw::provider::retire();
    #[cfg(reader_chokes_fixture)]
    let tiled = false;
    let extents = crate::startup_output::startup_row180_weathering3::weathering_driver::retire_extents();
    // r53-g1: the published generator record leases C09 from the retiring device.
    let generator = indirect_args::retire_generator();
    prepared.is_some() || variants || generator || extents || tiled
}
