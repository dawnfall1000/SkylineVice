//! Before-use Vulkan pipeline for the Weathering indirect-argument generator.
//! No descriptor allocation, recording, or guest publication on this path.

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_row180_weathering3::{indirect_args, weathering_recipes::Recipes};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

#[path = "startup_weathering_fullscreen.rs"]
mod fullscreen;

pub(crate) struct PreparedShaders {
    generator: Result<Arc<GeneratorPipeline>>,
    common_vs: Result<Arc<[u32]>>,
    recipes: Result<Arc<Recipes>>,
}

static PREPARED: Mutex<Option<(usize, PreparedShaders)>> = Mutex::new(None);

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
            let result = device.create_compute_pipelines(vk::PipelineCache::null(), &info, None);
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

/// Invoked on the full FXDB path before publication and outside its lock.
/// The vertex-only candidate and the complete compute pipeline fail independently.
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
    PreparedShaders {
        generator,
        common_vs,
        recipes: Recipes::prepare(readiness).map(Arc::new),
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
        shaders.recipes.as_ref().cloned().map_err(|error| anyhow::anyhow!("{error:#}"))
    })
}

pub(crate) fn retire_device() -> bool {
    let prepared = PREPARED.lock().unwrap_or_else(|e| e.into_inner()).take();
    prepared.is_some()
}
