//! Device-free tests of the SPIR-V inspection and the pipeline/draw contract.

use super::contract::Interface;
use super::spirv::{self, Stage};
use super::*;
use crate::startup_reader_chokes::ImageRole;
use ash::vk::Handle;

const ENTRY: &CStr = c"main";

/// Minimal module: header, OpCapability Shader, OpMemoryModel, extra words, OpEntryPoint.
fn module(model: u32, extra: &[u32]) -> Vec<u32> {
    let name = u32::from_le_bytes(*b"main");
    let mut words = vec![spirv::MAGIC, 0x0001_0000, 0, 16, 0];
    words.extend([0x0002_0011, 1]); // OpCapability Shader
    words.extend([0x0003_000E, 0, 1]); // OpMemoryModel Logical GLSL450
    words.extend_from_slice(extra);
    words.extend([0x0005_000F, model, 1, name, 0]); // OpEntryPoint model %1 "main"
    words
}

fn vs() -> Vec<u32> {
    module(0, &[])
}
fn fs() -> Vec<u32> {
    module(4, &[])
}

fn caps() -> DeviceCaps {
    DeviceCaps {
        max_bound_descriptor_sets: 4,
        max_per_stage_descriptor_samplers: 16,
        max_per_stage_descriptor_uniform_buffers: 12,
        max_per_stage_descriptor_storage_buffers: 4,
        max_per_stage_descriptor_sampled_images: 16,
        max_per_stage_descriptor_storage_images: 4,
        max_per_stage_resources: 128,
        max_descriptor_set_samplers: 96,
        max_descriptor_set_uniform_buffers: 72,
        max_descriptor_set_storage_buffers: 24,
        max_descriptor_set_sampled_images: 96,
        max_descriptor_set_storage_images: 24,
        max_push_constants_size: 128,
        max_vertex_input_bindings: 16,
        max_vertex_input_attributes: 16,
        max_vertex_input_binding_stride: 2048,
        max_vertex_input_attribute_offset: 2047,
        max_color_attachments: 8,
        max_fragment_dual_src_attachments: 1,
        max_viewport_dimensions: [4096, 4096],
        viewport_bounds_range: [-8192.0, 8191.0],
        max_uniform_buffer_range: 16384,
        max_storage_buffer_range: 1 << 27,
        min_uniform_buffer_offset_alignment: 256,
        min_storage_buffer_offset_alignment: 64,
        independent_blend: true,
        dual_src_blend: false,
        depth_bias_clamp: false,
        maintenance5: false,
    }
}

const BINDINGS: [vk::VertexInputBindingDescription; 2] = [
    vk::VertexInputBindingDescription {
        binding: 0,
        stride: 20,
        input_rate: vk::VertexInputRate::VERTEX,
    },
    vk::VertexInputBindingDescription {
        binding: 1,
        stride: 16,
        input_rate: vk::VertexInputRate::INSTANCE,
    },
];
const ATTRIBUTES: [vk::VertexInputAttributeDescription; 3] = [
    vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::R32G32B32_SFLOAT,
        offset: 0,
    },
    vk::VertexInputAttributeDescription {
        location: 1,
        binding: 0,
        format: vk::Format::R16G16_SFLOAT,
        offset: 12,
    },
    vk::VertexInputAttributeDescription {
        location: 2,
        binding: 1,
        format: vk::Format::R32G32B32A32_SFLOAT,
        offset: 0,
    },
];
const SET0: [LayoutBinding; 3] = [
    LayoutBinding {
        binding: 0,
        ty: vk::DescriptorType::UNIFORM_BUFFER,
        count: 1,
        stages: vk::ShaderStageFlags::VERTEX,
    },
    LayoutBinding {
        binding: 1,
        ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
        count: 1,
        stages: vk::ShaderStageFlags::FRAGMENT,
    },
    LayoutBinding {
        binding: 2,
        ty: vk::DescriptorType::SAMPLED_IMAGE,
        count: 2,
        stages: vk::ShaderStageFlags::FRAGMENT,
    },
];
const SETS: [&[LayoutBinding]; 1] = [&SET0];
const PUSH: [vk::PushConstantRange; 2] = [
    vk::PushConstantRange {
        stage_flags: vk::ShaderStageFlags::VERTEX,
        offset: 0,
        size: 16,
    },
    vk::PushConstantRange {
        stage_flags: vk::ShaderStageFlags::FRAGMENT,
        offset: 16,
        size: 8,
    },
];
const FORMATS: [vk::Format; 1] = [vk::Format::R8G8B8A8_UNORM];

fn blend() -> [vk::PipelineColorBlendAttachmentState; 1] {
    [vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::RGBA)]
}

fn desc<'a>(
    vs: &'a [u32],
    fs: &'a [u32],
    blend: &'a [vk::PipelineColorBlendAttachmentState],
) -> PipelineDesc<'a> {
    PipelineDesc {
        vertex: ShaderStage {
            spirv: vs,
            entry: ENTRY,
        },
        fragment: Some(ShaderStage {
            spirv: fs,
            entry: ENTRY,
        }),
        vertex_bindings: &BINDINGS,
        vertex_attributes: &ATTRIBUTES,
        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        primitive_restart: false,
        color_formats: &FORMATS,
        blend,
        blend_constants: [0.0; 4],
        depth_stencil: Some(DepthStencil {
            format: vk::Format::D32_SFLOAT,
            depth_test: true,
            depth_write: true,
            depth_compare: vk::CompareOp::GREATER_OR_EQUAL,
            stencil: None,
        }),
        raster: Raster {
            cull: vk::CullModeFlags::BACK,
            front_face: vk::FrontFace::COUNTER_CLOCKWISE,
            depth_bias: None,
        },
        set_layouts: &SETS,
        push_ranges: &PUSH,
        caps: caps(),
    }
}

fn interface() -> Interface {
    let (v, f, b) = (vs(), fs(), blend());
    Interface::new(&desc(&v, &f, &b)).expect("baseline desc")
}

fn lease() -> Lease {
    Arc::new(())
}

fn slice(raw: u64, offset: u64, range: u64) -> BufferSlice {
    BufferSlice {
        buffer: vk::Buffer::from_raw(raw),
        offset,
        range,
        lease: lease(),
    }
}

fn image(usage: vk::ImageUsageFlags) -> NativeBinding {
    NativeBinding::Image {
        owner: "native-raster-test",
        role: ImageRole::Sampled,
        image: vk::Image::from_raw(0x100),
        view: vk::ImageView::from_raw(0x101),
        format: vk::Format::R8G8B8A8_UNORM,
        extent: vk::Extent3D {
            width: 4,
            height: 4,
            depth: 1,
        },
        usage,
        range: vk::ImageSubresourceRange::default(),
        dimensions: (1, 1),
        clear: None,
        lease: lease(),
    }
}

fn spec() -> DrawSpec {
    DrawSpec {
        // 3 vertices x 20 B = 60; 2 instances x 16 B = 32.
        vertex: vec![(0, slice(1, 0, 60)), (1, slice(2, 0, 32))],
        index: None,
        descriptors: vec![
            DescriptorWrite {
                set: 0,
                binding: 0,
                ty: vk::DescriptorType::UNIFORM_BUFFER,
                sampler: vk::Sampler::null(),
                resource: DescriptorResource::Buffer(slice(3, 256, 64)),
            },
            DescriptorWrite {
                set: 0,
                binding: 1,
                ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                sampler: vk::Sampler::from_raw(7),
                resource: DescriptorResource::Image {
                    binding: image(vk::ImageUsageFlags::SAMPLED),
                    layout_use: ImageUse::Sampled,
                },
            },
            DescriptorWrite {
                set: 0,
                binding: 2,
                ty: vk::DescriptorType::SAMPLED_IMAGE,
                sampler: vk::Sampler::null(),
                resource: DescriptorResource::ImageArray(
                    vec![
                        image(vk::ImageUsageFlags::SAMPLED),
                        image(vk::ImageUsageFlags::SAMPLED),
                    ]
                    .into(),
                ),
            },
        ],
        push: vec![
            PushConstants {
                stages: vk::ShaderStageFlags::VERTEX,
                offset: 0,
                bytes: vec![0; 16],
            },
            PushConstants {
                stages: vk::ShaderStageFlags::FRAGMENT,
                offset: 16,
                bytes: vec![0; 8],
            },
        ],
        call: DrawCall::Auto {
            vertex_count: 3,
            first_vertex: 0,
            instances: 2,
        },
        viewport: vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: 64.0,
            height: 64.0,
            min_depth: 0.0,
            max_depth: 1.0,
        },
        scissor: vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: vk::Extent2D {
                width: 64,
                height: 64,
            },
        },
        leases: Vec::new(),
    }
}

fn err(result: Result<impl std::fmt::Debug>) -> String {
    format!("{:#}", result.expect_err("expected a refusal"))
}

// ------------------------------------------------------------------ SPIR-V

#[test]
fn spirv_accepts_matching_entry_point() {
    let info = spirv::inspect(&vs(), Stage::Vertex, ENTRY).unwrap();
    assert_eq!(info.version, 0x0001_0000);
}

#[test]
fn spirv_capability_table_matches_khronos_grammar() {
    // Values from spirv.core.grammar.json (Capability operand kind).
    assert_eq!(spirv::cap::TESSELLATION_POINT_SIZE, 23);
    assert_eq!(spirv::cap::GEOMETRY_POINT_SIZE, 24);
    assert_eq!(spirv::cap::IMAGE_GATHER_EXTENDED, 25);
    assert_eq!(spirv::cap::GEOMETRY_STREAMS, 54);
    assert_eq!(spirv::cap::MULTI_VIEWPORT, 57);
    assert_eq!(spirv::cap::RAY_QUERY_POSITION_FETCH_KHR, 5391);
    assert_eq!(spirv::cap::RAY_CULL_MASK_KHR, 6020);
    let table = spirv::OUT_OF_SCOPE_CAPABILITIES;
    for (i, (value, _)) in table.iter().enumerate() {
        assert!(!table[..i].iter().any(|(v, _)| v == value), "{value} twice");
    }
    assert!(
        !table
            .iter()
            .any(|(v, _)| *v == spirv::cap::IMAGE_GATHER_EXTENDED)
    );
}

#[test]
fn spirv_accepts_in_scope_capabilities() {
    // ImageGatherExtended (25) is a baseline capability, not tessellation.
    let gather = module(4, &[0x0002_0011, spirv::cap::IMAGE_GATHER_EXTENDED]);
    spirv::inspect(&gather, Stage::Fragment, ENTRY).unwrap();
}

#[test]
fn spirv_rejects_malformed_modules() {
    assert!(err(spirv::inspect(&[], Stage::Vertex, ENTRY)).contains("no instructions"));
    let mut swapped = vs();
    swapped[0] = spirv::MAGIC.swap_bytes();
    assert!(err(spirv::inspect(&swapped, Stage::Vertex, ENTRY)).contains("magic"));
    let mut version = vs();
    version[1] = 0x0001_0700;
    assert!(err(spirv::inspect(&version, Stage::Vertex, ENTRY)).contains("version"));
    let mut schema = vs();
    schema[4] = 1;
    assert!(err(spirv::inspect(&schema, Stage::Vertex, ENTRY)).contains("schema"));
    let mut truncated = vs();
    truncated.pop();
    assert!(err(spirv::inspect(&truncated, Stage::Vertex, ENTRY)).contains("past the module end"));
    let zero = module(0, &[0x0000_0011]);
    assert!(err(spirv::inspect(&zero, Stage::Vertex, ENTRY)).contains("zero word count"));
    // Name without a terminating nul inside the instruction.
    let mut unterminated = vs();
    let n = unterminated.len();
    unterminated[n - 1] = u32::from_le_bytes(*b"abcd");
    assert!(err(spirv::inspect(&unterminated, Stage::Vertex, ENTRY)).contains("unterminated"));
}

#[test]
fn spirv_rejects_stage_mismatch_and_missing_entry() {
    assert!(err(spirv::inspect(&fs(), Stage::Vertex, ENTRY)).contains("is Fragment, not Vertex"));
    assert!(err(spirv::inspect(&vs(), Stage::Fragment, ENTRY)).contains("is Vertex, not Fragment"));
    assert!(err(spirv::inspect(&vs(), Stage::Vertex, c"other")).contains("no entry point"));
    // A mesh entry named main is reported as such, not accepted.
    assert!(err(spirv::inspect(&module(5365, &[]), Stage::Vertex, ENTRY)).contains("MeshEXT"));
}

#[test]
fn spirv_rejects_out_of_scope_capabilities() {
    for (cap, name) in [
        (3, "Tessellation"),
        (2, "Geometry"),
        (23, "TessellationPointSize"),
        (24, "GeometryPointSize"),
        (57, "MultiViewport"),
        (5283, "MeshShadingEXT"),
        (4479, "RayTracingKHR"),
        (4472, "RayQueryKHR"),
        (5391, "RayQueryPositionFetchKHR"),
        (6020, "RayCullMaskKHR"),
    ] {
        let m = module(0, &[0x0002_0011, cap]);
        assert!(
            err(spirv::inspect(&m, Stage::Vertex, ENTRY)).contains(name),
            "{name}"
        );
    }
}

// --------------------------------------------------------- pipeline contract

#[test]
fn desc_rejects_fragment_stage_mismatch() {
    let (v, b) = (vs(), blend());
    let wrong = vs();
    assert!(err(Interface::new(&desc(&v, &wrong, &b))).contains("fragment shader"));
}

#[test]
fn desc_rejects_unsupported_topologies() {
    let (v, f, b) = (vs(), fs(), blend());
    let mut d = desc(&v, &f, &b);
    d.topology = vk::PrimitiveTopology::PATCH_LIST;
    assert!(err(Interface::new(&d)).contains("tessellation"));
    d.topology = vk::PrimitiveTopology::TRIANGLE_LIST_WITH_ADJACENCY;
    assert!(err(Interface::new(&d)).contains("geometry shader"));
    d.topology = vk::PrimitiveTopology::TRIANGLE_LIST;
    d.primitive_restart = true;
    assert!(err(Interface::new(&d)).contains("primitiveTopologyListRestart"));
    d.topology = vk::PrimitiveTopology::TRIANGLE_STRIP;
    Interface::new(&d).unwrap();
    d.topology = vk::PrimitiveTopology::POINT_LIST;
    d.primitive_restart = false;
    assert!(err(Interface::new(&d)).contains("maintenance5"));
    // A PointSize declaration does not prove a write: still refused.
    let declared = module(0, &[0x0004_0047, 2, 11, 1]); // OpDecorate %2 BuiltIn PointSize
    let mut p = desc(&declared, &f, &b);
    p.topology = vk::PrimitiveTopology::POINT_LIST;
    assert!(err(Interface::new(&p)).contains("maintenance5"));
    d.caps.maintenance5 = true;
    Interface::new(&d).unwrap();
}

#[test]
fn desc_rejects_bad_vertex_input() {
    let (v, f, b) = (vs(), fs(), blend());
    let mut d = desc(&v, &f, &b);
    let rgb8 = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::R8G8B8_UNORM,
        offset: 0,
    }];
    d.vertex_attributes = &rgb8;
    assert!(err(Interface::new(&d)).contains("not a mandatory VERTEX_BUFFER format"));
    let stray = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 5,
        format: vk::Format::R32_SFLOAT,
        offset: 0,
    }];
    d.vertex_attributes = &stray;
    assert!(err(Interface::new(&d)).contains("undeclared binding 5"));
    let a2b10 = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::A2B10G10R10_UINT_PACK32,
        offset: 4,
    }];
    d.vertex_attributes = &a2b10;
    Interface::new(&d).unwrap();
    let twice = [BINDINGS[0], BINDINGS[0]];
    d.vertex_attributes = &[];
    d.vertex_bindings = &twice;
    assert!(err(Interface::new(&d)).contains("declared twice"));
}

#[test]
fn desc_rejects_unmodelled_features_and_bad_layouts() {
    let (v, f) = (vs(), fs());
    let dual = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC1_COLOR)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    assert!(err(Interface::new(&desc(&v, &f, &dual))).contains("dualSrcBlend"));
    let b = blend();
    let mut d = desc(&v, &f, &b);
    d.raster.depth_bias = Some(DepthBias {
        constant: 1.0,
        slope: 1.0,
        clamp: 0.5,
    });
    assert!(err(Interface::new(&d)).contains("depthBiasClamp"));
    d.raster.depth_bias = None;
    let input = [LayoutBinding {
        binding: 0,
        ty: vk::DescriptorType::INPUT_ATTACHMENT,
        count: 1,
        stages: vk::ShaderStageFlags::FRAGMENT,
    }];
    let input_sets: [&[LayoutBinding]; 1] = [&input];
    d.set_layouts = &input_sets;
    assert!(err(Interface::new(&d)).contains("not supported"));
    let ubo_array = [LayoutBinding {
        binding: 0,
        ty: vk::DescriptorType::UNIFORM_BUFFER,
        count: 2,
        stages: vk::ShaderStageFlags::VERTEX,
    }];
    let array_sets: [&[LayoutBinding]; 1] = [&ubo_array];
    d.set_layouts = &array_sets;
    assert!(err(Interface::new(&d)).contains("arrays are not supported"));
    let compute = [LayoutBinding {
        binding: 0,
        ty: vk::DescriptorType::UNIFORM_BUFFER,
        count: 1,
        stages: vk::ShaderStageFlags::COMPUTE,
    }];
    let compute_sets: [&[LayoutBinding]; 1] = [&compute];
    d.set_layouts = &compute_sets;
    assert!(err(Interface::new(&d)).contains("outside vertex|fragment"));
    d.set_layouts = &SETS;
    let shared = [
        PUSH[0],
        vk::PushConstantRange {
            stage_flags: vk::ShaderStageFlags::VERTEX,
            offset: 16,
            size: 4,
        },
    ];
    d.push_ranges = &shared;
    assert!(err(Interface::new(&d)).contains("more than one range"));
    let large = [vk::PushConstantRange {
        stage_flags: vk::ShaderStageFlags::VERTEX,
        offset: 64,
        size: 128,
    }];
    d.push_ranges = &large;
    assert!(err(Interface::new(&d)).contains("maxPushConstantsSize"));
    d.push_ranges = &PUSH;
    d.depth_stencil = Some(DepthStencil {
        format: vk::Format::D32_SFLOAT,
        depth_test: true,
        depth_write: false,
        depth_compare: vk::CompareOp::LESS,
        stencil: Some(StencilState {
            front: vk::StencilOpState::default(),
            back: vk::StencilOpState::default(),
        }),
    });
    assert!(err(Interface::new(&d)).contains("depth-only"));
}

#[test]
fn depth_only_pipeline_needs_no_fragment_shader() {
    let v = vs();
    let undefined = [vk::Format::UNDEFINED];
    let b = blend();
    let f = fs();
    let mut d = desc(&v, &f, &b);
    d.fragment = None;
    assert!(err(Interface::new(&d)).contains("without a fragment shader"));
    d.color_formats = &undefined;
    Interface::new(&d).unwrap();
    d.depth_stencil = None;
    assert!(err(Interface::new(&d)).contains("no colour or depth/stencil attachment"));
}

// ------------------------------------------------------------ draw contract

#[test]
fn baseline_draw_is_accepted() {
    interface().check_draw(&spec()).unwrap();
}

#[test]
fn vertex_ranges_are_checked() {
    let i = interface();
    let mut s = spec();
    s.call = DrawCall::Auto {
        vertex_count: 3,
        first_vertex: 1,
        instances: 2,
    };
    // Vertex 3 ends at 3*20+16 = 76 > 60.
    assert!(err(i.check_draw(&s)).contains("vertex binding 0 needs 76 B"));
    let mut s = spec();
    s.call = DrawCall::Auto {
        vertex_count: 3,
        first_vertex: 0,
        instances: 3,
    };
    assert!(err(i.check_draw(&s)).contains("vertex binding 1 needs 48 B"));
    let mut s = spec();
    s.call = DrawCall::Auto {
        vertex_count: 0,
        first_vertex: 0,
        instances: 1,
    };
    assert!(err(i.check_draw(&s)).contains("empty draw"));
    let mut s = spec();
    s.vertex.pop();
    assert!(err(i.check_draw(&s)).contains("no vertex buffer for binding 1"));
    let mut s = spec();
    s.vertex.push((7, slice(9, 0, 4)));
    assert!(err(i.check_draw(&s)).contains("undeclared binding 7"));
    let mut s = spec();
    s.vertex[0].1 = slice(1, 8, vk::WHOLE_SIZE);
    assert!(err(i.check_draw(&s)).contains("explicit nonzero range"));
    let mut s = spec();
    s.vertex[0].1 = slice(1, u64::MAX - 4, 60);
    assert!(err(i.check_draw(&s)).contains("overflows"));
    let mut s = spec();
    s.vertex[0].1 = slice(0, 0, 60);
    assert!(err(i.check_draw(&s)).contains("null buffer"));
}

#[test]
fn index_ranges_are_checked_for_u16_and_u32() {
    let i = interface();
    let indexed = |first_index, index_count| DrawCall::Indexed {
        index_count,
        first_index,
        vertex_offset: 0,
        instances: 2,
    };
    let mut s = spec();
    s.call = indexed(2, 6);
    s.index = Some((slice(5, 0, 16), vk::IndexType::UINT16));
    i.check_draw(&s).unwrap();
    s.call = indexed(3, 6);
    assert!(err(i.check_draw(&s)).contains("18 B exceed the index slice range 16"));
    s.index = Some((slice(5, 0, 32), vk::IndexType::UINT32));
    s.call = indexed(2, 6);
    i.check_draw(&s).unwrap();
    s.call = indexed(u32::MAX, 2);
    assert!(err(i.check_draw(&s)).contains("exceed the index slice range"));
    s.call = indexed(0, 1);
    s.index = Some((slice(5, 2, 32), vk::IndexType::UINT32));
    assert!(err(i.check_draw(&s)).contains("not aligned to 4"));
    s.index = Some((slice(5, 0, 32), vk::IndexType::from_raw(1_000_265_000)));
    assert!(err(i.check_draw(&s)).contains("not UINT16/UINT32"));
    s.index = None;
    assert!(err(i.check_draw(&s)).contains("without an index buffer"));
    // Indexed draws can only prove one vertex element per binding.
    let mut s = spec();
    s.call = indexed(0, 3);
    s.index = Some((slice(5, 0, 6), vk::IndexType::UINT16));
    s.vertex[0].1 = slice(1, 0, 20);
    i.check_draw(&s).unwrap();
    s.vertex[0].1 = slice(1, 0, 14);
    assert!(err(i.check_draw(&s)).contains("vertex binding 0 needs 16 B"));
    let mut s = spec();
    s.index = Some((slice(5, 0, 6), vk::IndexType::UINT16));
    assert!(err(i.check_draw(&s)).contains("non-indexed draw supplied an index buffer"));
}

#[test]
fn descriptors_must_be_complete_and_compatible() {
    let i = interface();
    let mut s = spec();
    s.descriptors.remove(1);
    assert!(
        err(i.check_draw(&s))
            .contains("set 0 binding 1 (COMBINED_IMAGE_SAMPLER) has no descriptor")
    );
    let mut s = spec();
    s.descriptors[0].ty = vk::DescriptorType::STORAGE_BUFFER;
    assert!(err(i.check_draw(&s)).contains("layout declares UNIFORM_BUFFER"));
    let mut s = spec();
    s.descriptors[0].resource = DescriptorResource::Buffer(slice(3, 64, 64));
    assert!(err(i.check_draw(&s)).contains("not aligned to 256"));
    let mut s = spec();
    s.descriptors[0].resource = DescriptorResource::Buffer(slice(3, 0, 1 << 20));
    assert!(err(i.check_draw(&s)).contains("exceeds the device maximum"));
    let mut s = spec();
    s.descriptors[1].sampler = vk::Sampler::null();
    assert!(err(i.check_draw(&s)).contains("without a sampler"));
    let mut s = spec();
    s.descriptors[1].resource = DescriptorResource::Image {
        binding: image(vk::ImageUsageFlags::SAMPLED),
        layout_use: ImageUse::ComputeSampled,
    };
    assert!(err(i.check_draw(&s)).contains("ComputeSampled"));
    let mut s = spec();
    s.descriptors[1].resource = DescriptorResource::Image {
        binding: image(vk::ImageUsageFlags::COLOR_ATTACHMENT),
        layout_use: ImageUse::Sampled,
    };
    assert!(err(i.check_draw(&s)).contains("lacks"));
    let mut s = spec();
    s.descriptors[1].resource = DescriptorResource::Buffer(slice(3, 0, 64));
    assert!(err(i.check_draw(&s)).contains("buffer slice in a COMBINED_IMAGE_SAMPLER"));
    let mut s = spec();
    s.descriptors[2].resource =
        DescriptorResource::ImageArray(vec![image(vk::ImageUsageFlags::SAMPLED)].into());
    assert!(err(i.check_draw(&s)).contains("1 descriptors written but layout declares 2"));
    let mut s = spec();
    let duplicate = s.descriptors[0].clone();
    s.descriptors.push(duplicate);
    assert!(err(i.check_draw(&s)).contains("written twice"));
    let mut s = spec();
    s.descriptors[0].set = 1;
    assert!(err(i.check_draw(&s)).contains("descriptor set 1 outside the layout"));
    let mut s = spec();
    s.descriptors[0].binding = 9;
    assert!(err(i.check_draw(&s)).contains("binding 9 is not in the layout"));
}

#[test]
fn push_constants_must_fit_and_cover_declared_ranges() {
    let i = interface();
    let mut s = spec();
    s.push.pop();
    assert!(err(i.check_draw(&s)).contains("is not supplied"));
    let mut s = spec();
    s.push[0].bytes = vec![0; 20];
    assert!(err(i.check_draw(&s)).contains("outside the declared ranges"));
    let mut s = spec();
    s.push[1].offset = 18;
    assert!(err(i.check_draw(&s)).contains("4-byte multiples"));
    let mut s = spec();
    s.push[1].bytes = vec![0; 16];
    assert!(err(i.check_draw(&s)).contains("outside the declared ranges"));
    // One range shared by both stages must be pushed with both stages.
    let (v, f, b) = (vs(), fs(), blend());
    let shared = [vk::PushConstantRange {
        stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
        offset: 0,
        size: 8,
    }];
    let mut d = desc(&v, &f, &b);
    d.push_ranges = &shared;
    let both = Interface::new(&d).unwrap();
    let mut s = spec();
    s.push = vec![PushConstants {
        stages: vk::ShaderStageFlags::VERTEX,
        offset: 0,
        bytes: vec![0; 8],
    }];
    assert!(err(both.check_draw(&s)).contains("but pushes only VERTEX"));
    s.push[0].stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
    both.check_draw(&s).unwrap();
}

#[test]
fn viewport_and_scissor_must_be_nonempty() {
    let i = interface();
    let mut s = spec();
    s.viewport.width = 0.0;
    assert!(err(i.check_draw(&s)).contains("empty viewport"));
    let mut s = spec();
    s.viewport.height = -64.0;
    s.viewport.y = 64.0;
    i.check_draw(&s).unwrap();
    s.viewport.max_depth = 2.0;
    assert!(err(i.check_draw(&s)).contains("outside [0, 1]"));
    let mut s = spec();
    s.viewport.x = f32::NAN;
    assert!(err(i.check_draw(&s)).contains("not finite"));
    let mut s = spec();
    s.scissor.extent.height = 0;
    assert!(err(i.check_draw(&s)).contains("empty scissor"));
    let mut s = spec();
    s.scissor.offset.x = -1;
    assert!(err(i.check_draw(&s)).contains("negative"));
    let mut s = spec();
    s.scissor.offset.x = i32::MAX;
    assert!(err(i.check_draw(&s)).contains("overflows i32"));
}

// ------------------------------------------------- review regressions

#[test]
fn vertex_alignment_is_checked() {
    let (v, f, b) = (vs(), fs(), blend());
    let mut d = desc(&v, &f, &b);
    // R32 component alignment 4: offset 2 is misaligned.
    let odd = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::R32_SFLOAT,
        offset: 2,
    }];
    d.vertex_attributes = &odd;
    assert!(err(Interface::new(&d)).contains("offset 2 not aligned to 4"));
    // Packed formats align to the whole word, not the 1-byte component.
    let packed = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::A8B8G8R8_UNORM_PACK32,
        offset: 2,
    }];
    d.vertex_attributes = &packed;
    assert!(err(Interface::new(&d)).contains("not aligned to 4"));
    // R8G8B8A8 is component-aligned: offset 1 and stride 7 are fine.
    let bytes = [vk::VertexInputAttributeDescription {
        location: 0,
        binding: 0,
        format: vk::Format::R8G8B8A8_UNORM,
        offset: 1,
    }];
    d.vertex_attributes = &bytes;
    let odd_stride = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 7,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    d.vertex_bindings = &odd_stride;
    Interface::new(&d).unwrap();
    // A 4-aligned attribute behind a stride of 18 is misaligned from element 1 on.
    let stride18 = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 18,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    d.vertex_bindings = &stride18;
    d.vertex_attributes = &ATTRIBUTES[..1];
    assert!(err(Interface::new(&d)).contains("stride 18 not aligned"));
    // The slice offset must keep the binding's alignment.
    let i = interface();
    let mut s = spec();
    s.vertex[0].1 = slice(1, 2, 64);
    assert!(err(i.check_draw(&s)).contains("offset 2 not aligned to its attributes' 4"));
    s.vertex[0].1 = slice(1, 4, 60);
    i.check_draw(&s).unwrap();
}

#[test]
fn unused_vertex_binding_is_not_charged_a_range() {
    let (v, f, b) = (vs(), fs(), blend());
    let mut d = desc(&v, &f, &b);
    d.vertex_attributes = &ATTRIBUTES[..2]; // binding 1 declared, never read
    let i = Interface::new(&d).unwrap();
    let mut s = spec();
    s.vertex[1].1 = slice(2, 0, 4); // far below 2 instances x 16 B
    i.check_draw(&s).unwrap();
}

#[test]
fn src1_factors_need_dual_src_blend_even_when_disabled() {
    let (v, f) = (vs(), fs());
    let disabled = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(false)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC1_ALPHA)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    assert!(err(Interface::new(&desc(&v, &f, &disabled))).contains("dualSrcBlend"));
    let mut d = desc(&v, &f, &disabled);
    d.caps.dual_src_blend = true;
    Interface::new(&d).unwrap();
    // Enabled dual-source blending: at most maxFragmentDualSrcAttachments slots.
    let enabled = vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::ONE)
        .dst_color_blend_factor(vk::BlendFactor::SRC1_COLOR)
        .color_write_mask(vk::ColorComponentFlags::RGBA);
    let one = [enabled];
    let mut d = desc(&v, &f, &one);
    d.caps.dual_src_blend = true;
    Interface::new(&d).unwrap();
    let two = [enabled, enabled];
    let formats = [vk::Format::R8G8B8A8_UNORM; 2];
    let mut d = desc(&v, &f, &two);
    d.color_formats = &formats;
    d.caps.dual_src_blend = true;
    assert!(err(Interface::new(&d)).contains("maxFragmentDualSrcAttachments"));
}

#[test]
fn layout_descriptor_totals_are_limited_across_stages() {
    let (v, f, b) = (vs(), fs(), blend());
    // Three sets with one UBO each: 2 per stage, 3 for the whole layout.
    let both = [LayoutBinding {
        binding: 0,
        ty: vk::DescriptorType::UNIFORM_BUFFER,
        count: 1,
        stages: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
    }];
    let vert = [LayoutBinding {
        stages: vk::ShaderStageFlags::VERTEX,
        ..both[0]
    }];
    let frag = [LayoutBinding {
        stages: vk::ShaderStageFlags::FRAGMENT,
        ..both[0]
    }];
    let sets: [&[LayoutBinding]; 3] = [&both, &vert, &frag];
    let mut d = desc(&v, &f, &b);
    d.set_layouts = &sets;
    d.caps.max_per_stage_descriptor_uniform_buffers = 2;
    d.caps.max_descriptor_set_uniform_buffers = 3;
    Interface::new(&d).unwrap();
    // Each stage fits, but the layout total of 3 does not.
    d.caps.max_descriptor_set_uniform_buffers = 2;
    assert!(err(Interface::new(&d)).contains("maxDescriptorSetUniformBuffers"));
    // Combined image samplers count as samplers and as sampled images.
    let mut d = desc(&v, &f, &b);
    d.caps.max_descriptor_set_samplers = 0;
    assert!(err(Interface::new(&d)).contains("maxDescriptorSetSamplers"));
    let mut d = desc(&v, &f, &b);
    d.caps.max_descriptor_set_sampled_images = 2;
    assert!(err(Interface::new(&d)).contains("maxDescriptorSetSampledImages"));
}

#[test]
fn fragment_per_stage_resources_include_colour_attachments() {
    let (v, f, b) = (vs(), fs(), blend());
    // Fragment: 1 combined + 2 sampled images + 1 colour attachment = 4.
    let mut d = desc(&v, &f, &b);
    d.caps.max_per_stage_resources = 4;
    Interface::new(&d).unwrap();
    d.caps.max_per_stage_resources = 3;
    assert!(err(Interface::new(&d)).contains("including 1 colour attachments"));
}

/// `image(usage)` with a different `VkImage` handle.
fn image_at(raw: u64, usage: vk::ImageUsageFlags) -> NativeBinding {
    match image(usage) {
        NativeBinding::Image {
            owner,
            role,
            view,
            format,
            extent,
            usage,
            range,
            dimensions,
            clear,
            lease,
            ..
        } => NativeBinding::Image {
            owner,
            role,
            image: vk::Image::from_raw(raw),
            view,
            format,
            extent,
            usage,
            range,
            dimensions,
            clear,
            lease,
        },
        other => other,
    }
}

#[test]
fn one_image_may_not_mix_layout_uses_in_a_draw() {
    let (v, f, b) = (vs(), fs(), blend());
    let set = [
        SET0[0],
        SET0[1],
        SET0[2],
        LayoutBinding {
            binding: 3,
            ty: vk::DescriptorType::STORAGE_IMAGE,
            count: 1,
            stages: vk::ShaderStageFlags::FRAGMENT,
        },
    ];
    let sets: [&[LayoutBinding]; 1] = [&set];
    let mut d = desc(&v, &f, &b);
    d.set_layouts = &sets;
    let i = Interface::new(&d).unwrap();
    let storage = |raw: u64| DescriptorWrite {
        set: 0,
        binding: 3,
        ty: vk::DescriptorType::STORAGE_IMAGE,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Image {
            binding: image_at(
                raw,
                vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            ),
            layout_use: ImageUse::Storage,
        },
    };
    // The sampled descriptors (combined + both array elements) share image 0x100.
    let mut s = spec();
    s.descriptors.push(storage(0x200));
    i.check_draw(&s).unwrap();
    // The same VkImage as a storage image and as sampled descriptors: refused.
    let mut s = spec();
    s.descriptors.push(storage(0x100));
    assert!(err(i.check_draw(&s)).contains("one image has one layout"));
    // A combined image sampler and a storage image naming one image: refused.
    let mut s = spec();
    s.descriptors[1].resource = DescriptorResource::Image {
        binding: image_at(0x300, vk::ImageUsageFlags::SAMPLED),
        layout_use: ImageUse::Sampled,
    };
    s.descriptors.push(storage(0x300));
    assert!(err(i.check_draw(&s)).contains("one image has one layout"));
}

// ----------------------------------------------------- context independence

#[test]
fn module_reads_no_title_context_or_tls() {
    let sources = [
        ("native_raster.rs", include_str!("../native_raster.rs")),
        ("contract.rs", include_str!("contract.rs")),
        ("spirv.rs", include_str!("spirv.rs")),
    ];
    // Built by concatenation so this file does not match itself.
    let forbidden = [
        ["rd", "::<"].concat(),
        ["CTX", "_"].concat(),
        ["ctx", ":"].concat(),
        ["thread", "_local"].concat(),
        ["_t", "ls"].concat(),
        ["thread_render", "_state"].concat(),
        ["bind", "_tables"].concat(),
        ["read", "_unaligned"].concat(),
        ["as *", "const"].concat(),
        ["PE", "_SHIFT"].concat(),
        ["draw_primitive", "_with"].concat(),
        ["record", "_draw("].concat(),
    ];
    for (name, text) in sources {
        for token in &forbidden {
            assert!(!text.contains(token.as_str()), "{name} contains {token}");
        }
    }
}
