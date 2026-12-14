# Boundary coverage census

Use the [current coverage workflow](../../howto/shader-coverage.md) before verification boots. Uncovered sites guide investigation. Dispatcher interception alone earns no coverage. The historical results below used earlier rules.

## December 14 checkpoint

**54.65% static coverage** on PS5 retail 1.00. The world72zwide census covered 2,796 of 5,116 sites. The 2,320 remaining sites reach 416 entry points. The executable was unchanged from world72zmember. Seven verified native replacements accounted for the additional 80 sites. Another 26 previously covered sites changed attribution to the caller.

| Static evidence | Sites |
| --- | ---: |
| Whole callee entry | 1,148 |
| Whole caller entry | 62 |
| Direct site arm | 116 |
| Verified internal cuts | 1,425 |
| Reviewed stock CPU or guarded paths | 45 |
| Uncovered | 2,320 |

The [site review](r54wide-sites.tsv) contains the original 2,400 gaps, partitioned into 509 MainView, 453 temporal and 1,438 other sites. Owner candidates and review classifications are static leads. Use the final census column for coverage. The [inline slot scan](r54wide-slots.tsv) records the 283 remaining release sites. Blank fields mean unresolved. The [engine notes](world62.md#alternate-transforms-and-renderer-entry-audit) explain the slot analysis, transform selection and outstanding cascade work.

The last normal boot recorded 191, 107, 507 and 247 shadow draws. Five skipped slice 2 proxies prevented a complete depth receipt for MV-08 row 36. No GPU completion or visible world frame was established. The later parent and inline transform paths have focused test coverage only. The strict archive and contract checks used the existing boot window. The historical observer fixture was absent. The current PE retains the original 05309A50 prologue and the census awards it no whole-caller credit.

The PS5 [annotation table](r54wide-names.tsv) and [fresh IDA readback](r54wide-verify.tsv) cover 23 addresses. Nineteen names changed. Four entries keep existing names or use comments, including the slot inside the data item at 0D42B1B8. The private and canonical database files differed in binary hash. Their annotation reports matched byte for byte, and all 23 reopened names and comment pairs passed. No Scarlett findings changed.

| Input | SHA-256 |
| --- | --- |
| Original PS5 ELF | `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` |
| Staged PE | `1470de42d4304ba06b886f92830e52cc755ad138a582cb188af36bbc83c5d3d7` |
| Prior PS5 IDA | `8984b41957c0f475decb79c1da377863ddac6302a47646d16519a2cf8bce0f33` |
| Reopened PS5 IDA | `a67dc8c78d1facdd389de748613ff461c950eef59b806f7707e3750bf903e009` |

## Historical baseline (2026-12-10)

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

All 17 chunks returned (2026-12-10). `join.tsv`: 711 rows = 274 direct callees (one row per
renderer entry point from `boundary_edges.tsv`) + 437 indirect (callbacks, vtable slots, job
bodies). Direct callees by native_action: new-owner 142, existing-owner 63, cpu-replay 44,
skip-logonce 23, not-renderer 2. Indirect rows are heuristic (field counts, `[I]`, low confidence):
cpu-replay 227, stock-ok 75, new-owner 61, existing-owner 57, skip-logonce 15, needs-read 2.

### Key findings (per chunk `.md` for evidence)

- **Census candidates (not blanket exemptions):** ReleaseRetailBufferRoot 00C95770 (847
  edges, console arm cut at 00C957FA), ReleaseTextureBackingReference 00C87990 (337, cut at
  00C87A17), NullVirtual_ret 000012D0 (29, `ret`), and 0323F010 / 059AB4B0
  (allocator TLS, not renderer context) have conservative rules below. CreateRetailTextureBacking
  01BCBCD0 needs its residual existing-object arm cut as well as entry+8. The earlier claimed
  coverage of 0633D990 is rejected: its stock tail still needs the absent context. The 25
  phase-job-2 CPU candidates need exact guard spans before they can be exempted.
- **Real gaps reached in world today** (stock-run code with no cut): the fade overlay 0113EB20,
  RenderRetailStartupCallback 05309A50 (0 patched bytes), RunHairKeyBankTransferCallback 06F684C0,
  the stock terrain job (06445EB0 feedback clear, 036640F0), the stock decal job (010D8140,
  08542770, 085425C0), camera activation (040A7040, 002EB080 active-camera arm), exposure compute
  01FED3A0, sub_1209E40 (the uncut rotating-row wrapper: give it the r422 skip policy),
  08D55630 (menu lifecycle 4), 002F20C0 inline console-storage arm (third copy of the arm cut in
  00C95770/00C87990), resource-access declarations 0023F890 / 00240C50 (declare_engine adapter).
- **One owner per family** (state-targets W1): SelectRenderPhaseColorTargets 011EBD40,
  SelectRenderPhaseDepthTarget 011EB9D0, push/pop 0648E6C0 / 011DA9C0 as one entry-cut family on a
  native thread render state (40 edges); a generic compute-item dispatch owner for 08542770,
  082043C0, 063EE530, 02499A20 (plumbing-b-2 T3); a drawable draw-list job owner
  (06345080/06345A20/06344070, phase-job-2).
- **Not reached today** (behind skipped job bodies / native dispatcher): the S4 model path
  (002E8490, 003324B0, 02601860, 040094A0 (TLS shim at entry: no entry cut), 084E2CB0, 085277B0,
  0638A060), jobs 13/65, technique-pass from MainView rows.
- Each chunk `.md` lists disjoint worker tasks and open questions with the static fact that
  closes them.

## Conservative census rules (t_caed1e2e)

`covered.tsv` is the reviewed allowlist, not a list of claimed successes. Columns:
`callee`, `class`, `reason`, `evidence_site`, `patched_sites`, `stock_spans`.

- `covered-inside`: **every** semicolon-separated ELF VA in `patched_sites` must have a
  new staged E9 cut, differing from the full five-byte baseline window. Existing converter
  E9 shims, retargeted baseline E9s, short/missing windows and traps do not qualify. Only
  reviewed console-arm sites belong here; a random changed reader is not isolation evidence.
- `stock-ok`: source-proved non-renderer CPU function. Optional `stock_spans` fingerprints
  must match both images. 000012D0 is actually `c3` at entry in both PEs; the census row's
  `31 c0 c3` begins at +1, so no return-zero behavior is claimed for 000012D0.
- `stock-guard`: requires exact reviewed guard spans in `stock_spans`, encoded as
  `ELFVA:hexbytes` separated by semicolons. Every span must match baseline and stage.
  This is evidence preservation, not automatic CFG proof; the reviewer must establish that
  the complete inline console half is guarded. Renderer callees remain separate edges.
- `pending`: grants no coverage. 011DE090 and 0633D990 retain their context-dependent stock
  bodies. The 25 phase-job-2 CPU candidates also remain pending: the supplied rows name
  only generic `if(ctx)` conditions and pseudo-C files, not exact guard instruction spans.
  The director authorized promotion only with exact per-callee guards; none were invented.

The 01BCBCD0 predicate requires **both** 01BCBCD8 and residual 01BCBD6D. 040D4180 requires
040D425A plus the registry owner. 002F20C0 requires 002F2164 plus 002F2630. They will flip
once the t_310ebed0 changes are integrated **and staged**, not merely committed.
Coverage means console/context isolation, not successful resource lifetime or rendered output.
The original caller/job/site/entry statuses keep precedence. Indirect edges remain outside this tool.

GPU-free rerun on the existing shared `target/stage/retail.exe` (not rebuilt here):
**1,198 UNCOVERED edges / 269 callees**, down from 2,414 / 274. The new rules account for
1,184 inside-cut edges (847 buffer-root + 337 texture-ref) and 32 stock-ok edges.
All 5,116 input edges reconcile. `uncovered.tsv` is the committed remaining list;
`census-summary.txt` contains exact input SHA-256s, rejected rules and status counts.
No title boot, GPU fixture, staging write or runtime modification was performed.

Reproduce from the integrated branch:

```sh
unset PYTHONPATH PYTHONHOME
py -3.12 -B tools/census/test_boundary_coverage.py
py -3.12 -B tools/census/boundary_coverage.py D:/SkylineVice/target/ps5-boot-current/retail.exe D:/SkylineVice/target/stage/retail.exe > docs/engine/boundary-coverage/uncovered.tsv 2> docs/engine/boundary-coverage/census-summary.txt
```

## Next step

1. Supply reviewed exact guard instruction spans before promoting phase-job-2 candidates;
   keep them UNCOVERED until then. Integrate and stage all diagnosed owner cards, then rerun.
2. Group the remaining `cpu-replay`, `existing-owner` and `new-owner` rows by `files_to_touch`
   into disjoint worker tasks (one per entry-point family). The director reviews and boots the
   integrated batch; this census change alone does not clear the boot gate.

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
