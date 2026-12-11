# Independent source review and disposition (checkpoint, not task completion)

Reviewers were read-only and ran no build/tests/GPU/title. IO author was Claude;
IO review was Codex. Mask author was Codex; mask review was Claude.

## IO findings addressed

1. Upper-only CCDIST1 is densely placed, so the initial fixed POS2 mapping was wrong.
   The adapter now explicitly refuses upper-only layouts until that layout has its own
   implementation. This is native shader correctness admission, not a stock CPU guard.
   Selected VS322 uses CCDIST0 and is unaffected.
2. Export presence is not per-lane coverage: unreachable/skipped/narrowed-EXEC clip exports
   could previously pass. The new conservative proof accepts a straight-line body only,
   after the independently proved NGG prologue, with no branches/calls/potential EXEC writes,
   both Position and all enabled clip vectors before the first endpgm. It makes no arbitrary
   CFG coverage claim. Conditional and wide destinations are considered, not just the
   under-approximate full-write set in regs::access.
3. Mixed clip/cull layout errors are propagated even if there is no clip export to reach
   export_clip. New authored regressions cover these cases and were compiled, not executed.

## Mask findings addressed or bounded

- NOP spans, complete source hashes, branch displacements, uniform predicate provenance,
  post-join register uses and exact emitted resource sets were independently checked.
  No incorrect specialization span was found.
- Added `VariantIdentity::verify_level_record` so cached zero/nonzero pipelines admit fresh
  numerical records without re-lowering. This checks 64B and the original uniform predicate.
  `MaskPyramidLowered::verify_bound_record` remains the exact original-draw snapshot/upload
  check; a fresh draw must compare its upload to its own fresh producer snapshot.
- Full PS27 planner failure is now retained in `ps27-exec-proof.txt` and receipt.json;
  the batch report's 200-character first-compare diagnostic is not presented as the full reason.
- Documented that mask specializations use default options, unlike the opt-in catalogue run.
- Documented the last-iteration inherited binding for nonzero levels and its lease obligation.
- One review suggestion that the level record tail must be uninitialized was rejected from
  the complete loop flow: analysis and synthesis use the same signed first/end comparison
  (ELF062A2EF0 and062A33AD). Synthesis can execute only after at least one analysis iteration;
  analysis stores record+18..3F at062A31F7..3226 before the synthesis upload. This is already
  proved in diagnosis/blur.md:95. The isolated synthesis block doesn't establish the reaching
  stores, but neither does its lack of tail stores invalidate those earlier stores. Native
  producers must initialize all 64 bytes according to that recipe, never copy unknown stack data.

After changes, the parent reran the actual private build, test-target compilation and CPU
lowering/spirv-val receipt. All 499 prior successful catalogue stages and all six mask variants
still pass; PS27 remains refused. This is a checkpoint source review with findings addressed,
not a claim that the entire selected output chain, future PS27 adapter, or GPU behavior is approved.

## Cache boundary exception

An earlier IO delegate reported a check target outside this private worktree. Parent rejected
that result as task validation and performed its own actual private build/check/lower/spirv-val.
See README.md. No tests/GPU/window/title were run by any worker in this checkpoint.
