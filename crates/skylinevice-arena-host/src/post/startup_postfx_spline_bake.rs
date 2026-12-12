//! Native half of the checked spline queue consumer at 0287118D.
#[cfg(test)]
#[path = "startup_postfx_spline_bake_fixture.rs"]
mod fixture;
use super::{
    acquire_spline_lut, Declaration, SplineLut, EFFECT, EXTENT, OWNER, SEMANTICS, TECHNIQUES, WIDTH,
};
use crate::startup_native_pass_slots::{link_compute_stage, semantic_class};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use crate::startup_sv_pixel_binding::binder::{self, PassUserData};
use anyhow::{ensure, Context, Result};
use ash::{vk, Device};
use std::sync::Arc;
use sv_core::startup_guard_log::{effect_bridge_result, log_now};
use sv_effects::{startup_effect_readiness::PassStages, startup_effect_semantics::EffectSemantics};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};
use sv_vkcore::{
    vk_buffers::OwnedBuffer,
    vk_device::{lock_renderer_pool, EnabledShaderFeatures},
};

const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const SSBO: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const UBO: vk::DescriptorType = vk::DescriptorType::UNIFORM_BUFFER;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_IMAGE;
pub(super) const STRIDE: u32 = 0x20;
const STEP_NUMERATOR: f64 = 1.0; // ELF 09C94C48, 000000000000f03f.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Constants,
    Segments,
    Lut,
}
const INPUTS: [Input; 3] = [Input::Constants, Input::Segments, Input::Lut];

pub(super) fn parameters(
    width: u32,
    n: u32,
    normalization: [u8; 8],
) -> Result<([u8; 16], [u32; 3], usize)> {
    ensure!((2..=4).contains(&n), "invalid segment count {n}");
    ensure!((1..=WIDTH).contains(&width), "invalid LUT width {width}");
    let mut out = [0; 16];
    out[..4].copy_from_slice(&((STEP_NUMERATOR / f64::from(width - 1)) as f32).to_le_bytes());
    out[4..8].copy_from_slice(&width.to_le_bytes());
    out[8..].copy_from_slice(&normalization);
    Ok((out, [width.div_ceil(128), 1, 1], (n * STRIDE) as usize))
}

pub(super) struct BakePlan {
    layout: binder::BindPlan,
    stages: Vec<binder::LoweredStage>,
    // Descriptor bindings in layout order; not the order of the title setters.
    inputs: Vec<Input>,
    push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
}

pub(super) fn plan(
    decl: &Declaration,
    registry: &EffectSemantics,
    n: u32,
    variation: usize,
    enabled: EnabledShaderFeatures,
) -> Result<BakePlan> {
    ensure!(
        decl.phase == 2 && (2..=4).contains(&n) && variation < 2,
        "unready spline bake declaration or invalid pass"
    );
    let (ordinal, stage_ids) =
        decl.techniques[(n - 2) as usize].context("missing spline technique")?;
    let ready = &decl.readiness;
    let effect = ready
        .effect(EFFECT)
        .context("missing mounted postfx_splines")?;
    let pass = effect
        .pass(ordinal, variation)
        .context("missing spline bake pass")?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("spline bake is not compute")
    };
    ensure!(
        id == stage_ids[variation],
        "spline bake stage identity changed"
    );
    let linked = link_compute_stage(ready, effect, EFFECT, id, &mut |class, hash| {
        registry.lookup(class, hash).map_or(0, |id| id.value())
    })?;
    let keys = linked.keys();
    let user = PassUserData::from_link_bytes(linked.user)?;
    let stages = binder::lower_pass(ready, &pass.stages, enabled)?;
    let mut layout = binder::plan(&user, &keys, &[stages[0].program()])?;
    let stage = &stages[0].lowered;
    ensure!(
        stage.workgroup == Some([128, 1, 1]),
        "spline bake workgroup differs from retail dispatch: {:?}",
        stage.workgroup
    );
    ensure!(
        stage.required_subgroup_size.is_none(),
        "spline bake requires an unserved subgroup size {:?}",
        stage.required_subgroup_size
    );
    stage.check_compute_derivatives(false)?;
    crate::startup_sv_pixel_binding::check_enabled_features(stage, enabled)?;
    let route = |slot: crate::startup_reader_draws::SlotKey| {
        SEMANTICS.iter().zip(decl.semantics).zip(INPUTS).find_map(
            |((&(class, hash), sem), input)| {
                let id = sem?;
                (class == semantic_class(slot.table)
                    && ((id.value() >> 2) & 0x7ff) == slot.slot
                    && !linked.misses.contains(&(slot.stage, slot.table, hash)))
                .then_some(input)
            },
        )
    };
    let mut inputs = Vec::new();
    for b in &layout.bindings {
        let input = b.slot.and_then(route).with_context(|| {
            format!(
                "missing spline binding {} {:?}: {:?}; unresolved FXDB slots {:?}",
                b.binding, b.slot, b.source, linked.misses
            )
        })?;
        let binding = stage
            .descriptors
            .iter()
            .find(|d| layout.stages[0].remap.contains(&(d.binding, b.binding)))
            .with_context(|| format!("missing reflected spline binding {}", b.binding))?;
        let ok = match input {
            Input::Constants => matches!(b.ty, UBO | SSBO) && !binding.writable,
            Input::Segments => b.ty == SSBO && !binding.writable,
            Input::Lut => {
                b.ty == STORAGE
                    && binding.writable
                    && b.kind
                        == (DescKind::StorageImage {
                            dim: ImageDim::D1,
                            arrayed: false,
                            comp: Comp::Float,
                        })
            }
        };
        ensure!(
            ok && b.detail == BindingDetail::Single,
            "unsupported spline binding {} {:?}: {binding:?}",
            b.binding,
            b.slot
        );
        inputs.push(input);
    }
    for input in INPUTS {
        ensure!(
            inputs.contains(&input),
            "spline pass lacks binding for {input:?}"
        );
    }
    // Supply reflected structured-buffer strides only for the proven segment
    // record (028714CF). No owner data for other push fields is synthesized.
    let mut strides = Vec::new();
    for (name, at) in &layout.stages[0].strides {
        let local = name
            .strip_prefix("buffer_stride_")
            .and_then(|i| i.parse::<u32>().ok());
        let merged = layout.stages[0]
            .remap
            .iter()
            .find_map(|&(from, to)| (Some(from) == local).then_some(to));
        let source = merged
            .and_then(|to| layout.bindings.iter().position(|b| b.binding == to))
            .map(|i| inputs[i]);
        ensure!(
            source == Some(Input::Segments),
            "missing spline stride owner for {name} (dword {at}): {source:?}"
        );
        strides.push((
            *at as u16,
            format!(
                "push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"
            ),
        ));
    }
    layout.owner_claims.retain(|(stage, name)| {
        !(*stage == CS && strides.iter().any(|(_, served)| name == served))
    });
    layout.require_complete()?;
    let push = layout.push(|flags, dword| {
        (flags == CS && strides.iter().any(|&(at, _)| at == dword)).then_some(STRIDE)
    })?;
    Ok(BakePlan {
        layout,
        stages,
        inputs,
        push,
    })
}

struct Work {
    device: Device,
    layouts: binder::Layouts,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    buffers: [OwnedBuffer; 2],
    lut: Arc<SplineLut>,
}

impl Drop for Work {
    fn drop(&mut self) {
        unsafe {
            if self.pool != vk::DescriptorPool::null() {
                self.device.destroy_descriptor_pool(self.pool, None)
            }
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None)
            }
        }
    }
}

fn make_buffer(
    device: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    data: &[u8],
) -> Result<OwnedBuffer> {
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            memory,
            data.len() as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::UNIFORM_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?
    };
    let mapped = unsafe { buffer.map_coherent()? };
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), mapped, data.len()) };
    Ok(buffer)
}

pub(super) fn record(
    rec: &mut Recording<'_>,
    image: usize,
    memory: &vk::PhysicalDeviceMemoryProperties,
    lut: Arc<SplineLut>,
    plan: &BakePlan,
    constants: &[u8; 16],
    segments: &[u8],
    groups: [u32; 3],
) -> Result<()> {
    let storage_view = lut
        .writable_view()
        .context("missing spline LUT storage view")?;
    // vkCmdDispatch-None-08600/08114: every accessed set must be compatible
    // with the compute pipeline and every accessed descriptor valid. Use the
    // same linker/reflection plan for SPIR-V, layout and descriptor writes.
    let layouts = unsafe { binder::create_layouts(rec.device, &plan.layout)? };
    let programs = [plan.stages[0].program()];
    let modules = binder::relocated_modules(&plan.layout, &programs)?;
    let buffers = [
        make_buffer(rec.device, memory, constants)?,
        make_buffer(rec.device, memory, segments)?,
    ];
    let mut work = Work {
        device: rec.device.clone(),
        layouts,
        pipeline: vk::Pipeline::null(),
        pool: vk::DescriptorPool::null(),
        buffers,
        lut,
    };
    let shader = unsafe {
        rec.device.create_shader_module(
            &vk::ShaderModuleCreateInfo::default().code(&modules[0].1),
            None,
        )?
    };
    let create = vk::ComputePipelineCreateInfo::default()
        .layout(work.layouts.pipeline_layout)
        .stage(
            vk::PipelineShaderStageCreateInfo::default()
                .stage(CS)
                .module(shader)
                .name(c"main"),
        );
    let result = unsafe {
        rec.device
            .create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&rec.device), &[create], None)
    };
    unsafe { rec.device.destroy_shader_module(shader, None) };
    work.pipeline = match result {
        Ok(result) => result[0],
        Err((partial, err)) => {
            for handle in partial.into_iter().filter(|h| *h != vk::Pipeline::null()) {
                unsafe { rec.device.destroy_pipeline(handle, None) };
            }
            return Err(err).context("create spline compute pipeline");
        }
    };
    let sizes: Vec<_> = [SSBO, UBO, STORAGE]
        .into_iter()
        .filter_map(|ty| {
            let count = plan.layout.bindings.iter().filter(|b| b.ty == ty).count() as u32;
            (count != 0).then(|| {
                vk::DescriptorPoolSize::default()
                    .ty(ty)
                    .descriptor_count(count)
            })
        })
        .collect();
    work.pool = unsafe {
        rec.device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?
    };
    let set = unsafe {
        rec.device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(work.pool)
                .set_layouts(&[work.layouts.set_layout]),
        )?
    }[0];
    let infos = [
        vk::DescriptorBufferInfo::default()
            .buffer(work.buffers[0].handle())
            .range(constants.len() as u64),
        vk::DescriptorBufferInfo::default()
            .buffer(work.buffers[1].handle())
            .range(segments.len() as u64),
    ];
    let view = vk::DescriptorImageInfo::default()
        .image_view(storage_view)
        .image_layout(vk::ImageLayout::GENERAL);
    let writes: Vec<_> = plan
        .layout
        .bindings
        .iter()
        .zip(&plan.inputs)
        .map(|(b, input)| {
            let write = vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(b.binding)
                .descriptor_type(b.ty);
            match input {
                Input::Constants => write.buffer_info(&infos[..1]),
                Input::Segments => write.buffer_info(&infos[1..]),
                Input::Lut => write.image_info(std::slice::from_ref(&view)),
            }
        })
        .collect();
    let target = NativeBinding::Image {
        owner: EFFECT, dimensions: (1, 1),
        role: ImageRole::Sampled,
        image: work.lut.image(),
        view: storage_view,
        format: vk::Format::R32_SFLOAT,
        extent: EXTENT,
        usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        range: work.lut.range(),
        clear: None,
        lease: work.lut.clone(),
    };
    unsafe { rec.device.update_descriptor_sets(&writes, &[]) };
    let work = Arc::new(work);
    (rec.retain)(work.clone())?;
    // Vulkan Synchronization (image layout transitions and access scopes):
    // storage uses GENERAL; the tracked COMPUTE_SHADER / SHADER_STORAGE_WRITE
    // producer supplies the dependency to the next reader's transition to
    // SHADER_READ_ONLY_OPTIMAL and its actual SHADER_SAMPLED_READ stage.
    chokes::use_image(rec, image, &target, ImageUse::ComputeStorageWrite)?;
    let bind = vk::PipelineBindPoint::COMPUTE;
    // Descriptorsets / vkCmdBindDescriptorSets: "There is a separate set of
    // bind points for each pipeline type, so binding one does not disturb the
    // others." Push constants here are compute-stage-only. No legacy dirty
    // propagation (01202760) or console ring pressure/rollover is applicable.
    unsafe {
        rec.device
            .cmd_bind_pipeline(rec.command, bind, work.pipeline);
        rec.device.cmd_bind_descriptor_sets(
            rec.command,
            bind,
            work.layouts.pipeline_layout,
            0,
            &[set],
            &[],
        );
        for (stage, offset, bytes) in &plan.push {
            rec.device.cmd_push_constants(
                rec.command,
                work.layouts.pipeline_layout,
                *stage,
                *offset,
                bytes,
            );
        }
        rec.device
            .cmd_dispatch(rec.command, groups[0], groups[1], groups[2]);
    }
    Ok(())
}

/// The byte-checked hook passes the current queue, shell, recipe, count, the
/// 0x96-byte stack copy, and the translated guest TLS legacy context pointer.
/// Status 1 resumes the next-request gate. Status 2 has logged and must trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_record_startup_spline_bake(
    image: usize,
    queue: usize,
    shell: *const u8,
    recipe: *const u8,
    n: u32,
    request: *const u8,
    legacy: usize,
) -> u32 {
    effect_bridge_result("postfx spline bake ELF 0287118D", || {
        ensure!(legacy == 0, "postfx spline bake with a live legacy context {legacy:#x}");
        ensure!(image != 0 && queue != 0 && !shell.is_null() && !recipe.is_null() && !request.is_null(), "missing native bake operand");
        // Native LUT has one mip and no guest image/view pointers to evaluate
        // the stock width expression through. Use the owner's 4096x1 extent.
        let (variation, normalization) = unsafe {
            ensure!(recipe.cast::<usize>().read_unaligned() == shell.addr()
                && request.add(0x80).cast::<u32>().read_unaligned() == n
                && request.add(0x88).cast::<usize>().read_unaligned() == recipe.addr(), "copied request, count or recipe no longer matches the shell");
            (usize::from(shell.add(0x18).cast::<u32>().read_unaligned() != 0), shell.add(0x1c).cast::<[u8; 8]>().read_unaligned())
        };
        let (constants, groups, bytes) = parameters(WIDTH, n, normalization)?;
        let segments = unsafe { std::slice::from_raw_parts(request, bytes) };
        let lut = acquire_spline_lut(image, queue, shell.addr()).context("native spline LUT not owned by this queue")?;
        let (device, memory, enabled, core, format) = {
            let pool = lock_renderer_pool()?;
            let p = pool.as_ref().context("spline bake has no renderer device")?;

            (p.device.handle(), unsafe { p.owner.instance.get_physical_device_memory_properties(p.physical) }, p.enabled_shader_features, p.core_features,
                unsafe { format_features(&p.owner.instance, p.physical) })
        };
        let full = super::full_effects()?;
        let plan = {
            let slot = OWNER.lock().map_err(|_| anyhow::anyhow!("spline owner lock poisoned"))?;
            let owner = slot.as_ref().filter(|o| o.image == image && o.root == queue).context("spline queue owner retired")?;
            plan(owner.declaration.as_ref().context("missing spline declaration")?, full.semantics(), n, variation, enabled)?
        };
        check_format(&plan, core, format)?;
        chokes::with_recording(image, &mut |rec| {
            ensure!(rec.device.handle() == device && rec.key.is_some(), "missing owning spline frame or foreign device");
            record(rec, image, &memory, lut.clone(), &plan, &constants, segments, groups)
        })?;
        log_now(&format!("SkylineVice postfx spline bake: shell={:#x} technique={:08X} variation={variation} segments={n} width={WIDTH} groups={}", shell.addr(), TECHNIQUES[(n - 2) as usize], groups[0]));
        Ok(1)
    }).unwrap_or(2)
}

pub(super) unsafe fn format_features(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
) -> vk::FormatFeatureFlags2 {
    let mut features = vk::FormatProperties3::default();
    unsafe {
        instance.get_physical_device_format_properties2(
            physical,
            vk::Format::R32_SFLOAT,
            &mut vk::FormatProperties2::default().push_next(&mut features),
        )
    };
    features.optimal_tiling_features
}

pub(super) fn check_format(
    plan: &BakePlan,
    core: vk::PhysicalDeviceFeatures,
    features: vk::FormatFeatureFlags2,
) -> Result<()> {
    // SPIR-V capabilities 55/56 are StorageImageRead/WriteWithoutFormat.
    // On Vulkan 1.3 the optimal-tiled view needs the explicit format feature
    // (Resources: Image Views; vkCmdDispatch OpTypeImage-07027/07028).
    for op in plan.stages[0].lowered.spirv[5..]
        .chunks_exact(2)
        .take_while(|w| w[0] == 0x20011)
    {
        match op[1] {
            55 => ensure!(
                core.shader_storage_image_read_without_format == vk::TRUE
                    && features.contains(vk::FormatFeatureFlags2::STORAGE_READ_WITHOUT_FORMAT),
                "spline R32_SFLOAT lacks formatless storage read"
            ),
            56 => ensure!(
                core.shader_storage_image_write_without_format == vk::TRUE
                    && features.contains(vk::FormatFeatureFlags2::STORAGE_WRITE_WITHOUT_FORMAT),
                "spline R32_SFLOAT lacks formatless storage write"
            ),
            _ => {}
        }
    }
    Ok(())
}
