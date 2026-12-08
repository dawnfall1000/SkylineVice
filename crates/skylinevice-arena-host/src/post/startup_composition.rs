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
use sv_frame::frame_primary::RecordedPrimary;
use sv_frame::startup_regular_pass::{RecordedRegularPass, RegularColorSample};
use sv_frame::startup_callback_render::{INPUT, LOCATION, OUTPUT, Op, PUSH_CONSTANT, Spirv};
use sv_effects::startup_default_tail::EarlyImUse;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use sv_frame::startup_frame_commands::RecordingFrame;
use sv_frame::startup_regular_finish::{RegularPrimarySource, RegularPrimaryWrite};
use sv_frame::startup_regular_targets::RegularTarget;
use crate::startup_ui_menu_graphics::im_rects::{ImRect, ImRectRoute};
use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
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
    /// r95: the destination the title derives at 0x02F5F775..0x02F5F7A0 (stock: the
    /// output target, 3840x2160 at the menu). TL/BL/BR are written at (0,0), (0,h),
    /// (w,h) of THIS extent and the camera projection (B +0x160, stock capture
    /// 2/3840, -2/2160, translate -1,+1) maps it onto the full clip square. The
    /// native raster target (`destination_extent`) may be smaller; the viewport
    /// (0x02F5F2A2) is the actual attachment.
    pub title_extent: vk::Extent2D,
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
        let w = input.title_extent.width as f32;
        let h = input.title_extent.height as f32;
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

/// Probe resources are plain Vulkan handles destroyed once, after the frame.
struct OwnedSend<T>(T);
unsafe impl<T> Send for OwnedSend<T> {}
unsafe impl<T> Sync for OwnedSend<T> {}

/// The composition sampler (inline PS sampler s8:s11 = 400, FFF000, AF00000, 0).
pub(crate) fn sampler_info() -> vk::SamplerCreateInfo<'static> {
    vk::SamplerCreateInfo::default()
        .mag_filter(vk::Filter::LINEAR)
        .min_filter(vk::Filter::LINEAR)
        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
        .address_mode_u(vk::SamplerAddressMode::REPEAT)
        .address_mode_v(vk::SamplerAddressMode::REPEAT)
        .address_mode_w(vk::SamplerAddressMode::REPEAT)
        .anisotropy_enable(true)
        .max_anisotropy(ANISOTROPY)
        .max_lod(4095.0 / 256.0)
}

/// r95: a cached composition set may be reused only for the same adopted
/// target and the same image behind the same view handle. r94a: the epoch-1
/// regular colour record was released at the transient handoff (its texfamily
/// view destroyed, the image kept alive by the cached `_source`); the next
/// record's view reused the handle value, the view-only key returned the old
/// set, and the composite sampled the abandoned image (transparent black).
pub(crate) fn reuse_descriptor(
    cached: (vk::ImageView, vk::Image, &RegularTarget),
    live: (vk::ImageView, vk::Image, &RegularTarget),
) -> bool {
    cached.0 == live.0 && cached.1 == live.1 && cached.2.same_target(live.2)
}

/// BL, BR, TL, TR equal to (-1,-1), (1,-1), (-1,1), (1,1) at w = 1 within
/// float rounding of the engine's affine camera arithmetic.
pub(crate) fn full_clip_square(clip: &[[f32; 4]; 4]) -> bool {
    const EPS: f32 = 1e-4;
    let want = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
    clip.iter().zip(want).all(|(row, [x, y])| {
        row[3] > 0.0 && (row[0] / row[3] - x).abs() <= EPS && (row[1] / row[3] - y).abs() <= EPS
    })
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
    image: vk::Image,
    layout: vk::ImageLayout,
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
                .create_sampler(&sampler_info(), None)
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

    /// One combined image sampler set of the hand pipeline in `pool`.
    unsafe fn write_set(&self, pool: vk::DescriptorPool, view: vk::ImageView, layout: vk::ImageLayout) -> Result<vk::DescriptorSet> {
        let device = &self.device;
        unsafe {
            let set = device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[self.descriptor_layout]),
            )?[0];
            let image = [vk::DescriptorImageInfo::default().sampler(self.sampler).image_view(view).image_layout(layout)];
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&image)],
                &[],
            );
            Ok(set)
        }
    }

    /// The hand composite inside an open rendering scope on the primary:
    /// four strip vertices (BL, BR, TL, TR clip rows in `clip`), premultiplied blend.
    unsafe fn draw_hand(&self, command: vk::CommandBuffer, set: vk::DescriptorSet, clip: &[u8; 64], vp: vk::Viewport, scissor: vk::Rect2D) {
        let device = &self.device;
        unsafe {
            device.cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            device.cmd_bind_descriptor_sets(command, vk::PipelineBindPoint::GRAPHICS, self.layout, 0, &[set], &[]);
            device.cmd_push_constants(command, self.layout, vk::ShaderStageFlags::VERTEX, 0, clip);
            device.cmd_set_viewport(command, 0, &[vp]);
            device.cmd_set_scissor(command, 0, &[scissor]);
            device.cmd_draw(command, 4, 1, 0, 0);
        }
    }

    /// r94: the clip rows of the live composite rectangle (BL, BR, TL, TR),
    /// for the svtrace composite record.
    pub(crate) fn clip_rows(&self, input: &CompositionInput) -> Result<[[f32; 4]; 4]> {
        self.transform.transform(input)
    }

    /// Which backend records the composite ("hand" pipeline or the binder route).
    pub(crate) fn backend(&self) -> &'static str {
        if self.sv_route.is_some() { "binder im pass 92" } else { "hand pipeline" }
    }


    /// r97 (trace only): the composite pipeline drawn full-screen into four
    /// 64x36 scratch targets cleared to 0, each changing ONE input:
    /// `live-set` (the cached live set), `fresh-set` (a new set, same view),
    /// `fresh-view` (a new 2D RGBA8 view of the same image), `copied-image`
    /// (the source copied into a new single-mip sampled image). Each is dumped,
    /// and `native.composite_objects` records the sampler create info, layouts
    /// and device feature the pipeline was built with.
    ///
    /// # Safety
    /// Outside rendering on the live `frame`, after `record` for the same sample.
    pub(crate) unsafe fn trace_sample_probe(
        self: &Arc<Self>,
        commands: &mut sv_frame::startup_frame_commands::FrameCommands,
        frame: RecordingFrame,
        source: &RegularTarget,
        sample: &RegularColorSample,
    ) -> Result<()> {
        if !sv_core::svtrace::on() || self.sv_route.is_some() {
            return Ok(());
        }
        use ash::vk::Handle;
        const PW: u32 = 64;
        const PH: u32 = 36;
        let device = self.device.clone();
        let info = sampler_info();
        sv_core::svtrace::emit("native.composite_objects", |e| {
            e.x("pipeline", self.pipeline.as_raw())
                .x("pipeline_layout", self.layout.as_raw())
                .x("set_layout", self.descriptor_layout.as_raw())
                .x("sampler", self.sampler.as_raw())
                .s("binding", "set 0 binding 0 COMBINED_IMAGE_SAMPLER x1 FRAGMENT; push 64 B VERTEX")
                .s("color_format", "R8G8B8A8_UNORM")
                .raw("sampler_info", &format!(
                    "{{\"mag\":{},\"min\":{},\"mip\":{},\"address\":[{},{},{}],\"lod_bias\":{},\"min_lod\":{},\"max_lod\":{},\"aniso\":{},\"max_aniso\":{},\"compare\":{},\"compare_op\":{},\"border\":{},\"unnormalized\":{}}}",
                    info.mag_filter.as_raw(), info.min_filter.as_raw(), info.mipmap_mode.as_raw(),
                    info.address_mode_u.as_raw(), info.address_mode_v.as_raw(), info.address_mode_w.as_raw(),
                    info.mip_lod_bias, info.min_lod, info.max_lod, info.anisotropy_enable, info.max_anisotropy,
                    info.compare_enable, info.compare_op.as_raw(), info.border_color.as_raw(), info.unnormalized_coordinates));
        });
        let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        struct Owned {
            device: Device,
            images: Vec<(vk::Image, vk::DeviceMemory)>,
            views: Vec<vk::ImageView>,
            pools: Vec<vk::DescriptorPool>,
        }
        impl Drop for Owned {
            fn drop(&mut self) {
                unsafe {
                    for pool in self.pools.drain(..) { self.device.destroy_descriptor_pool(pool, None); }
                    for view in self.views.drain(..) { self.device.destroy_image_view(view, None); }
                    for (image, memory) in self.images.drain(..) {
                        self.device.destroy_image(image, None);
                        self.device.free_memory(memory, None);
                    }
                }
            }
        }
        let mut owned = Owned { device: device.clone(), images: Vec::new(), views: Vec::new(), pools: Vec::new() };
        let command = frame.command_buffer();
        let barrier = |image, old, new, ss, sa, ds, da| {
            vk::ImageMemoryBarrier2::default().image(image).subresource_range(range).old_layout(old).new_layout(new)
                .src_stage_mask(ss).src_access_mask(sa).dst_stage_mask(ds).dst_access_mask(da)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        };
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let result = (|| -> Result<()> {
            let mut make_image = |owned: &mut Owned, w: u32, h: u32, usage: vk::ImageUsageFlags| -> Result<(vk::Image, vk::ImageView)> {
                unsafe {
                    let image = device.create_image(
                        &vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D).format(FORMAT)
                            .extent(vk::Extent3D { width: w, height: h, depth: 1 }).mip_levels(1).array_layers(1)
                            .samples(vk::SampleCountFlags::TYPE_1).usage(usage),
                        None,
                    )?;
                    let req = device.get_image_memory_requirements(image);
                    let index = (0..self.memory.memory_type_count)
                        .find(|&i| req.memory_type_bits & (1 << i) != 0
                            && self.memory.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
                        .context("no device-local memory for the composite probe")?;
                    let memory = device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?;
                    device.bind_image_memory(image, memory, 0)?;
                    owned.images.push((image, memory));
                    let view = device.create_image_view(
                        &vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(FORMAT).subresource_range(range),
                        None,
                    )?;
                    owned.views.push(view);
                    Ok((image, view))
                }
            };
            let fresh_set = |owned: &mut Owned, view: vk::ImageView| -> Result<vk::DescriptorSet> {
                unsafe {
                    let pool = device.create_descriptor_pool(
                        &vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&[vk::DescriptorPoolSize::default()
                            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(1)]),
                        None,
                    )?;
                    owned.pools.push(pool);
                    self.write_set(pool, view, L::SHADER_READ_ONLY_OPTIMAL)
                }
            };
            let live = unsafe { self.descriptor(source, sample)? };
            let fresh = fresh_set(&mut owned, sample.view)?;
            // A new plain 2D view of the live image.
            let new_view = unsafe {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default().image(sample.image).view_type(vk::ImageViewType::TYPE_2D).format(FORMAT).subresource_range(range),
                    None,
                )?
            };
            owned.views.push(new_view);
            let fresh_view_set = fresh_set(&mut owned, new_view)?;
            // A copy of the live image into a new sampled image.
            let (copy, copy_view) = make_image(&mut owned, sample.extent.width, sample.extent.height,
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)?;
            unsafe {
                device.cmd_pipeline_barrier2(command, &vk::DependencyInfo::default().image_memory_barriers(&[
                    barrier(sample.image, sample.access.layout, L::TRANSFER_SRC_OPTIMAL, sample.access.stage, sample.access.access, S::COPY, A::TRANSFER_READ),
                    barrier(copy, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, S::NONE, A::NONE, S::COPY, A::TRANSFER_WRITE),
                ]));
                let layers = vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 };
                device.cmd_copy_image(command, sample.image, L::TRANSFER_SRC_OPTIMAL, copy, L::TRANSFER_DST_OPTIMAL, &[vk::ImageCopy::default()
                    .src_subresource(layers).dst_subresource(layers)
                    .extent(vk::Extent3D { width: sample.extent.width, height: sample.extent.height, depth: 1 })]);
                device.cmd_pipeline_barrier2(command, &vk::DependencyInfo::default().image_memory_barriers(&[
                    barrier(sample.image, L::TRANSFER_SRC_OPTIMAL, sample.access.layout, S::COPY, A::NONE, sample.access.stage, sample.access.access),
                    barrier(copy, L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, S::COPY, A::TRANSFER_WRITE, S::FRAGMENT_SHADER, A::SHADER_SAMPLED_READ),
                ]));
            }
            let copied_set = fresh_set(&mut owned, copy_view)?;
            let _ = copy;
            let variants = [("live-set", live.set), ("fresh-set", fresh), ("fresh-view", fresh_view_set), ("copied-image", copied_set)];
            for (label, set) in variants {
                let (target, target_view) = make_image(&mut owned, PW, PH, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)?;
                unsafe {
                    device.cmd_pipeline_barrier2(command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(
                        target, L::UNDEFINED, L::COLOR_ATTACHMENT_OPTIMAL, S::NONE, A::NONE, COLOR_STAGE, A::COLOR_ATTACHMENT_READ | COLOR_WRITE)]));
                    let color = [vk::RenderingAttachmentInfo::default().image_view(target_view)
                        .image_layout(L::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR)
                        .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: [0.0; 4] } })
                        .store_op(vk::AttachmentStoreOp::STORE)];
                    let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: PW, height: PH } };
                    device.cmd_begin_rendering(command, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color));
                    let clip: [[f32; 4]; 4] = [[-1.0, -1.0, 0.0, 1.0], [1.0, -1.0, 0.0, 1.0], [-1.0, 1.0, 0.0, 1.0], [1.0, 1.0, 0.0, 1.0]];
                    let mut push = [0u8; 64];
                    for (d, v) in push.chunks_exact_mut(4).zip(clip.as_flattened()) {
                        d.copy_from_slice(&v.to_le_bytes());
                    }
                    let vp = vk::Viewport { x: 0.0, y: PH as f32, width: PW as f32, height: -(PH as f32), min_depth: 0.0, max_depth: 1.0 };
                    self.draw_hand(command, set, &push, vp, area);
                    device.cmd_end_rendering(command);
                    crate::renderer_output::startup_trace_image::dump(
                        &device, &self.memory, commands, frame, target, range, vk::Extent2D { width: PW, height: PH }, FORMAT,
                        crate::renderer_output::startup_trace_image::DumpState { layout: L::COLOR_ATTACHMENT_OPTIMAL, stage: COLOR_STAGE, access: COLOR_WRITE },
                        target.as_raw(), &format!("probe-{label}"),
                    )?;
                }
            }
            commands.retain(frame.key(), live)?;
            Ok(())
        })();
        commands.retain(frame.key(), Arc::new(OwnedSend(owned)))?;
        result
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
        if let Some(descriptor) = cached.as_ref().filter(|descriptor| {
            reuse_descriptor(
                (descriptor.view, descriptor.image, &descriptor._source),
                (sample.view, sample.image, source),
            )
        }) {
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
            image: sample.image,
            layout: sample.access.layout,
            _source: source.clone(),
        };
        descriptor.set = unsafe { self.write_set(pool, sample.view, sample.access.layout)? };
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
                && sample.title_view == binding.title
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
        // r95: the engine's rectangle is the whole title destination, so its
        // clip rows must be the full square (BL, BR, TL, TR). Anything else is
        // not what the engine produced (r94a: a 1920x1080 rectangle under the
        // 3840x2160 camera covered one quarter and passed a coverage test).
        ensure!(
            input.title_extent.width != 0 && input.title_extent.height != 0,
            "regular composition without a title destination extent"
        );
        ensure!(
            full_clip_square(&clip),
            "regular composition rectangle is not the full title destination: clip rows {clip:?} \
             (title extent {:?}, raster extent {:?}, a {:?}, b {:?})",
            input.title_extent, extent, input.a, input.b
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
                    // r95: positions in the title destination's units (as stock writes them).
                    let w = input.title_extent.width as f32;
                    let h = input.title_extent.height as f32;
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
                self.draw_hand(command, descriptor.set, &bytes, vp, scissor);
                sv_core::svtrace::emit("native.composite_draw", |e| {
                    use ash::vk::Handle;
                    e.site(sv_core::sym!("CompositeRetailRegularColorToCurrentPrimary") as u64)
                        .x("command", command.as_raw())
                        .x("pipeline", self.pipeline.as_raw())
                        .x("set", descriptor.set.as_raw())
                        .x("set_view", descriptor.view.as_raw())
                        .x("set_image", descriptor.image.as_raw())
                        .i("set_layout", i64::from(descriptor.layout.as_raw()))
                        .x("sample_view", sample.view.as_raw())
                        .x("sample_image", sample.image.as_raw())
                        .x("attachment_view", primary.view.as_raw())
                        .x("attachment_image", primary.image.as_raw())
                        .i("attachment_layout", i64::from(primary.layout.as_raw()))
                        .s("load_store", "LOAD/STORE")
                        .u("area_w", u64::from(extent.width))
                        .u("area_h", u64::from(extent.height))
                        .s("push", &bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
                });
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


#[cfg(test)]
mod r94_fixture {
    //! r94: composite(source = known colour) -> primary readback through the
    //! real hand pipeline (`CompositionPipeline::new`, `write_set`,
    //! `draw_hand`) on the device: premultiplied blend over a cleared primary,
    //! the flipped viewport the live path requires (vp.y = h, height = -h),
    //! a full BL/BR/TL/TR clip quad, and source orientation (UV (0,0) = TL).
    use super::*;
    use sv_effects::startup_default_tail::TechniqueLink;
    use sv_effects::startup_effect_db::{MountedMember, decode_mode_zero};

    const W: u32 = 64;
    const H: u32 = 36;
    const TOP: [u8; 4] = [0x20, 0x20, 0x2c, 0xff]; // stock menu backdrop
    const BOTTOM: [u8; 4] = [0x00, 0x00, 0x40, 0x80]; // premultiplied half-transparent blue

    fn readiness() -> Option<Result<EffectReadiness>> {
        let path = std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB")
            .map(std::path::PathBuf::from)
            .or_else(|| Some(std::path::PathBuf::from("D:/SkylineVice/target/ps5-fxdb-mounted-input.bin")))
            .filter(|p| p.exists())?;
        Some((|| {
            let bytes = std::fs::read(&path)?;
            let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
            let catalog = decode_mode_zero(
                MountedMember { expected_path: name, opened_path: name, logical_len: bytes.len(), extended_stages: false },
                bytes.into(),
            )?;
            Ok(EffectReadiness::build(Arc::new(catalog), false)?)
        })())
    }

    #[test]
    fn composite_of_a_known_colour_reaches_the_primary() -> Result<()> {
        let Some(ready) = readiness() else { return Ok(()) };
        let ready = ready?;
        let im = ready.effect("im").context("im")?;
        let link = |name: &str| -> Result<TechniqueLink> {
            let t = ready.technique(im, name).with_context(|| format!("{name}"))?;
            let pass = im.pass(t.ordinal, 0).context("pass")?;
            let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = pass.stages else { bail!("{name} stages") };
            Ok(TechniqueLink { technique: t.ordinal, pass: pass.ordinal, row: pass.record.clone(), vertex, fragment })
        };
        let early = EarlyImUse {
            effect_ordinal: im.ordinal,
            techniques: [link("default_pos_cpv")?, link("default_pos_cpv_tex")?],
            semantics: {
                let semantics = sv_effects::startup_effect_semantics::prepare_effect_semantics(ready.catalog(), "im")?;
                sv_effects::startup_default_tail::EARLY_IM_SEMANTIC_HASHES.map(|hash| semantics.lookup(0, hash))
            },
        };
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let result = (|| -> Result<()> {
                let (physical, family) = instance
                    .enumerate_physical_devices()?
                    .into_iter()
                    .find_map(|p| {
                        instance
                            .get_physical_device_queue_family_properties(p)
                            .iter()
                            .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                            .map(|f| (p, f as u32))
                    })
                    .context("no Vulkan graphics device")?;
                let limits = instance.get_physical_device_properties(physical).limits;
                let mem = instance.get_physical_device_memory_properties(physical);
                let mut f13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
                let features = vk::PhysicalDeviceFeatures::default().sampler_anisotropy(true);
                let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
                let device = instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_features(&features).push_next(&mut f13),
                    None,
                )?;
                let pipeline = CompositionPipeline::new(&device, &ready, &early, true, limits.max_sampler_anisotropy, mem)?;
                // r95: the live r94a inputs. a = identity (stock VS constant 5f28eb83 is two
                // identities), b = the camera projection stock binds (flattened SRT c66e4878:
                // 2/3840, -2/2160, translate -1,+1).
                let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
                let projection = [
                    [2.0 / 3840.0, 0.0, 0.0, 0.0],
                    [0.0, -2.0 / 2160.0, 0.0, 0.0],
                    [0.0, 0.0, -1.0, 0.0],
                    [-1.0, 1.0, 0.0, 1.0],
                ];
                let input = |title: vk::Extent2D| CompositionInput {
                    alternate_path: false,
                    explicit_destination: false,
                    variation: 0,
                    destination_mip: 0,
                    destination_layer: 0,
                    destination_extent: vk::Extent2D { width: 1920, height: 1080 },
                    title_extent: title,
                    a: identity,
                    b: projection,
                    color_mask: vk::ColorComponentFlags::RGBA,
                    viewport: vk::Viewport { x: 0.0, y: 1080.0, width: 1920.0, height: -1080.0, min_depth: 0.0, max_depth: 1.0 },
                    scissor: vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: 1920, height: 1080 } },
                };
                // r94a: the owner built the rectangle from the 1920x1080 raster target.
                let live = pipeline.clip_rows(&input(vk::Extent2D { width: 1920, height: 1080 }))?;
                eprintln!("r95 live (raster-extent rectangle) clip rows {live:?}");
                ensure!(
                    live == [[-1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], [-1.0, 1.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]],
                    "the r94a quarter does not reproduce: {live:?}"
                );
                ensure!(!full_clip_square(&live), "the r94a quarter must fail the composite contract");
                let fixed = pipeline.clip_rows(&input(vk::Extent2D { width: 3840, height: 2160 }))?;
                eprintln!("r95 title-extent rectangle clip rows {fixed:?}");
                ensure!(full_clip_square(&fixed), "title-extent rectangle is not the full clip square: {fixed:?}");
                let quarter = run(&device, family, &mem, &pipeline, live, (0, W / 2, 0, H / 2));
                let full = run(&device, family, &mem, &pipeline, fixed, (0, W, 0, H));
                drop(pipeline);
                let outcome = quarter.and(full);
                device.device_wait_idle()?;
                device.destroy_device(None);
                outcome
            })();
            instance.destroy_instance(None);
            result
        }
    }

    /// Draw `clip` through the hand pipeline; the source must appear exactly in
    /// the pixel rectangle `cover` (x0, x1, y0, y1) and the cleared primary elsewhere.
    unsafe fn run(
        device: &Device,
        family: u32,
        mem: &vk::PhysicalDeviceMemoryProperties,
        pipeline: &CompositionPipeline,
        clip: [[f32; 4]; 4],
        cover: (u32, u32, u32, u32),
    ) -> Result<()> {
        unsafe {
            let memory_for = |req: vk::MemoryRequirements, flags: vk::MemoryPropertyFlags| -> Result<vk::DeviceMemory> {
                let index = (0..mem.memory_type_count)
                    .find(|&i| req.memory_type_bits & (1 << i) != 0 && mem.memory_types[i as usize].property_flags.contains(flags))
                    .context("memory type")?;
                Ok(device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?)
            };
            let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
            // r96: the live source is a texfamily regular backing (MUTABLE_FORMAT with the
            // UNORM/SRGB frame-format list, usage 0x1F); the live primary is the windowed
            // offscreen output image (attachment + storage companion + transfer).
            let formats = [vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_SRGB];
            let image = |usage: vk::ImageUsageFlags, mutable: bool| -> Result<(vk::Image, vk::DeviceMemory, vk::ImageView)> {
                let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
                let mut info = vk::ImageCreateInfo::default()
                    .flags(if mutable { vk::ImageCreateFlags::MUTABLE_FORMAT } else { vk::ImageCreateFlags::empty() });
                if mutable {
                    info = info.push_next(&mut list);
                }
                let image = device.create_image(
                    &info
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(FORMAT)
                        .extent(vk::Extent3D { width: W, height: H, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .usage(usage),
                    None,
                )?;
                let memory = memory_for(device.get_image_memory_requirements(image), vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
                device.bind_image_memory(image, memory, 0)?;
                let view = device.create_image_view(
                    &vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(FORMAT).subresource_range(range),
                    None,
                )?;
                Ok((image, memory, view))
            };
            let (source, source_mem, source_plain_view) = image(vk::ImageUsageFlags::from_raw(0x1f) | vk::ImageUsageFlags::COLOR_ATTACHMENT, true)?;
            // r104: the live source is the keyed scene colour 7 (keyedtarget): an
            // attachment view restricted by VkImageViewUsageCreateInfo to
            // COLOR_ATTACHMENT plus a separate SAMPLED view. The composite takes its
            // view from the target's sample role, never the attachment view.
            let restricted = |usage: vk::ImageUsageFlags| -> Result<vk::ImageView> {
                let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
                Ok(device.create_image_view(
                    &vk::ImageViewCreateInfo::default().image(source).view_type(vk::ImageViewType::TYPE_2D).format(FORMAT)
                        .subresource_range(range).push_next(&mut view_usage),
                    None,
                )?)
            };
            let attachment_view = restricted(vk::ImageUsageFlags::COLOR_ATTACHMENT)?;
            let sampled_view = restricted(vk::ImageUsageFlags::SAMPLED)?;
            let keyed_source = RegularTarget::from_engine_record(
                0x1004_8028_f0,
                source,
                attachment_view,
                sv_frame::startup_regular_targets::SampleRole::Separate(sampled_view),
                sv_vkcore::vk_targets::AttachmentSpec {
                    extent: vk::Extent2D { width: W, height: H },
                    format: FORMAT,
                    usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                    samples: vk::SampleCountFlags::TYPE_1,
                    range,
                    clear: crate::startup_targets::StartupClear::Color([0.0; 4]),
                },
                Arc::new(()),
            );
            let source_view = *keyed_source.sampled_color_binding()?.view;
            ensure!(source_view == sampled_view && source_view != attachment_view, "composite was handed the attachment view");
            let (primary, primary_mem, primary_view) = image(
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_DST
                    | vk::ImageUsageFlags::TRANSFER_SRC,
                false,
            )?;
            let bytes = (W * H * 4) as u64;
            let make_buffer = |usage| -> Result<(vk::Buffer, vk::DeviceMemory)> {
                let buffer = device.create_buffer(&vk::BufferCreateInfo::default().size(bytes).usage(usage), None)?;
                let memory = memory_for(
                    device.get_buffer_memory_requirements(buffer),
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                device.bind_buffer_memory(buffer, memory, 0)?;
                Ok((buffer, memory))
            };
            let (upload, upload_mem) = make_buffer(vk::BufferUsageFlags::TRANSFER_SRC)?;
            let (readback, readback_mem) = make_buffer(vk::BufferUsageFlags::TRANSFER_DST)?;
            let mapped = device.map_memory(upload_mem, 0, bytes, vk::MemoryMapFlags::empty())?.cast::<u8>();
            for y in 0..H {
                for x in 0..W {
                    let px = if y < H / 2 { TOP } else { BOTTOM };
                    std::ptr::copy_nonoverlapping(px.as_ptr(), mapped.add(((y * W + x) * 4) as usize), 4);
                }
            }
            device.unmap_memory(upload_mem);
            let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(family), None)?;
            let cmd = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1),
            )?[0];
            let descriptor_pool = device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&[vk::DescriptorPoolSize::default().ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(1)]),
                None,
            )?;
            let set = pipeline.write_set(descriptor_pool, source_view, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)?;
            device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
            let barrier = |image, old, new, src_stage, src_access, dst_stage, dst_access| {
                vk::ImageMemoryBarrier2::default()
                    .image(image)
                    .subresource_range(range)
                    .old_layout(old)
                    .new_layout(new)
                    .src_stage_mask(src_stage)
                    .src_access_mask(src_access)
                    .dst_stage_mask(dst_stage)
                    .dst_access_mask(dst_access)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            };
            use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
            device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&[
                barrier(source, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, S::NONE, A::NONE, S::COPY, A::TRANSFER_WRITE),
                barrier(primary, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, S::NONE, A::NONE, S::CLEAR, A::TRANSFER_WRITE),
            ]));
            device.cmd_copy_buffer_to_image(cmd, upload, source, L::TRANSFER_DST_OPTIMAL, &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width: W, height: H, depth: 1 })]);
            // The live primary is the regular preclear's transparent black.
            device.cmd_clear_color_image(cmd, primary, L::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: [0.0; 4] }, &[range]);
            device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&[
                barrier(source, L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, S::COPY, A::TRANSFER_WRITE, S::FRAGMENT_SHADER, A::SHADER_SAMPLED_READ),
                barrier(primary, L::TRANSFER_DST_OPTIMAL, L::COLOR_ATTACHMENT_OPTIMAL, S::CLEAR, A::TRANSFER_WRITE, COLOR_STAGE,
                    A::COLOR_ATTACHMENT_READ | COLOR_WRITE),
            ]));
            let color = [vk::RenderingAttachmentInfo::default()
                .image_view(primary_view)
                .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE)];
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: W, height: H } };
            device.cmd_begin_rendering(cmd, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color));
            let mut push = [0u8; 64];
            for (d, v) in push.chunks_exact_mut(4).zip(clip.as_flattened()) {
                d.copy_from_slice(&v.to_le_bytes());
            }
            let vp = vk::Viewport { x: 0.0, y: H as f32, width: W as f32, height: -(H as f32), min_depth: 0.0, max_depth: 1.0 };
            pipeline.draw_hand(cmd, set, &push, vp, area);
            device.cmd_end_rendering(cmd);
            device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(
                primary, L::COLOR_ATTACHMENT_OPTIMAL, L::TRANSFER_SRC_OPTIMAL, COLOR_STAGE, COLOR_WRITE, S::COPY, A::TRANSFER_READ,
            )]));
            device.cmd_copy_image_to_buffer(cmd, primary, L::TRANSFER_SRC_OPTIMAL, readback, &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width: W, height: H, depth: 1 })]);
            device.end_command_buffer(cmd)?;
            let queue = device.get_device_queue(family, 0);
            device.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&[cmd])], vk::Fence::null())?;
            device.queue_wait_idle(queue)?;
            let out = std::slice::from_raw_parts(device.map_memory(readback_mem, 0, bytes, vk::MemoryMapFlags::empty())?.cast::<u8>(), bytes as usize).to_vec();
            device.unmap_memory(readback_mem);
            for object in [descriptor_pool] { device.destroy_descriptor_pool(object, None); }
            device.destroy_command_pool(pool, None);
            for (buffer, memory) in [(upload, upload_mem), (readback, readback_mem)] {
                device.destroy_buffer(buffer, None);
                device.free_memory(memory, None);
            }
            drop(keyed_source);
            device.destroy_image_view(attachment_view, None);
            device.destroy_image_view(sampled_view, None);
            for (image, memory, view) in [(source, source_mem, source_plain_view), (primary, primary_mem, primary_view)] {
                device.destroy_image_view(view, None);
                device.destroy_image(image, None);
                device.free_memory(memory, None);
            }
            let px = |x: u32, y: u32| -> [u8; 4] { out[((y * W + x) * 4) as usize..][..4].try_into().unwrap() };
            let (x0, x1, y0, y1) = cover;
            let mut worst = 0u8;
            for y in 0..H {
                for x in 0..W {
                    let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
                    let got = px(x, y);
                    let want = if !inside {
                        [0; 4]
                    } else {
                        // Source rows scale onto the covered height; skip the filtered seam.
                        let sy = (y - y0) * H / (y1 - y0);
                        if sy + 1 == H / 2 || sy == H / 2 || sy + 2 == H / 2 || sy == H / 2 + 1 {
                            continue;
                        }
                        if sy < H / 2 { TOP } else { BOTTOM }
                    };
                    worst = worst.max((0..4).map(|c| got[c].abs_diff(want[c])).max().unwrap());
                }
            }
            eprintln!("r94 composite fixture cover {cover:?}: TL {:02x?} centre-top {:02x?} BR {:02x?}, worst {worst}", px(0, 0), px(W / 2, H / 4), px(W - 1, H - 1));
            ensure!(worst <= 1, "composite output differs from the known source (worst {worst}): top {:02x?} bottom {:02x?}", px(W / 2, 1), px(W / 2, H - 2));
            Ok(())
        }
    }
}


#[cfg(test)]
mod r95_descriptor_key {
    use super::*;
    use ash::vk::Handle;
    use sv_vkcore::vk_targets::AttachmentSpec;
    use crate::startup_targets::StartupClear;

    fn target(record: usize, image: u64, view: u64) -> RegularTarget {
        let spec = AttachmentSpec {
            extent: vk::Extent2D { width: 1920, height: 1080 },
            format: FORMAT,
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        RegularTarget::from_engine_record(record, vk::Image::from_raw(image), vk::ImageView::from_raw(view),
            sv_frame::startup_regular_targets::SampleRole::AttachmentViewUnrestricted, spec, Arc::new(()))
    }

    /// r104 (GPU-free): a keyed scene colour target carries two view roles. The
    /// composition source binding (`sampled_color_binding`) is the SAMPLED view;
    /// rendering keeps the attachment view; image, range and title identity agree.
    #[test]
    fn the_composite_is_never_handed_the_attachment_only_view() {
        let spec = AttachmentSpec {
            extent: vk::Extent2D { width: 1920, height: 1080 },
            format: FORMAT,
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            clear: StartupClear::Color([0.0; 4]),
        };
        // Record-backed regular target (keyed) with a separate SAMPLED view.
        let keyed = RegularTarget::from_engine_record(0x1004_8028_f0, vk::Image::from_raw(0x11), vk::ImageView::from_raw(0xa77),
            sv_frame::startup_regular_targets::SampleRole::Separate(vk::ImageView::from_raw(0x5a3)), spec, Arc::new(()));
        let sample = keyed.sampled_color_binding().unwrap();
        let attach = keyed.binding();
        assert_eq!((sample.view.as_raw(), attach.view.as_raw()), (0x5a3, 0xa77));
        assert_eq!((sample.image, sample.title), (attach.image, attach.title));
        assert_eq!(sample.range.aspect_mask, attach.range.aspect_mask);
        // The same through the scene attachment adopted from keyedtarget (index 7).
        let scene = crate::startup_targets::SceneAttachment::from_record(crate::startup_targets::RecordSceneAttachment {
            record: 0x1004_8028_f0,
            image: vk::Image::from_raw(0x11),
            view: vk::ImageView::from_raw(0xa77),
            sample_view: vk::ImageView::from_raw(0x5a3),
            spec,
            keep: Arc::new(()),
        });
        let scene_target = RegularTarget::from_scene(Arc::new(scene));
        assert_eq!(scene_target.sampled_color_binding().unwrap().view.as_raw(), 0x5a3);
        assert_eq!(scene_target.binding().view.as_raw(), 0xa77);
        // texfamily handoff pair: the unrestricted record view serves both roles.
        let texfamily = target(0x1004_803a_40, 0x33, 0x44);
        assert_eq!(texfamily.sampled_color_binding().unwrap().view.as_raw(), 0x44);
    }

    /// r94a: the record released at the transient handoff and its successor
    /// whose view reused the old handle value must not share a cached set.
    #[test]
    fn a_reused_view_handle_does_not_reuse_the_old_composition_set() {
        let old = target(0x1004_80e8_10, 0x11, 0x22);
        let new = target(0x1004_803a_40, 0x33, 0x22);
        let (view, old_image, new_image) = (vk::ImageView::from_raw(0x22), vk::Image::from_raw(0x11), vk::Image::from_raw(0x33));
        assert!(reuse_descriptor((view, old_image, &old), (view, old_image, &old.clone())), "same target recurs");
        assert!(!reuse_descriptor((view, old_image, &old), (view, new_image, &new)), "handle reuse across targets");
        // Even an identical image handle under a new adoption is a new set.
        let same_handles = target(0x1004_803a_40, 0x11, 0x22);
        assert!(!reuse_descriptor((view, old_image, &old), (view, old_image, &same_handles)));
    }
}
