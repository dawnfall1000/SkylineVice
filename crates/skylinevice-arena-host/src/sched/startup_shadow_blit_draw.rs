//! The 1x `shadowSmartBlit/copyDepthBlit` arm. Keep 02ADF957's mask,
//! 02ADF9CF's depth selection, 02ADFA20's config bind, and 02ADFB75's restore.
//! Replace the console temporary vertex reservation and rectangle draw only.
#[path = "startup_shadow_blit_shader.rs"]
mod shader;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, atomic::AtomicU32};

use crate::startup_output::{startup_row180_intern_alt as interner, startup_row180_passtables as passes};
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding};
use crate::startup_reader_draws::{self as draws, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw};
use crate::startup_reader_pipelines::{depth_stencil_state, program_pair, raster_cull, rectangles};
use crate::startup_witness_trace as trace;

static READER: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("BindShadowSmartBlitRenderConfiguration")) as u32);
static CUT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ShadowBlitReadersBlitCut")) as u32);
const NAME: &str = "shadowSmartBlit";
const TECH: &str = "copyDepthBlit";

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn wr<T: Copy>(p: usize, v: T) {
    unsafe { (p as *mut T).write_unaligned(v) }
}
fn at(image: usize, va: usize) -> usize {
    image + 0x10000 + va
}

/// Only let the original config bind run with a published native pair.
fn claim(image: usize, effect: usize) -> Result<Option<(usize, usize, usize)>> {
    let Some((name, ready)) = passes::owned_effect_readiness(image, effect) else {
        return Ok(None);
    };
    if name != NAME {
        return Ok(None);
    }
    ensure!(
        unsafe { rd::<u8>(at(image, (sv_core::sym!("g_shadowSmartBlitUseCompute") as _))) } == 0,
        "copyDepthBlit reached outside mode zero"
    );
    let selector = usize::from(unsafe { rd::<u8>(at(image, (sv_core::sym!("g_shadowSmartBlitGraphicsTechniqueSelector") as _))) });
    let e = ready.effect(NAME).context("shadow blit effect missing")?;
    let t = ready
        .technique(e, TECH)
        .context("shadow blit technique missing")?;
    ensure!(
        selector == t.ordinal,
        "selector {selector:#x} is not copyDepthBlit"
    );
    let pair = program_pair(&ready, NAME, TECH, 0)?;
    ensure!(
        (
            pair.vertex.family,
            pair.vertex.ordinal,
            pair.fragment.family,
            pair.fragment.ordinal
        ) == (0, 2596, 1, 2910)
            && pair.vertex_fp.code == 0x2c74_6dc9_9046_54ea
            && pair.fragment_fp.code == 0xbfe2_bb18_b4b3_6bac,
        "unrecognized copyDepthBlit shader pair {pair:?}"
    );
    // 0851571B -> 0012AFA3 publishes the *selected* VS special register.
    // The pre-flush ctx+49068 can belong to a different pass; don't use it.
    let vs = ready
        .stage(pair.vertex)
        .and_then(|stage| stage.program.as_ref())
        .context("shadow VS program missing")?;
    let specials = &ready.catalog().bytes()[vs.reflection.specials.clone()];
    let modifier = u64::from_le_bytes(
        specials
            .get(0x18..0x20)
            .context("shadow VS modifier missing")?
            .try_into()?,
    );
    ensure!(
        modifier == 0x4000_0000,
        "unexpected shadow VS draw modifier {modifier:#x}"
    );
    let config = unsafe { rd::<usize>(at(image, (sv_core::sym!("g_shadowSmartBlitRenderConfiguration") as _))) };
    let key = interner::configuration_inputs(image, config)
        .context("0642EF0D did not publish the native blit config")?;
    let pass = usize::from_le_bytes(key[..8].try_into()?);
    ensure!(
        unsafe { draws::bound_pass_is(effect, selector, 0, pass) },
        "shadow blit config links a different pass"
    );
    Ok(Some((config, pass, selector)))
}

pub(super) fn admit_reader(image: usize, effect: usize) -> u32 {
    bridge((*READER), || {
        if let Some((config, pass, selector)) = claim(image, effect)? {
            static HITS: AtomicU32 = AtomicU32::new(0);
            if let Some(hit) = trace::sample(&HITS, 4) {
                trace::emit(
                    "x2",
                    (*READER),
                    "shadow_blit_admitted",
                    format_args!(
                        "tid={:x} hit={hit} mode=0 selector={selector:x} effect={effect:x} config={config:x} pass={pass:x}",
                        trace::tid()
                    ),
                );
            }
        }
        Ok(draws::STOCK) // CPU config bind at 02ADFA01..25
    })
}

// NativeBinding doesn't carry sample count or dimensionality. Verify an exact
// live texfamily backing. Its native image creation is TYPE_1, and its engine
// request must also be 1x, not a coerced MSAA image or a resolved surrogate.
fn check_1x(image: usize, record: usize, b: &NativeBinding, role: tex::Role) -> Result<()> {
    let NativeBinding::Image {
        image: handle,
        format,
        range,
        owner,
        ..
    } = b
    else {
        bail!("shadow blit view is a buffer")
    };
    ensure!(
        *owner == "texfamily",
        "view {record:#x}: sample count unproven for {owner}"
    );
    let offset = if role == tex::Role::Sampled { 0x18 } else { 0x20 };
    let token = unsafe { rd::<usize>(record + offset) };
    let (own_image, own_view, root, own_role, _, native, _) =
        tex::resolve_token(token).context("shadow blit view retired")?;
    let backing = tex::resolve_backing(image, root).context("shadow blit backing retired")?;
    ensure!(
        own_image == image
            && own_view == record
            && own_role == role
            && native.image == *handle
            && Arc::ptr_eq(&native, &backing.image),
        "shadow blit backing changed"
    );
    ensure!(
        role != tex::Role::Sampled
            || matches!(
                native.swizzle.r,
                vk::ComponentSwizzle::IDENTITY | vk::ComponentSwizzle::R
            ),
        "shadow sampled view does not route red from depth"
    );
    ensure!(
        backing.desc.kind == 1
            && backing.desc.samples == 0
            && range.level_count == 1
            && matches!(
                *format,
                vk::Format::D16_UNORM | vk::Format::D32_SFLOAT | vk::Format::X8_D24_UNORM_PACK32
            )
            && range.aspect_mask == vk::ImageAspectFlags::DEPTH,
        "shadow blit requires 1x 2D depth-only: kind={}, sample exponent={}, format={format:?}, range={range:?}",
        backing.desc.kind,
        backing.desc.samples
    );
    Ok(())
}

struct Objects {
    device: Device,
    view: vk::ImageView,
    sampler: vk::Sampler,
    set: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    modules: [vk::ShaderModule; 2],
    _root: chokes::Lease, // destroy the private view before releasing the image
}

impl Drop for Objects {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            for module in self.modules {
                self.device.destroy_shader_module(module, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set, None);
            self.device.destroy_sampler(self.sampler, None);
            self.device.destroy_image_view(self.view, None);
        }
    }
}

fn objects(
    device: &Device,
    src: &NativeBinding,
    range: vk::ImageSubresourceRange,
    dst: vk::Format,
    depth: &vk::PipelineDepthStencilStateCreateInfo<'_>,
) -> Result<Objects> {
    let NativeBinding::Image {
        image, format, lease, ..
    } = src
    else {
        bail!("not a sampled image")
    };
    let mut res = Objects {
        device: device.clone(),
        view: vk::ImageView::null(),
        sampler: vk::Sampler::null(),
        set: vk::DescriptorSetLayout::null(),
        layout: vk::PipelineLayout::null(),
        pipeline: vk::Pipeline::null(),
        modules: [vk::ShaderModule::null(); 2],
        _root: lease.clone(),
    };
    // PS 2910's shader-constant S# with single-sample ballot zero.
    res.sampler =
        crate::startup_sv_pixel_binding::binder::static_sampler(device, [0, 0x00ff_f000, 0x0500_0000, 0])?;
    unsafe {
        res.view = device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(*image)
                .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                .format(*format)
                .subresource_range(range),
            None,
        )?;
        let immutable = [res.sampler];
        let bindings = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            .immutable_samplers(&immutable)];
        res.set = device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )?;
        res.layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&[res.set]),
            None,
        )?;
        let mut stages = Vec::new();
        for (i, (flags, code)) in [
            (vk::ShaderStageFlags::VERTEX, shader::vertex()),
            (vk::ShaderStageFlags::FRAGMENT, shader::fragment()),
        ]
        .into_iter()
        .enumerate()
        {
            res.modules[i] =
                device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            stages.push(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(flags)
                    .module(res.modules[i])
                    .name(c"main"),
            );
        }
        let mut rendering = vk::PipelineRenderingCreateInfo::default().depth_attachment_format(dst);
        let vi = vk::PipelineVertexInputStateCreateInfo::default();
        let ia =
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let vp = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend = vk::PipelineColorBlendStateCreateInfo::default();
        let dynamic = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .push_next(&mut rendering)
            .stages(&stages)
            .vertex_input_state(&vi)
            .input_assembly_state(&ia)
            .viewport_state(&vp)
            .rasterization_state(&raster)
            .multisample_state(&ms)
            .depth_stencil_state(depth)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(res.layout);
        match device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None) {
            Ok(pipelines) => res.pipeline = pipelines[0],
            Err((partial, e)) => {
                for pipeline in partial {
                    device.destroy_pipeline(pipeline, None);
                }
                bail!("copyDepthBlit graphics pipeline: {e:?}");
            }
        }
    }
    Ok(res)
}

/// CPU cleanup at 011ED45A..4C2, minus the reservation we never made.
unsafe fn finish(ctx: usize) {
    unsafe {
        wr(ctx + 0x12568, 0usize);
        wr(ctx + 0x12534, rd::<u16>(ctx + 0x12534) & 0xf000);
        wr(ctx + 0x12530, 0u32);
        wr(ctx + 0x122b0, 0usize);
        wr(ctx + 0x123c8, 0usize);
        // No temporary console stream was created at 000FC310.
        wr(ctx + 0x123c0, 0u32);
        wr(ctx + 0x1222d, 4u8);
        let dirty = rd::<u64>(ctx + 0x123b0) & !0x40000;
        wr(
            ctx + 0x123b0,
            dirty | (u64::from(rd::<u8>(ctx + 0x1229d) != 4) << 18),
        );
        wr(ctx + 0x12124, 1u8);
    }
}

unsafe fn record(image: usize, ctx: usize, source_ctx: usize, layer: u32, src_record: usize) -> Result<u32> {
    if image == 0 {
        return Ok(draws::STOCK);
    }
    let effect = unsafe { rd::<usize>(at(image, (sv_core::sym!("g_shadowSmartBlitEffect") as _))) };
    let Some((config, pass, selector)) = claim(image, effect)? else {
        return Ok(draws::STOCK);
    };
    ensure!(
        ctx != 0 && ctx == source_ctx,
        "shadow blit TLS draw and selection contexts differ"
    );
    unsafe {
        ensure!(
            rd::<usize>(ctx + 0x121d8) == pass
                && rd::<usize>(ctx + 0x121e0) == config
                && rd::<u8>(ctx + 0x1222d) == 0x11,
            "missing bound shadow rectangle pass"
        );
        ensure!(
            rd::<usize>(ctx + 0x12540) == 0,
            "outstanding stock vertex upload at shadow draw"
        );
        let pending = (rd::<u64>(ctx + 0x20) & 0x0000_03ff_fffd_ffff) | rd::<u64>(ctx + 0x123b0);
        ensure!(
            pending & 0x0000_0300_0000_0000 == 0 || rd::<usize>(ctx + 0x121a0) == 0,
            "pending shadow renderer callback"
        );
        ensure!(
            rd::<u32>(ctx + 0x1e690) == 0,
            "pending deferred renderer work at shadow draw"
        );
    }
    let semantic = unsafe { rd::<u16>(at(image, (sv_core::sym!("g_shadowSmartBlitSourceVar") as _))) };
    let slot = usize::from(semantic >> 2);
    ensure!(
        semantic != 0 && slot < 0x800,
        "invalid shadow source semantic {semantic:#x}"
    );
    ensure!(
        src_record != 0 && unsafe { rd::<usize>(ctx + 0x40 + 8 * slot) } == src_record,
        "shadow sampled table disagrees with 02ADF3C2"
    );
    let src = chokes::resolve_binding(image, src_record)?.context("shadow source has no native owner")?;
    let targets = unsafe { chokes::current_targets(image, ctx)? };
    ensure!(
        targets.color.iter().all(Option::is_none),
        "shadow blit has a colour target"
    );
    let (dst_record, dst) = targets
        .depth
        .context("no selected native shadow depth attachment")?;
    check_1x(image, src_record, &src, tex::Role::Sampled)?;
    check_1x(image, dst_record, &dst, tex::Role::DepthAttachment)?;
    let NativeBinding::Image {
        image: source,
        range,
        usage,
        ..
    } = &src
    else {
        unreachable!()
    };
    let NativeBinding::Image {
        role: ImageRole::Depth,
        image: target,
        format,
        range: dst_range,
        extent,
        usage: dst_usage,
        ..
    } = &dst
    else {
        bail!("destination is not a native depth image")
    };
    ensure!(
        source != target
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && dst_usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT),
        "invalid shadow usages or same-image feedback"
    );
    ensure!(
        layer < range.layer_count && dst_range.layer_count == 1,
        "shadow slice {layer} outside source or destination window"
    );
    let src_layer = range
        .base_array_layer
        .checked_add(layer)
        .context("shadow layer overflow")?;
    let slice = vk::ImageSubresourceRange {
        base_array_layer: src_layer,
        layer_count: 1,
        ..*range
    };
    let extent = vk::Extent2D {
        width: (extent.width >> dst_range.base_mip_level).max(1),
        height: (extent.height >> dst_range.base_mip_level).max(1),
    };
    let depth_id = usize::from(unsafe { rd::<u16>(config + 0x1a) });
    let raster_id = usize::from(unsafe { rd::<u8>(config + 0x1c) });
    ensure!(
        depth_id < 270 && raster_id < 78,
        "shadow depth/raster state outside its interner"
    );
    let depth_key = unsafe { rd(at(image, 0x0E38_5E9A) + 24 * depth_id) };
    let raster_key = unsafe { rd(at(image, 0x0E38_4CFC) + 16 * raster_id) };
    let depth = depth_stencil_state(depth_key, *format, 0)?;
    ensure!(
        depth.depth_test_enable == vk::TRUE
            && depth.depth_write_enable == vk::TRUE
            && depth.depth_compare_op == vk::CompareOp::ALWAYS
            && depth.stencil_test_enable == vk::FALSE
            && raster_cull(raster_key)? == vk::CullModeFlags::NONE,
        "unexpected shadow fixed state: depth={depth_key:02x?}, raster={raster_key:02x?}"
    );
    let (viewport, scissor) = unsafe { rectangles(rd(ctx + 0x121e8), rd(ctx + 0x12200), extent)? };
    // The draw-enable authority is the verified VS modifier (claim: 0x40000000, inside the
    // 0xE0000000 enable mask). Stale ctx+49068 is neither read nor written here.
    if scissor.extent.width != 0 && scissor.extent.height != 0 {
        // Same native-emitter scope the generic reader draws open around their recording.
        let _scope = crate::startup_state_flush::enter_native_emitter(ctx);
        // Unlike the compute owner, require a graphics recording. No second
        // recorder is attempted if any part of encoding fails.
        chokes::with_recording(image, &mut |rec| {
            ensure!(rec.dynamic_rendering, "no native shadow graphics scope");
            let resources = Arc::new(objects(rec.device, &src, slice, *format, &depth)?);
            let mut sample = src.clone();
            if let NativeBinding::Image { view, range, .. } = &mut sample {
                *view = resources.view;
                *range = slice;
            }
            let draw = NativeDraw {
                pipeline: resources.pipeline,
                layout: resources.layout,
                set_layouts: vec![resources.set],
                // The only immutable sampler lives in a COMBINED_IMAGE_SAMPLER binding that the
                // descriptor write below already counts; none is a standalone SAMPLER binding.
                immutable_samplers: 0,
                descriptors: vec![DescriptorWrite {
                    set: 0,
                    binding: 0,
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    sampler: resources.sampler,
                    resource: DescriptorResource::Image {
                        binding: sample,
                        layout_use: ImageUse::Sampled,
                    },
                }],
                vertex: vec![],
                index: None,
                call: DrawCall::Auto {
                    vertex_count: 3,
                    first_vertex: 0,
                    instances: 1,
                },
                viewport,
                scissor,
                push: vec![],
                leases: vec![resources],
            };
            // Same-layout depth LOAD after earlier depth writes still needs
            // a memory dependency; also order the fragment sample after a
            // prior producer even if an earlier compute read set this layout.
            let barrier = vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                .dst_stage_mask(
                    vk::PipelineStageFlags2::FRAGMENT_SHADER
                        | vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                        | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                )
                .dst_access_mask(
                    vk::AccessFlags2::SHADER_SAMPLED_READ
                        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                );
            unsafe {
                rec.device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(&[barrier]),
                )
            };
            // Live depth LOAD/STORE, no colour; the tracker orders and leases the roots.
            let _extent = unsafe { draws::record_draw(rec, image, ctx, &draw)? };
            // The tracker coalesces same-layout reads; retain all potential
            // reader stages for the source's next layout change, not only
            // the former tracked compute read's stage.
            chokes::adopt_layout(
                image,
                *source,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
            )?;
            static RECORDED: AtomicU32 = AtomicU32::new(0);
            if let Some(hit) = trace::sample(&RECORDED, 4) {
                trace::emit(
                    "x2",
                    (*CUT),
                    "shadow_blit_recorded",
                    format_args!(
                        "tid={:x} hit={hit} frame={} ctx={ctx:x} selector={selector:x} vs=2596 ps=2910 samples=1 src={src_record:x}/{source:?} mip={} layer={src_layer} dst={dst_record:x}/{target:?} mip={} layer={} format={format:?} rejoin=02ADFB75",
                        trace::tid(),
                        rec.frame,
                        range.base_mip_level,
                        dst_range.base_mip_level,
                        dst_range.base_array_layer
                    ),
                );
            }
            Ok(())
        })?;
    }
    unsafe { finish(ctx) };
    Ok(draws::NATIVE)
}

fn bridge(site: u32, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice copyDepthBlit ELF {site:08X} stop: {error:#}");
            draws::STOP
        }
        Err(_) => {
            eprintln!("SkylineVice copyDepthBlit ELF {site:08X} panicked");
            draws::STOP
        }
    }
}

/// 02ADFAEA: r15 TLS context, r14 selection context, r13d slice, [rbp-270] source.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_shadow_blit_draw(
    image: usize,
    ctx: usize,
    source_ctx: usize,
    layer: u32,
    source: usize,
) -> u32 {
    bridge((*CUT), || unsafe { record(image, ctx, source_ctx, layer, source) })
}
