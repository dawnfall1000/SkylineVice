# Native temporal implementation contract (t_58f7ef37, resumed)

This supersedes the older partial `CONTRACT.md` at checkpoint59d68f38. It is an implementation/parent-wiring contract, not title/GPU acceptance. Do not register a successful required post pass until its current mount, actual selected source owners and initialization/dependency services can construct these inputs.

## Shared frame ABI (single owner)

`frame_contract::PostFrame` remains the only proposed full mutable post frame. `chain.rs` still uses its older metadata frame pending parent integration; no second guest context or resource registry was added. Existing output worker consumes this contract and must not edit a duplicate copy.

`EventReceipt` adds `selected_shader: Option<Arc<ComputeProgram>>` and `raster_shader: Option<temporal_blit::BlitIdentity>`. An encoded event now retains the actual immutable selected shader/typed-access manifest and relocation (or exact raster identity), not only `ProgramIdentity`. `accesses` are per-record normalized allocation/range accesses. Neither an encoded receipt nor the normal CPU tail is GPU acceptance/completion. Keep encoded accepted-prefix receipts if a later suffix fails. `FrameKey.segment.ordinal` names the real native prefix, not an engine frame counter.

The existing TargetRef/BufferRef must be acquired atomically from the real primitive/REGULAR_TARGETS owners. Engine wrapper/registry identity is NOT the backing identity. `InputImageLink::attest(offset, engine_input, TargetRef)` supplies the actual owner bridge, retained with its source generation. Input70/78/88/90 are joined to the independently owned display pair. Do not write Rust pointers into title wrappers.

## CPU producer and immutable uploads

`temporal_cpu::TemporalCpuOwner` implements constructor A208 bytes, normal record mutations, original ordered reset, one-hot entity lanes and .9 continuity, signed extent/inverse fields, exact-order f32 filter products, independent raw/projection jitter, settings A lanes, sampler policy/bias row selection, init/reselect sequence modulus and scheduler sequence slots. `init_sequence_modulus` implements062E8074..80A4 (mode1=8, otherwise CVTTSS2SI of 8*(outputW/renderW)^2), not a constant8 or submission count. Host sinf/log2f and MXCSR numerical parity are not claimed without authorized regression execution.

`capture_outer_input(fields, OuterInputEvent)` is the unsafe source-owner boundary: it derives outer elapsed*1000, camera scale, reset XOR, eligible/override native input60 selection, optional68/80/98 gates and A0 view mask, then copies exactly176B with23 field provenance rows and recovered zero padding. Caller must capture one actual view/scheduler event and retain every pointer source; unrelated allocation generations may differ, device and selection must be coherent. Input capture is not a GPU initialization proof. The internal bare field assembler is not public.

`record_normal(&mut copied_input, event)` produces A208 from the persistent CPU owner. Copy-only does not call it. `nested_b208` builds the separate fully specified208B outer record. Upload A, B and exposure240 into distinct `ConstantPublication`/FrameRing slices. Preserve persistent lanes across native device/resource recreation; replay actual title settings events rather than zeroing them. Parent must apply `FrameRing::flush_ranges` to the actual noncoherent memory before submit; an Arc does not flush memory.

## Mounted selected program preparation

`ComputeProgram::prepare_temporal(selection, readiness, mount, Some(actualA) for recipe0 / None for6,8,1,2, image, ComputeDevice, TemporalDevice, semantic)` uses actual `pass_stage_input` from mounted EffectReadiness and the source-pinned temporal adapter. It shares native linker, bind plan, relocation, pipeline, descriptors and recorder with generic compute. It never uses a reference shader ordinal as live readiness.

`TemporalMount::attest(archive,member,mount_generation,readiness_publication,Arc<EffectReadiness>)` is an unsafe mount-owner snapshot. Its private immutable identities and exact readiness Arc cannot be detached or mutated later. `TemporalDevice.identity` is the current owning logical-device epoch and digest of FINAL enabled features. Querying physical support is insufficient. Supply actual enabled subgroupSizeControl when the selected module requires a subgroup size.

`record_temporal` requires current mounted lease/device identity, a fresh actual CPU binding publication for main, and the EXACT `ConstantPublication<208>` bound to the relocated A/B slot. It joins buffer/offset/208B range/ring generation lease and immutable bytes; NotMain means no A specialization, NOT no A/B read. Required slots come from the selected final module; pruned side-record semantic misses are not mandatory dummy bindings. Typed R/RG formats and emitted read/write capabilities are checked. DEPTH Float and STENCIL Uint are distinct single-aspect contracts, including combined depth/stencil formats. Same-backing R32_UINT storage/RGB9E5 Float sampling is checked in the temporal owner route.

## Persistent nested state and actual temporal recording

`NestedResources` borrows real existing primitive owners for one persistent packed R16_UINT/R8_UINT pair, the optional render-size RGBA8/RG8 mismatch pair, and the independently owned output-size display pair. It is NOT a second image registry and does not manufacture initialized texels. `NestedBindingOwner` stores actual per-semantic last-binder state across setupA, outer2 and explicit native migration adoption. A no-setup path retains that state; it never reselects mismatch scratch from current dimensions. Withdrawal/reselect must withdraw both resources and inherited binding publication.

Create `TemporalOwnerEvent::attest` at the actual native core producer event with full frame/view/receiver key, receiver9c, rawB3D1808, actual nested constant slot and global extents, and the same atomically acquired TemporalSources. This unsafe capture asserts that scene_r8 is the owner348 FE319E4D publication, prepare scene is B3D1878, and black is the existing E769EF0 opaque-black owner, not authored substitute content.

`TemporalCall::begin(state,nested,rawSharpen98,rawB3D2140,owner_event)` freezes the source/constant/selection state. No public mutable expected-step list can skip work. `state()` supplies an immutable snapshot for pipeline selection. `next_step()` and `requirements(step)` expose the real next operation and source-selected original ResourcePaths BEFORE the parent obtains fresh exact-segment owner dependencies and constructs DispatchInput. A future step cannot reuse pre-barrier readiness from an earlier step.

Normal selected sequence:6 -> actual sampler row refresh -> `setup_a` (bindings only) ->0 -> optional8+triplet swap -> conditional1 -> normal_tail -> conditional outer2. Recipe1/2 use mounted TAA2 even for a TAA2U receiver. Parent invokes actual native sampler owner on returned repacked rows before resolve and retains prior native sampler leases. Input60!=1 does not perform new setupA; missing actual inherited outputs refuse. Entity-disabled selected modules declare packed binding Unused because those reads were actually pruned, not because a missing resource is excused. Render/output parity advances only the real callback event, never record/submit/normal_tail.

For every `record`, parent supplies a SelectedCompute with real current resources, enabled-device facts and freshly encoded owner ImageReadiness/BufferOrdering. Recorder checks selected effect/relative recipe/workgroup/grid, every final descriptor's exact source target, coherent view/recording and typed formats; then calls real `ComputeProgram::record_temporal`. The existing command owner retains all pipelines, descriptor pools, images/views, buffers and ring pages to actual fence/timeline completion.

`normal_tail` is called exactly once AFTER normal6/0/[8]/[1], BEFORE outer2. Publish its returned modulo value into the independently selected scheduler slot via the native CPU owner. Copy-only never calls it. `finish` exports only56B of64B and publishes the leased tuple; outer nested images remain separate resources, not invented tuple fields.

## Copy-only and later raster output

`record_copy_transfer` is the receiver9c==0 arm: actual previous output history root -> owner88 override or owner58 fallback. It requires exact owner-attested transfer dependencies and initialized source coverage, native tracked layouts, matching source/destination format/extent, retained leases and no feedback alias. No history rotation, sequence update or new history producer is inferred.

`temporal_blit::BlitRequest::copy_only` is receiver9c!=0: sampled previous output history -> exact selected output attachment, recipe7, current A208. `BlitRequest::output` is the SEPARATE later vslot8 caller source/destination: recipe9 only raw99==1+SDR+engine format18->1C, else5. It is not automatically a final-present target.

`SelectedRasterConfig::attest` must use actual selected configuration cell owner+2A8+16*recipe+8*rawHDR, with its native blend/write mask/raster/viewport/scissor/load values and retained config owner. No guessed blend/load defaults. `PreparedBlit::prepare` verifies exact original VS303/PS6032/6033/6034 code+metadata, mounted readiness, native slot semantics and native pipeline. `BlitReadiness` requires exact segment source/noise/LOAD-destination initialized owner proofs and actual A208 buffer dependency; tracker layout/lease alone is insufficient. Actual recording uses the shared native raster Scope and DrawAuto3.

## Existing exposure and retirement

The existing native ExposureOwner creates the real DEVICE_LOCAL16B pair, transfer-zero initialization and four-one override with retained original luminance owner. All readers/declarations must call bound_read outside rendering for RAW plus conservative WAR aggregation. Late15/16/18 use actual mounted effects; no PSSR17. Preserve explicit phase36 no-work and flag write behavior. Creator/reselect/shutdown withdraw publication immediately; escaped/recorded native leases survive until their actual completion. Drops now withdraw native TemporalProducer, ExposureProducer and ExposureOwner publication defensively. Parent still owns title CPU alias-before-root cleanup and actual root registry publication/adoption; do not duplicate an existing buffer owner.

## Parent-only boundary/installer deltas

1. Replace old metadata-only chain PostFrame and `record(&PostFrame)` with this full mutable frame, using actual core view/gates/camera/scene/outputs. Preserve required output refusals until sibling recorders are genuinely ready.
2. Version-bind native temporal construction/reselect/resources from the real game-core seam; reference bodies02AFBFC0/062E8040/062E9890/029A0330/0386A0E0 define contracts, not hardcoded1.002 patch addresses. Create/adopt real engine CPU shells and resource owner publications; no dummy context and no replay of renderer-owned bodies.
3. Native selected receiver vslot13/vslot16 and outer nested branch call the concrete TemporalCall recorder at the game-core boundary, not per-console instruction thunks. Route vslot8 through the exact separate raster helper.
4. Install callbackFD6B9B27/0626AB70 with exposure BYTE XOR unconditional, native history event only active owner!=null && rawB3D2140==0. Preserve other scalar toggles; do not rotate on successful Vulkan submission.
5. Wire real settings/jitter/sampler CPU events, native scheduler sequence publication, full teardown/reselect withdrawal and actual resource/root/effect lifetimes. Parent owns existing primitive/REGULAR_TARGETS initialization coverage and per-segment dependencies, including partial prefixes and suffix abort.
6. Preserve startup_output adoption05307B86, ordinary UI separation and startup_composition LOAD/STORE ownership. No new compositor or final target registry was added.

## Evidence/remaining validation

This card never executes tests, GPU/window/title or shared caches. Private cargo check/build logs are retained with the source handoff. Regressions are authored/typechecked only. Numerical parity, live1.002 source matching, initialized world data and runtime/T5 acceptance require the existing parent validation/review lanes.

The old B-TEMPORAL-ACCESS image frontier is closed by actual source-pinned adapter and typed-format dependencies. The additional scalar-buffer producer seam is tracked separately in task t_10700cc2; until it is consumed, required pass-specific scalar paths fail closed and this implementation is NOT released as complete.
