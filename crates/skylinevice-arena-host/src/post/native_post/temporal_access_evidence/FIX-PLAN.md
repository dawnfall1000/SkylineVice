# Exact fix plan and parent API / installer deltas

This is a finished diagnosis/implementation brief, not implemented shader support. Child card recorded in HANDOFF.json owns the temporal adapter. Shared typed-format owner t_34e77a6e finishes first; temporal child starts from checkpoint1add05e6 plus that released API, so there are no competing `mem/spirv.rs` edits. It need not wait for unrelated PS27 proof in t_005990f5. Temporal recorder owner remains t_58f7ef37; it owns frame_contract.rs and is additionally gated by that child. No existing integration/review lane is released by calling this diagnosis complete.

## 1. Source-pinned shader adapter

Add `sv_shader::temporal::{TemporalVariant, adapt}` (new dedicated module). Input is actual mounted stage bytes+metadata, readiness identity and CPU-attested constantA predicates. The adapter handles only matched code hashes from gpu/fingerprints.json, correct family5, local recipe0/6/8 or nested1/2, wave metadata and original descriptor loads/branch bytes; source mismatch is Unsupported, NOT a global heuristic or silent no-op. A later dump requires independently matched stage fingerprints, not an ordinal whitelist. Do not copy raw shaders into git. Preserve original PC aliases/relocation map for diagnostic access receipts.

`TemporalVariant` contains booleans derived from the exact published constant bytes:
- `integer_output = u32(A[68..6C]) !=0`
- `optional_history = u32(A[A4..A8]) !=0`
- `entity_enabled = u32(A[48..4C]) !=0`
- `current_entity_inputs = u32(A[60..64]) ==0`
- `packed_history_black = u32(A[64..68]) !=0`
Only applicable fields enter a stage-specific key; canonicalize irrelevant fields (e.g. packed-black when entity disabled). The uploaded raw u32s remain unmodified. In particular A60 is also converted to float and used numerically (2640@0080C/01634;2646@01520); specialize only its proved branch edges, never replace that load with a boolean value. Consumer validates these same booleans immediately before record against immutable A and CPU bindings; a mismatched variant cannot reuse a pipeline.

Implementation: use existing instruction splice/branch relocation utilities (or add one validated reusable relocation operation after the shared owner). Constant-specialize the exact CFG edges, remove unreachable original instructions BEFORE reflection, and reflect/lower the remaining original program. Do not emit all descriptors and merely trust driver DCE. Do not zero an entire resource/table. Operation equivalence:

| Specialization | Original proof | Exact effect |
|---|---|---|
|optional=false|A+a4→optional VCC conjunction (wave32 low mask), DA4→1120/16F0→2CB4; tail1B04→1B1C/359C→35B4|Delete unreachable optional branch region and optional sample50, optional store230 and their descriptor loads/queries/declarations. Keep all other values/branches unchanged. optional=true retains original pixel predicate, not an unconditional optional sample.|
|integer=false|1B2C→1BC0 /35C4→3658|Remove integer encode/store250; retain float store210 unchanged.|
|integer=true|opposite branch then1BBC→1BD8 /3654→3670|Remove float block/store210; retain exact RGB9E5 integer encoding arithmetic and raw-Uint store250, with no numerical cast.|
|entity_enabled=false|1734→1918/1968→1AC8, or31CC→33B0/3400→3560|Remove unreachable depth10, packed30/F0 and current170/B0 image accesses; preserve initialized vector values and all surviving numeric code/continuity behavior. Do not delete unconditional1D0/1F0 writes.|
|entity_enabled=true,current_entity_inputs=false|1818→1954/1A18→1AEC or32B0→33EC/34B0→3584|Remove unreachable sampled inputs170/B0 including queries/descriptors, preserving packed-read/unpack outputs; do not zero them.|
|packed_history_black=true on entity-enabled|062C5200 binds existing opaque-black to10BAA4CD/5C4EA27D on effective input3D!=0|At original30/F0 image_load PCs, substitute the X result's **raw bits0** exactly (stock Float black X is0). Keep the original result-write/EXEC predicate and any required address/numeric semantics; eliminate those image ops and declarations. No fake black integer UAV/view. packed-black=false binds real R16_UINT/R8_UINT histories.|

**Wave proof:** wrappers2640/2646 have binary_type0, header special dispatch_modifier8001, wave32 bit15 set. Thus VCCZ ignores scratch high word; several high-word registers are repurposed floats. Other selected kernels2644/2645/2641/2642 have modifier1, Wave64. Preserve native lowerer's proven wave mapping for those; don't apply wave32 lane-local shortcuts across them. Workgroups8x8 for6/0/8,16x16 for1/2 are unchanged.

## 2. Numeric type and physical-channel contract

Reuse existing `ReflectOptions.comp_hints`, keyed by **Origin::key()** (not display ResourcePath spelling without verifying key conversion). Exact Uint overrides:
- main0: USER2+10 is the **Uint stencil-aspect** view BF6DF40 (not float depth), when entity-enabled; USER0+C0 is the **Uint stencil-aspect** common AAB0CCB1 view (normal binder uses g_retailSceneReconstructionDepthSampledAlias), under original projected-coordinate EXEC. USER2+30 R16_UINT and+F0 R8_UINT when not eliminated by packed-black/entity-disabled; USER2+250 R32_UINT if integer selected.
- nested1/CS2641: storage USER2+40 R16_UINT and+60 R8_UINT.
- nested2/CS2642: sampled USER2+0 R16_UINT and+20 R8_UINT.
All raw register words remain u32; `from_comp/to_comp` Uint paths must be identity, not float conversion. Main previous output+1B0 remains **Float**, including integer mode's RGB9E5 sampled view.

Consume t_34e77a6e's sole shared API: **existing** `ReflectOptions.storage_formats` with `StorageImageFormat::{R32Float,R32Uint,R16Uint,R8Uint,R8Unorm,Rg8Unorm,Rg32Uint}`. Do not introduce the formerly proposed competing physical-mask map. The typed format carries proved physical channels (R=1,RG=3; unknown/default=F) through `ImgVar`; before binding, recorder proves effective view format/swizzle agrees with the emitted SPIR-V type. In img_store, `(dmask & physical_mask)==physical_mask` constructs vec4 with unchanged written channels and typed0 for absent channels, emitting ImageWrite without ImageRead. Missing physical components are discarded by Vulkan image-write conversion; there are no old bits to preserve. Otherwise retain existing RMW and initialized-read hazards. Preserve original EXEC/live/OOB guards and data indexing even if nonexistent channels are selected. Do NOT generalize to arbitrary dmask1/dmask3. Source/format proof must select the enum, never stage ordinal alone.

Selected physical masks:
- R8_UNORM(optional230, prepare render history), R32_UINT(main250), R16_UINT/R8_UINT(nested1):1.
- RG8_UNORM(main1F0,nested2+60):3.
- RGBA8/16F: F.
- primary float format1A/R11G11B10:7 (dmaskF still covers it).
For these selected R/RG bindings use the **explicit typed format** from storage_formats. Parent compute must extend its current formatless-only admission to validate that exact SPIR-V format against actual view format; require its actual storage/extended-format capabilities rather than falsely requiring formatless-read features. Remaining default formatless bindings retain exact enabled read/write-without-format checks according to **emitted** reads/writes. Do not force a depth or Uint image through Float storage.

Main storage produced ranges become write-only (no manufactured preservation read); *real earlier source reads* keep initialization/dependency requirements. Nested first writes can establish their full physical channels without requiring old texels. An image layout transition/allocation is not an initialized range. Retain owner initialization for previous histories/packed reads until a valid preceding writer covers them.

## 3. Selected access manifest and compute admission

Adapter returns `SelectedTemporalProgram { lowered, source_identity, transform_identity, variant, required_bindings, original_to_native, accesses, format_proofs }`. These are design API names, not claims about existing compiled structs. `required_bindings` and accesses MUST derive from final emitted module AFTER pruning; queries count as descriptor uses even if no texel read. Do not simply filter metadata or excuse a missing resource while leaving an OpLoad/Query/Sample/Read/Write in the module.

Parent compute changes (owned t_58f7ef37, not edited here): consume this lowered/manifest as the same mounted ComputeProgram, retain canonical descriptor relocation (original ResourcePath is not a native binding number); build its set layout from the **selected** descriptor set and reject extra/missing/wrong-kind bindings. Current `storage_image_reads()` must inspect final SPIR-V, not assume all written images read. Extend `RequiredBinding` with immutable physical-format proof token and validate Uint/Float, effective STORAGE/SAMPLED usage, identity storage swizzle, exact mip/layer/rectangle and generation against atomic owner snapshots. Make numeric-class validation **aspect-aware**: combined D32_SFLOAT_S8_UINT (and other explicitly supported depth/stencil formats) STENCIL-only views read Comp::Uint, DEPTH-only views Comp::Float; current format_comp(format) omits this. Require stencil initialized coverage, not merely depth. Existing ImageFacts/ImageReadiness services remain authoritative; no alternate target registry. A `StorageWrite` proof may omit prior initialized-read coverage only when final selected module truly does not read it.

Immutable pipeline/cache identity includes actual archive/member+stage code digest, mounted effect/technique/relative recipe and stage metadata digest, current readiness-publication identity, transform version+fingerprint, canonical variant, exact final descriptors/numeric types/physical-format mask and workgroup/wave policy, device epoch/enabled feature set. Resource allocation generations belong to per-record binding/lease/readiness joins, not needlessly to immutable pipeline shape keys. Same-address mount/readiness or engine owner reuse must invalidate prior joins. No reference catalogue ordinal can stand in for live1.002 readiness. Publish a manifest SHA alongside immutable shader artifacts; do not cache by pass pointer or variant alone.

## 4. Native CPU/recorder API for temporal owner

Keep existing mutable PostFrame; extend its nested temporal state rather than a second frame ABI:

```
TemporalCpuPublication { owner_instance, view_identity, generation,
    raw_input176_with_provenance, persistent_A208, raw_jitter_publication,
    scheduler_indices, raw_sampler_policy_and_rows }
NestedBindingPublication { publication_key, equal_extent,
    display_pair, mismatch_scratch_pair_if_created, packed_pair,
    last_binder_state_for_26D6D186_and_29F86E98, // setupA OR outer2 OR PSML binding events
    initialized_ranges_and_segment_dependencies }
TemporalNativeSelection { title_mode, native_mode, source_pinned_variant,
    selected_main_effect, selected_nested_TAA2_effect, readiness }
```

A is generated using CONSTANT-A.md and current persistent native CPU owner bytes, B using nested/B208.tsv (fully initialized208), input176 using nested/input176.tsv (including raw flags/padding). A3C=0 does not erase the fourth input vector lane; it is not copied into A. Keep immutable208/208/240 FrameRing slices and flush noncoherent dirty ranges before submit. Jitter/filter state, sampler row policy, history sequence/modulus and callback parity are distinct CPU publications. Normal tail writes old_sequence%modulus then increments; copy-only does not.

The native normal sequence is recipe6→sampler refresh→setupA→recipe0→optional8+tuple swap→conditional nested1→normal sequence/result7. SetupA is NOT an extra compute dispatch. Native outer follows original copy-only-vs-normal branch then optional outer nested2 with B; it does not dispatch nested1 and2 unconditionally. Details, source/destination/history roles and exact predicates are in nested/DIAGNOSIS.md. Output result writes only56 of64 bytes; output7 is owner88 (fallback58 by consumer), not a newly invented eighth field or final present target.

Parent owns first-use resource owner integration: publish real resident/transient/nested/display leases and effective formats through existing REGULAR_TARGETS/primitive registries; create no parallel final-target registry. All1D0/1F0 writes require actual per-semantic **last-binder** generations even when input60!=1: setupA and outer2 both mutate slots3146/3150, and legacy PSML can also do so. Outer2 at mismatch rebinds the display pair, so the next no-setup resolve must retain that display binding, NOT reconstruct a mismatch-scratch selection from dimensions. A source-selected input60==1 helper also dereferences input68/80/98; require actual native publications before those operations, with named native missing-resource errors, not a null-pointer stock replay. On reset native Uint-read adapter removes stock-black-substituted integer reads, not all history reads. Exposure common reads remain currentj/opposite1-j with their own exact ranges, separate from input176+68.

## 5. Installer deltas — game-core boundary, no context mirror

1. Version-bind native temporal construction/reselect/resources from the real game-core seam; reference bodies02AFBFC0,062E8040,062E9890,029A0330,0386A0E0 define CPU values/ownership, not universal1.002 VAs. Preserve underlying non-renderer CPU initialization only where proven context-free; don't execute its renderer half.
2. Replace selected receiver vslot13 normal062EAE60 and vslot16 copy062ED320 at the existing native game-core owner dispatch, plus outer nested branches0384295E..42D51, using typed publications above. Do not install thunk-per-ISA/console-context replay or an all-pass metadata success stub.
3. Native settings/jitter events must preserve062ECF50/062EAB90 semantics and provide their persistent CPU fields to this recorder. Native sampler refresh forwards policy/rows to actual native sampler owner; old descriptor leases survive accepted segments.
4. Install existing callbackFD6B9B27/0626AB70 seam: exposure BYTE XOR unconditionally, native TAA bank event only with active owner and rawB3D2140==0. Normal dispatch/submit never substitutes for that event. Full teardown/reselect withdraws resident, packed/scratch and display owner publications at their own actual lifecycle, without confusing independently owned sets.
5. Chain integration consumes only complete required recorders; t_58f7ef37 remains owner of that integration and must not remove refusals/register success before real source-pinned shaders, resource initialization, selected bindings and encoding exist. This diagnosis does not call output sibling or T5 complete.

## 6. Implementation acceptance, no title/GPU needed for this prerequisite

Author regressions for all4 integer/optional combinations, entity on/off, current inputs on/off, reset packed-black; compare original source PCs/selected image-op sets and verify inactive descriptors/queries are absent. Assert same numeric encode/unpack instruction order, correct wave32 metadata, all original branch targets relocated, source mismatch refused, wrong variant/A rejected, physical R/RG store no ImageRead but partial RGBA preserves it, Uint vs Float and RGB9E5 alias roles checked. Include nested1/2 packed formats and exact workgroup geometry. Produce selected real-stage offline lowering/spirv-val receipts and immutable manifest hashes. Workers may author tests but must not execute tests/GPU/window/title/shared caches; isolated shader build/check/static spirv-val is sufficient at this stage. Parent runs authorized integrated regressions later.

## Official Vulkan basis (consulted source receipts in spec/)

Khronos Vulkan-Docs `descriptorsets.adoc`: without PARTIALLY_BOUND, statically-used slots must be populated; with it only dynamically-used slots, but the feature must actually be enabled. We choose **pruned descriptor specializations**, not an unnegotiated partially-bound/null-descriptor feature. `commonvalidity/draw_dispatch_common.adoc` VUID-format-07753 requires view numeric type to match OpTypeImage sampled type. `images.adoc` discards write components absent from the physical format, proving full-physical-channel elimination is safe. `resources.adoc` requires submitted image users complete before destruction; UNDEFINED is not initialized contents. `synchronization.adoc` distinguishes RAW/WAW memory dependencies from WAR execution dependencies. The docs HTML surface returned403; receipts use the official KhronosGroup source repository, not a third-party mirror. No spec rule makes a CPU callback or a generic Arc an initialization/completion receipt.
