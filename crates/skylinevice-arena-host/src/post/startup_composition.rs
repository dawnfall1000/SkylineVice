//! Ordinary retail ELF 0x0113D213 → 0x02F5F0C0 composition.
//!
//! At 0x02F5F6F5 the non-null owner supplies its sampled view at +0x28
//! through semantic 0x4FA5D763. The caller passes a null destination at
//! 0x0113D211. The stock fallback selects the current output from
//! 0x0E7BBB58[0x0E7BB968] and derives the destination extent and mip at
//! 0x02F5F775..0x02F5F7A0. Use the same typed primary acquisition here.
//! The camera scope at 0x02F5F3E8 selects the effective A and B semantics.
//! Pass 92 uses side record 27: A at SRT byte 0, image at 0x10,
//! B pointer at 0x30. The shader reads B's matrix at pointer +0x160.
//! At 0x02F5F885 the retail allocator requests three 24-byte records.
//! 0x02F5F8C2..0x02F5F8FD writes TL/BL/BR with Z=0, white and UVs
//! (0,0), (0,1), (1,1). Primitive 0x11 links as rect-list. Lower the
//! fourth corner from the three VS results for an ordinary Vulkan strip.
//! The acquired view and the sampled source lease replace guest descriptors.
use crate::frame_primary::RecordedPrimary;
use crate::startup_ui_menu_graphics::im_rects::{ImRect, ImRectRoute};
use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
use crate::startup_regular_pass::{RecordedRegularPass, RegularColorSample};
use crate::startup_callback_render::{INPUT, LOCATION, OUTPUT, Op, PUSH_CONSTANT, Spirv};
use crate::startup_default_tail::EarlyImUse;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use crate::startup_frame_commands::RecordingFrame;
use crate::startup_output::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};
use crate::startup_targets::startup_regular_targets::RegularTarget;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
const ANISOTROPY: f32 = 4.0;
const COLOR_STAGE: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
const COLOR_WRITE: vk::AccessFlags2 = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;

pub(crate) struct CompositionInput {
    pub alternate_path: bool,       // 0x0E7BBBB4 == 1
    pub explicit_destination: bool, // RSI at 0x0113D213
    pub variation: usize,           // ECX at 0x02F5F770
    pub destination_mip: u32,
    pub destination_layer: u32,
    pub destination_extent: vk::Extent2D,
    /// Effective camera blocks 0x1D970B17 at base and 0x07487391 at +0x160.
    pub a: [[f32; 4]; 4],
    pub b: [[f32; 4]; 4],
    pub color_mask: vk::ColorComponentFlags,
    /// Actual native viewport, with negative height for retail positive-up clip.
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

struct Arithmetic {
    destination: usize,
    sources: [usize; 3],
}

struct TransformProgram {
    arithmetic: Vec<Arithmetic>,
    position: [usize; 4],
}

impl TransformProgram {
    fn lower(code: &[u8]) -> Result<Self> {
        let mut pc = 0x1f8;
        let mut arithmetic = Vec::new();
        while pc < 0x278 {
            let instruction = word(code, pc) as usize;
            let (destination, sources) = if instruction >> 16 == 0xd541 {
                let args = word(code, pc + 4) as usize;
                pc += 8;
                (
                    256 + (instruction & 255),
                    [args & 511, (args >> 9) & 511, (args >> 18) & 511],
                )
            } else if instruction >> 25 == 0x1f {
                let destination = 256 + ((instruction >> 17) & 255);
                pc += 4;
                (
                    destination,
                    [
                        instruction & 511,
                        256 + ((instruction >> 9) & 255),
                        destination,
                    ],
                )
            } else {
                bail!("unsupported local composition VS operation at {pc:#x}");
            };
            arithmetic.push(Arithmetic {
                destination,
                sources,
            });
        }
        ensure!(
            pc == 0x278 && word(code, pc) == 0xf800_08cf,
            "changed composition VS export"
        );
        let position = word(code, pc + 4)
            .to_le_bytes()
            .map(|reg| 256 + usize::from(reg));
        Ok(Self {
            arithmetic,
            position,
        })
    }

    fn transform(&self, input: &CompositionInput) -> Result<[[f32; 4]; 4]> {
        let w = input.destination_extent.width as f32;
        let h = input.destination_extent.height as f32;
        let positions = [[0.0, 0.0, 0.0], [0.0, h, 0.0], [w, h, 0.0]];
        let mut clip = [[0.0; 4]; 3];
        for (position, result) in positions.into_iter().zip(&mut clip) {
            let mut registers = [f32::NAN; 512];
            registers[265..268].copy_from_slice(&position);
            registers[48..64].copy_from_slice(input.a.as_flattened());
            registers[28..44].copy_from_slice(input.b.as_flattened());
            for op in &self.arithmetic {
                let [a, b, c] = op.sources.map(|reg| registers[reg]);
                // Legacy MAD/MAC rounds its product separately.
                registers[op.destination] = a * b + c;
            }
            *result = self.position.map(|reg| registers[reg]);
        }

        // Rect-list adds the corner opposite BL. This path has constant W/Z
        // and affine UVs. Reject camera transforms that change that contract.
        let [tl, bl, br] = clip;
        let w = tl[3];
        ensure!(
            clip.as_flattened().iter().all(|v| v.is_finite())
                && w > 0.0
                && (0.0..=w).contains(&tl[2])
                && bl[2..] == tl[2..]
                && br[2..] == tl[2..]
                && tl[0] == bl[0]
                && bl[1] == br[1]
                && tl[0] < br[0]
                && bl[1] < tl[1],
            "unsupported retail composition rectangle transform"
        );
        let tr = [br[0], tl[1], tl[2], w];
        Ok([bl, br, tl, tr])
    }
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn local_program<'a>(
    ready: &'a EffectReadiness,
    early: &EarlyImUse,
) -> Result<(&'a [u8], &'a [u8])> {
    let bytes = ready.catalog().bytes();
    let im = ready.effect("im").context("missing mounted im effect")?;
    let selected = &early.techniques[1];
    let pass = im
        .pass(selected.technique, 0)
        .context("missing composition pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        bail!("composition pass lacks its VS/PS pair");
    };
    ensure!(
        im.ordinal == early.effect_ordinal
            && im.ordinal == 1
            && early.semantics[0].is_some()
            && (selected.technique, selected.pass, pass.ordinal) == (91, 92, 92)
            && selected.row == pass.record
            && selected.vertex == *vertex
            && selected.fragment == *pixel
            && *vertex
                == (StageId {
                    family: 0,
                    ordinal: 3
                })
            && *pixel
                == (StageId {
                    family: 1,
                    ordinal: 74
                })
            && fingerprint(&bytes[pass.record.clone()]) == 0xaf5e_9735_af5c_d5a9
            && pass.side_indices == [None, Some(27), None, None],
        "unexpected mounted im composition selection"
    );
    let Some(SideSource::Inline(side)) = im.side_records.get(27) else {
        bail!("missing local im composition bindings");
    };
    ensure!(
        fingerprint(&bytes[side.clone()]) == 0xf200_5dfa_9ef0_598e,
        "changed composition SRT"
    );
    let stage = |id, header, code| -> Result<_> {
        let program = ready
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .context("missing local composition shader")?;
        let source = &bytes[program.code.clone()];
        ensure!(
            fingerprint(&bytes[program.header.clone()]) == header && fingerprint(source) == code,
            "changed local composition shader {id:?}"
        );
        Ok(source)
    };
    Ok((
        stage(*vertex, 0x51e5_c736_44ac_acd8, 0xced6_a670_c2fe_19b3)?,
        stage(*pixel, 0xca27_18e3_4f07_8bd8, 0x1b51_ae0a_58b5_cc95)?,
    ))
}

// Four post-VS clip positions in BL, BR, TL, TR order.
fn vertex_words() -> Vec<u32> {
    let mut spv = Spirv::default();
    let float = spv.global(Op::TypeFloat, &[32]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let int = spv.global(Op::TypeInt, &[32, 1]);
    let boolean = spv.global(Op::TypeBool, &[]);
    let bvec4 = spv.global(Op::TypeVector, &[boolean, 4]);
    let vec2 = spv.global(Op::TypeVector, &[float, 2]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let vertex = spv.variable(int, INPUT);
    spv.decorate(&[vertex, 11, 42]); // BuiltIn VertexIndex
    let position = spv.variable(vec4, OUTPUT);
    spv.decorate(&[position, 11, 0]); // BuiltIn Position
    let uv = spv.variable(vec2, OUTPUT);
    spv.decorate(&[uv, LOCATION, 0]);
    let block = spv.global(Op::TypeStruct, &[vec4; 4]);
    spv.decorate(&[block, 2]);
    for member in 0..4 {
        spv.member_offset(block, member, 16 * member);
    }
    let push = spv.variable(block, PUSH_CONSTANT);
    let vec4_ptr = spv.global(Op::TypePointer, &[PUSH_CONSTANT, vec4]);
    let main = spv.begin_main();
    let signed = spv.value(Op::Load, int, &[vertex]);
    let index = spv.value(Op::Bitcast, uint, &[signed]);
    let positions = [0, 1, 2, 3].map(|member| {
        let member = spv.constant(uint, member);
        let ptr = spv.value(Op::AccessChain, vec4_ptr, &[push, member]);
        spv.value(Op::Load, vec4, &[ptr])
    });
    let mut clip = positions[3];
    for threshold in (1..=3).rev() {
        let bound = spv.constant(uint, threshold);
        let select = spv.value(Op::ULessThan, boolean, &[index, bound]);
        let lanes = spv.value(Op::CompositeConstruct, bvec4, &[select; 4]);
        clip = spv.value(
            Op::Select,
            vec4,
            &[lanes, positions[threshold as usize - 1], clip],
        );
    }
    let uint_one = spv.constant(uint, 1);
    let right_bit = spv.value(Op::BitwiseAnd, uint, &[index, uint_one]);
    let is_left = spv.value(Op::ULessThan, boolean, &[right_bit, uint_one]);
    let uint_two = spv.constant(uint, 2);
    let is_bottom = spv.value(Op::ULessThan, boolean, &[index, uint_two]);
    let zero = spv.constant(float, 0);
    let one = spv.constant(float, 1.0_f32.to_bits());
    let u = spv.value(Op::Select, float, &[is_left, zero, one]);
    let v = spv.value(Op::Select, float, &[is_bottom, one, zero]);
    let coord = spv.value(Op::CompositeConstruct, vec2, &[u, v]);
    spv.store(position, clip);
    spv.store(uv, coord);
    spv.finish(main, false, &[vertex, position, uv])
}

fn fragment_words(code: &[u8]) -> Result<Vec<u32>> {
    ensure!(
        word(code, 0x58) == 0xf080_0f09 && word(code, 0x84) == 0xf800_1c0f,
        "changed composition sample or export operation"
    );
    let mut spv = Spirv::default();
    let glsl = spv.glsl450();
    let float = spv.global(Op::TypeFloat, &[32]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let vec2 = spv.global(Op::TypeVector, &[float, 2]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uv = spv.variable(vec2, INPUT);
    spv.decorate(&[uv, LOCATION, 0]);
    let target = spv.variable(vec4, OUTPUT);
    spv.decorate(&[target, LOCATION, 0]);
    let image = spv.global(Op::TypeImage, &[float, 1, 0, 0, 0, 1, 0]);
    let combined = spv.global(Op::TypeSampledImage, &[image]);
    let descriptor = spv.variable(combined, 0);
    spv.decorate(&[descriptor, 34, 0]); // DescriptorSet
    spv.decorate(&[descriptor, 33, 0]); // Binding
    let main = spv.begin_main();
    let resource = spv.value(Op::Load, combined, &[descriptor]);
    let coord = spv.value(Op::Load, vec2, &[uv]);
    let rgba = spv.value(Op::ImageSampleImplicitLod, vec4, &[resource, coord]);

    // The verified vertex records carry white modulation.
    let rounded = spv.round_half_rtz_rgba(glsl, float, uint, vec4, rgba);
    spv.store(target, rounded);
    Ok(spv.finish(main, true, &[uv, target]))
}

pub(crate) struct CompositionPipeline {
    device: Device,
    transform: TransformProgram,
    sampler: vk::Sampler,
    descriptor_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    sampled_descriptor: Mutex<Option<Arc<CompositionDescriptor>>>,
    sv_route: Option<Mutex<ImRectRoute>>,
    memory: vk::PhysicalDeviceMemoryProperties,
}

struct ShaderModule<'a>(&'a Device, vk::ShaderModule);

impl Drop for ShaderModule<'_> {
    fn drop(&mut self) {
        unsafe { self.0.destroy_shader_module(self.1, None) };
    }
}

struct CompositionRecording {
    _descriptor: Arc<CompositionDescriptor>,
    _pipeline: Arc<CompositionPipeline>,
}

struct CompositionDescriptor {
    device: Device,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    view: vk::ImageView,
    _source: RegularTarget,
}

impl Drop for CompositionDescriptor {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

impl Drop for CompositionPipeline {
    fn drop(&mut self) {
        drop(
            self.sampled_descriptor
                .get_mut()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take(),
        );
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device
                .destroy_descriptor_set_layout(self.descriptor_layout, None);
            self.device.destroy_sampler(self.sampler, None);
        }
    }
}

fn composition_blend() -> vk::PipelineColorBlendAttachmentState {
    vk::PipelineColorBlendAttachmentState::default()
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::ONE)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD)
                .color_write_mask(vk::ColorComponentFlags::RGBA)
}

impl CompositionPipeline {
    /// # Safety
    /// The device must outlive the pipeline and all recorded draws. Dynamic
    /// rendering and synchronization2 must be enabled. The feature bit must
    /// come from this device's actual creation. Supply the limit reported by
    /// the same physical device.
    pub(crate) unsafe fn new(
        device: &Device,
        readiness: &EffectReadiness,
        early_im: &EarlyImUse,
        sampler_anisotropy_enabled: bool,
        max_sampler_anisotropy: f32,
        memory: vk::PhysicalDeviceMemoryProperties,
    ) -> Result<Arc<Self>> {
        ensure!(
            sampler_anisotropy_enabled,
            "retail composition requires samplerAnisotropy"
        );
        ensure!(
            max_sampler_anisotropy.is_finite() && max_sampler_anisotropy >= ANISOTROPY,
            "retail composition requires {ANISOTROPY}x anisotropy, device limit is {max_sampler_anisotropy}"
        );
        let (vs, fs) = local_program(readiness, early_im)?;
        let mut result = Self {
            device: device.clone(),
            transform: TransformProgram::lower(vs)?,
            sampler: vk::Sampler::null(),
            descriptor_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            sampled_descriptor: Mutex::new(None),
            sv_route: None,
            memory,
        };
        if std::env::var_os("SKYLINEVICE_SV_MENU_PASSES").is_some() {
            let route = ImRectRoute::prepare(readiness, ImRect::Composition)?
                .with_sampler_limit(max_sampler_anisotropy);
            result.sv_route = Some(Mutex::new(route));
            return Ok(Arc::new(result));
        }
        let vertex = vertex_words();
        let fragment = fragment_words(fs)?;
        unsafe {
            // Inline sampler in the mounted PS: s8:s11 = 400, FFF000,
            // AF00000, 0. No external startup sampler is consumed.
            result.sampler = device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::LINEAR)
                        .min_filter(vk::Filter::LINEAR)
                        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::REPEAT)
                        .address_mode_v(vk::SamplerAddressMode::REPEAT)
                        .address_mode_w(vk::SamplerAddressMode::REPEAT)
                        .anisotropy_enable(true)
                        .max_anisotropy(ANISOTROPY)
                        .max_lod(4095.0 / 256.0),
                    None,
                )
                .context("create retail composition sampler")?;
            let binding = [vk::DescriptorSetLayoutBinding::default()
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
            result.descriptor_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding),
                None,
            )?;
            let descriptor_layouts = [result.descriptor_layout];
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX)
                .size(64)];
            result.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&descriptor_layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let shader = |words| {
                device
                    .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)
                    .map(|module| ShaderModule(device, module))
            };
            let vs = shader(&vertex)?;
            let fs = shader(&fragment)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs.1)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs.1)
                    .name(c"main"),
            ];
            let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
            let topology = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_STRIP);
            let viewport = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let raster = vk::PipelineRasterizationStateCreateInfo::default()
                .line_width(1.0)
                .polygon_mode(vk::PolygonMode::FILL);
            let multisample = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            // r51-s9: hand-lowered pass 92 pair; shared sv-shader sample-contract rule.
            crate::startup_sv_pixel_binding::check_rasterization(
                &[crate::startup_sv_pixel_binding::ShaderOrigin::Hand("startup_composition")],
                multisample.rasterization_samples,
            )?;
            // 0x02F5F1BA selects the recipe published at 0x085441FF.
            let attachment = [composition_blend()];
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachment);
            let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic =
                vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
            let formats = [FORMAT];
            let mut rendering =
                vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
            let info = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vertex_input)
                .input_assembly_state(&topology)
                .viewport_state(&viewport)
                .rasterization_state(&raster)
                .multisample_state(&multisample)
                .color_blend_state(&blend)
                .dynamic_state(&dynamic)
                .layout(result.layout)
                .push_next(&mut rendering);
            match device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) {
                Ok(pipelines) => result.pipeline = pipelines[0],
                Err((partial, error)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(error).context("create retail composition pipeline");
                }
            }
        }
        Ok(Arc::new(result))
    }

    /// Reuse an immutable descriptor while the same sampled view recurs.
    /// Earlier frames retain their descriptor generation if the view changes.
    unsafe fn descriptor(
        &self,
        source: &RegularTarget,
        sample: &RegularColorSample,
    ) -> Result<Arc<CompositionDescriptor>> {
        let mut cached = self
            .sampled_descriptor
            .lock()
            .map_err(|_| anyhow::anyhow!("composition descriptor cache lock poisoned"))?;
        if let Some(descriptor) = cached
            .as_ref()
            .filter(|descriptor| descriptor.view == sample.view)
        {
            return Ok(Arc::clone(descriptor));
        }

        let device = &self.device;
        let pool_sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)];
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&pool_sizes),
                None,
            )?
        };
        let mut descriptor = CompositionDescriptor {
            device: device.clone(),
            pool,
            set: vk::DescriptorSet::null(),
            view: sample.view,
            _source: source.clone(),
        };
        unsafe {
            descriptor.set = device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[self.descriptor_layout]),
            )?[0];
            let image = [vk::DescriptorImageInfo::default()
                .sampler(self.sampler)
                .image_view(sample.view)
                .image_layout(sample.access.layout)];
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(descriptor.set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&image)],
                &[],
            );
        }
        let descriptor = Arc::new(descriptor);
        *cached = Some(Arc::clone(&descriptor));
        Ok(descriptor)
    }

    /// # Safety
    /// Use the active frame on this device, outside rendering. The source must
    /// come from prepare_regular_color_sampling for this pass. The primary
    /// must have completed recording a full defined write in this frame and
    /// have format RGBA8 UNORM. Retain the returned write through the queue
    /// fence, or reset the command buffer before dropping it after abort.
    pub(crate) unsafe fn record(
        self: &Arc<Self>,
        frame: RecordingFrame,
        primary: &mut RecordedPrimary,
        primary_extent: vk::Extent2D,
        pass: &RecordedRegularPass,
        sample: RegularColorSample,
        input: CompositionInput,
    ) -> Result<RegularPrimaryWrite> {
        ensure!(
            !input.alternate_path
                && !input.explicit_destination
                && input.variation == 0
                && input.destination_mip == 0
                && input.destination_layer == 0
                && input.destination_extent == primary_extent
                && input.color_mask == vk::ColorComponentFlags::RGBA,
            "unsupported regular composition producer, destination or mask"
        );
        let extent = primary_extent;
        let vp = input.viewport;
        let scissor = input.scissor;
        let fits = |offset: i32, count: u32, length: u32| {
            u32::try_from(offset)
                .ok()
                .and_then(|offset| offset.checked_add(count))
                .is_some_and(|end| count != 0 && end <= length)
        };
        ensure!(
            extent.width != 0
                && extent.height != 0
                && vp.x == 0.0
                && vp.y == extent.height as f32
                && vp.width == extent.width as f32
                && vp.height == -(extent.height as f32)
                && vp.min_depth == 0.0
                && vp.max_depth == 1.0
                && fits(scissor.offset.x, scissor.extent.width, extent.width)
                && fits(scissor.offset.y, scissor.extent.height, extent.height),
            "unsupported regular composition viewport or scissor"
        );
        let range = |range: vk::ImageSubresourceRange| {
            range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_mip_level == 0
                && range.level_count == 1
                && range.base_array_layer == 0
                && range.layer_count == 1
        };
        ensure!(
            pass.frame == frame.key()
                && primary.lease.frame() == frame.key()
                && !pass.color_is_primary
                && primary.image != vk::Image::null()
                && primary.view != vk::ImageView::null()
                && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && primary.access == COLOR_WRITE
                && range(primary.range),
            "composition has no matching loaded primary write"
        );
        let (source, access) = pass
            .color
            .as_ref()
            .context("missing composition color lease")?;
        let binding = source.sampled_color_binding()?;
        ensure!(
            sample.frame() == frame.key()
                && sample.title_view == std::ptr::from_ref(binding.view).addr()
                && sample.image == *binding.image
                && sample.view == *binding.view
                && sample.image != primary.image
                && sample.extent == binding.extent
                && binding.samples == vk::SampleCountFlags::TYPE_1
                && binding.format == FORMAT
                && range(binding.range)
                && sample.access.layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                && sample.access.stage == vk::PipelineStageFlags2::FRAGMENT_SHADER
                && sample.access.access == vk::AccessFlags2::SHADER_SAMPLED_READ
                && access.layout == sample.access.layout
                && access.stage == sample.access.stage
                && access.access == sample.access.access,
            "composition requires the transitioned single-mip normalized RGBA8 color lease"
        );
        let clip = self.transform.transform(&input)?;
        // A terminal-write token requires actual raster coverage. Check for
        // a pixel center strictly inside the rectangle and the live scissor.
        let ndc_to_pixel = |component: usize, value: f32, length: u32| {
            let ndc = f64::from(value) / f64::from(clip[0][3]);
            let direction = if component == 0 { 1.0 } else { -1.0 };
            (1.0 + direction * ndc) * f64::from(length) * 0.5
        };
        let covered = |lo: f64, hi: f64, offset: i32, count: u32| {
            let first = ((lo - 0.5).floor() + 1.0).max(f64::from(offset)) + 0.5;
            first < hi.min(f64::from(offset) + f64::from(count))
        };
        ensure!(
            covered(
                ndc_to_pixel(0, clip[0][0], extent.width),
                ndc_to_pixel(0, clip[1][0], extent.width),
                scissor.offset.x,
                scissor.extent.width,
            ) && covered(
                ndc_to_pixel(1, clip[2][1], extent.height),
                ndc_to_pixel(1, clip[0][1], extent.height),
                scissor.offset.y,
                scissor.extent.height,
            ),
            "regular composition has no supported pixel coverage"
        );
        let mut bytes = [0; 64];
        for (destination, value) in bytes.chunks_exact_mut(4).zip(clip.as_flattened()) {
            destination.copy_from_slice(&value.to_le_bytes());
        }
        let device = &self.device;
        let command = frame.command_buffer();
        unsafe {
            let hand_descriptor = if self.sv_route.is_none() {
                Some(self.descriptor(source, &sample)?)
            } else {
                None
            };
            let dependency = [vk::ImageMemoryBarrier2::default()
                .src_stage_mask(COLOR_STAGE)
                .src_access_mask(COLOR_WRITE)
                .dst_stage_mask(COLOR_STAGE)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_READ | COLOR_WRITE)
                .old_layout(primary.layout)
                .new_layout(primary.layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(primary.image)
                .subresource_range(primary.range)];
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&dependency),
            );
            let color = [vk::RenderingAttachmentInfo::default()
                .image_view(primary.view)
                .image_layout(primary.layout)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE)];
            device.cmd_begin_rendering(
                command,
                &vk::RenderingInfo::default()
                    .render_area(vk::Rect2D {
                        offset: vk::Offset2D::default(),
                        extent,
                    })
                    .layer_count(1)
                    .color_attachments(&color),
            );
            let backing: Result<Lease> = if let Some(route) = &self.sv_route {
                (|| {
                    let mut route = route.lock().map_err(|_| anyhow::anyhow!("composition binder lock poisoned"))?;
                    let w = extent.width as f32;
                    let h = extent.height as f32;
                    // The hand transform check above proved constant Z/W and
                    // affine axis-aligned coverage. Supply the original xyz/UV
                    // records plus the matching fourth corner to the mounted VS.
                    let mut vertices = [0u8; 4 * 24];
                    for (dst, row) in vertices.chunks_exact_mut(24).zip([
                        [0.0, h, 0.0, 0.0, 1.0], [w, h, 0.0, 1.0, 1.0],
                        [0.0, 0.0, 0.0, 0.0, 0.0], [w, 0.0, 0.0, 1.0, 0.0],
                    ]) {
                        for (offset, value) in [0, 4, 8, 16, 20].into_iter().zip(row) {
                            dst[offset..offset+4].copy_from_slice(&value.to_le_bytes());
                        }
                        dst[12..16].fill(0xff);
                    }
                    let mut a = [0; 0x40];
                    for (dst, value) in a.chunks_exact_mut(4).zip(input.a.as_flattened()) {
                        dst.copy_from_slice(&value.to_le_bytes());
                    }
                    let mut b = [0; 0x1a0];
                    for (dst, value) in b[0x160..].chunks_exact_mut(4).zip(input.b.as_flattened()) {
                        dst.copy_from_slice(&value.to_le_bytes());
                    }
                    let image = NativeBinding::Image {
                        owner: "regular composition", role: ImageRole::Sampled, image: sample.image,
                        view: sample.view, format: binding.format, extent: vk::Extent3D { width: sample.extent.width,
                            height: sample.extent.height, depth: 1 }, usage: vk::ImageUsageFlags::SAMPLED,
                        range: binding.range, clear: None, lease: Arc::new(source.clone()),
                    };
                    route.record(device, &self.memory, frame, FORMAT, vp, scissor, composition_blend(),
                        [0.0; 4], &vertices, &a, Some(&b), Some(&image))
                })()
            } else if let Some(descriptor) = hand_descriptor {
                let set = descriptor.set;
                device.cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
                device.cmd_bind_descriptor_sets(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.layout,
                    0,
                    &[set],
                    &[],
                );
                device.cmd_push_constants(
                    command,
                    self.layout,
                    vk::ShaderStageFlags::VERTEX,
                    0,
                    &bytes,
                );
                device.cmd_set_viewport(command, 0, &[vp]);
                device.cmd_set_scissor(command, 0, &[scissor]);
                device.cmd_draw(command, 4, 1, 0, 0);
                Ok(Arc::new(CompositionRecording { _descriptor: descriptor, _pipeline: Arc::clone(self) }))
            } else {
                Err(anyhow::anyhow!("composition has neither shader backend"))
            };
            device.cmd_end_rendering(command);
            let backing = backing?;
            primary.access = COLOR_WRITE;
            Ok(RegularPrimaryWrite {
                frame: frame.key(),
                destination: primary.image,
                source: RegularPrimarySource::Sampled { sample, backing },
            })
        }
    }
}
