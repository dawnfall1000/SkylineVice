# Exact temporal Float DEPTH-aspect proof correction (v3)

Task `t_c128a55f`, direct base `91750afe92ea00945143eff9b11df45d28f7ea56`
(includes `4de2ce67` and its selective prerequisites). Scope: only temporal adapter,
temporal regressions and temporal evidence. No shared-format owner, compute consumer,
resource owner, recorder or installer is edited.

## Finished diagnosis and exact change

The supplied original-source diagnosis is
`crates/skylinevice-arena-host/src/post/native_post/temporal_access_evidence/paths.tsv`.
The exact relevant original rows are copied to `depth-aspect-correction/source-paths.tsv`;
its receipt pins canonical Git blob hashes for the complete original evidence and this slice.

| Recipe / stage | ResourcePath | Actual source role | New effective-view proof |
|---|---|---|---|
| Main resolve2640 / upscale2646 | USER[2]+0x70 | input176+08 / BF1A428 depth wrapper | `DepthAspectFloat` |
| Prepare2644 (relative6) | USER[2]+0x20 | same selected depth producer | `DepthAspectFloat` |

Both paths remain sampled `Comp::Float`, no storage-format override and emitted
OpTypeImage format `Unknown` (0). The new enum variant requires **DEPTH only**, not
COLOR, STENCIL or combined DEPTH|STENCIL, with the actual source-selected owner,
format, subresource, generation, initialization, accepted dependencies and GPU lifetime.
Combined depth/stencil backing format alone is not proof of the selected aspect.

The native consumer `t_58f7ef37` owns the matching `compute.rs` arm and actual source-owner
join. This adapter does not weaken the consumer's existing generic numeric/aspect checks,
accept arbitrary Float images, mint initialization evidence or replace the owner.

Unchanged:
- Main USER0+C0 / USER2+10: `StencilAspectUint`, Uint, STENCIL-only.
- Optional main sampled50: `SourceSelectedFloat` with actual real-R8 bank vs reset
  existing opaque-black owner obligation from **fresh raw A64 every record**.
- Optional storage230: exact typed R8_UNORM. No relaxation for generic partial stores.
- Same offsets in pack/unpack/sharpen do not become depth proofs.
- Original source admission, CFG specialization, bytes/arithmetic, numeric hints,
  storage emission, A208 identity and all published function signatures remain unchanged.

## API and cache identity

One new public enum variant: `ViewFormatRequirement::DepthAspectFloat`.
Consumers with exhaustive matches must add its exact depth-only Float arm.
No signature or public struct-field changes.

`TRANSFORM` advances v2 -> `taa2-original-cfg-typed-v3`. All cache identities include
that string; selected required manifests for the three affected stage/path pairs also
change. Historical v1 44-module lowering/validator receipts and v2 optional-history
compile receipts remain historical, not reissued as v3 validation.

## Authored regressions — typechecked, NOT executed

1. Unit `temporal::tests::depth_aspect_float_is_exact_to_prepare_and_main_paths`:
   checks all six recipe kinds across depth/stencil/neighbor offsets; exact positive
   and negative depth classification, proof fields, explicit role and Uint stencil split.
2. Ignored real-source
   `temporal_all_six_recipes_join_exact_depth_and_stencil_proofs`: six exact source
   wrappers, twenty canonical variants each for2640/2646 plus four siblings (44 total).
   Joins depth/stencil proofs to actual required descriptors, actual emitted accesses and
   original-to-native remaps; checks numeric class, sampled/no-write behavior, parsed
   emitted image format and no storage override. Requires exact per-stage depth/stencil
   counts; pack/unpack/sharpen must have zero depth proofs. Optional sampled/storage
   proof fields are checked when live. Payloads are not distributed.

Authorized parent-run commands (not executed here):

```text
cargo test -p sv-shader temporal::tests::depth_aspect_float_is_exact_to_prepare_and_main_paths -- --exact
set SV_TEMPORAL_STAGE_DIR=D:/.../in-complete
cargo test -p sv-shader --features fxdb --test temporal_access temporal_all_six_recipes_join_exact_depth_and_stencil_proofs -- --ignored --exact
```

## Actual verification and limits

Private absolute target:
`D:/SkylineVice/.worktrees/t_c128a55f/target/depth-aspect-correction/build`.
Default/fxdb all-target `cargo check` and fxdb `cargo build --lib` succeeded offline
with `-j 2`; tests were typechecked, not run. Exact commands, actual logs and canonical
source hashes: `depth-aspect-correction/receipt.json` and adjacent logs.

Independent opposite-family bounded source review (Reviewer-Claude): no P1/P2.
The review checked exact recipe/path limits, stencil/optional-history preservation and
nonvacuous actual-source regression joins. Its README v2-current wording observation
was corrected in the v3 evidence index. Review did not execute builds or tests.

No tests, v3 lowering/spirv-val, interpreter, GPU/window/title or shared cache execution.
No normal temporal recorder/runtime/T5 acceptance claimed. Consumer integration and
execution of the authored regressions remain with `t_58f7ef37` and its validation lanes.
