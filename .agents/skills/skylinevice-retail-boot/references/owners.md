# Primitive owners, null-shell stops, the cut census and the tracked cycle

Use when a stop is a trap or refusal in OUR thunk on a path that is plain title CPU code,
when planning which module to migrate next, or when running an integration cycle.
Design of record: `docs/renderer-cut-rework.md`; order of the wider cleanup: `docs/overhaul-plan.md`.

## The tracked cycle

Single branch `main`; workers in worktrees under `D:/SkylineVice-wt`.

```
bash tools/boot/integrate-boot.sh <prefix> "<branch> <branch>" "<filter> <crate:filter>"
bash tools/boot/boot-only.sh <prefix> <plan-name>      # reboot an exported plan (TRACE_DIR/TRACE_PROBES for svtrace)
```

`integrate-boot.sh` merges (and verifies each merge landed), touches the crates, runs the stage
gate, the named `--lib` test filters, the two-pass plan export, an unattended boot and a summary
(refusals, last lines, fault registers, `thunk-at.py` on the crash pc). Env: `BOOT_SECS`,
`SHOT_AT`, `SKIP_BOOT=1`, `SKYLINEVICE_PKG`. Loop scripts live in `tools/boot`; anything useful
that exists only under `target/` gets promoted and committed.

Render-job mode: `SKYLINEVICE_NATIVE_JOBS=1` routes render-job bodies through the native frame-graph
dispatcher (unowned bodies skipped), `=observe` runs stock bodies and logs job types and drain order,
unset = stock. For a frontier, boot both modes from one build (`integrate-boot.sh` then
`SKYLINEVICE_NATIVE_JOBS=1 boot-only.sh <prefix>b <prefix>`): stops that occur in both are outside the
jobs; stops only in stock mode are inside stock job bodies, which the native passes replace instead of
fixing their UD2 stamps one by one. The same frontier can stop at different sites between runs: compare
two runs before naming the next fix.

## Recognise the stop class before fixing anything

Symptom: silent UD2 / named refusal inside our thunk section (`py -3.12 tools/boot/thunk-at.py <pc>`
names the nearby title site and host import), at a load of an engine global or just before a call
to a generic engine routine (rotating-buffer lock `0133E600`, lane index `0021EC00`, a binder).

Cause pattern: an old dedicated module replaced a creation call (buffer factory `02F3FB60`,
`025D58D0`, `014C9990`, texture `01BC7E10`, keyed target `0386A690` ...) at ONE call site and left
the engine object/cell null, so every reader of that cell got its own fence. The title code behind
the fence is usually CPU-only.

Do not patch the single site. Ask: which primitive created the object, and does a shared owner
already serve that primitive? Then migrate the family:

1. Let the stock factory run (shell and CPU record real, stock-shaped; legacy descriptor pools exist
   natively, so pool pops are plain CPU code).
2. Native resource keyed by the engine object in the primitive's shared registry
   (typed grid roots, `sv-prim` prim_misc structured children, rawview, texfamily, keyedtarget).
3. CPU-written data: either `+0x18` IS the persistent mapping of the native buffer, or one hook
   after the title's write/unlock re-uploads. Never a hook at the lock.
4. Delete the dedicated module's arms, fences and exports; readers run stock.
5. A reader that ends in a console-context/AGC call or feeds a GPU pass (compute graph, shadow
   classification) is a real native feature: say so, do not remove-and-hope.

Second stop class, not fixable by a primitive owner: the stock continuation dereferences the
per-thread renderer context `[fs:0]-0x28` (null on this build) or runs inlined console encoding
(rollover, packet tails, constant publish, `mov byte [ctx+0x12124],1` before `0023F890`). That code
is renderer code. It is replaced at the game-core call boundary by the native renderer
(`docs/design/renderer-context.md`, specs in `docs/engine/native-renderer-spec/`), never by
removing the fence, thunking the inlined copy, or supplying a context. Look the function up in
`docs/engine/renderer-boundary/boundary.tsv` (RENDERER / MIXED / GAME-CORE) before deciding which
class a stop is.

Render-job worker loop (`FrameMarkerWorkerThreadEntry`): replacing only the job-body call is not enough.
The consumer also touches the renderer context before the call (per-job context reset), after it
(post-job renderer callbacks, span close and submit) and at the next iteration / drain path (command
storage restart). Cut all four context-only regions together when native jobs are armed, replay the
game-visible stores (busy bytes, slot loops, TLS flags, freelist return) in stock order, and keep stock
exactly when disarmed. Classify every instruction of a region (context-only / game-visible / callback)
in the brief before cutting.

A re-bind of an address that a shared owner already holds means the title freed and re-created the
object there on a path that skipped the retire cut: retire the old entry (refuse only while leased)
and bind the new one, one `observe_once` line; one address hosts one live engine object.

## Engine descriptor heap (texture views)

The console T32 descriptor heap is the title's texture alias pool: stock device init publishes
`[0E7911F8] = pool base` and `[0E3840F8] = pool count`, view factories pop a 32-byte pool slot into
`view+0x18`, and every heap index the title computes (constants, decoration work records, runtime
T# tables in shaders) is `(view+0x18 - [0E7911F8]) >> 5`. Native views must therefore hold real pool
slots (token header inside the slot, the rest in the registry) and the native bindless descriptor
arrays are indexed by that slot number. A token that points into Rust memory makes every stock index
meaningless and breaks the no-Rust-memory rule.

## Admission rule (applies to every shared owner)

Admit by the primitive's engine arguments (count, stride, kind, format, extent, flags), never by
the caller's return word. Unserved arguments: stock runs, one `observe_once` line with the
arguments; no trap. Caller lists (`ADMITTED_*`, `admitted_caller`, `return_admitted`) are the root
cause of new-game-state stops; the only list that may remain is the precedence list for existing
arms of other modules, and it is tracked as debt to delete.

## Measure with the census, not by counting stops

```
unset PYTHONPATH PYTHONHOME
py -3.12 tools/census/cut_census.py            # target/cutcensus.tsv: site, kind, target, name, ud2, insn
py -3.12 tools/census/cut_census_modules.py    # target/cutcensus-modules.tsv: per owning Rust file
```

It diffs `target/stage/retail.exe` against the stock PE. `call` rows = per-caller arms on a
primitive, `ripload` rows = patched loads of engine globals (fences/readers). Both should fall
with every migration; quote before/after in the handoff. Filter the TSV by address range to see
everything we patched inside one title function before reading its disassembly.

## Briefing a family migration

The diagnosis in the brief names: the creating call (site, arguments from the ELF), the cell(s),
every reader site and what it does (CPU-only vs console/GPU), the shared owner to use, where the
CPU data lives, the retire path, and the tests (stock bytes restored at the former sites,
independent literals from the ELF). Use a previous migration commit as the template. Ask the worker
to list, not fix, sibling families it meets.

Long briefs: write them to `target/<round>-briefs/<name>.md` and pass the path plus a short
summary in `context`; the full text does not need to travel inline.

## Verify the right build

- Workers never build into the integrator's `CARGO_TARGET_DIR` (a concurrent build there replaced
  the DLL that was then booted, giving a false result). They reuse an existing worker target dir;
  a fresh one fails on sdl3-sys.
- When a boot result contradicts the change, check the booted DLL for a string or symbol the
  change added before believing the boot.
- A guard-removal or admission change is accepted when the stage gate passes, the named tests
  pass, and the boot reaches at least the previous stop.

## Repo consolidation (when asked to tidy branches)

- `git merge-tree --write-tree main <branch>` tells whether an old branch still merges cleanly;
  merge it, gate and boot before deleting it.
- `git worktree remove` without `--force` first; for a dirty worktree save `git diff` (and
  `git diff --cached`, or `write-tree` + `commit-tree` + an `archive/*` tag) before forcing.
- Read-only audits (dead material, installer layer, Rust layering, docs/hygiene) can go to
  Explorer subagents in parallel; the orchestrator decides the order and writes it to `docs/`.
  Do not clean code that a pending rework deletes anyway.

## When the user questions the design

Answer with a measurement (census numbers, which lists exist), state the root cause in one
sentence, write the decision to `docs/`, then execute in phases. The user wants root-cause fixes
over per-stop patches and wants the orchestrator to decide and proceed.


## Primitive owners and coverage (learned)

- Before publishing a native CPU record with a null backing pointer, walk every reader of that record and its table slots for unguarded dereferences of the backing (for example `PrepareSelectedRenderTargets` reads `[[view+8]+0x5C]` with no null test). If any exist, publish CPU-shaped backing objects with the engine's real vtables, console words null and registry id 0. Resolve them by identity in one early resolver arm. A retired identity or wrong field is an error, never stock. Null backing is only safe when no walked reader dereferences it.
- A primitive owner that resolves operands (copy `0026A900`, binders) must look them up through the single root front (`sv_prim::startup_prim_rawview::resolve_root`, which covers every native root registry) before any per-family lookup (C08 triple, G5 pooled). A refusal like `view record has null +18 and no native owner` on an address that is a grid root record + 0x40 means the operand is a native grid root whose embedded view fell to the texture path because the buffer lookup only knew some families: widen the lookup at the primitive, do not add a per-caller arm. Probe the call site once (`src=r14 dst=r15 u64[reg+0x18]` and the owner globals) to see which operand and record kind it is.
- In a reader guard on a field that may hold either a native token pointer or inline console words, match the token by pointer identity against the owner's registry. Never dereference it to check.

- Get runtime truth from normal cdb boots with targeted witness scripts (`-ExtraCdb 'a.cdb;b.cdb'`): reader choke points, gate values, Scaleform store loads. DynamoRIO coverage is optional and slow (see the coverage bullet below); do not block a batch on it.
- When primitive owners land, audit older per-callsite modules for deliberate stop thunks (UD2) on calls those owners now serve, and route those calls to the owners. A stale stop then becomes the next boot stop even though the operation is implemented. To find which installer emitted a thunk at a given PE RVA, wrap every installer during a traced scratch attach and record each one's emitted RVA range.
- Stock writes into AGC global tables (e.g. `[0E3BF128]`) fault on PC because only the console AGC device init allocates them, and the PC runtime never runs it. Do not allocate the table: cut at the engine block that produces the resource the write describes, create it natively, and resume the original CPU tail after the descriptor write. `deadbeefcafebabe` in a fault's registers is the stack-protector canary, not a poison marker.

- Replace the console half of a legacy primitive at its descriptor-pool pop, not its whole body. Keep the CPU object stock, leave the descriptor slot null, and key a native registry by the aux object. Readers of the null slot are the follow-on gap, so lower them at shared choke points (`target/census/readers.md`).
- `attach_ps5_arena.read_instructions` reads the live patched buffer. An installer that patches a prologue other installers byte-check must run after them (rawview last; keyedtarget after the last app_retarget; texfamily hooks 01BCBCD0 at entry+8).
- Return-word admission (grid roots `025D58D0`, keyedtarget, texfamily, rawview and similar) never matches a stock call that an installer relocated into its thunk: the return word is then a PE address above 0x10000000, and the refusal line (`unadmitted ... caller, return 0x1007...; stock constructor replayed`) leads to a stock console path a few calls later. When an unadmitted return word is in the thunk region, fix admission for every return-word-admitted primitive at once, not one table entry. The working fix is one final attach pass (`installers/abi/attach_ps5_return_words.py`, run in `attach()` after every installer and before `.svtext` is written): every thunk `call D` directly followed by `jmp R`, where stock calls D at R-5, becomes a jump to a stub `push rax; lea rax,[R]; xchg [rsp],rax; jmp D`, so the callee sees the original ELF return word with registers, flags and stack depth unchanged. Calls the thunk continues after are left alone. Expect tests that compare `.svtext` bytes to need updating for the stubs.
- An admitted caller must never fall through to the stock body of a primitive: every check that still declines inside an admitted arm either serves natively or stops with a typed refusal naming the failed check (`<owner> refusal: which=N caller ELF ...: <check>`). A silent STOCK return there runs the console allocator and surfaces as an INT41 on an empty legacy pool one or two calls later (log pattern: `*_stock_return ... caller_admitted=1`). Accept inputs by shape at the primitive (e.g. any tightly packed single-mip 2D CPU seed whose length equals width x height x bpp), not by per-callsite recipe; per-callsite recipes miss the next caller with the same shape.
- Before counting a primitive owner as progress, check its admission set: an owner whose admission table is empty, or that only claims roots another owner publishes, changes nothing in the boot. Name the first caller to enroll and the readers that must be lowered first in the integration report, so the next round targets that step rather than the hook.
- Coverage capture under DynamoRIO is unsafe on this machine (it zeroes the upper halves of ymm6-15, see the discovery section): treat earlier DynamoRIO coverage data as observed under corrupted state and use the sv-trace thunk layer for coverage instead. Historical notes on the old path follow. Coverage capture (`tools/title-startup/coverage-capture.ps1` → `coverage_resolve.py` → census join) used DynamoRIO `-late`, because TTD needs admin on this machine. Keep coverage boots and debugger-witness boots separate. cdb software breakpoints break under DynamoRIO: the patched `int 3` executes from DR's code cache at an address cdb does not recognise, and the profile ends there. DR also raises and handles its own first-chance AVs (`safe_read` during block building), which the boot profile treats as a title stop unless faults inside `dynamorio.dll` are passed with `gn`. Run CDB witnesses (`-ExtraCdb`, `-StartupSite`) in a normal boot. The DR client streams its log because the process can be killed at any point.

Survey-boot lessons and the batch workflow: `references/survey-and-batch-workflow.md`.
