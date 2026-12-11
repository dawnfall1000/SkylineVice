# Optional sampled-history proof correction

## Scope and fixed contract

Task `t_d6dd10b6`, based directly on released
`4de2ce6757dc806b6b8cafb3abfac487346a0d05` and its existing prerequisites.
Only `crates/sv-shader/src/temporal.rs`, its temporal tests and this evidence are changed.
No alternate mutable-format owner, recorder, installer or resource allocator is edited.

Finished consumer diagnosis supplied by `t_58f7ef37`: original main shader paths
`2640@E7C` and `2646@29DC` (`temporal_access_evidence/paths.tsv`) sample optional
history X as Float. The CPU normal path selects the existing opaque-black default
when effective copied input3D is nonzero (raw A64 nonzero). It need not be an
R8_UNORM view. The separately selected optional storage output230 still requires
an exact R8_UNORM physical format.

The correction takes the explicitly allowed universal proof route:

- Main USER2+0x50: `ViewFormatRequirement::SourceSelectedFloat`, `Comp::Float`,
  no storage format. The role string explicitly requires the actual selected
  real R8_UNORM bank history **or** reset existing opaque-black default owner lease.
- Main storage USER2+0x230: unchanged `Exact(StorageImageFormat::R8Unorm)`,
  typed physical storage format, Float, no additional preservation read.
- Main sampled150/190 and all other exact typed-format obligations stay unchanged.
- No fabricated black image, dummy descriptor, missing-binding relaxation or shader
  operation substitution is added by this correction.

`SourceSelectedFloat` is **not** arbitrary Float-compatible format admission.
The native recorder must match the source-selected real publication/owner lease,
actual format, numeric class, aspect, usage, range, generation, initialization,
accepted-segment dependencies and GPU lifetime on every record. Reset must retain
its **actual existing opaque-black default** owner, not a substitute. Live optional
history must retain the real selected R8 bank owner with its exact R8 view proof.
This adapter does not provide those resource proofs or claim reset acceptance.

## Exact parent-facing API/cache consequences

No signatures, public structs, enum variants or constructor arguments are added.
`adapt`, `TemporalBindingPublication::new`, `verify_variant` and `verify_bound_a`
keep their existing signatures. `FormatProof.effective_view` and `.role` change
only for main sampled50. `TRANSFORM` advances from `taa2-original-cfg-typed-v1`
to `taa2-original-cfg-typed-v2`, invalidating old cache identities. The changed
required manifest also participates in the cache hash.

`packed_history_black` remains an **entity-packed shader specialization** field,
not the optional sampled-history reset selector. Entity disabling deliberately
canonicalizes it away. Therefore entity-disabled reset/live with optional history
can still share the v2 module, selected required manifest and pipeline cache key.
The recorder must use **fresh raw A64 / the actual CPU selection publication**,
not `variant().packed_history_black` or cached `constant_a()`, to prove optional
sampled50's current owner. This proof must be refreshed even on a cache hit.

The exact original A208 bytes remain in each uncached selected result.
`verify_bound_a` rejects a different raw A snapshot; `verify_variant` allows a
fresh same-shape A only with its matching CPU publication and existing packed
route proof. Neither function proves optional sampled50's selected resource.
Two different nonzero A64 values have the same shader shape/cache identity but
retain distinct exact A snapshots and publication digests. Entity-enabled
reset/live still produce different packed-history modules/keys as before.

## Authored regressions (not executed)

1. Unit `temporal::tests::optional_sampled_history_is_source_selected_but_storage_stays_exact_r8`:
   both main recipes, sampled50 Float/source-selected/no storage format and explicit
   exact-owner role, storage230 exact typed R8_UNORM.
2. Ignored real-source integration
   `temporal_optional_reset_preserves_raw_a_and_entity_dependent_cache_identity`:
   both 2640 and2646, optional enabled, entity disabled/enabled, live/reset, nonboolean
   raw A64 values0x80000000/13, raw A60=17, exact A208 preservation, publication
   mismatch refusal, exact-upload refusal and canonical cache/module identity
   consequences. No shader payload is distributed.

Parent-run commands, only when authorized:

```text
cargo test -p sv-shader temporal::tests::optional_sampled_history_is_source_selected_but_storage_stays_exact_r8 -- --exact
set SV_TEMPORAL_STAGE_DIR=D:/.../in-complete
cargo test -p sv-shader --features fxdb --test temporal_access temporal_optional_reset_preserves_raw_a_and_entity_dependent_cache_identity -- --ignored --exact
```

## Actual verification and limits

Private target:
`D:/SkylineVice/.worktrees/t_d6dd10b6/target/optional-history-correction/build`.
Default/fxdb all-target `cargo check` and fxdb library `cargo build` succeeded
with `--offline -j 2`; tests were typechecked, not executed. Exact commands,
canonical source hashes and retained actual logs are in
`optional-history-correction/receipt.json` and adjacent logs.
`rustfmt --check` on the two edited Rust files and `git diff --check` succeeded.

Independent opposite-family bounded source review (Reviewer-Claude) found no
P1/P2 issues in the correction or new regression assertions. Review was read-only;
no test/GPU/window/title execution. Two nonblocking observations concerned doc
specificity and an intentionally explicit canonicalization assertion; neither
changes the contract.

The original v1 44-module offline validator/access receipts are retained as
historical evidence, not relabeled as v2 results. No v2 shader lowering, SPIR-V
validation, interpreter, test, GPU/window/title or shared-cache run was performed.
The runtime change is proof metadata/cache version only; shader specialization
and lowering operations are unchanged. Parent `t_58f7ef37` owns actual recorder
admission and integration acceptance.
