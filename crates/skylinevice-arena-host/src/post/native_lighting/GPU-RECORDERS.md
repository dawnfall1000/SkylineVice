# Selected GPU recorder handoff — t_149907e3

This delivers callable selected native GPU owners, **not installed T2/world output**. Integration owns `mod.rs`/`passes.rs` and the real selected frame snapshot. Neither registration nor an empty command prefix is a recorded output. The temporary module declarations used to compile this work were reverted before publication; install the declarations in `parent-fixtures.json` once when integrating the CPU/shadow siblings.

Baseline: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; task0's contract tree is incorporated as `c1fda494` (the content from upstream `9a803cf3`). No mirrors, main-tree source edits, installer edits, native_post/native_geometry/RT edits or wk-r57 builds.

## Source correction: infiniteRR is not clear-then-shade

`contracts/lighting.md` step3 incorrectly prescribes clear then compute for every nonempty frame. The supplied original P:`062F6D30.c:1595–1862` has **exclusive** branches:

* current count nonzero: store CC56940=current, publish32-byte constants, select pass+24 (CS273), dispatch(1,1,1);
* otherwise prior CC56940 nonzero: select base pass(CS272), dispatch(1,1,1), reset CC56940=0;
* otherwise neither operation.

The count is `HIDWORD(v974)` at offset **+0x0C**, not +0x14, of the block starting at `v973` (P declarations593–594; stores1614–1624). The clear branch does not publish those constants. Independent review confirmed these facts against the supplied source. The gather filter admits source types1/2/4/32 (P700–703), explaining the proxy count sum. Both selected dispatch grids are explicitly(1,1,1) (P1733/1837).

`FrameRequirements.previous_infinite_count` is the frozen pre-frame CPU state. `LightingReceipt.infinite_count_after` is a **pending** CPU publication; apply it only when the corresponding selected recording/submission is accepted. Dropping/aborting preserves prior state. There is no CPU mutation inside the recorder.

## Hooks and call order

All paths below are under `native_lighting`, all APIs `pub(crate)` unless the shared interface declares otherwise. These consume the already mounted FXDB, existing BindTables/ring and coherent leased resources.

1. `stage_transform::checked_stage(db, StageId) -> Result<StageIdentity>` and `checked_pass(db, &SelectedPass)` check original header/code digests, selector/variation linkage and evidence inventory. `preflight_numeric_readers(visibility, complete_actual_reader_manifest)` refuses unproved bound readers. `preflight_footer_readers` admits only the checked UINT/x-only footer consumers. A three-program manifest is not permission to hide other actual readers.
2. `record::SelectedPipeline::build(db, Arc<SelectedPass>, &ReflectOptions, &BTreeMap<(stage,binding),capacity>, Option<&ProxyRaster>, without_volumes: bool) -> Result<Arc<Self>>` requires both five-bit volume counts to be zero for every instance when selecting the specialized PS344. It uses shared lowering and **TiledPipeline**. No loader, resource registry or pipeline cache is added. Caller's existing cache key must also include owner hints/features/fixed raster recipe; `numeric_identity` includes original identity, N1 version, remap version, actual transformed fingerprint and array capacity. Use `descriptors(stage)`/`push_layout(stage)`, not hard-coded binding numbers.
3. `record::uploads::upload(&mut FrameRing, &PreparedLightBatch, complete_actual_readers, visibility) -> Result<LightUploads>` copies N1 records/count×512, bins0x1002 into a native0x1004 UINT view (unread Y padding), two independent0x30 flag sets and136-byte proxy rows. `LightUploads::publish_shared(&mut BindTables, LightPublishSlots, actual_readers, actual_footer_readers)` rechecks the frozen reader set, preflights every slot/domain and forbids aliased cells before publishing. Empty numeric publication unbinds its slot, never retains last frame's shared binding accidentally. Do not call shared publication before the complete selected batch is admitted.
4. CS124: `record::n1::ClassifierN1::upload(&mut FrameRing, &LightUploads, &[Option<(Access, Option<vk::ImageViewType>)>]) -> Result<Self>` takes texture0 snapshots in **sorted-light ordinal order**. An Access is a coherent allocation/view/range/generation/frame+lease acquisition, not an address relookup. It selects type 1 rows from numeric word 6 bits 30–31, deduplicates their full native view/range/publication identities, writes 12-byte remap rows and native count, and retains the actual unique textures. Each unique ordinal retains its view type. CS124 checks streamed views for TYPE_2D per element during descriptor validation so an incompatible cube does not hide other missing inputs. The supplied numeric upload must be nonempty and count-coherent. The zero-light/no-numeric-publication case still needs the actual existing numeric owner binding from integration; this API will not manufacture a dummy allocation.
5. For a nonempty native image table, lower the selected CS124, obtain its reflected array binding, and supply capacity=the unique texture count. `ClassifierN1::array_proof(binding)` returns the actual immutable ring count and ordered views. For **all texture0 identities absent**, build with an empty array map and supply **no** array proofs. This selects the no-array variant; it does not change any title feature gate.
6. Generic cascade/async preparation:

   ```rust
   unsafe fn SelectedPipeline::prepare_bindings(
       self: &Arc<Self>, frame: FrameIdentity,
       updates: &[StageBindings<'_>], proofs: &[SampledArrayProof],
       classifier: Option<&record::n1::ClassifierN1>,
   ) -> Result<Arc<PreparedTiledBindings>>
   ```

   CS124 requires the classifier proof for both variants. It checks matching frame/scene publication, exact numeric/remap buffer ranges+leases,512/12 push strides, native table view order, count slice identity and transformed pipeline identity. Other stages reject a spurious classifier proof. The returned object is the **existing shared** prepared TiledPipeline owner.
7. `unsafe record::PreparedCompute::prepare(frame, Kernel, Arc<SelectedPipeline>, &StageBindings, &[SampledArrayProof], groups, Option<CountConstant>, Vec<Access>)` prepares supported range70 compute. `unsafe PreparedProxy::prepare(...)` prepares actual selected proxy/portal storage-writing draws. `PreparedLighting::prepare(FrameRequirements, compute_steps, dependencies, proxy_steps, actual_n1_readers, visibility)` validates the **whole selected sequence**, including cross-kind order and source count domains, before commands. `unsafe Arc<PreparedLighting>::record(rec, image_key, dependency_query)` returns a real nonzero `LightingReceipt`; it does not commit CPU history.
8. Legacy: `unsafe LegacyDraw::prepare(db, selection, existing_RasterPipeline, DrawSpec, Scope, &LegacyTarget, dictionary_texture, Option<LegacyItemChunk>)` consumes the **actual source-produced vertex stream** and existing raster pipeline. The unsafe provenance contract requires that pipeline to be built from this exact checked selection/fixed recipe. Settings48-byte and item32-byte constants, six×48-byte vertices/item, source chunking<=1024, separate3-vertex prepass, dictionary image and exact target are checked. `LegacySelection` carries the actual child-derived `prepass_selection`/`item_selections`; plan preparation verifies each draw belongs to its source arm, not merely some deferred_lighting pass. `PreparedLegacy::prepare/record` preserves both mipgen points and returns actual image/range/completion uses.

## Shared backend extension / shadow contract

`TiledPipeline::prepare_array_bindings` checks finite array shape, immutable GPU count bytes<=capacity, descriptor element order and actual count-buffer binding. Every descriptor, view and sampler is retained by `PreparedTiledBindings`; retain that owner on the recording **before any barrier/command**. Supported new descriptor details are RuntimeSampledImageArray/Count. Runtime sampler/storage-image/buffer arrays, comparison/unnormalized samplers and unknown source representations stay named errors, not successful no-work.

`PreparedTiledBindings` exposes `validate_recording(rec, raster)`, `validate_grid(groups)`, `validate_dispatch(rec,groups)`, `validate_indirect(rec, &BufferSlice, usage, offset)`, `resources(stage)`, direct `dispatch` and `dispatch_indirect`. See the exact Rust declarations for argument order. Indirect dispatch checks STORAGE_BUFFER|INDIRECT_BUFFER, explicit range/overflow,4-byte offset alignment and12-byte command fit; it retains the argument allocation and records shader-write→DRAW_INDIRECT/INDIRECT_COMMAND_READ before dispatch. Shadow still owns the25×32-byte producer chain,18 actual indirect consumers, semantic joins and outputs; label readiness alone is not argument production. CS123 **then CS124** remain mandatory, not alternatives.

The backend checks actual enabled runtimeDescriptorArray/nonuniform sampled-array features, workgroup/LDS/float-control limits, static sampler semantics, view numeric/dimension/storage facts, finite descriptor capacities and layout support. Image access contracts track actual normalized ranges with whole backing dimensions. Legacy uses six-mip backing dimensions rather than the single-mip convenience raster scope; it reuses RasterPipeline/prepare_reads/record_in_scope and native ranged mip barriers/blits.

## CS124 transformation evidence

Original code/header digests are pinned in `stage_pins.rs` and `cs124_n1.rs`; no original/generated shader bytes are committed. The source contains1999 decoded instructions and does not use ordinary SGPR96–105. The adapter reserves100–103 for its native-only descriptor path at entry. These edited ISA bytes are **only input to sv-shader**, never executed on RDNA (waitcnt scheduling is not retained as a hardware execution contract).

* Mixed load PC1B60 splits into unchanged N1+34→v41 and sorted ordinal sidecar texture0_plus_one→v40. It does not write heap bits or alter N1 numeric scalar fields.
* Presence and waterfall grouping stay in plus-one space. At both original descriptor fetches, subtract1 only after the presence check, then use the existing shared native sampled-array/query lowering. All five explicit-LOD samples and query-resinfo remain unchanged. The source static S# is unchanged.
* Every original direct branch is relocated by instruction-boundary identity. PC-relative code/data and indirect code transfers are refused for this pinned adapter.
* Dynamic variant:12264 edited bytes,201434SPIR-V words,28 descriptors, local8×6×1. Source-all-absent variant:12244 bytes,179568 words,25 descriptors, no remap/array/count descriptors. It specializes the exact presence branch to the original23F4 EXEC restore; all other source arithmetic stays. Both statically lower and pass external spirv-val for vulkan1.3. This is static validation, **not GPU semantic execution**.
* Finite descriptor capacity is part of pipeline identity; distinct capacities may require distinct cached pipelines (bounded384). Partially-bound descriptors are not assumed enabled, and no dummy/padded image table is introduced.

## Admission / external service matrix

| Operation | Delivered status |
|---|---|
| Selected depth-prefix/normal-cone/derived clusters | Shared selected compute preparation/recording; only closed supported variants admitted; actual view extents/mips/resources are inputs |
| InfiniteRR | Actual CS273 shade or source-transition CS272 clear; exclusive branches, real constants/grid |
| Non-RT laser, tile mask, bounds | Actual selected CS282/277/278 dispatches; independent light/job count domains; zero-count conditional work is not Recorded |
| Proxy buckets / portal | Real selected attachment-free storage-writing raster commands, original bucket order/index counts and cross-kind ordering |
| CS124 N1 | Source-pinned resource adapter and enforced dense remap/table/count proof, including source-all-absent specialization; generic shared preparation hook for shadow |
| Legacy prepass/items/mips | Actual existing raster draws + native ranged mip production; original CPU vertex arithmetic/arm selectors/fixed recipe remain caller inputs, not invented vertices |
| Enabled GI / Base-BVH4 / Trinity-BVH8 | Required typed producer publication+completion+lease inputs retained; missing GI/scene receipt rejected. Nonempty RT laser requires its actual native scene-service recorder and remains unadmitted here, never CS282 fallback |
| Legacy conditional tail fullscreen | Explicit required-output error when selected; its real target/recipe service is not implemented here, not silently dropped |
| Other selected source capabilities | Unsupported lowerer operations/representations return named errors before batch recording; no first-supported-pass or successful-skip substitution |
| mod.rs/passes.rs registration / real world snapshots | Owned by downstream integration, not installed by this card |

Every admitted command has resource stage/access/range contracts and actual completion ownership. Preparation allocates descriptors but emits no commands. Full-plan preflight happens before the first command; the retained parent owner protects encoded prefixes if an unexpected later error occurs. Such an error produces no successful whole-batch receipt; do not rewind ring bytes. External queue dependencies are queried against the existing owner, never replaced with label booleans. Subsequent consumers must use the same normalized ranges/tracker; accepted native prefixes require the existing frame-owner transaction semantics.

## Parent execution and verification

Compile-only worker verification: private library build and `cargo test -p skylinevice-arena-host --lib --no-run`; no test binaries, GPU/window fixtures or title were run. Existing unused-code/import/FFI and SDL linker/PDB warnings remain. See `gpu-recorder-verification.json` for exact receipt.

After integrating module declarations, run from a private worktree:

```powershell
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
  -SourceShaderArchive F:\GTAVIPS5\shaders.rpf
# GPU execution is opt-in and belongs to parent only:
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
  -RunGpuFixture -DumpPath <actual-local-dump> -ValidationLayerPath <SDK-Bin>
```

The first command runs all manifest CPU regressions plus the original-source CS124 transform/reflection fixture; it is not a GPU test. The second additionally executes the existing-owner offscreen **actual selected CS282** fixture under validation. The runner compiles a fresh executable, executes exact names one at a time and requires exactly one passed test per invocation; missing filters cannot pass. It refuses main-tree/wk-r57/outside-private-cache targets. Parent still owes actual CS124/classification/proxy/legacy GPU semantic fixtures and full integrated selected-world validation; static SPIR-V validation and the CS282 fixture are not proof of those outputs.
