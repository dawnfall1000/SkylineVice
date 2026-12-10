# Boundary coverage census (2026-12-10)

Why: boots r410..r435 fell back into crash-by-crash discovery (each boot stopped at the next
renderer function still reached with the null renderer context `[fs:0]-0x28`). This census makes
the remaining stops visible statically, before a boot. Rule (AGENTS.md "Boot gate"): every
UNCOVERED edge on the milestone path gets an owner in one batch before the next boot.

## Inputs and tool

- `tools/census/boundary_coverage.py` joins `docs/engine/renderer-boundary/boundary_edges.tsv`
  (5,116 game-core -> renderer call sites into 462 entries) with the byte diff of the staged PE
  (`target/stage/retail.exe`) against the converted stock PE. Status per edge: caller-native-job,
  caller-entry-cut, site-arm, callee-entry-cut, UNCOVERED.
- Result at integ/r267 after r435b: 1,133 caller-native-job, 1,018 caller-entry-cut, 478
  callee-entry-cut, 73 site-arm, **2,414 UNCOVERED** into **274** renderer entry points.
  Largest: ReleaseRetailBufferRoot 00C95770 (847 sites), ReleaseTextureBackingReference 00C87990
  (337), RecordResourceAccessBookkeeping 0023F890 (194), BindWeatheringVariantRenderConfig
  0633D990 (64), 002CDFE0 (63), CreateRetailTextureBacking 01BCBCD0 (44),
  PrepareGeometryMeshletDispatch 00312A10 (38).
- Limitation: only the first 5 bytes of caller/site/callee are compared, so an entry whose console
  half is cut inside its body reads UNCOVERED; the fan-out records that as `covered_inside`.

## Fan-out (17 read-only agents, shared brief `BRIEF.md`)

Chunks by callee subsystem (`chunks/<chunk>.tsv` + `.md`): lifecycle-bufferroot,
lifecycle-texbacking, lifecycle-other, resource-access, plumbing-a, plumbing-b-1/2, phase-job-1/2,
draw-dispatch, state-targets, binds-1/2, constants, technique-pass, unknown, plus `indirect`
(callbacks, stock-run job bodies, vtable slots, not in boundary_edges.tsv).

`join.tsv` = all returned rows with a `chunk` column (columns: callee, callee_name, edges,
covered_inside, reached, stock_effect, title_stores, native_action, cut, files_to_touch,
confidence, evidence).

Returned so far: 15 of 17 chunks + indirect (plumbing-a and state-targets were still running when
this was written; add them to `chunks/` and rerun the join when they land). Rows: 681.
native_action counts: cpu-replay 259, new-owner 187, existing-owner 113, stock-ok 75,
skip-logonce 18, other/needs-read 29.

## Next step (not started)

1. Fold `covered_inside` and `stock-ok` back into `boundary_coverage.py` (so the census stops
   reporting them) and rerun it on the next staged PE.
2. Group the `cpu-replay`, `existing-owner` and `new-owner` rows by `files_to_touch` into disjoint
   worker tasks (one per entry-point family), dispatch them in one wide batch, integrate, rerun the
   census, then boot once.

## Related branch state

- `r436/altout` (S8 alternate-output callback 05308C40 native owner, offscreen UI + composite)
  merged into integ/r267 unbuilt and unbooted; its handoff is `target/wk-r436-altout/handoff.md`.

### r436/altout round 2 (a05f27bb, merged)

UI-only frame route draws offscreen (mode 0: regular colour/depth targets; mode 1: scene colour
[0BF1A5C0] + the callback's depth) cleared to [AFAD5D8], then the regular composite copies it to
the primary. 011EE4D0 stores replayed at K5 (C353120=0, A96CC44=1, per-context float rows +0x0/+0xC
via shared `set_frame_context_float`). Open: mode 0 after the handoff drain has no offscreen target
(named refusal at K2); a non-empty deferred quad bank (06E38DB0, no native owner) is logged and
skipped. Handoff: target/wk-r436-altout/handoff.md.
