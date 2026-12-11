# Selected post shader checkpoint — t_005990f5

**INCOMPLETE task, usable implementation checkpoint.** Selected masked directional Blur PS27
remains a proved static dependency, now owned by `t_e41483b0 -> t_005990f5 -> t_82a5ac51`.
Do not release the output recorder on the basis of the catalogue pass count.
Additional diagnosed shared typed-format/physical-channel work (CS935 R32Float full-X
no-preservation-read plus temporal UINT/R/RG contracts) is now assigned to the sole
reflect/mem implementation owner `t_34e77a6e -> t_005990f5`. It starts the code checkpoint
and runs independently of the PS27 source-proof dependency. Existing `comp_hints` and
`storage_formats` remain the common API; source-pinned temporal branch/reset adapters
are separate ownership. This checkpoint does not pretend that new primitive has landed.
Native ClipDistance feature negotiation/admission was independently delivered as
`8508134b486ad2c7d048f7468d11085f88039bcc` by `t_76e9c8be -> t_82a5ac51`.
The output owner must integrate its explicit consumer admission delta; this shader
checkpoint does not edit the native base or install that separate patch.

## Revision and evidence scope

Clean base `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; diagnostic
`55a2471e85b2b4bf23342563a48fa7cd4be1e754` imported as `40ac1a54`.
Implementation changes are shared shader code only, plus the single workspace lockfile
entry required by the shader's SHA256 dependency. No post recorder, frame contract,
compositor, installer or legacy context mirror changed.

Actual local `F:/GTAVIPS5/shaders.rpf` stages were extracted again. All source/header/container
identities are in `source-identities.tsv`; the archive/member version is the diagnostic's
1.0 reference, **not** an attestation of live 1.002 mount readiness. The current native
consumer must match current mounted bytes/headers/effect selection; ordinal equality alone
is not an identity proof. Actual ELF was reread and decoded by the existing read-only
recover tool: SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`;
`elf-receipt.json` reproduces all 31 original ranges, including blur's whole span hash
`1401771855dff7ed3e2235ab57f79624aadfe462c20a730f56de507732466db1`.
No database was modified and no shader payload/SPIR-V is committed.

## Closed inherited-mask seam: original predicate, not a dummy mask

The CPU writer at ELF `062A358F` decrements RBX before `062A35D2` writes EBX into
per-level constant+8. The record is uploaded as 64 bytes at `062A360A`, through owner+1B4,
semantic **39C1323B**. Synthesis has level `k-1`. Thus first=0/end=1 uploads level=0.

Actual PS44 and PS46 agree on the prefix:

| ISA PC | Meaning |
|---|---|
| 08 | load pointer USER0+88 into s2:s3 |
| 14 | load level word from [s2:s3]+8 into s24 (PS44) / s28 (PS46) |
| 28 | SCC := level != 0 |
| 50 | if SCC=0, jump to 6C |
| 54 | load inherited-mask descriptor USER0+20 |
| 60 | sample that inherited mask, explicit LOD zero |
| 68 | jump to join114 (PS44) /190 (PS46) |
| 6C..join | original mask/entity calculation from different source slots |

USER0+20 maps to **ACE3726D**, owner+1AC, in the diagnostic side-record join.
The original never fetches/samples it at level zero. Generic predication emitted the
sample unconditionally before selecting its result. A prior initialized inherited image
is therefore neither required by the original level-zero operation nor a justification
for binding a black image.

`post_mask::lower_mask_pyramid` specializes the original uniform branch **before**
reflection/lowering, accepting only the two complete source SHA256 values and code sizes:

- PS44, 1072B: `675c18d6181b6afa22fb43a64a40fb37bbe96619297ce63e1e9f7318b3063137`
- PS46, 1184B: `89d81b987b05350a70099b6b9dbe225994d8b0ac4482c082839bbd993d281630`

Transform `retail-blur-mask-pyramid-level-v1`: level zero replaces `[50,6C)` with
whole DWORD NOPs. Nonzero replaces `[50,54)` and `[68,join)` with NOPs, preserving
the taken descriptor load/sample. Byte length and all surviving instruction PCs/branch
displacements remain unchanged. No mask value, lane test, colour value or branch selection
is invented. The original level word remains live for subsequent numerical calculations.
Both zero and nonzero variants are validated; nonzero still requires its initialized
same-generation inherited-mask producer/lease, as recovered in diagnosis/blur.md.
Specifically, the last synthesis iteration skips rebinding even when first>0; it
inherits the analysis binding (one iteration) or prior synthesis binding (multiple
iterations). The additional skip flag at062A33D0..33DF must also preserve the actual
previous binding/lease. A nonzero shader level is not evidence that this iteration
published ACE3726D.

### Exact specialized descriptor/resource sets

All paths below are the original source paths; emitted set0 bindings are in
`variant-descriptors.tsv` and operation-level read/query sites in `variant-accesses.tsv`.
All emitted image and buffer accesses here are reads/query, not writes. The render target
is an independent colour attachment, not one of these shader descriptors.

| Variant | Exact buffers | Exact sampled images | Baked sampler |
|---|---|---|---|
| PS44, level=0 | USER0[88]+0 (level64B), USER0[80]+0 (owner160B) | USER0+0, USER0+60 | `[146,16773120,105906176,0]` |
| PS46, level=0 | same | USER0+0, USER0+40, USER0+60 | same |
| PS44/46, level!=0 | USER0[88]+0 | USER0+20, USER0+60 | same |

There is **no** USER0+20 descriptor or image operation in either level-zero module.
The plain non-specialized module still has it and is not an admissible replacement for
this missing-binding case. Logical semantic binding tables alone cannot provide liveness.

## Selected lowering results and exact consumer adapter

| Named required stage | CPU result | Required consumer condition |
|---|---|---|
| Blur VS3 | baseline pass | actual paired header/readiness/fixed-state contract |
| Blur PS26 config7 | pass | fragment quad-control + maximal-reconvergence enabled |
| Blur PS27 config8 | **FAIL** | partial-EXEC derivative source proof t_e41483b0 |
| Blur PS30 config2 | pass | fragment quad-control + maximal-reconvergence enabled |
| Blur PS31 config11 | pass | fragment quad-control + maximal-reconvergence enabled |
| footage VS322 Normal rel0 | pass after shared clip IO fix | enabled shaderClipDistance, array length2 within device limit |
| footage PS423 Normal rel0 | pass | actual single-sample rasterization; runtime sampler array/count resources |
| Blur PS44/46 | pass; specialized zero/nonzero modules also pass | use level adapter below, not generic reflection for level0 |

The options were already implemented in the coherent transformer:
`Options { fragment_quad_control: true, single_sample_adjust_ballot: true, ..Default::default() }`.
This checkpoint enables them only in the CPU evidence tool, **not** globally in production.
The quad variants' existing EXEC planner must prove the complete program (including saved
mask use and quad coordinate initialization). Their projected masks never become numeric
Wave64 words; scheduling is quad-converged and parked lanes retain their last values.
Do not suppress the PS27 failure or force an unproved lane-local mode. Successful
SPIR-V validation does not establish hardware rendering equivalence.
The six mask-specialization modules use default options (both flags false) and need
neither extension contract. Options are still part of the ordinary immutable pipeline key.

The pure clip fix derives POS1/POS2 meaning from PA_CL_VS_OUT_CNTL rather than the ordinal.
Actual VS322 has register0x207=0x400003, EXP at150 target13/mask3, source v13/v14: two pure
clip distances. `io_clip.rs` emits `float[2]` BuiltIn ClipDistance and capability32,
preserves Position/PARAM, and refuses sideband/cull/absent component ambiguity.
Admission additionally proves a straight-line body after the verified NGG prologue,
with no control flow or potential EXEC writes and both Position/clip exports before
the first endpgm. It does not confuse export presence with per-lane coverage.
Upper-only CCDIST1 layouts (whose vectors are densely packed) are explicitly unsupported,
not incorrectly routed to POS2. Mixed clip/cull metadata is rejected even without a clip export.
`Lowered::requires_clip_distance()` exposes the device requirement; current coherent
vk_device.rs806..824 does not enable this core feature, hence the linked native-base task.

Native masked-pyramid adapter call:

```rust
let variant = sv_shader::post_mask::lower_mask_pyramid(
    &mounted_pixel_input, &actual_level_record_64b, &options, &reflection_options,
)?;
// Use variant.lowered descriptors, not the generic stage's descriptor set.
// Upload variant.level_record() to MaskPyramidLowered::level_constant_path().
variant.verify_bound_record(actual_uploaded_bytes)?;
// Reusing the immutable shader/pipeline for another draw needs no recompile:
variant.identity.verify_level_record(fresh_actual_uploaded_bytes)?;
// Separately compare the fresh upload to that draw's fresh CPU producer snapshot.
// Cache pipeline by variant.identity AND ordinary mounted header/pair/options/format/device
// identity; pin the actual constant slice, sampled views/sampler leases and recording lifetime.
```

The specialization result stores an immutable record snapshot. A numerical update needs
`VariantIdentity::verify_level_record` (64B and the same zero/nonzero predicate), not a new
lowering or equality to the old draw's record. Exact uploaded-byte equality is a separate
recorder-side assertion against that draw's producer snapshot. Include transform version,
source/transformed SHA256 and zero/nonzero predicate
in pipeline identity. Distinct specialization descriptor layouts must not reuse the generic
binding numbers. Keep source generation, current mounted catalogue and submission completion
in the existing native frame contract; this helper does not create resources, leases or
initialization evidence. Use the same compiled stage features for pixel/vertex pair linkage.

## Remaining selected dependency: PS27, not its first compare

With both options PS27 fails at the deeper proof: sample_a at **1D0** uses coordinate
v6/v7 with no full-quad seed. Actual source WQM40; outer cmpxF0 narrows; complementary
EXEC114 selects the loop arm. v6 first writes148/17C under that narrowed EXEC; v7 first
writes1C8 inside the loop; cmpx1B0 can retire lanes. No WQM expansion precedes sample1D0.
An outer-bypassed neighbour has never-written coordinates; an already participating retired
neighbour retains its last coordinates. Recomputing both from the current tap, zero-seeding,
fixed LOD or blindly hoisting Grad(v4,v5) changes that distinction.
`exec/plan.rs`'s refusal is retained. The specialist must recover derivative source pairing,
inactive/unwritten VGPR guarantees and PS5 `_a` adjustment semantics before prescribing a
native adapter. A 64-lane subgroup alone is not a proof or a supply of missing register values.

## Reproduction and truthful counts

From this worktree, all native path environment values must be Windows absolute paths:

```text
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/extract_stages.py F:/GTAVIPS5/shaders.rpf target/post-diagnosis/in-complete
python crates/sv-shader/evidence/selected-post/reproduce.py --manifest target/post-diagnosis/in-complete/manifest.tsv --out target/selected-post-checkpoint --build-dir target/analysis-build --spirv-val D:/VulkanSDK/1.4.363.1/Bin/spirv-val.exe
```

Observed reproduction exits **2**, deliberately, because required PS27 fails. It builds and
compiles test targets, runs ordinary transformer binaries, invokes static spirv-val, inventories
actual emitted descriptor operations and writes `receipt.json`. It never executes tests,
interpreter, GPU, windows or title. Authored level0/1/4 constant records exercise the static
specialization interface; they are explicitly **not captured title state** or content witnesses.

- 522 unique catalogue stages attempted: 499 lower+spirv-val passes, 23 explicit failures.
- 879 stage-use joins updated in this directory's `stage-contracts.tsv`; the original diagnosis
  data remain unchanged and are superseded here only for lowering outcomes/access variants.
- 501 base modules (499 stages plus two existing paired EntityMask variants), 3324 descriptor rows.
- Eight named required stages checked: seven passes, one PS27 failure. This does not turn the
  remaining catalogue's unselected failures into selected-frame obligations.
- Six specialization validation modules (PS44/46 × level0/1/4), 27 descriptor-operation rows.
- Source and generated-module hashes, validator identity, exact commands and exit statuses are
  published. Payloads remain under private ignored target directories.

Separate default-options control (`default-control.json`, `default-lower-report.tsv`):
354/522 lower+spirv-val passes and168 explicit failures, zero prior pass-to-fail transitions.
All325 prior descriptor-bearing module hashes available in the original diagnosis are
byte-identical; that hash comparison does not claim coverage of descriptor-free modules.
The opt-in run has158 more passing stages than the original341-stage baseline. Reproduce
the default control with the same privately built lower_all binary and manifest/validator,
omitting `--fragment-quad-control` and `--single-sample-adjust` and choosing a fresh output
directory. A successful lower_all exit still requires inspecting its TSV outcomes.

Authored regressions were **not run**. Parent commands: `cargo test -p sv-shader --lib io::clip`,
`cargo test -p sv-shader --lib post_mask`, and the ignored local-source regression with
`SV_POST_STAGE_DIR` pointing at the extracted manifest directory. Parent must check exact
execution counts when it runs them; this worker only performed `cargo check --lib --tests`.

### Validation boundary exception

The parent used only its private `target/analysis-build` for accepted receipts. One delegated
IO worker reported commands targeting **D:/SkylineVice/target/io-build**, contrary to the
private-cache instruction; those commands are not accepted as task validation and their
results were replaced by the parent's actual private build/check/lower/spirv-val run. No
shared-cache isolation claim is made for that delegated attempt. Neither agent ran tests or
a GPU/window/title. No attempt was made to remove any external cache files.
