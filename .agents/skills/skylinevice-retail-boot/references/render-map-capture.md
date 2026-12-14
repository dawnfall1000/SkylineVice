# Render-map capture: from a run to producer work lists

The harness lives in `tools/rendermap/` (integration branch `rendermap/integ2` merges trace, sched2, unwind1, ingest1, mem1, gates, cov). Only the parent launches the title.

## Launch

1. Stage: `py -3.12 -m tools.rendermap.capture --inputs D:/SkylineVice/target stage --profile full ...` (default indirect observer is call-site thunks; DynamoRIO modes refuse unless the ymm preflight passes). The stage runs a loader gate (suspended process to the loader breakpoint, every sv_trace IAT slot bound) and checks/creates every env path AnyPS5 opens.
2. Smoke-launch 60-90 s with `capture.py probe --i-am-the-parent` before handing the user any long capture; read `title.log` for `FATAL`/`what():` and `[present]` lines.
3. Set `SV_TRACE_STACK_BYTES=1024` (compile-time max). 512-byte snapshots cut 99% of stacks before the thread entry (needed bytes p50 840, p90 3,032, p99 3,976); 4096 needs `MAX_STACK` raised in `crates/sv-trace/src/lib.rs`, the `svtr.record_bodies` envelope and the 512 cap in `resource.rs` (about 96% rooted, ~3.5 MB per 1k samples).
4. Pass the controller gate on a stock capture by having the user reconnect the controller when the screen goes black (until native input is armed).

## Ingest a run

Artifacts may sit in a probe dir instead of `RUN/artifacts`; pass `--artifacts-dir`:

```
py -3.12 -m tools.rendermap.capture --inputs D:/SkylineVice/target ingest RUN --artifacts-dir RUN/debug-LABEL --db OUT/rendermap.sqlite --guest-rva-end 0x8f7a000
py -3.12 -m tools.rendermap.capture --inputs D:/SkylineVice/target report RUN --artifacts-dir RUN/debug-LABEL --db OUT/rendermap.sqlite --out OUT/report
py -3.12 tools/rendermap/memory_consumers.py --run RUN/debug-LABEL --elf _decomp/ps5-retail/eboot.elf --out OUT/memory-consumers.tsv
```

Run the memory script by path, not `-m` (it fails to import `tools` as a module). A 1.4 M-record capture ingests in under two minutes; the report takes longer.

Report files to read first: `worklist.tsv` (uncovered producers grouped by primitive), `producer-first-hit.tsv`, `boundary-hits.tsv` (import + unwound engine chain), `resource-records.tsv`, `census-not-observed.tsv`.

## Reading the results

- The unwinder stitches short snapshots with same-thread donors whose overlapping return addresses match; this raised rooted samples from 0.5% to 70%. Stitching loads the whole trace into memory.
- Indirect edges derived from stacks (`method=svtr-stack-derived`) are containing-function callees, not exact entries after tail jumps, and resolve few census sites; treat them as leads.
- The stock scheduler runs rows through an inlined worker; row dispatch is recorded at ELF `0x000E81A9` (`call [rsi+0x50]`). Captures before that fix have no row attribution.
- Memory rows tie to the resource hook that returned the object; most census joins fail only because wrapper functions (`085218E0`, `01A1AFD0`) have no census row, so add census rows for wrappers rather than loosening the join.
- A trace counter that stays flat while frames advance (pad reads, row dispatch) is evidence of what the title did not call, not of what the user did.

## From a report to a round of packages

1. Take `worklist.tsv` and `brief-index.json` from the report; the briefs are already grouped by primitive (import name, `sink:ADDR`, or `unmapped:ADDR`) with every producer site, its stock bytes and its static coverage mark.
2. Cut a round base first: a new `restructure/rN` that merges the previous round's finished package branches, and build it once so every package starts from code that compiles.
3. Group the briefs into 12-16 packages by shared owner, not by count: pool sinks together, render-target backing sinks together, register-state imports, draw/dispatch imports, sync/submit imports, shaders (with pipeline prebuild), memory imports plus the memory-consumer table, display, audio output, audio decode, unmapped sites, and one package that derives indirect edges from the run's stacks and publishes a shared call-tree file the others read.
4. Write the common rules and per-package scope once to `target/rN-packages.md` using a literal `PKG` token (never angle brackets), and give each `delegate_task` goal only "read the file, PKG = pN". Tell every package that the coverage marks may be stale against the round base, and which siblings share neighbouring files.
5. Expect stale marks: the report's coverage comes from the static census classification, and in practice most "uncovered" sites of a package were already served by earlier owners (call sites into a callee that is hooked, or sites inside a body a placement installer skips). Rerun the census join against the round base before cutting packages, so workers spend their time on the real gaps (callers whose roots have no owner, readers not yet lowered) instead of auditing covered sites. A package that finds its sites covered should name the blocking dependency ("13 sites wait on p6's roots") so the next round targets it.

## Merging harness branches

- Parallel branches collide in `tools/rendermap/capture.py` (imports, argparse help); keep both sides' features.
- The user's global gitignore ignores `*.log`, so a worker's `.log` fixture is silently uncommitted and its test fails after merge: check `git check-ignore -v` on fixture files and `git add -f` them.
- Selftest is `py -3.12 -m tools.rendermap selftest`; then run every `tools/rendermap/tests/test_*.py`.
