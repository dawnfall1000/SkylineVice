# Closed shadow delivery — t_4528b905

**Implementation phase complete.** The former CS124 and BC56297B+218 blockers are closed, not bypassed. Runtime wiring and execution remain the existing integration/review children. This file supersedes the historical checkpoint in handoff.md and reveal-index-frontier.md.

Private branch wt/t_4528b905 incorporates coherent7cefa165, selected contracts9a803cf3, actual GPU52b93036, shadow checkpoint7e19b9fd, sourcec65dd5cd and scene13 service11c1175e. This delivery edits only post/native_lighting/**. Prerequisite service edits remain their original owner's work. No tests/GPU/window/audio/title execution occurred.

## Implemented ownership

- Arguments: separate800-byte25x32 allocation;18 indirect consumers read12bytes at32*slot. Storage/indirect alignment, bounds, overflow, usage and alias/content generation are checked. Host code does not fabricate XYZ or initialize untouched padding.
- Real source-selected rows/camera produce four numeric float4 planes per quad (64bytes), source append order and350 clamp, original rsqrt/FMA/radius order. FrameRing owns22400-byte capacity with count*64 authored prefix; zero tail implements original out-of-range fetch semantics. VkBufferView-owning Arc is retained, not merely its buffer page.
- ClassifierOwner has real shared-allocator arguments/list/counters/intermediate owners and original field aliases. Separate121/122 initialization receipt precedes mandatory123->124->selected125/126->127->matching128/129->source-selected130. One-shot CAS prevents reuse of an in-flight allocation or partial receipt.
- CS123 and PPPC consume the SAME QuadUpload and numeric count. CS124 uses the GPU sibling's actual checked N1/remap pipeline, including original-source-all-textures-absent no-array variant; it cannot be omitted.
- All18 reveal variations preserve source-selected checkerboard/local size, list stores, PPPC9..17, and both actual storage outputs (USER2+660 BF0/BE8 backing; USER2+640 packed-scene companion). USER4+10 must be owner.field(0x48), the read-only numeric counters/prefix alias. Real target/mip dependencies remain.
- Directional async-other CS1143/1144 preserves Base/BVH8, independent slot0/selected-slot behavior, original optional-context fallback, destination mip and8x4 grid. Checked min/max/dilate/copy/mip compute uses actual source-selected grids/resources.

## New checked reveal adapter

See ../contracts/reveal-native-index.md. All162 same-width edits across CS137..154 are installed in reveal_adapter.rs/reveal_pins.rs. Exact original header/code SHA and transformed-code SHA must match. Only proved descriptor-fetch/dead-index slices change; numeric prefix/PPPC, branches/EXEC/waits, samplers,528 samples and outputs remain. Edited ISA is shared-lowerer input ONLY.

The direct sampled ResourcePath is USER[2]+0x10100, distinct from CS124's0x10000. It names existing C042D08 / SCENE_TARGETS[13] R32_SFLOAT primary, not its STORAGE-only BF1A430 companion. Reflection must yield one read-only, non-MS/non-arrayed float2D SampledImage and no dynamic sampled array/count. PipelineIdentity carries stage/version/original+transformed hashes. Binding numbers and push layouts are rebuilt, never assumed from original ISA. No duplicate loader/registry/image/context/heap/dummy descriptor is created.

## Exact new hooks

Types below are in cascade_record, except RevealSamplingInput in cascade_record::reveal_adapter:

```rust
RevealSamplingInput::from_source(
    frame: interface::FrameIdentity,
    source: sv_frame::startup_scene_registry::Scene13SourceLease,
    expected: sv_frame::startup_scene_registry::Scene13SourceIdentity,
    content_publication: NonZeroU64,
    dependency: Arc<WrittenDependency>,
) -> Result<Arc<RevealSamplingInput>>

PreparedCompute::prepare_reveal(
    device: DeviceInputs<'_>, db: &EffectReadiness,
    mounted_publication: NonZeroU64, slot: shadow_arguments::RevealSlot,
    source_selector: u16, frame: interface::FrameIdentity,
    source: Arc<RevealSamplingInput>,
    hints: &sv_shader::reflect::ReflectOptions,
    make: impl FnOnce(&sv_shader::Lowered) -> Result<BindingPacket>,
) -> Result<PreparedCompute>

PreparedReveal::prepare(
    frame: interface::FrameIdentity,
    owner: Arc<ClassifierOwner>, passes: Vec<PreparedCompute>,
    quad_count: u32, plane_upload: Option<Arc<QuadUpload>>,
    primary: ImageInput, sampled_primary: ImageInput,
    output_publications: [OutputPublication; 2], companion: ImageInput,
) -> Result<PreparedReveal>
```

`reveal_adapter::sampled_path()` exposes the private path; `PreparedCompute::reveal_identity()` exposes its immutable identity. Ordinary prepare(Reveal(..)) refuses bypasses. The callback must skip sampled_path BEFORE ordinary BindTables slot resolution. This owner injects the exact Resource::Image and InputUse::Image itself; preexisting path/binding/use conflicts are rejected. Do not publish fake slot0x2020, preserve old binding42/count50, or upload console descriptors.

All18 prepared stages must hold the SAME source Arc/mounted publication. Explicit consuming FrameIdentity is checked at prepare. Mandatory CS124 frame flows through PreparedClassification into unforgeable ArgumentsProduced; record joins it to the reveal/source frame before commands. A frameN snapshot cannot authorize frameN+1 arguments. Sampled source cannot alias either storage output.

Existing CS124 entry remains unsafe PreparedCompute::prepare_balance(frame, mounted_publication, source_selector, &Arc<record::SelectedPipeline>, &record::n1::ClassifierN1, groups, BindingPacket)->Result<PreparedCompute>. Exact older argument/plane/classifier/directional signatures and arithmetic explanations remain in the historical checkpoint; its blocker claims are superseded here.

## Parent call order and ownership

1. Capture actual world camera/scene/gate/frame snapshot. Preserve independent legacy/tiled selection and enabled GI/RT inputs; this module never disables them.
2. Acquire scene13 ONCE with acquire_scene13_source(output_generation); capture identity and SAME Arc<SceneTargetBatch>. Allocation/output/source-selection publications are NOT content readiness. Native mainview replaces the original common refresh: do not wait for a nonexistent CB-upload receipt or add meaningless544-byte upload.
3. Obtain actual selected CS280 content generation/completion (Kernel::DepthPrefix(5), storage BF1A430 of SAME owner13), or original-scheduling-authorized retained earlier content. WrittenResource must be Image{backing:source.primary().backing_identity.get(),image:source.primary().image.as_raw()}; its epoch is actual content, not allocation ID. Construct RevealSamplingInput. Acquisition/creation clear/index publication/CPU label cannot substitute for the writer.
4. Allocate fresh ClassifierOwner on actual device/family, upload source planes/scalars through existing ring, prepare every selected stage/resource before commands. Record PreparedInitialization at its original earlier point; later PreparedClassification consumes its receipt. CS123/PPPC share exact upload/count. CS124 uses actual LightUploads and source Access snapshots via sibling ClassifierN1; immutable mounted-TXD keeps its real upload-family exception, mutable targets require produced tracker contents.
5. PreparedReveal::record consumes exact ArgumentsProduced owner/frame/quads. All18 offsets, dependencies and tracked mip/layer contents preflight before its first command; pipeline/descriptors/source/owner/view/planes are retained. The shared backend records STORAGE-write->DRAW_INDIRECT read visibility and actual18 indirect calls; image tracker orders BF1A430 writes->primary sampled reads. Source selection/lease is not a barrier. Later overwrite needs read->write ordering too.
6. Same command segment can carry an unfinished writer. A different segment requires actual queried Retired receipt; foreign-family use remains unadmitted without a native transfer owner. WrittenDependency::after_write is unsafe: invoke only after real named writes/retention on that exact segment, never to bless readiness labels. Pending/Recording/Aborted/unknown are not completion.
7. Mint fresh resource-specific OutputPublication via next_output_publication; publish ShadowResult through existing owners only on accepted actual recording, preserving prefix/suffix abort and history semantics. Logical scene13 retirement withdraws lookup while existing Arc leases survive completion; recreation uses a new allocation publication. No second registry or retirement implementation is needed.

## Admission and integration boundary

Supported: exact121/122->123/124->paired counts/list->selected130; all18 checked reveal/PPPC; directional alternate and selected processing compute, with actual native inputs/outputs/dependencies. No irrecoverable source join remains for these supported paths.

Explicit unadmitted capability cases: CS124 zero-light without actual existing numeric owner binding; foreign queue-family transfer; device extents exceeding conservative indirect-count proof. No clamp, omitted124, gate-off or fake no-work success is used. Caster/composite raster, mainview registration and full T2 output remain the existing downstream integration scope, not installed-output claims of this card.

## Verification / exact parent fixtures

With temporary private registration (restored before commit), all three commands exit0:

```sh
CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_4528b905/target/build cargo check -p skylinevice-arena-host --lib --tests
CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_4528b905/target/build cargo test -p skylinevice-arena-host --lib --no-run
CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_4528b905/target/build cargo build -p skylinevice-arena-host --lib
```

Private logs: target/shadow-check/reveal-final-{check,no-run,build}.log. Existing warnings remain. Prior standalone arguments/quads compile receipts are historical, not claimed rerun.

All18 actual original SGA transformations were statically lowered using the production transform-prefix code/exact pin table and shared lowerer. Each matched original/transformed SHA, produced direct float2D/no-array SPIR-V, and passed spirv-val --target-env vulkan1.3 (18/18 exit0). The private conversion program was not a test executable and did no GPU work. Source/generated payloads stay local target only. reveal-lowering.tsv records non-payload results.

31 shadow CPU fixtures plus1 ignored all18-original fixture are authored/compiled. Shared parent-fixtures.json now has54 CPU,2 original-source and1 opt-inGPU fixtures, including GPU sibling tests. **None was executed.** New coverage includes162 edits, invalid ranges, reflection shape, primary/storage roles, frame/scene/content identity, private binding collisions and Arc retention; original-source fixture checks every untouched instruction including numeric prefix/PPPC/control/MIMG, then lowers all18.

Parent registers interface/stage_transform/record/legacy/cascade_record/shadow_arguments/shadow_quads ONCE in mod.rs, then runs the existing run-parent-fixtures.ps1 with -TargetDirectory <private>\target\build. Its exact-run checks prevent zero-match success. CPU namespaces shadow_arguments::, shadow_quads::, cascade_record:: must run31 nonignored shadow tests total. Original static test exact filter:

`native_lighting::cascade_record::reveal_adapter::tests::reveal_all18_original_selected_transforms_preserve_control_samples_and_numeric_reads -- --exact --ignored`

Set SKYLINEVICE_LIGHTING_SOURCE_ARCHIVE to the user's real original shaders.rpf; the runner accepts -SourceShaderArchive <original-shaders.rpf> to execute both original-source fixtures. Integrated GPU validation/title witness remains parent-only.

Independent Claude read-only review performed; frame/argument gap, output alias exclusion, prefix read-only use and missing negative fixtures were corrected and compiled. No second post-fix approval claimed; existing graph review remains final integrated gate. Compilation/SPIR-V validation is not GPU parity or a rendered-world witness.
