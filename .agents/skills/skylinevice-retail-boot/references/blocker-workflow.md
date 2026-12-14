# Blocker workflow: orchestration, IDA reads, probe moves, build isolation

Read this before acting on any boot stop. (SKILL.md is at its size cap, so these always-on rules live here.)

## Orchestration and quota discipline

- Claude orchestrates; the user rates Codex poorly as an orchestrator. Codex workers are fine for bounded leaf packages.
- Map the whole row statically before fixing any of its stops. A stop inside a scheduler row (e.g. row 189) means the row is unmapped: walk it completely in IDA (see "Map a whole row" below) and close every open site in one batch. Fixing one boot stop at a time is the rejected approach; each boot only reveals the next sibling.
- Scope of native replacement: renderer (graphics/compute resources, descriptors, views, command spans, shader state, the GPU memory they own) and input only. Everything else (audio, files, saves, streaming I/O, kernel) comes from the executing base, which is KytyPS5 (vendored at `third_party/KytyPS5`, replacing AnyPS5); input is native because the base's input was buggy. The project is private self-use: never raise licensing (GPL references may be used as code).
- One issue, one worker. A boot stop gets exactly one worker, and more workers run in parallel only for genuinely independent issues that are already known (e.g. a mapped package list, a separate subsystem). Never add workers to fill slots or meet a parallelism quota: the user calls padding a waste. Most single stops are fastest closed directly by the orchestrator from the log plus a few disassembly reads; delegate only when the root cause needs a real investigation.
- When a mapped package list does exist, dispatch it in one wave: one shared brief file with the exact output schema, one package per worker.
- Write the shared brief file BEFORE the `delegate_task` call and put its literal text (or its absolute path plus a one-line summary of base tree, worktree, IDA and no-test rules) in every task's `context`. Children receive `context` verbatim, so a placeholder there leaves the whole wave without base tree or rules, and the only repair is steering each child individually.
- Avoid side work that cannot move the boot: export audits, fixture refreshes, repeated full suites, or re-tests of already-passing components burn the user's weekly quota.
- Report the blocker question as answered or unanswered; never present offline passes as progress on a stop they cannot affect. When asked "does it boot?", answer with the last boot's actual stop first.
- Stop every live worker the moment the user signals waste; resume only on an explicit go-ahead, not on the standing-goal auto-reminder.

Boots under the KytyPS5 base (launcher, symbol sidecar, survey layout, Kyty rebuilds and patches, diagnosing Kyty-vs-AnyPS5 divergences): `kyty-boot.md`.

## Answer producer questions with Zword and canonical evidence

1. Resolve the name, site and comments with `py -3.12 -B tools/zword/retail.py lookup <VA>` from the checkout. See `docs/howto/zword.md` for the shared PS5 binary ID.
2. Decompile the producer and consumer at verified entries. Ask for the field, branch or release path in a bounded window. Keep the decompilation and graph IDs when paging.
3. Check source instructions using `site <ELF-VA>`. Inspect pinned diagnostics and cross-check types, bounds, missing xrefs and ambiguous continuations using the Hex-Rays files or `tools/ida/query/qpool.sh`.
4. Record original bytes, the staged difference, the observed behavior and any inference separately. Queue names and comments for the canonical batch. Only the single writer refreshes the projection after publication.

## Cross-check the Zword map with the IDA census

1. Use a verified, exclusively reserved replica named `retail-ro.i64` for the IDA-only census. The census tool requires that stem. Check the hash against canonical and keep routine decompilation in the shared Zword store.
2. Walk: `idat.exe -A -L<dir>/census.log -S"D:/SkylineVice/tools/ida/ps5_producer_census.py D:/SkylineVice <outdir> 80 <root>" <copy>`; roots are keys of `ROOTS` in the script (`180`..`189`, `252`, `post-group`, `menu-ui`). Check the log for `CENSUS COMPLETE` and `depth_cut: 0`. Run several roots in parallel, one copy each; a `bTree error ... Permission denied` on one root is a copy-lock collision, so check ownership and preserve recoverable sidecars before retrying on an uncontended replica.
3. Join against the staged PE you will actually boot with `scripts/census_join_staged.py <root-tag>`, setting `JOIN_WT`/`JOIN_PE`/`JOIN_OUT` to the integration worktree and its stage (the defaults point at an older stage; the stock `census_join.py` needs boundary files that may be missing). Classes: `site-patched`, `upstream-cut`, `owner-named` (return named in owner source), `owner-unnamed` (hooked sink, caller not admitted -> stock replay -> console pool), `stock`. The last two are the work.
For staged join refreshes, key fixture evidence by exact stock `(site, sink, return)` plus the verified installed cut(s). Parse explicit `SERVED` tables without running fixtures; never scan arbitrary test constants as admissions. Qualify shared triple dispatch by the outer return, preserve known alternate witnesses if the walker retained a different predecessor, and report conditional staged transfers separately from verified native owners. Count available and missing root inputs explicitly.

4. Split open rows into per-stage `pkg-<stage>.tsv` packages; separate branches the observed boot did not take (e.g. a key-miss drain arm) into their own packages rather than dropping them. Roots share paths: after the first root, dedupe open sites across all root joins (minus sites already packaged) and bin them by owning function into balanced packages.

Layout note for module mapping: `.text` is hot-to-cold ordered below `0x4357790` (functions pulled out of their objects, no library runs) and link-ordered above it. A RAGE library therefore has a hot fragment early and its cold body at its link position (grcore cold body `084DF900-08553620`, graphics initializer `085434B0`); find module boundaries in the upper half and pair hot fragments through vtable siblings and shared globals, not address adjacency. IDA's `.data.rel.ro` vtables read as zeros: rebuild slots from the ELF RELA relocations.

The join's `owner-named` test is a constant search, so it undercounts: caller-agnostic owners (texfamily deny-list admission, keyedtarget `root_publish_bridge`, keyed-view queues `0E3D1F08/10` lowered by the row-252 drain, raw views resolved by root, entry cuts such as `RendererDrawAuto`/rollover, cuts inside the sink) and proven-unreachable rows still show as `owner-unnamed`/`stock`. Tell workers to verify those per row and pin served callers in a test table instead of adding code, then count the real open set from their disposition TSVs, not from the join.
For wrapped ordered movie records, check both return registers and the actual attachment lease before replacing bind/restore. The wrapper can consume a target in RAX and a saved-binding flag in RDX, including on a null-target path; a later tail jump inherits the wrapper caller's return. Do not equate an installed material or ring detour with a native draw: a distinct movie attachment needs to be published to the draw-time lease, not merely tracked as a thread binding.

5. Dispatch every package at once with a shared BRIEF (scope rule, owners to reuse, IDA copy rules, per-row disposition native / proven-unreachable / open-with-reason, patch against the current index, separate commented blocks in shared tables).

## Integrate parallel worker patches

- Keep the integration line on top of `main`: merge `main` into the integration branch at the start of every round and commit the integration branch after every gated round. A detached staged-index integration that skips a restructure wave on `main` ends in a structural merge (dozens of file-location conflicts across extracted crates) that needs a dedicated port worker.
- Host/shell pitfalls that break gates and boots on this machine (MSYS paths into native tools, stuck `index.lock` from desktop git polls, Store WinDbg cdb lookup, windowed-boot default): `windows-host-pitfalls.md`.
- Shared append-only tables edited by parallel workers (e.g. the symbol carrier) get `merge=union` in `.gitattributes`; after merging, dedupe same-name rows and assert no name maps to two values (see the `skylinevice-hook-symbol-parity` skill).
- Every script a boot or gate executes (launcher, cycle build/attach/audit, loader check, startup verifier) lives in the repo under `tools/boot`, never in a `target/` stage: a launcher kept in `target/` reads tools from whichever checkout it hardcodes, so edits made in the integration worktree silently do not run.

- Build the merge in a separate detached worktree from the index tree (`git worktree add --detach`, `git read-tree <tree>`, `git checkout-index -a -f`, then `git update-index -q --refresh` before any `git apply`, or every file reports `does not match index`). Leave the shared index untouched while other workers still patch against it.
- Default driver: `scripts/integrate_patches.py WT PATCH...` with `KNOWN_TREES` set to every tree id recorded so far (newest first). It applies clean patches, else detects each patch's base tree and replays its per-file edits with `scripts/patch_replay.py` (preceding-context anchor, following-context fallback). Record the tree id it prints after each patch: workers patch against whatever index state they saw, so every recorded tree is a candidate base and a restore point.
- A patch that fails mid-replay has already modified the files before the failing one. Undo those first with a reverse-diff replay (`git diff THEIRS BASE -- file`, replayed with BASE=THEIRS) or `git apply --index --reverse --include=<file>`, then fix the failing file and continue; rerunning blind duplicates edits.
- A worker may have built its patch against an index snapshot that still held staged conflict markers (its context lines contain `>>>>>>> theirs`), so no tree matches its base. If its hunks are purely additive (no `-` lines), append the `+` lines at the intended anchor by hand; otherwise rebase it by hand.
- When `--3way` lacks blobs, build each side as a tree with a temporary `GIT_INDEX_FILE` (`read-tree base; apply --cached patch; write-tree`) and run `git merge-file` per file. Normalize all three sides to LF (`tr -d '\r'`) before `merge-file` and restore CRLF afterwards; a worker patch made with LF otherwise turns into one whole-file conflict.
- When two workers generalized the same owner differently, keep the more general structure and fold the other's table entries into it; port its unit test to the kept API.
- When a patch changes a shared table's signature (e.g. a count becomes `Option<u32>`), hand-merge: convert every row other packages added, and correct that patch's assertions that contradict rows another package admitted after its base (its "not admitted" check becomes the other package's admission).
- Resolve each three-way merge before starting the next into the same file. Staging (`git add`) a still-conflicted result and merging another patch on top nests the markers; recover by resetting to the last tested tree (`git read-tree <tree>; git checkout-index -a -f`), reapplying the cleanly-applying patches first, then merging the conflicting ones one at a time.
- Several workers appending test modules/table blocks at the same anchor (end of file, end of a table) defeat line-based merging: `merge-file` aligns their identical `#[cfg(test)]`/`mod ... {` lines as shared context and drops block headers. Use the replay driver instead of `merge-file` for those files.
- Workers do not run tests, so their new test assertions are unverified: when a worker-added test fails, check its counts against the worker's own handoff before touching production code (a wrong expected count is a test fix).
- Before attributing any failing test to the merge, run it on the untouched base worktree; harness failures that reproduce there (stale counts, missing fixture stubs, stale default stage paths) are pre-existing and are not round blockers. The Python installer fixtures need explicit inputs: texfamily `--cpu-only <eboot.elf> <unpatched baseline.exe>` (never the staged PE: its preflight requires stock bytes), rawview_pool `--stage <stage> --out <dir>` with `SKYLINEVICE_FIXTURE_DEPS`/`SKYLINEVICE_TEXFAMILY_FIXTURE_DEPS` pointing at a release `deps` dir that holds the pinned `ash`/`anyhow` rlibs.
- Drop a worker patch that re-implements sites an already-merged patch owns (same returns, same shapes); keep only its open-row notes.
- Keep dependency direction one-way between owner and reader modules: a primitive owner (e.g. `startup_prim_misc`) must expose plain data (handles, ranges, formats, leases) and let the reader/choke module build its binding types. Fixture test crates include owner files standalone via `#[path]`, so `crate::<reader>` references in an owner break `cargo check --tests` while the lib suite still passes (when an owner must call another module, expose a `OnceLock<fn>` hook in the owner and let the other module register itself); always run `cargo check --tests` after a merge, not only the lib tests.
- After every merge round, run one gated chain where each step runs only if the previous passed: `cargo check --tests`, arena + `sv-shader` lib suites, the stage cycle (build, attach from pristine, audit, loader) in its own `wk-integ-<round>` stage, then the boot. A fresh `CARGO_TARGET_DIR` can fail building `sdl3-sys` here; point the release cycle at an existing target dir that already built it (dependency artifacts are shared across worktrees).

## Apply mapped names to the canonical IDA database (single writer)

1. Merge shard `names.tsv` files into one `apply.tsv` (`va`, `name`, `comment`): drop placeholder/structural names (hex-suffixed `*_<VA>`, `*At<VA>`, `Use*/Feed*/EmitAgc*_<VA>`, `plt_*`, `UnknownRenderer*`, `GameCode_*`, `*_StrRef`), rank topic packages above address sweeps regardless of their confidence label, give sweep inferences comments only, and limit comment-only rows to renderer rows (sweeps label most of the image `not-renderer` by absence; commenting those is noise). Record name conflicts with the losing candidates in the comment.
2. Back up canonical (`retail.i64.bak-<date>-pre-<round>`) and confirm the backup hash equals the canonical hash.
3. Dry-run `scripts/ida_batch_apply.py` then `scripts/ida_batch_verify.py` on a private copy (`-S"<script> <apply.tsv> <out.json> <mark>"`, one mark string per round so reruns skip already-commented rows). Apply rules: rename only auto-named addresses (`has_user_name` false), keep analyst names and put the new name in the repeatable comment as an alias, never force-suffix a taken name, append to existing comments, `DBFL_KILL` on any error so a partial batch is never saved.
4. A name/comment on an address inside a larger IDA-guessed data item (e.g. `ymmword_<addr>` spanning several globals) silently does not attach: undefine the auto item (`del_items(head, DELIT_SIMPLE, size)`) first; if the containing item is analyst-defined, a struct, or code, note `+off (VA): name` on its head instead. Run a second rename pass, because undefining one item lets IDA re-cover a neighbour; a few may still need a manual rename in the next batch.
5. Only when the dry-run verify is clean (or the residue is explained), run apply then verify on canonical, and record the new canonical hash.

## Distinguish menu input from window focus and a stalled pump

Bracket a physical held press with `pump_complete`, `gamepad_button`, `pad_publish`, `scePadReadState`, and the engine post-store site `08412660`. Window focus gates keyboard/mouse only; a connected neutral read can persist after the SDL owner stops pumping. Do not infer a pad mapping fault from neutral reads. Compare the raw and engine masks separately: stock `08412649` rotates AX by 8 before storage, so guest Cross `0x4000` becomes engine `0x40`.

## Route a descriptor-pool stop by its return chain

The same INT41 (`014CA5DB`, via `025D5AF2`) recurs for every unadmitted typed-grid caller. The decoded return chain (survey absolute returns - image base - 0x10000) picks the owner; extend the owner's table and add no new detour:

- `025D5AF2` <- `025D342B/345D/3488` <- X: X calls the triple helper `025D3360`. Add three `triple(0x025D_3426/3458/3483, X_RET, slot, SHAPE)` rows in `sched/startup_row180_ph_g5.rs`, keyed by the outer return word. Derive the `RootShape` from the call's registers (`esi`, `edx` count, `ecx` stride, `r8d` -> `r9: 2`, `r9` seed desc; stack words 2/tag0/tag1/0 -> `(tag0, tag1)`). Use `Count::Positive` and `Seed::Optional` for a runtime count with a zeroed `count*stride` seed; `record: true` publishes host-coherent engine records (fine for bring-up; move GPU-only consumers device-local later).
- `025D5AF2` <- direct factory return (e.g. `01BC5021`, `06415828`): add the exact return and shape to the row-189 table of the shared `025D5B20` post-shell owner (`prim/startup_prim_grid_row189.rs`, seed policy `Null`/`FullCopy`).
- Then bump `ROWS.len()` in `table_is_unique_and_views_have_roots`; `cut_sites().len()` must stay unchanged, which proves no new patch site.
- A log pair `grid root: unadmitted 025D58D0 caller, return X; stock constructor replayed` followed by `row-189 grid root X record ...` is benign: the entry-level admission declined and the `025D5B20` post-shell owner then served the root.

## Null-global access violations: trace the writer and its native arm first

An AV like `movzx ecx, word [rdx+0xCF8]` with `rdx = [global]` null is not a missing hook at the faulting site. In IDA, list `XrefsTo(global)` writes; the writer can live in a different scheduler row than the reader.

1. Check whether a native arm deliberately skips the writer (e.g. row 188's `03949C6F` arm jumps past the projected-decal `RequireRetailRegisteredShaderEffect` calls and leaves `0CD80628/30/38` null by design). If so, the reader is an unguarded consumer of an intentionally-null root: add a native arm at the reader that computes what it needs from the native owner's retained data and rejoins the stock successor, replaying the stock load when that owner is inactive. Then grep the whole ELF for other readers of the same roots and close them in the same batch: readers that only need data the native owner retains (e.g. a technique index scan) get native arms sharing one helper. Readers that go deeper (pass rows, compute-stage binds, technique binders) get a named refusal through a guard export that logs site/technique/pass/program, so a stray reach names itself instead of AV-ing on the null root.
1b. If a native owner already covers the faulting function but stock still runs, check before writing code: does the owner's claim/admission function have a production caller (not only a fixture), and does `attach_ps5_arena.py` install the owner thunk rather than an observer-only variant (e.g. `install_sampler_observer` always replays stock)? A claim that never fires looks identical to a missing owner. Add a first-N-calls trace through an unqueued direct writer when the decision path is unclear.
2. Only if the writer actually ran: grep `.log.err` for `effect registry: served '<effect>'`. The registry serves any FXDB effect that decodes, even with unlowerable passes (those are refused per pass at bind), so a missing `served` line is not explained by `target/census/r43-shader-failures-j1.tsv`. That census is also stale against the current `sv-shader`; re-run the offline lowering before routing work by its classes.

## Deliberate title crash sites (watchdogs)

Some stops are the title killing itself, not a fault at the reported site; fix the stalled producer, never the crash site.

- AV writing address 0 at ELF `0847C55A` (`mov dword [0],0; int 41` after an optional hook call) is the frame-end hang watchdog (loop `0847C3A0..0847C567`, thread entry `0847C630`). It fires when `RetailFrameEndGlobalClockSample` `[0E0E75D0]` (writer `0847C30D` in `0847C190`) stays unchanged for 30 samples. Native frames may still be presenting; the main thread is blocked (verifier: `group never returned on the main thread`).
- First suspect a blocking log write, not a missing GPU signal: the confirmed cause was the frame thread stuck in `NtWriteFile` on stderr redirected to the pooled `D:` volume (fixed by `abi/startup_stderr_relay.rs`). Boot with the heartbeat witness armed so the stall leaves a symbolized minidump; recipe and symbol path in `watchdog-pitfalls.md`.
- The `.err` FATAL thread dump is only a fallback: thread ids there are decimal (the survey's `tid` is hex), and its "return address candidates" are raw stack words, so keep only call-preceded ones. Only after the minidump rules out stderr/lock waits, walk the main thread's wait object back to a producer that never signals.
- Witness-probe budget races also stop boots without a title fault (`0x80000003`, `kind:"other"`, `unsupported`); see `watchdog-pitfalls.md`.

## Texfamily volume seeds

For `01BCBCD0` descriptors, kind byte `+6 == 3` makes `+4` (`cnt`) the Z extent (`02253D90`), and `01BC9780` builds view type 10 (full 3D). Treat kind-3 `cnt` as depth with one array layer: row pitch `w*bpe`, slice `row*h`. Do not lower it as array layers. The shared uploader already multiplies by `extent.depth`.

## Witness probes on patched sites

- `patch-start` refusal from profile generation means an installer now owns that instruction. Disassemble the staged PE (RVA = ELF + 0x10000), move the probe to the first intact stock successor after the jump and NOP padding whose registers still carry the same meaning, and update `expect`. Never disable the patch-start check.
- Add new probes to an existing owner fragment (`tools/boot/r56-menu-<owner>.json`): `r56_menu_fragments.py` rejects unknown or repeated `owner` values, so a fresh private fragment fails generation.
- Validate with `r53-w1-boot.ps1 ... -Only menu -MenuFragment ... -PrepareOnly` (dry-runs every breakpoint) before a real boot.

## Isolate parent regression builds across worktrees

Use a separate `CARGO_TARGET_DIR` per source worktree for RED/GREEN comparisons. A shared target can execute the preceding worktree's test binary: identical filtered-test counts and identical panic sites despite changed source are a warning. Rerun with a fresh private target and require the named test to execute before judging the candidate.
