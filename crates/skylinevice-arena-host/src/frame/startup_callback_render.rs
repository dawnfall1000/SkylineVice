//! Native lowering for the retail startup callback. The title still owns the
//! progress value (ELF 0x06194A90), camera scope, vertices and draw order.

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use crate::startup_clear::{
    ClearAttachment, ClearCoverage, ClearRecording, ClearValue, record_full_attachment_clear,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use crate::startup_frame_commands::RecordingFrame;

pub(crate) const PROGRESS_VERTEX_COUNT: u32 = 8;
pub(crate) const PROGRESS_VERTEX_STRIDE: u32 = 24;
pub(crate) const PROGRESS_VERTEX_BYTES: usize =
    (PROGRESS_VERTEX_COUNT * PROGRESS_VERTEX_STRIDE) as usize;

/// ELF 0x05309ED0 selects only the bound color view. The clear value comes
/// from the callback's packed RGBA8 operand, in little-endian channel order.
///
/// # Safety
/// The active frame and image must belong to this Vulkan 1.3 device with
/// dynamic rendering enabled. The native owner establishes the image layout,
/// acquire and access dependencies, and retains the view through retirement.
/// Record outside a rendering scope. The next draw must synchronize against
/// COLOR_ATTACHMENT_OUTPUT / COLOR_ATTACHMENT_WRITE before loading the view.
pub(crate) unsafe fn record_color_clear(
    device: &Device,
    frame: RecordingFrame,
    target: &ClearAttachment,
    packed_rgba: u32,
) -> Result<()> {
    let rgba = packed_rgba
        .to_le_bytes()
        .map(|channel| f32::from(channel) * (1.0 / 255.0));
    let command = frame.command_buffer();
    if rgba.iter().all(|&channel| matches!(channel, 0.0 | 1.0)) {
        let target = ClearAttachment {
            value: ClearValue::Color(rgba),
            ..*target
        };
        unsafe {
            record_full_attachment_clear(
                &ClearRecording {
                    device,
                    command_buffer: command,
                    dynamic_rendering_enabled: true,
                },
                Some(&target),
                None,
            )?;
        }
        return Ok(());
    }

    // The existing startup clear owner restricts its literal values to 0/1.
    // For the callback's variable UNORM value use the same load-clear scope.
    let range = |r: vk::ImageSubresourceRange| {
        r.aspect_mask == vk::ImageAspectFlags::COLOR
            && r.level_count == 1
            && r.layer_count == 1
            && r.base_array_layer != u32::MAX
            && r.base_mip_level != u32::MAX
    };
    ensure!(
        target.image != vk::Image::null()
            && target.view != vk::ImageView::null()
            && target.format == vk::Format::R8G8B8A8_UNORM
            && matches!(
                target.samples,
                vk::SampleCountFlags::TYPE_1
                    | vk::SampleCountFlags::TYPE_4
                    | vk::SampleCountFlags::TYPE_8
            )
            && matches!(
                target.layout,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL | vk::ImageLayout::GENERAL
            )
            && target.coverage == ClearCoverage::FullPixelsAndSamples
            && target.area.offset == vk::Offset2D::default()
            && target.area.extent == target.extent
            && (1..=i32::MAX as u32).contains(&target.extent.width)
            && (1..=i32::MAX as u32).contains(&target.extent.height)
            && range(target.view_range)
            && range(target.clear_range)
            && target.view_range.base_mip_level == target.clear_range.base_mip_level
            && target.view_range.base_array_layer == target.clear_range.base_array_layer,
        "startup callback clear requires a complete native RGBA8 color view"
    );
    let color = vk::RenderingAttachmentInfo::default()
        .image_view(target.view)
        .image_layout(target.layout)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            color: vk::ClearColorValue { float32: rgba },
        });
    let scope = vk::RenderingInfo::default()
        .render_area(target.area)
        .layer_count(1)
        .color_attachments(std::slice::from_ref(&color));
    unsafe {
        device.cmd_begin_rendering(command, &scope);
        device.cmd_end_rendering(command);
    }
    Ok(())
}

/// Read from the effective native semantic bindings after the callback's
/// camera selection, in source vector order. B is already at block +0x160.
pub(crate) struct ProgressTransforms {
    pub a: [u8; 64],
    pub b: [u8; 64],
}

/// Native buffer slice. The memory owner retains it through GPU completion.
#[derive(Clone, Copy)]
pub(crate) struct ProgressVertices {
    pub buffer: vk::Buffer,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
}

impl ProgressVertices {
    fn validate(self) -> Result<()> {
        ensure!(
            self.buffer != vk::Buffer::null()
                && self.size >= PROGRESS_VERTEX_BYTES as u64
                && self.offset % 4 == 0
                && self.offset.checked_add(self.size).is_some(),
            "missing or invalid native progress vertex slice"
        );
        Ok(())
    }

    /// Record the actual 24-byte records written by ELF
    /// 0x0530A3BD..0x0530A723, then make them visible to vertex input.
    ///
    /// # Safety
    /// Record outside rendering on the live graphics frame. The destination
    /// must cover this slice and have TRANSFER_DST and VERTEX_BUFFER usage.
    /// The memory owner guarantees the slice is writable for this recording
    /// and retains it through GPU completion. Each upload needs its own
    /// slice, or explicit ordering against any earlier reads of that slice.
    pub(crate) unsafe fn record_upload(
        self,
        device: &Device,
        frame: RecordingFrame,
        bytes: &[u8; PROGRESS_VERTEX_BYTES],
    ) -> Result<()> {
        self.validate()?;
        let command = frame.command_buffer();
        let barrier = vk::BufferMemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::VERTEX_ATTRIBUTE_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(self.buffer)
            .offset(self.offset)
            .size(PROGRESS_VERTEX_BYTES as u64);
        unsafe {
            device.cmd_update_buffer(command, self.buffer, self.offset, bytes);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::VERTEX_INPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[barrier],
                &[],
            );
        }
        Ok(())
    }
}

/// One pipeline for the callback's color-only rendering scope. Fixed state
/// comes from the live producer and is immutable for this pipeline.
pub(crate) struct ProgressPipeline {
    device: Device,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

pub(crate) struct ProgressState<'a> {
    pub color_format: vk::Format,
    pub raster: vk::PipelineRasterizationStateCreateInfo<'a>,
    pub multisample: vk::PipelineMultisampleStateCreateInfo<'a>,
    pub blend: vk::PipelineColorBlendStateCreateInfo<'a>,
}

impl ProgressPipeline {
    /// # Safety
    /// Use the live renderer device with dynamic rendering enabled. The state
    /// and its Vulkan pointer fields must remain valid during this call.
    /// Keep the device alive, and retire all draws before dropping the pipeline.
    pub(crate) unsafe fn new(
        device: &Device,
        readiness: &EffectReadiness,
        state: &ProgressState<'_>,
    ) -> Result<Self> {
        ensure!(
            state.color_format != vk::Format::UNDEFINED,
            "missing progress color format"
        );
        ensure!(
            state.blend.attachment_count == 1 && !state.blend.p_attachments.is_null(),
            "progress draw requires one resolved blend attachment"
        );
        let [vertex, fragment] = lower_program(readiness)?;
        let mut result = Self {
            device: device.clone(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        let range = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .size(128);
        unsafe {
            result.layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&[range]),
                    None,
                )
                .context("create startup progress pipeline layout")?;
            let vs = Shader::new(device, &vertex)?;
            let ps = Shader::new(device, &fragment)?;
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs.handle)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(ps.handle)
                    .name(c"main"),
            ];
            let bindings = [vk::VertexInputBindingDescription::default()
                .stride(PROGRESS_VERTEX_STRIDE)
                .input_rate(vk::VertexInputRate::VERTEX)];
            let attributes = [
                vk::VertexInputAttributeDescription::default().format(vk::Format::R32G32B32_SFLOAT),
                vk::VertexInputAttributeDescription::default()
                    .location(1)
                    .offset(12)
                    .format(vk::Format::R8G8B8A8_UNORM),
            ];
            let vertex = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&bindings)
                .vertex_attribute_descriptions(&attributes);
            let strip = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_STRIP);
            let viewport = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let dynamic = vk::PipelineDynamicStateCreateInfo::default()
                .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
            let formats = [state.color_format];
            let mut rendering =
                vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
            let pipeline = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vertex)
                .input_assembly_state(&strip)
                .viewport_state(&viewport)
                .rasterization_state(&state.raster)
                .multisample_state(&state.multisample)
                .color_blend_state(&state.blend)
                .dynamic_state(&dynamic)
                .layout(result.layout)
                .push_next(&mut rendering);
            match device.create_graphics_pipelines(vk::PipelineCache::null(), &[pipeline], None) {
                Ok(pipelines) => result.pipeline = pipelines[0],
                Err((partial, error)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(error).context("create startup progress triangle-strip pipeline");
                }
            }
        }
        Ok(result)
    }

    /// Record ELF 0x0530A723's eight-vertex, one-instance draw.
    ///
    /// # Safety
    /// The frame must be recording inline in a compatible dynamic rendering
    /// scope with a single color attachment, no depth/stencil and view mask 0.
    /// The caller sets render area, load/store and optional resolve, and passes
    /// the actual Vulkan viewport (including Y convention) and scissor.
    /// The caller synchronizes attachment and vertex reads, keeps the pipeline,
    /// vertex slice and attachment resources alive through retirement, and
    /// rebinds state needed by subsequent draws.
    pub(crate) unsafe fn record(
        &self,
        frame: RecordingFrame,
        vertices: ProgressVertices,
        transforms: &ProgressTransforms,
        viewport: vk::Viewport,
        scissor: vk::Rect2D,
    ) -> Result<()> {
        vertices.validate()?;
        let mut constants = [0; 128];
        constants[..64].copy_from_slice(&transforms.a);
        constants[64..].copy_from_slice(&transforms.b);
        let command = frame.command_buffer();
        unsafe {
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device.cmd_set_viewport(command, 0, &[viewport]);
            self.device.cmd_set_scissor(command, 0, &[scissor]);
            self.device.cmd_push_constants(
                command,
                self.layout,
                vk::ShaderStageFlags::VERTEX,
                0,
                &constants,
            );
            self.device
                .cmd_bind_vertex_buffers(command, 0, &[vertices.buffer], &[vertices.offset]);
            self.device
                .cmd_draw(command, PROGRESS_VERTEX_COUNT, 1, 0, 0);
        }
        Ok(())
    }
}

impl Drop for ProgressPipeline {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

struct Shader<'a> {
    device: &'a Device,
    handle: vk::ShaderModule,
}

impl<'a> Shader<'a> {
    unsafe fn new(device: &'a Device, code: &[u32]) -> Result<Self> {
        let handle = unsafe {
            device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
        }
        .context("create locally lowered startup shader module")?;
        Ok(Self { device, handle })
    }
}

impl Drop for Shader<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_shader_module(self.handle, None) }
    }
}

// Exact section fingerprints from the mounted input documented in
// docs/ps5-im-untextured-program.md. They guard the opcode and ABI assumptions
// below without embedding the title shader bytes or generated variants.
fn require_fingerprint(bytes: &[u8], expected: u64, name: &str) -> Result<()> {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    ensure!(
        hash == expected,
        "unrecognized mounted startup {name} ({hash:016x})"
    );
    Ok(())
}

pub(crate) fn lower_program(readiness: &EffectReadiness) -> Result<[Vec<u32>; 2]> {
    let bytes = readiness.catalog().bytes();
    let im = readiness
        .effect("im")
        .context("missing mounted im effect")?;
    let technique = readiness
        .technique(im, "default_pos_cpv")
        .context("missing default_pos_cpv")?;
    ensure!(
        technique.ordinal == 90 && technique.passes == (91..92),
        "unexpected progress technique"
    );
    let pass = im
        .pass(technique.ordinal, 0)
        .context("missing progress pass 91")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        interpolants,
    } = &pass.stages
    else {
        bail!("progress pass has no linked graphics pair");
    };
    ensure!(
        pass.ordinal == 91
            && *vertex
                == (StageId {
                    family: 0,
                    ordinal: 7
                })
            && *fragment
                == (StageId {
                    family: 1,
                    ordinal: 14
                })
            && interpolants.len() == 1
            && interpolants[0].vertex_output.is_some()
            && pass.side_indices == [None, Some(14), None, None],
        "unexpected progress pass linkage"
    );
    let Some(SideSource::Inline(side)) = im.side_records.get(14) else {
        bail!("progress pass has no inline camera binding");
    };
    require_fingerprint(
        &bytes[side.clone()],
        0x187f_76b7_4382_eaeb,
        "camera binding",
    )?;
    require_fingerprint(&bytes[pass.record.clone()], 0x2321_fb8f_76e5_d218, "pass")?;
    let stage_code = |id, header_hash, code_hash| -> Result<&[u8]> {
        let program = readiness
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .context("missing mounted progress stage")?;
        require_fingerprint(&bytes[program.header.clone()], header_hash, "stage header")?;
        let code = &bytes[program.code.clone()];
        require_fingerprint(code, code_hash, "stage code")?;
        Ok(code)
    };
    let vertex = stage_code(*vertex, 0x8491_31e7_9b46_4b88, 0x2af3_9a23_de41_cf25)?;
    let fragment = stage_code(*fragment, 0x060c_e47b_535c_5241, 0x3a5c_1b96_fe0d_b7bc)?;
    Ok([lower_vertex(vertex)?, lower_fragment(fragment)?])
}

// SPIR-V 1.0 instructions used by the two specialized lowerings.
#[repr(u16)]
#[derive(Clone, Copy)]
pub(crate) enum Op {
    ExtInstImport = 11,
    ExtInst = 12,
    MemoryModel = 14,
    EntryPoint = 15,
    ExecutionMode = 16,
    Capability = 17,
    TypeVoid = 19,
    TypeBool = 20,
    TypeInt = 21,
    TypeFloat = 22,
    TypeVector = 23,
    TypeImage = 25,
    TypeSampledImage = 27,
    TypeStruct = 30,
    TypePointer = 32,
    TypeFunction = 33,
    Constant = 43,
    ConstantComposite = 44,
    Function = 54,
    FunctionEnd = 56,
    Variable = 59,
    Load = 61,
    Store = 62,
    AccessChain = 65,
    Decorate = 71,
    MemberDecorate = 72,
    CompositeConstruct = 80,
    CompositeExtract = 81,
    ImageSampleImplicitLod = 87,
    Bitcast = 124,
    FAdd = 129,
    FMul = 133,
    Select = 169,
    UGreaterThan = 172,
    ULessThan = 176,
    FOrdLessThan = 184,
    BitwiseOr = 197,
    BitwiseAnd = 199,
    Label = 248,
    Return = 253,
}

fn emit(section: &mut Vec<u32>, op: Op, operands: &[u32]) {
    section.push((((1 + operands.len()) as u32) << 16) | op as u32);
    section.extend_from_slice(operands);
}

#[derive(Default)]
pub(crate) struct Spirv {
    last_id: u32,
    imports: Vec<u32>,
    annotations: Vec<u32>,
    globals: Vec<u32>,
    body: Vec<u32>,
}

impl Spirv {
    fn id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    pub(crate) fn global(&mut self, op: Op, args: &[u32]) -> u32 {
        let id = self.id();
        let operands: Vec<_> = std::iter::once(id).chain(args.iter().copied()).collect();
        emit(&mut self.globals, op, &operands);
        id
    }

    pub(crate) fn value(&mut self, op: Op, ty: u32, args: &[u32]) -> u32 {
        let id = self.id();
        let operands: Vec<_> = [ty, id].into_iter().chain(args.iter().copied()).collect();
        emit(&mut self.body, op, &operands);
        id
    }

    pub(crate) fn constant(&mut self, ty: u32, bits: u32) -> u32 {
        let id = self.id();
        emit(&mut self.globals, Op::Constant, &[ty, id, bits]);
        id
    }

    pub(crate) fn splat(&mut self, scalar: u32, vector: u32, bits: u32) -> u32 {
        let component = self.constant(scalar, bits);
        let id = self.id();
        emit(
            &mut self.globals,
            Op::ConstantComposite,
            &[vector, id, component, component, component, component],
        );
        id
    }

    pub(crate) fn variable(&mut self, ty: u32, storage: u32) -> u32 {
        let ptr = self.global(Op::TypePointer, &[storage, ty]);
        self.variable_with_pointer(ptr, storage)
    }

    fn variable_with_pointer(&mut self, ptr: u32, storage: u32) -> u32 {
        let id = self.id();
        emit(&mut self.globals, Op::Variable, &[ptr, id, storage]);
        id
    }

    pub(crate) fn decorate(&mut self, args: &[u32]) {
        emit(&mut self.annotations, Op::Decorate, args);
    }

    pub(crate) fn member_offset(&mut self, block: u32, member: u32, offset: u32) {
        emit(
            &mut self.annotations,
            Op::MemberDecorate,
            &[block, member, 35, offset],
        );
    }

    pub(crate) fn store(&mut self, pointer: u32, value: u32) {
        emit(&mut self.body, Op::Store, &[pointer, value]);
    }

    /// Lower FP16 RTZ color export into a widened vec4 without shaderFloat16.
    pub(crate) fn round_half_rtz_rgba(
        &mut self,
        glsl: u32,
        float: u32,
        uint: u32,
        vec4: u32,
        rgba: u32,
    ) -> u32 {
        let boolean = self.global(Op::TypeBool, &[]);
        let uvec4 = self.global(Op::TypeVector, &[uint, 4]);
        let bvec4 = self.global(Op::TypeVector, &[boolean, 4]);
        // Widen the FP16 RTZ export back into Vulkan's f32 output. These shaders preserve
        // half subnormals.
        // Work on magnitudes and restore sign, including negative zero. Preserve
        // infinity and retained NaN payload bits, and saturate finite overflow.
        let sign_mask = self.splat(uint, uvec4, 0x8000_0000);
        let magnitude_mask = self.splat(uint, uvec4, 0x7fff_ffff);
        let truncate = self.splat(uint, uvec4, !0x1fff);
        let min_normal = self.splat(uint, uvec4, 0x3880_0000);
        let max_finite = self.splat(uint, uvec4, 0x477f_e000);
        let inf = self.splat(uint, uvec4, 0x7f80_0000);
        let quiet_bit = self.splat(uint, uvec4, 0x0040_0000);
        let scale = self.splat(float, vec4, 16777216.0f32.to_bits());
        let step = self.splat(float, vec4, (1.0f32 / 16777216.0).to_bits());

        let bits = self.value(Op::Bitcast, uvec4, &[rgba]);
        let sign = self.value(Op::BitwiseAnd, uvec4, &[bits, sign_mask]);
        let mag = self.value(Op::BitwiseAnd, uvec4, &[bits, magnitude_mask]);
        let overflow = self.value(Op::UGreaterThan, bvec4, &[mag, max_finite]);
        let finite = self.value(Op::Select, uvec4, &[overflow, max_finite, mag]);
        let normal = self.value(Op::BitwiseAnd, uvec4, &[finite, truncate]);
        let small = self.value(Op::ULessThan, bvec4, &[mag, min_normal]);
        let positive = self.value(Op::Bitcast, vec4, &[finite]);
        let scaled = self.value(Op::FMul, vec4, &[positive, scale]);
        let integral = self.value(Op::ExtInst, vec4, &[glsl, 8, scaled]); // Floor
        let tiny = self.value(Op::FMul, vec4, &[integral, step]);
        let tiny_bits = self.value(Op::Bitcast, uvec4, &[tiny]);
        let finite_bits = self.value(Op::Select, uvec4, &[small, tiny_bits, normal]);
        let is_finite = self.value(Op::ULessThan, bvec4, &[mag, inf]);
        let is_nan = self.value(Op::UGreaterThan, bvec4, &[mag, inf]);
        let payload = self.value(Op::BitwiseAnd, uvec4, &[mag, truncate]);
        let nan = self.value(Op::BitwiseOr, uvec4, &[payload, quiet_bit]);
        let special = self.value(Op::Select, uvec4, &[is_nan, nan, inf]);
        let magnitude = self.value(Op::Select, uvec4, &[is_finite, finite_bits, special]);
        let signed = self.value(Op::BitwiseOr, uvec4, &[magnitude, sign]);
        self.value(Op::Bitcast, vec4, &[signed])
    }

    pub(crate) fn glsl450(&mut self) -> u32 {
        let id = self.id();
        emit(
            &mut self.imports,
            Op::ExtInstImport,
            &[id, 0x4c53_4c47, 0x6474_732e, 0x3035_342e, 0],
        );
        id
    }

    pub(crate) fn begin_main(&mut self) -> u32 {
        let void = self.global(Op::TypeVoid, &[]);
        let signature = self.global(Op::TypeFunction, &[void]);
        let main = self.id();
        let label = self.id();
        emit(&mut self.body, Op::Function, &[void, main, 0, signature]);
        emit(&mut self.body, Op::Label, &[label]);
        main
    }

    pub(crate) fn finish(mut self, main: u32, fragment: bool, interface: &[u32]) -> Vec<u32> {
        emit(&mut self.body, Op::Return, &[]);
        emit(&mut self.body, Op::FunctionEnd, &[]);
        let mut words = vec![0x0723_0203, 0x0001_0000, 0, self.last_id + 1, 0];
        emit(&mut words, Op::Capability, &[1]); // Shader
        words.extend(self.imports);
        emit(&mut words, Op::MemoryModel, &[0, 1]); // Logical GLSL450
        let mut entry = vec![
            if fragment { 4 } else { 0 },
            main,
            u32::from_le_bytes(*b"main"),
            0,
        ];
        entry.extend_from_slice(interface);
        emit(&mut words, Op::EntryPoint, &entry);
        if fragment {
            emit(&mut words, Op::ExecutionMode, &[main, 7]); // OriginUpperLeft
        }
        words.extend(self.annotations);
        words.extend(self.globals);
        words.extend(self.body);
        words
    }
}

pub(crate) const INPUT: u32 = 1;
pub(crate) const OUTPUT: u32 = 3;
pub(crate) const PUSH_CONSTANT: u32 = 9;
pub(crate) const LOCATION: u32 = 30;
pub(crate) const NO_CONTRACTION: u32 = 42;

fn word(code: &[u8], pc: usize) -> u32 {
    u32::from_le_bytes(code[pc..pc + 4].try_into().unwrap())
}

fn lower_vertex(code: &[u8]) -> Result<Vec<u32>> {
    let mut spv = Spirv::default();
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec3 = spv.global(Op::TypeVector, &[float, 3]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let xyz = spv.variable(vec3, INPUT);
    let rgba = spv.variable(vec4, INPUT);
    let position = spv.variable(vec4, OUTPUT);
    let color = spv.variable(vec4, OUTPUT);
    spv.decorate(&[xyz, LOCATION, 0]);
    spv.decorate(&[rgba, LOCATION, 1]);
    spv.decorate(&[position, 11, 0]); // BuiltIn Position
    spv.decorate(&[color, LOCATION, 0]);

    let block = spv.global(Op::TypeStruct, &[vec4; 8]);
    spv.decorate(&[block, 2]); // Block
    for member in 0..8 {
        spv.member_offset(block, member, member * 16);
    }
    let constants = spv.variable(block, PUSH_CONSTANT);
    let row_ptr = spv.global(Op::TypePointer, &[PUSH_CONSTANT, vec4]);
    let main = spv.begin_main();
    let xyz_value = spv.value(Op::Load, vec3, &[xyz]);
    let color_value = spv.value(Op::Load, vec4, &[rgba]);

    // Lower the shader's memory inputs into SSA. A occupies s48:s63, B
    // s28:s43, and formatted position v9:v11. Color needs no arithmetic.
    let mut registers = [0; 512];
    for (component, register) in registers[(256 + 9)..(256 + 12)].iter_mut().enumerate() {
        *register = spv.value(Op::CompositeExtract, float, &[xyz_value, component as u32]);
    }
    for (member, scalar_base) in [48, 52, 56, 60, 28, 32, 36, 40].into_iter().enumerate() {
        let index = spv.constant(uint, member as u32);
        let pointer = spv.value(Op::AccessChain, row_ptr, &[constants, index]);
        let row = spv.value(Op::Load, vec4, &[pointer]);
        for component in 0..4 {
            registers[scalar_base + component] =
                spv.value(Op::CompositeExtract, float, &[row, component as u32]);
        }
    }

    // Decode the mounted transform's VMad/VMac operands through POS0 export.
    // Both opcodes round the product separately in the pinned ISA decoder.
    let mut pc = 0x174;
    while pc < 0x1f4 {
        let instruction = word(code, pc);
        let (dst, src0, src1, src2) = if instruction >> 16 == 0xd541 {
            let args = word(code, pc + 4) as usize;
            pc += 8;
            (
                256 + (instruction as usize & 255),
                args & 511,
                (args >> 9) & 511,
                (args >> 18) & 511,
            )
        } else if instruction >> 25 == 0x1f {
            let bits = instruction as usize;
            let dst = 256 + ((bits >> 17) & 255);
            pc += 4;
            (dst, bits & 511, 256 + ((bits >> 9) & 255), dst)
        } else {
            bail!("unexpected progress transform opcode at {pc:#x}");
        };
        let [a, b, c] = [registers[src0], registers[src1], registers[src2]];
        ensure!(
            a != 0 && b != 0 && c != 0,
            "unresolved progress transform operand"
        );
        let product = spv.value(Op::FMul, float, &[a, b]);
        spv.decorate(&[product, NO_CONTRACTION]);
        let sum = spv.value(Op::FAdd, float, &[product, c]);
        spv.decorate(&[sum, NO_CONTRACTION]);
        registers[dst] = sum;
    }
    let components = word(code, 0x1f8)
        .to_le_bytes()
        .map(|reg| registers[256 + usize::from(reg)]);
    ensure!(
        components.iter().all(|&component| component != 0),
        "unresolved POS0 export"
    );
    let clip = spv.value(Op::CompositeConstruct, vec4, &components);
    spv.store(position, clip);
    spv.store(color, color_value);
    Ok(spv.finish(main, false, &[xyz, rgba, position, color]))
}

fn lower_fragment(code: &[u8]) -> Result<Vec<u32>> {
    ensure!(
        [0x24, 0x28]
            .into_iter()
            .all(|pc| word(code, pc) >> 25 == 0x2f),
        "progress fragment must pack RGBA using binary16 RTZ"
    );
    let mut spv = Spirv::default();
    let glsl = spv.glsl450();
    let float = spv.global(Op::TypeFloat, &[32]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let boolean = spv.global(Op::TypeBool, &[]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uvec4 = spv.global(Op::TypeVector, &[uint, 4]);
    let bvec4 = spv.global(Op::TypeVector, &[boolean, 4]);
    let color = spv.variable(vec4, INPUT);
    let target = spv.variable(vec4, OUTPUT);
    spv.decorate(&[color, LOCATION, 0]);
    spv.decorate(&[target, LOCATION, 0]);

    // Smooth center-interpolated RGBA8 UNORM is in [0,1]. For normal half
    // values, widening after RTZ simply clears the 13 extra mantissa bits.
    // Half subnormals have a fixed 2^-24 step. Work in f32 to avoid any
    // dependency on shaderFloat16 or float16 denormal mode.
    let mask = spv.splat(uint, uvec4, !0x1fff);
    let min_normal = spv.splat(float, vec4, (1.0f32 / 16384.0).to_bits());
    let scale = spv.splat(float, vec4, 16777216.0f32.to_bits());
    let step = spv.splat(float, vec4, (1.0f32 / 16777216.0).to_bits());
    let main = spv.begin_main();
    let rgba = spv.value(Op::Load, vec4, &[color]);
    let bits = spv.value(Op::Bitcast, uvec4, &[rgba]);
    let truncated = spv.value(Op::BitwiseAnd, uvec4, &[bits, mask]);
    let normal = spv.value(Op::Bitcast, vec4, &[truncated]);
    let scaled = spv.value(Op::FMul, vec4, &[rgba, scale]);
    let integral = spv.value(Op::ExtInst, vec4, &[glsl, 8, scaled]); // Floor
    let subnormal = spv.value(Op::FMul, vec4, &[integral, step]);
    let use_subnormal = spv.value(Op::FOrdLessThan, bvec4, &[rgba, min_normal]);
    let rounded = spv.value(Op::Select, vec4, &[use_subnormal, subnormal, normal]);
    spv.store(target, rounded);
    Ok(spv.finish(main, true, &[color, target]))
}
