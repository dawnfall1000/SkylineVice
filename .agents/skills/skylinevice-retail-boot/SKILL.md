---
name: skylinevice-retail-boot
description: Use when iterating SkylineVice retail startup on Windows.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [windows, vulkan, debugging]
    related_skills: [skylinevice-static-decomp-map, systematic-debugging]
---

## Rule zero: a boot verifies a work-list item, it never chooses the next task

- Before any boot, name the work-list item it verifies (`BOOT_FOR="<live-anykyty entry / spec F0x / PROGRESS task>"`). No item to name means no boot: go back to the list.
- The next task comes from the work list (PROGRESS.md "Next task", `docs/engine/boundary-coverage/live-anykyty/`), not from where the last boot stopped. A stop that is off the list is logged in PROGRESS.md as parked, not chased. Why: chasing stops produced about 20 boots and 8 hours with coverage unchanged at 54.65% while the 155-entry live list sat unused.
- `integrate-boot.sh` writes `target/boot-ledger.tsv` (prefix, uncovered sites, BOOT_FOR). Two boots in a row without the uncovered count moving is the stop signal: return to static batching. Do not rationalise a third.
- When the user assigns a task, restate it as the single active item and check every new brief against it. If a brief does not serve it, do not dispatch it; say so and ask or park it.
- Report the coverage number with every boot result, including when it did not move.

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Map the guest PC to a verified ELF site. Resolve the containing entry, read the branch and both continuations, then compare the original bytes with the installed cut before a verification boot.

# SkylineVice retail boot loop

## Gate before every boot (user rule)

No crash-driven iteration. Before ANY boot, from the integ worktree:
`py -3.12 tools/census/boundary_coverage.py > target/census/boundary-uncovered.tsv`.
Every UNCOVERED game-core -> renderer edge on the milestone path is mapped and owned in ONE wide
fan-out (10-40 agents, one per entry-point family, model-routing ladder), integrated together, then
booted once. A boot that stops at an edge the census listed is a process failure. Details: skill
`skylinevice-static-decomp-map`, sections "Boot gate" and "Fleet usage".

## Read first

In references/: `sv-shader-transformer.md` "Diagnose one stage's bindings" (reflect_probe / spirv-dis / disasm for descriptor refusals), `stop-triage-and-guards.md` (decompile first, no guards), `kyty-boot-loop.md` (workers), `unattended-input.md`, `stock-on-base.md`, `owners.md`, `cut-rework.md`, `shots.md` (pictures, mandatory).

Under the Kyty base, the build/plan/boot sequence is `references/kyty-boot-loop.md`. A frame-end stall (heartbeat witness then title watchdog 0847C55A): `references/hangs-and-intermittent-crashes.md` "Frame-end stall": the Kyty HLE import tracer first (svtrace channel `hle`; the boot script writes `hle-dump` to `control-hle` every 4 s so pre-stall dumps exist; `tools/kyty/trace/svtrace_hle.py`; it shows whether anything is blocked at all, and a per-call-site rate comparison of a pre-stall and a stall dump names the per-frame step that drops out), then probe-free live counter/row reads across separate cdb invocations (`cdb -pv` suspends the process, so in-session `.sleep` reads are frozen) (`scripts/stall-live-state.sh`), then the graph-wide pending/in-flight read `scripts/stall-graph-pending.cdb` (names the holder row that blocks the frame), all-thread live dump `scripts/stall-dump-all.sh`. A Vulkan device loss after a submit: `references/hangs-and-intermittent-crashes.md` "GPU device lost" (validated boot first, then `SKYLINEVICE_GPU_BREADCRUMBS=1` with the report file; narrow to one draw with per-draw markers and a sentinel-filled indirect-row readback, whose copied prefix locates the hung batch when checkpoints come back empty; the same last-copied batch across boots means a hung shader, not a frame timeout; the fault-info query is opt-in because it crashed the driver). Device memory exhausted after some world frames: the same file, "GPU memory exhaustion after N world frames" (count memory blocks by kind between presents, read the per-call-site live-allocation report and watch which site keeps growing, sample total VRAM alongside). A boot that presents frames but shows a black window with no fault or refusal: `references/kyty-silent-stall.md` (the integrator diagnoses it personally with live-process probes; workers only fix named issues; in-game world frames presenting the job-62 clear: section "In-game world frames present but stay black", which lists every caller of the post chain and the `unowned render job skipped` check to run first). Before either, run the stock Kyty reference and compare: `references/stock-kyty-ground-truth.md` (stock run, svtrace capture/report, debugger-free probes, cdb rules).

`references/blocker-workflow.md`: map whole rows with Zword and confirm gaps in pooled IDA before fixing stops (`scripts/census_join_staged.py`, join against the stage you will boot), current AGENTS.md scope, IDA census replicas (never `-c`), patch merging (`scripts/integrate_patches.py` driver + `scripts/patch_replay.py`) and per-round gates, grid-stop routing, null-global stops (check for a native arm that skips the writer first). Bring-up boots run stub-log-continue (`survey-boot-lessons.md` "Discovery boots", user rule).

Standing setup (user decisions): KytyPS5 (`third_party/KytyPS5` + `tools/kyty/patches/`) is the executing base, booted with `tools/boot/run-kyty.ps1 [-DryRun | -Survey -Discovery -AgcSink <tsv>]`; its `app0` needs the dump's original SELF PRXs. Boots open a normal resizable window. Every boot script lives in `tools/boot`; `target/` holds outputs only, and after editing a boot tool confirm the copy the boot actually loaded has the change. Hooks bind by name (skill `skylinevice-hook-symbol-parity`). Licensing is irrelevant; do not raise it.

## Selected-save launch

On branches containing `tools/boot/prepare_save_launch.py`, use `run-kyty.ps1 -SaveGame <ASAV-or-installed-slot> -RunDir <source-Kyty-run>` (or `SKYLINEVICE_SAVE_GAME`); `-PrepareSaveOnly` is GPU-free. See `docs/howto/load-savegame.md`. Keep the selected container byte-identical and launch from a unique private cwd containing the real Player/settings profiles plus only that story entry. Do not edit the source set or renumber its header, and do not call a prepared manifest a loaded world. The retail title owns decoding, state transitions and world lifetime; renderer inputs remain its queue/camera/streaming records. A live autosave can become newer than the originally imported manual slot, so never pin tests or selection to the initial set's ordering. Require the renderer integration's `SKYLINEVICE_NATIVE_JOBS=1` consumer before a combined runtime claim; the docs-only main branch lacks it. Preserve published save sessions after exit; title autosaves and asynchronous loads outlive preparation. Restore scripted-input environment overrides when a launcher can run in an existing shell.

## Booting a kanban worktree build

A `.worktrees/t_*` checkout has no `target`/`_decomp` junctions and must not get any (a worktree removal could follow them). Build and gate there with absolute paths (`stage-gate.sh --stage D:/SkylineVice/target/wk-<id>/stage`, private `CARGO_TARGET_DIR`), export the plan to `D:/SkylineVice/target/kyty-plan/<prefix>.svkp` + `-arena.dll`, then run `tools/boot/boot-only.sh <prefix> <prefix>` from `D:/SkylineVice-wt/integ` with `SKYLINEVICE_RUNTIME_SYMBOLS=<stage>/skylinevice_arena.svsym` and `SKYLINEVICE_FORMAT_CENSUS` set. The same two variables make the two environment-dependent sv-prim tests pass.

## Replace console-optimized producers, never port them

Anything that produces RDNA2-specific or console-optimized output (the sr_* QBVH/BVH8 builder, tiled/DCC/HTILE surfaces, console descriptor and command-buffer encoders, wave64 builders) is replaced at its PRODUCERS with a native PC implementation keyed by the engine inputs. Do not port, translate or emulate the console format or its builder passes: treat them as dead on PC, hook the CPU-side entry points, and answer every reader of the console data from native state.

## Upscaling targets the engine's own temporal producers

The PS5 retail binary has no FSR/FidelityFX. Mode 5 is Sony PSML (libScePsml_mfsr2, PSSR, Trinity-only: never emulated); mode 6 is the engine's TAA2U family. Hook the upscaler at the engine's own temporal producers (TAA2U / TemporalAA / TAA_Utilities, jitter 0x062EAB90) using their inputs; see docs/ps5-upscaler-boundary.md and docs/rsf-integration-design.md.

## Discover producers from a reference run, not from boot stops (user direction)

Discover producers from the in-game stock reference (AnyKyty with the user's save) and static maps, never from boot stops. Before building or debugging any executing base, fetch every remote and branch of AnyPS5, its forks and KytyPS5, and search the title's community thread and PRs: others may already run the title further (user correction). Full procedure: `references/reference-run-discovery.md`.

## Map every gate before booting (user correction; enforced)

Every gate on the path is mapped and closed statically before a boot; the map gate tool enforces it. Full text: `references/map-gate.md`.

## Apply IDA queues with every integration

Each integration applies its queued names to canonical IDA in one batch. Full text: `references/ida-canonical-batches.md`.

## Protect gitignored evidence

Never delete target/ evidence except your own wk dir; commit anything durable. Full text: `references/survey-and-batch-workflow.md`.

## Survey boots must run long

Survey/discovery boots run long and unattended. Full text: `references/survey-and-batch-workflow.md`.

## When to Use

Use for normal PS5 retail startup builds and engine producer verification in the SkylineVice checkout.

PS5 retail is primary. Use Scarlett only for independent comparison with its own image ID, address space and verified build. Keep findings separate as described in AGENTS.md.

## Repository layout

- Project agent config lives in the repo under `.agents/`: `skills/` (the SkylineVice skills; the
  Hermes skills dir holds symlinks to these, so `skill_manage` edits land in git), `agents/`
  (Claude Code subagents `sv-scout/explorer/implementer/senior/reviewer`, carrying WORKER-COMMON)
  and `mcp.json` (zword, context7, microsoft-learn). `.claude/skills`, `.claude/agents` and
  `.mcp.json` are local symlinks into it, excluded via `.git/info/exclude` because the repo has
  `core.symlinks=false` (a committed link becomes a text file on checkout). Commit skill changes
  with named paths like any other file.

- `_ref/` is reference material only and is gitignored. Never place submodules or build dependencies there. Pinned dependencies live under `external/`: `external/AnyPS5` (providers) and `external/ReScaleFrame` (RSF, branch `rust/orchestrator-anomaly`), which supplies the upscaler/frame-generation replacement and the overlay design. Never use the stale `D:/Coding/ReScaleFrame` main checkout as the RSF source.
- When the user points at another project as a reference (a console-compat layer, a fork), shallow-clone it into `_ref/<name>` (`git clone --depth 1`), check its licence, and hand workers read-only study briefs that ask for design notes in their own words with file:line citations; GPL code is never copied or closely paraphrased. Feed the resulting handoff to the running workers that own the same subsystem via `steer`.
- RSF is an upscaler/frame-generation dependency and a style source, not a UI to embed. When the user asks to reuse another project's "style and design", borrow only the look (palette, typography, spacing, radii, control appearance) into one SkylineVice theme module that names its source, and build SkylineVice's own model, panels, tabs and settings. Do not depend on, wrap or port that project's UI crate: the user wants SkylineVice's own settings and info surfaces.
- When moving a submodule that has nested submodules, check `git status` afterwards. A never-fetched nested module stub (e.g. AnyPS5's `3rdparty/quickjs/test262`) breaks recursive status; restore it to the uninitialized state by removing its `.git` file and the empty `.git/modules/.../test262` directory.

## Map first, then batch (user correction)

- Do not iterate boot → crash → fix → boot. The user rejects that loop as too slow. First build a full static producer census: discover the console-boundary sinks generically (sceAgc/VideoOut imports, the legacy pools 0E3BEC80/0E3BEC30/0E3BEF00/0E7BBC58, the deferred view lists 0E3D1F08/10/18, and INT41 guards on them). Then walk forward from every scheduler root and the post-group/menu roots, resolving indirect calls via vtables and registered callback records. Join the result with the installed patch set. Tool: `tools/ida/ps5_producer_census.py` + `tools/title-startup/census_join.py` → `target/census/`.
- Anchor the sinks on the executing base's providers (KytyPS5 HLE + title PRXs; AnyPS5 for older stages) intersected with the title's real imports, shard the walk by root, and join coverage against a fresh attach. Then histogram the uncovered rows by sink and give each dominant engine primitive ONE native owner at its entry, plus a single owner for shared concerns such as the engine format → Vulkan table, whose API is published early. Recipe and pitfalls: [Producer census](references/producer-census.md).
- Split what remains into non-overlapping work packages, run them in parallel, integrate once and boot once. Use the boot to resolve only the indirect targets listed in `unresolved_indirect.tsv`, not to discover producers. Workers already running on known producers keep going; their sites show up in the census as covered.

## Verify worker premises before relaying them

Confirm a worker claim with one read of code/IDA before relaying or briefing on it. Full text: `references/worker-brief-checks.md`.

## Route cost (user correction)

- Use Implementer-Claude (Sonnet) and Implementer-Codex for nearly all implementation, including follow-up and reconciliation tasks. In the route ladder only Senior-Claude and Reviewer-Claude run on `claude-opus-5-5`; reserve them for genuinely very hard problems or final review, because the user's Claude limit drains fast on them (about 11% in two hours of wide fan-out). Check the ladder with the model-routing skill's `route_ledger.py ladder` before choosing a route for a large batch.

## Keep the fleet wide (user correction)

Fan out widely (10-40 agents, disjoint files, model-routing ladder); never serialize independent work. Full text: `references/fleet.md` (also: auditing and steering the Hermes Kanban board against the goal: real code vs evidence, last boot/frame, base branch, canonical IDA commit state).

## Worker brief hygiene (learned)

Briefs are finished diagnoses with evidence, exact change, files, verification; workers never boot, test or stash. Before briefing a fix for one of our own refusals, run the "Recurring native-owner mistakes" checklist (pre-call vs terminal route, per-effect allow-lists, selector off-by-one, resolver Err vs absence, extra indirection, guest fields of natively constructed records, the installer's real constructor for a cell (Rust host addresses in title cells), owners cloned onto a sibling path, unbounded guest sizes, partial-channel stores, stride push fields, capabilities whose device feature is off, validated-boot VUID classes (constant buffers bound as storage, buffer-view usage, component type, storage-view swizzle), thunked job records, depth format view mode, stock null V#, effectless state, which thread runs a hook and when a job runs relative to the regular begin, one command buffer per frame, one access tracker per image (abort-safe journal), content provenance across frames, world draws that trap instead of omitting on a missing input). After every merge, build the test profile yourself and run each handoff's listed test filters before booting: a worker's "cargo check passes" has been false and its untested fixtures wrong. Boot as soon as the merged pieces can produce new evidence on their own; do not hold the boot for an unrelated running worker. Full text: `references/worker-brief-checks.md`.

## Canonical IDA apply (learned)

Single writer, save, reopen, verify. Full text: `references/ida-canonical-batches.md`.

## Primitive owners and coverage (learned)

One native owner per engine primitive serves every caller; existing call-site arms keep precedence. Full text: `references/owners.md`.

