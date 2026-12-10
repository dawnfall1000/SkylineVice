# Boundary-coverage fan-out (read-only static map), shared brief

Goal: every game-core -> renderer call edge that the staged PE still leaves UNCOVERED gets a
finished, implementable classification, so ONE batch of owners can be built before the next boot
(no crash-driven discovery). Your chunk: `D:/SkylineVice/target/census/chunks/<chunk>.tsv`
(columns caller, caller_name, call_site, kind, callee, callee_name, callee_subsystem, status).

Context (read first): `D:/SkylineVice-wt/integ/AGENTS.md`, `docs/design/renderer-context.md`
(renderer incl. its per-thread context `[fs:0]-0x28` is replaced at the game-core call boundary;
title renderer bodies do not run; no guards on stock CPU code; refuse only for wrong native
result or absent console context), boundary map `D:/SkylineVice/docs/engine/renderer-boundary/`
(report.md, boundary.tsv, boundary_edges.tsv, fields.tsv), native renderer specs
`D:/SkylineVice/docs/engine/native-renderer-spec/S1..S8*/` (contracts and existing native owners),
census tool `D:/SkylineVice-wt/integ/tools/census/boundary_coverage.py` (how UNCOVERED is decided:
only the first 5 bytes of caller/callee/site are compared).

Sources: pseudo-C `D:/SkylineVice/target/pseudoc/<AA>/<ADDR>.c` (header lists callers);
ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf` (`objdump -d -M intel --start-address --stop-address`;
"no section overlaps" warning is harmless); staged PE `D:/SkylineVice/target/stage/retail.exe` vs
converted stock `D:/SkylineVice/target/ps5-boot-current/retail.exe` (PE RVA = ELF VA + 0x10000;
byte diff shows what our installers patched anywhere in a function); installers
`D:/SkylineVice-wt/integ/tools/title-startup/installers/**` and symbols
`tools/title-startup/installers/retail-1.0-symbols.tsv` (name, kind, ELF VA, bytes, installer:line);
Rust owners `D:/SkylineVice-wt/integ/crates/**`; read-only IDA `bash D:/SkylineVice/tools/ida/query/qpool.sh <out> d:<addr> x:<addr>`
(never run idat on the canonical DB). Read-only: do not edit code, do not build, test or boot.

Per callee (renderer entry point) in your chunk, decide and record:
1. `covered_inside`: is its console/context half already cut inside the body (patched bytes in the
   staged PE at the ctx reads / AGC calls)? Name the patched sites and the installer. If every
   ctx/AGC path in the callee is cut, the edge is covered: say so and stop for that callee.
2. `reached`: which callers run in the in-world path today. Callers that are render-job bodies the
   native dispatcher skips (sv-frame `frame_graph/job_table.rs`, not in `STOCK_JOBS` of `jobs.rs`) are
   NOT reached. Stock-run jobs (terrain 011F5060, decal hit 03180380), frame callbacks
   (RenderRetailRegularCallback 0113C130, FinishRetailAlternateOutputRenderCallback 05308C40,
   RenderRetailStartupCallback 05309A50, RunRetailSchedulerFrameCallbackFirst 06F64750), game-core
   per-frame code, streaming/loading and teardown paths ARE reached. Give the chain.
3. `stock_effect`: what the callee does in engine terms; every title-visible CPU store (address,
   value) vs context-only work.
4. `native_action`: one of `existing-owner:<export/module>` (an owner that already implements this
   semantics, e.g. lifetime retire, bind tables, frame graph, MainView services), `cpu-replay`
   (only title stores, list them), `new-owner:<contract>` (spec row from S1..S8 or a new contract
   written out), `skip-logonce` (pure context work, no title-visible effect).
5. `cut`: entry cut (stock bytes at the entry, check no converter TLS shim `mov reg, fs:[0]` at the
   cut; give the first instructions) or the call sites, rejoin and live registers if not an entry cut.
6. `evidence`: pseudo-C lines / addresses you read. Mark [R] read vs [I] inferred.

Deliverable: `D:/SkylineVice/target/census/out/<chunk>.tsv` with header
`callee	callee_name	edges	covered_inside	reached	stock_effect	title_stores	native_action	cut	files_to_touch	confidence	evidence`
(one row per callee) and `D:/SkylineVice/target/census/out/<chunk>.md` (findings, grouping into
implementable worker tasks with disjoint files, open questions each with the static fact that closes
it). Final answer: the two paths and a 15-line summary with counts per native_action.
