# Recurring stop class: fix the cut, not the stop

The user's rule: when the same kind of stop shows up a second time, stop fixing instances and fix the
mechanism that produces them. Say so in the report, measure it, write the decision into `docs/design/`,
then fan the migration out. Do not present a third instance as a new finding.

One boot cycle is `bash tools/boot/integrate-boot.sh <prefix> "<branches>" "<filter | crate:filter ...>"`
(merge, stage gate, tests, plan export, unattended boot, summary with the thunk at the crash pc);
`tools/boot/boot-only.sh <prefix> <plan>` re-boots an exported plan; `tools/boot/thunk-at.py <pc>` names
the imports and resume addresses around a crash pc inside our thunk section.

## Recognising the class

A stop belongs to it when the trap or refusal sits in OUR thunk and one of these is true:

- a dedicated module retargets the call that creates an engine resource (buffer, view, target, texture,
  rotating shell) and leaves the engine cell or a record field null, so lock/write/read/retire sites are
  fenced (`cmp [cell],0 ; jne ; ud2`, "unlowered map/writer", "needs the ... consumer");
- a shared owner declines the call because the caller's return word is not on its list;
- a reader hook rejects a whole state unconditionally ("nonempty ... is not lowered").

Read the code before blaming a null cell: a cell can already hold a stock-shaped object while the stop
comes from a hook that rejects every non-empty case. State in the brief which of the two it is, or mark
it unverified.

## Measure before deciding

- `py -3.12 tools/census/cut_census.py` diffs `target/stage/retail.exe` against
  `target/ps5-boot-current/retail.exe` and writes `target/cutcensus.tsv` (site, kind, target, name,
  ud2, original instruction). Kinds: callsite arm, patched load of an engine global, prologue, other.
- `py -3.12 tools/census/cut_census_modules.py` attributes each site to the Rust file whose export the
  thunk calls: the migration worklist and the number to drive down.
- Quote counts per primitive (arms on the same callee) and per module; they are the argument for the
  redesign and the acceptance measure afterwards.

## The rule set (docs/design/renderer-cut-rework.md, recipe in docs/design/phase2-recipe.md)

1. One native owner per engine resource primitive, serving every caller; admission by the primitive's
   arguments, never by caller return word.
2. The engine CPU object is always real and stock-shaped (stock constructor runs, including the pop from
   the natively created legacy descriptor pools); native code never reads the descriptor words.
3. The native resource is keyed by the engine object in the primitive's registry. CPU-written data: the
   engine pointer is the native mapping, or one refresh hook at the engine's own unlock point re-uploads.
4. Unserved arguments: stock runs, one `observe_once` line with the arguments. No trap.
5. Readers are lowered at shared bind/draw/dispatch points by registry lookup; native passes resolve
   their resources from the engine cell. Loads of engine globals are not patched.

Generic engine helpers with many callers (the rotating-buffer lock, pipeline warm-up collectors) are
CPU code: make their inputs real, or return "nothing to do" for a native effect, instead of fencing each
caller.

## Order of work

1. Phase 1, one worker per primitive, shared files only: remove caller lists, report unserved argument
   shapes and the arms that still bypass the owner (debt list). Existing arms keep precedence.
2. Phase 2, one worker per module family with disjoint files: per patched site classify as callsite arm
   (delete, drop its return word from the precedence list), fence (delete), native pass (keep, re-key to
   registry lookup), reader reaching a console call (keep, list for phase 3), CPU declaration (keep).
   One worker owns the monolithic installer; the others may only delete their own import/install lines
   in it.
3. Phase 3: owners at the bind/dispatch primitives the remaining readers converge on.

Pilot one family that contains the current stop before fanning out; merge family branches one at a time
with a boot between them so a regression is attributable. Code beyond the frontier cannot be exercised
by a boot: report that the gate and census are its only checks. Merging the remaining families in one
go after booting only the first hides which branch broke startup: a green gate and compile say nothing
about a deleted cut that stock now runs through.

### Before writing the family briefs

- Check what each module's patches actually target (census column 3 per owning file) before calling it
  "per-caller arms": a file full of calls to console sync imports, or the shared owners' own ABI facade,
  is not a resource-arm module and the worker will correctly leave it alone.
- Check that each module has an installer file of its own. Modules whose thunks are inline in the
  monolithic installer belong to that file's single owner, otherwise they are skipped for ownership.
- Name the native passes that test "guest cell is null => native": deleting the arm makes the cell real
  and the pass silently takes its stock branch. Those consumers are re-keyed to the registry first, in
  the same branch, or the arm stays.

### Blanket UD2 stamps and new cuts

- When a stop is a blanket "legacy renderer instruction" stamp, map the whole stamp list once (read-only
  worker: phase per stamp = init / teardown / per-frame-loading / per-frame-world / unreachable, the
  operation, the shared primitive) before fixing the one that fired. Stamps inside stock render-job
  bodies are answered by the native job dispatcher (bodies skipped or owned), not by one fix per stamp;
  only the ones outside job bodies (callbacks, frame setup) get owners, grouped by shared primitive.
- Every new retarget must start on stock ELF bytes: the stage audit (`AUDIT FAILED ... ELF stock-byte
  mismatches`) rejects a cut whose original bytes are the converter's own rewrite (e.g. its TLS jump for
  `mov reg, fs:[0]`). Put the cut on the next stock instruction and byte-check the converter jump as an
  anchor instead of replacing it.
- A queue or loop whose count is zero during loading only reaches its stamp in world: read the count
  cell before assuming a stamp is dead.

### Native render-job dispatcher (world jobs)

- Before cutting anything in the job consumer loop (`FrameMarkerWorkerThreadEntry`), map the whole
  iteration in the ELF: per-job prologue, the body call, the completion tail after it, the
  next-iteration context restart guarded by a frame flag, and the drain-path twin of that restart. Each
  touches the null renderer context separately; cutting only the prologue just moves the fault.
- Before putting a job body on the dispatcher's stock list, list its calls in the pseudo-C. If it
  selects targets, draws, dispatches, binds rows or records resource access, it is a whole render pass
  on the renderer context. Running it stock makes every boot stop in the next context-acting callee.
  Leave such a body unowned (skipped, with the stock consumer tail completing its record) until it has
  a native owner. Only bodies whose renderer calls all go to existing native owners run stock.
  A stock-run body still calls the shared phase begin/end functions
  (`BeginRenderPhaseJob` / `EndRenderPhaseJob`), so those need entry cuts for every caller that share
  one native implementation with the job owners.
- A job labelled GAME-CORE can still inline renderer work deep in a callee; the terrain
  virtual-texture update inlines target selection, copies and compute between its CPU page-selection
  blocks. When a stop's return words lead into such a callee, have a read-only spec written that splits
  its blocks into game-core and renderer, then cut the renderer blocks inside the function. Keep the job
  stock.
- When a stop lands in a helper with dozens of callers (for example the rotating frame-constant rows:
  four wrappers and three leaves, 400+ call sites), cut the whole family in one batch with shared
  native functions. Cutting the one wrapper on the crash path only moves the stop to its sibling.
- Publishing missing state (a registry, a table of rows) makes code that used to exit early run its
  full body. Read that body before the boot; the next stop is usually its first context access.
- The console T32 descriptor heap is the texture alias pool: stock publishes its base/count to the heap
  cells after creating the pool, view factories pop a 32-byte slot for the view's descriptor word, and
  every heap index is `(slot - base) >> 5`. Native view tokens must be pool slots (header inside the
  slot, data in the registry) so stock indices stay dense and a bindless Vulkan array can be indexed by
  them; an address-valued token makes every stock index meaningless.

### Classes workers get wrong

- Console acceleration-structure / BVH / PSR builders and their geometry-row writers are console
  producers. A cut in front of one is never a "fence" or "CPU finalizer" (class 2): it stays and belongs
  to the native RT owner, together with the module that decodes its geometry. Say this in every phase-2
  brief; a removed cut here crashes at startup on the builder's null result.
- After a fan-out, screen the removed sites yourself: diff the pre-change census against the new one and
  flag every removed site whose target or enclosing function is RT/AS/BVH-named, then have the fixing
  worker repeat it by following calls two levels.
- "Reaches a console call" from a whole-function static scan over-keeps fences; report kept readers as
  an approximation, not as proven class 4.
- Buffers that moved to the CPU-backed owner have no refresh at unlock: harmless until a native reader
  exists, so list them instead of adding hooks blind.

### Merging branches that all shrink the same list

Several families remove different entries from the same precedence list, which conflicts textually.
Resolve by entry, not by line: the result is the base list minus every entry any branch removed
(`py -3.12 tools/restructure/check_precedence_lists.py`, `--fix` restores missing entries). A
line-level "keep lines present on both sides" drops whole lines when a line holds several entries, and
each lost entry lets the shared owner and a surviving arm both claim one resource. Size-assertion
tuples in the owner's tests are recomputed from the merged lists; run the owner crates' tests
(`sv-prim:startup_prim_`) before the boot, because they are what catches a lost entry.

### Stops after the merge: capabilities the deleted arms carried

Once the merged tree boots, the next stops are things a per-caller arm did silently and the shared
owner does not (a writable view in a sibling format, a multi-level seed, a CPU-writable texture). Fix
each in the shared owner by arguments, for every caller; never restore the arm.

- Make the refusal name both sides first (image format, engine code, role, producing caller/key,
  declared usage and format list), boot once with a short timeout, then diagnose. One boot then
  yields the diagnosis instead of a guess.
- Before briefing, read what the shared owner already does for that descriptor. A brief that says
  "the owner creates X wrongly" when it already creates X correctly and only fails to record or admit
  it sends the worker to rebuild existing code; state the gap as narrowly as the code shows.
- A startup crash at a title pc right after a fan-out merge is usually a deleted cut: take the return
  word from the guest stack, find the call site in the pre-merge symbols/installer
  (`git show <pre-merge>:<installer>`), and name the callee in IDA before deciding it was "CPU-only".
- An arm that jumped over a stretch of stock code also hid every call in that stretch. Before deleting
  one, list the calls it skipped and when the site runs: a skipped effect lookup that now executes
  before the full shader database mounts hits the title's own "must register" assertion. The registry
  must answer init-database effects from the init owner until the full catalog is mounted.
- Regression or new frontier: look the faulting site and its callers up in the PRE-merge census. No
  patch there before means the game simply got further; do not hunt for a deleted cut. If the new
  frontier is a console subsystem with many readers of one owner object (ray-tracing acceleration
  buckets, a BVH scene), do not cut at the crash: dispatch a read-only static map first (owner layout,
  engine producers vs console builders vs GPU consumers, existing dormant native code, minimal cut that
  runs no console code and fakes nothing) and place the cut from it in one batch.
- When a merged fix is "confirmed live", name the log line that proves each half. A staged-on-lock line
  without the first-flush line proves the lock, not the upload; say which half is still unproven.
- A test filter that matches zero tests prints `ok. 0 passed`: read the count, and rerun with the
  module path the handoff gives before calling the new code tested.
- Workers never run their unit tests, so the first run at integration often fails on the fixture, not
  the code. Examples: a lock count off by one; a toggle that switches rows between two runs; a
  duplicate already refused one layer earlier by the decoder. Read the assert against the code and the
  stock evidence, fix the fixture in the integration tree, commit it named, and do not loosen the
  assert. The boot result decides whether the code is right.

### CPU-written GPU resources (the unified-memory cases)

The console lets the CPU write a texture or buffer in place and has no unlock call; the port answers
that at the engine's lock primitive, never per resource and never with shared pages or page tracking.

- Design: the shared owner accepts the creation by arguments; one hook inside the generic lock
  function (on the path for that resource kind, before stock reads the record's data pointer, so it
  covers every caller) gives a record with a native resource a host staging span in the layout stock
  expects, publishes it in the record, and marks it dirty for the frame; one flush on the render side,
  before the frame's draws can sample it, converts and uploads. Stock keeps computing its own
  subresource pointers.
- Settle before dispatch, or make it a stop condition: whether the lock returns CPU memory on our
  build, whether the writer has an end-of-write call (often none), how many levels it writes, and
  whether the existing layout planner reproduces stock's per-level offsets for that description.
- Check every path that assumed the record's data pointer is null (view creation, retirement, the
  stock destructor's ownership flag): a staging pointer must never be freed by stock.
- Give the worker an explicit stop condition for the part you could not prove ("if the lock yields no
  CPU pointer, stop and report the fields"). A worker that stops there with the missing facts costs
  minutes; one that improvises a hook costs a wrong design.

## Worker logistics that cost time when missing

- Workers refuse briefs that ask them to find a cause ("determine why", "diagnose the refusals") under
  the orchestrator-diagnoses rule. Read-only *mapping/spec* briefs (classify every X, write the spec of
  function Y) are accepted. For a "why is this refused / why does this crash" question, run the probe
  yourself (disasm, exec_probe, pseudo-C, objdump of the ELF) and hand over the finished rule.

- Long briefs: write them to `target/<round>-briefs/<name>.md` and pass the path; the delegate call
  carries only a summary of the diagnosis. Put the shared recipe in a tracked doc, not in each brief.
- Each worker needs its own cargo target dir. A fresh one fails building sdl3-sys, so have it copy a
  prebuilt worktree target dir once. Never let a worker build into the integrator's target dir: a
  concurrent build there replaces the DLL the integrator is about to boot, and the boot result is then
  about the wrong code (re-merge, rebuild, re-boot when in doubt).
- A worktree has no `_decomp` or `target/ps5-boot-current`: tell the worker to junction them.
- Workers on parallel branches where one calls a function the other rewrites must keep its name and
  signature; say so in both briefs.
- A harness may refuse a worker's write to `AGENTS.md`. Do not route around it by merging the branch's
  version: keep the file unchanged in the merge, show the user the old -> new list of rule changes and
  apply only on approval.

## Consolidation requests ("optimize, simplify, one branch")

- Branch state first: `git branch --no-merged <trunk>`, worktree list, untracked files. Merge what is
  clean and consistent with the current direction, boot once to show no regression, tag obsolete heads
  under `archive/`, fast-forward `main`, delete merged branches, remove worktrees without `--force`;
  for a dirty one save `git diff` (and a `write-tree`/`commit-tree` tag for a staged index) before
  forcing.
- Anything used daily from `target/` (boot scripts, crash-pc helper, IDA query scripts) gets promoted
  into `tools/` and exercised once: the first run of a promoted script usually exposes a path bug.
- Run read-only audits in parallel (dead material, installer layer, Rust runtime, docs/hygiene), each
  writing a report with file:line evidence; decide the order yourself and record it in
  `docs/design/overhaul-plan.md`. Do not clean code the redesign is about to delete.
- Deletions are accepted on evidence: staged image byte-identical before/after, export count drops by
  exactly the removed exports, no previously passing GPU-free test fails.
