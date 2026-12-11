# `sv_prim::native_raster` — context-independent raster pipelines

No title memory, engine context, pass tables or TLS are read. Every input is an argument.
Recording reuses `startup_reader_draws::{prepare_reads, record_in_scope}`. The module adds no
registry, uploader or swapchain.

## Create (once per shader/state combination; the caller caches the `Arc`)

```rust
use sv_prim::native_raster::*;
let caps = DeviceCaps::new(&physical_limits, &enabled_features); // set caps.maintenance5 if enabled
// SAFETY: see "create safety" below (valid SPIR-V, dynamicRendering + synchronization2,
// supported shader capabilities, `device` outlives every lease of the pipeline).
let pipeline: Arc<RasterPipeline> = unsafe { RasterPipeline::create(&device, &PipelineDesc {
    vertex: ShaderStage { spirv: &vs_words, entry: c"main" },
    fragment: Some(ShaderStage { spirv: &fs_words, entry: c"main" }), // None = depth-only
    vertex_bindings: &[vk::VertexInputBindingDescription { .. }],
    vertex_attributes: &[vk::VertexInputAttributeDescription { .. }],
    topology: vk::PrimitiveTopology::TRIANGLE_LIST,
    primitive_restart: false,                         // strip/fan only
    color_formats: &[vk::Format::R8G8B8A8_UNORM],     // UNDEFINED = unused slot
    blend: &[vk::PipelineColorBlendAttachmentState { .. }], // one per colour slot
    blend_constants: [0.0; 4],
    depth_stencil: Some(DepthStencil { format, depth_test, depth_write, depth_compare, stencil: None }),
    raster: Raster { cull, front_face, depth_bias: None },
    set_layouts: &[&[LayoutBinding { binding, ty, count, stages }]], // by set index
    push_ranges: &[vk::PushConstantRange { .. }],
    caps,
}) }?;
```

`create` validates first, then creates the set layouts, the pipeline layout, temporary shader
modules and the pipeline. Shader modules are always destroyed. Partial pipelines from a failed
`vkCreateGraphicsPipelines` are destroyed. If any step fails, everything created so far is
destroyed. `Drop` destroys the pipeline, the layout and the set layouts. Accessors are
`pipeline()`, `layout()` and `set_layouts()`.

### Create safety (`RasterPipeline::create` is `unsafe`)

Validation reads only the SPIR-V header, the entry point and an out-of-scope capability list, plus
the limits and features in `caps`. The caller guarantees:

- both modules are valid SPIR-V for the device's Vulkan environment (`spirv-val --target-env
  vulkan1.3`); malformed-but-well-framed SPIR-V is not caught here;
- `device` was created with Vulkan 1.3 `dynamicRendering` and `synchronization2` enabled (the
  device fixture `tests/native_raster_device.rs` enables exactly these through
  `VkPhysicalDeviceVulkan13Features`);
- every capability, extension, storage class and built-in the shaders use is supported and enabled
  on `device` (e.g. `shaderImageGatherExtended`, `fragmentStoresAndAtomics`,
  `vertexPipelineStoresAndAtomics`), and the shader interface matches the descriptor;
- `caps` holds the limits and *enabled* features of `device`;
- `device` outlives the `Arc<RasterPipeline>` and every lease of it (prepared draws, recordings
  that retained one): `Drop` destroys the handles through `device`.

Fixed state: polygon FILL, line width 1.0, 1 sample with a full sample mask, dynamic
VIEWPORT and SCISSOR (count 1), and `VkPipelineRenderingCreateInfo` (dynamic rendering, view mask 0).
The depth and stencil rendering formats both come from `DepthStencil::format`, depending on which
aspects the format has.

## Draw (per draw)

```rust
let draw: NativeDraw = pipeline.prepare(DrawSpec {
    vertex: vec![(binding, BufferSlice { .. })],      // exactly the declared bindings
    index: Some((BufferSlice { .. }, vk::IndexType::UINT16)), // iff DrawCall::Indexed
    descriptors: vec![DescriptorWrite { set, binding, ty, sampler, resource }],
    push: vec![PushConstants { stages, offset, bytes }], // must cover every declared byte
    call: DrawCall::Indexed { .. } | DrawCall::Auto { .. },
    viewport, scissor,
    leases: vec![],                                   // extra keep-alives (see below)
})?;
unsafe {
    startup_reader_draws::prepare_reads(rec, image_base, &draw)?; // before the scope
    /* caller: cmd_begin_rendering with formats == the pipeline's */
    startup_reader_draws::record_in_scope(rec, &draw)?;
    /* caller: cmd_end_rendering */
}
```

`prepare` adds the `Arc<RasterPipeline>` to `NativeDraw::leases`. `record_in_scope` retains it,
together with every slice, image, `Sampler(lease)` and texel lease and the per-draw descriptor
pool, until the recording's fence. `check(&spec)` runs the same validation without building a draw.
`image_base` is only the image-tracker key that `prepare_reads` already takes.

**Uploaded textures must be registered under the same key.** `prepare_reads` treats an image the
tracker has never seen under `image_base` as unwritten and initialises it (clear to the binding's
clear value) before the read, which would overwrite an upload made outside the tracker. Before
`prepare_reads`, the producer of an uploaded image either records its copy after
`startup_reader_chokes::use_image(rec, image_base, &binding, ImageUse::TransferDst)` in the same
recording (the device fixture does this), or calls
`startup_reader_chokes::adopt_layout(image_base, image, layout, stage, access)` with the layout and
write the upload left. Using a different key than the draw's `prepare_reads` re-initialises it.

**Unleased handles.** The recorder does not lease the raw `DescriptorWrite::sampler` of a
`COMBINED_IMAGE_SAMPLER` (or `SAMPLER`) write, nor the elements of a `SamplerArray`. Their owner
must be in `DrawSpec::leases`, or be a registry that destroys them only after the recording's fence
has completed (or after device idle). `prepare` cannot check this.

**One layout per image.** All descriptors of one draw (including every `ImageArray` element) that
name the same `VkImage` must use the same `ImageUse`; `prepare` refuses a sampled + storage mix,
because the tracker keeps one layout per image. No descriptor may name an image that is a
colour/depth attachment of the rendering scope the draw is recorded in: attachment feedback loops
are not supported, and keeping attachments out of the descriptors is the scope owner's job.

Descriptor resource forms (the existing `DescriptorResource`):
| layout type | resource | extra rule |
|---|---|---|
| UNIFORM_BUFFER / STORAGE_BUFFER | `Buffer(BufferSlice)` | offset aligned to the min*BufferOffsetAlignment, range ≤ max*BufferRange, no WHOLE_SIZE |
| SAMPLED_IMAGE (count 1) | `Image { layout_use: Sampled }` | image usage ⊇ SAMPLED |
| SAMPLED_IMAGE (count n) | `ImageArray` with len n | each element usage ⊇ SAMPLED |
| COMBINED_IMAGE_SAMPLER | `Image { layout_use: Sampled }` + non-null `sampler` | |
| STORAGE_IMAGE | `Image { layout_use: Storage }` | usage ⊇ STORAGE |
| SAMPLER (count 1 / n) | `Sampler(lease)` + non-null `sampler` / `SamplerArray` with len n | |
| UNIFORM/STORAGE_TEXEL_BUFFER | `Texel(TexelBinding)` | non-null view |

Each layout binding with a nonzero count gets exactly one write, starting at element 0, with a
matching `ty`.

## What is refused (explicitly)

- SPIR-V: wrong magic or byte order, a version outside 1.0..=1.6, a nonzero schema word, a zero or
  overrunning word count, an unterminated entry name, a missing entry point, a stage/execution-model
  mismatch, and the out-of-scope capabilities in `spirv::OUT_OF_SCOPE_CAPABILITIES` (values named
  in `spirv::cap`, from the Khronos `spirv.core.grammar.json`): Geometry (2), Tessellation (3),
  TessellationPointSize (23), GeometryPointSize (24), GeometryStreams (54), MultiViewport (57) and
  the viewport-array capabilities that depend on it (5254, 5255, 5259), GeometryShaderPassthroughNV
  (5251), MeshShadingNV/EXT (5266, 5283), and every ray tracing/query capability (4471, 4472, 4478,
  4479, 5191, 5192, 5336, 5340, 5341, 5353, 5381, 5383, 5388, RayQueryPositionFetchKHR 5391, 5409,
  5418, 5419, 5437, RayCullMaskKHR 6020, 6032). ImageGatherExtended (25) is in scope. The check
  reads only the header, capabilities and entry points; it does not validate or reflect shaders.
- Topology: PATCH_LIST (tessellation), *_WITH_ADJACENCY (geometry), primitive restart on list
  topologies, and POINT_LIST unless `caps.maintenance5` (without it the point size is undefined
  unless the shader *writes* PointSize, which a declaration does not prove).
- Vertex input: duplicate bindings or locations, a stride, offset or count over the limits, a
  binding that is not declared, and formats outside the Vulkan-mandatory VERTEX_BUFFER set (taken
  from the spec format tables, including A2B10G10R10_UNORM/UINT_PACK32). No format-property query
  is assumed. Fetch alignment: an attribute offset must be a multiple of its format's component
  size (packed `*_PACK32` formats: 4); a binding's stride and each draw's slice offset must be a
  multiple of the largest alignment of the attributes read through it.
- Attachments: no colour or depth attachment at all, colour formats without a fragment shader,
  a depth/stencil format in a colour slot, a stencil test on a depth-only format, and depth state
  on a stencil-only format. Any SRC1 blend factor needs `caps.dual_src_blend`, even with
  `blend_enable = false` (the factor itself is invalid without the feature). Enabled dual-source
  blending allows at most `caps.max_fragment_dual_src_attachments` colour slots. Differing blend
  states need `caps.independent_blend`, and a nonzero depth bias clamp needs `caps.depth_bias_clamp`.
- Layouts: unsupported types (input attachment, dynamic buffers, inline uniform, acceleration
  structure), arrays other than SAMPLER and SAMPLED_IMAGE, stages outside VERTEX|FRAGMENT,
  more sets than maxBoundDescriptorSets, and immutable samplers (not modelled). Descriptor limits,
  summed in `u64`: per stage, maxPerStageDescriptor{Samplers,UniformBuffers,StorageBuffers,
  SampledImages,StorageImages} and maxPerStageResources (for the fragment stage including every
  colour attachment slot); for the whole layout (all sets, each binding once whatever its stages),
  maxDescriptorSet{Samplers,UniformBuffers,StorageBuffers,SampledImages,StorageImages}.
  COMBINED_IMAGE_SAMPLER counts as a sampler and a sampled image, UNIFORM_TEXEL_BUFFER as a sampled
  image, STORAGE_TEXEL_BUFFER as a storage image. `DeviceCaps::new` reads all of these from
  `VkPhysicalDeviceLimits`.
- Push ranges: not a multiple of 4, empty, over maxPushConstantsSize, or a stage in two ranges.
  Each push must follow the `vkCmdPushConstants` byte and stage rules, and every declared byte
  must be pushed by every draw.
- Draw: an empty draw (count or instances 0), a missing, duplicate or undeclared vertex binding,
  a misaligned vertex slice offset, a vertex slice smaller than the provable fetch range (a declared
  binding that no attribute reads is not charged a range), an index slice smaller than
  `(first_index + index_count) * size`, a misaligned index offset, an index type other than
  UINT16/UINT32, an index buffer on a non-indexed draw, a null buffer, a WHOLE_SIZE range or a
  zero range, offset+range overflow, a viewport that is non-finite, empty, beyond the limits or
  outside depth [0,1], a scissor that is empty, negative or overflows, and one `VkImage` used with
  two different `ImageUse`s in the same draw.

## Producer obligations (not provable here)

- **Indexed draws**: the index values plus `vertex_offset` must address vertices that lie inside
  every VERTEX-rate slice. Without CPU index data, `prepare` only proves that one element fits
  (alignment holds for any index, since offset and stride are both aligned). robustBufferAccess is
  not assumed. Instance-rate and non-indexed ranges are proved exactly
  (`first_instance` is 0 and divisors are 1).
- The shader interface (input locations and types, descriptor set/binding use, push block layout,
  outputs per colour slot) must match the descriptor. Use SPIR-V from the existing `sv_shader`
  lowerer or the fixture compiler; this module is not a second translator or reflector.
- Colour formats must support COLOR_ATTACHMENT, plus BLEND where blending is enabled, and depth
  formats must support DEPTH_STENCIL_ATTACHMENT. The caller's rendering scope must use exactly
  `color_formats` and the depth/stencil format, with 1 sample.
- Vertex buffer memory must be bound at an address aligned to at least 4 bytes (the slice offset is
  checked relative to the buffer, not the device address).
- A shader that writes storage images or buffers needs `fragmentStoresAndAtomics` or
  `vertexPipelineStoresAndAtomics` enabled (part of `create`'s safety contract). The write is not
  ordered for later consumers by this module; the consumer's owner adds that dependency.
- Unleased sampler handles and uploaded-image registration: see "Draw" above.

Tests: `native_raster/tests.rs` (device-free). They cover malformed SPIR-V, stage mismatch,
out-of-scope capabilities checked against the Khronos grammar values (ImageGatherExtended 25 is
accepted), topologies (POINT_LIST without maintenance5), vertex alignment and unused bindings,
vertex and index range overflow (u16/u32), SRC1 factors with blending disabled and the dual-source
attachment limit, per-layout and per-stage descriptor totals (colour attachments in
maxPerStageResources), mixed layout uses of one image, missing or mismatched descriptors, push
constants, viewport/scissor, and a source scan for title context/TLS reads. The device fixture is
`crates/sv-prim/tests/native_raster_device.rs`.
