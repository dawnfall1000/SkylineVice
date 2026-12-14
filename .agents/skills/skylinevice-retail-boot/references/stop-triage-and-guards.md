# Stop triage: trace the binary first, let stock code run

The user's standing direction: diagnose stops by tracing and decompiling the title, and do not stop the title with our own guards in front of game code that would simply run.

## Classify the stop before anything else

1. **Our own refusal** (`SkylineVice ... refused: ...` then `int 41; ud2` at a host pc in the thunk area). Ask: does the code behind it need the console context or produce native output? If not, the guard is the bug: remove it (rule below), do not widen it case by case.
2. **Access violation on a small address** (`0x12124`, `0xA38`, ...) with `[fs:0-0x28]` as base: stock console-context code reached with the null context. Find the function, split it into CPU blocks and console blocks, give the console half a native owner or a null-context skip.
3. **The title's own assert**: `int 0x41` at an ELF pc inside title code (not our thunk). Treat as wrong data handed to the game by a native owner, not as a guard. Decompile the asserting function and read what condition it tests.

4. **A pre-placed trap**: illegal instruction (`code=3221225501`) at an ELF pc inside title code, fault bytes `0f 0b 90 90`. An old installer put a `ud2` on a root that was 'not expected to be reached' (e.g. a non-empty deferred list). Look the address up in `tools/title-startup/installers/retail-1.0-symbols.tsv` (column 3) to find the installer line and its comment, then decompile the function under it and check which callees already have native owners before removing the trap: removing it alone can turn a stop into a silent stall.

When two stops in a row are class 1, stop iterating and audit the guard family; most stops in a long session were class 1.

A refusal line that does not print the values it tested is not diagnosable: make the message print them (cells with their ELF addresses, the record description, the recording state), reboot once, then diagnose. Do this before opening IDA.

**Silent trap in the thunk area** (`ud2`, host pc `0x90ffxxxxx`, no `refused` line even with `SKYLINEVICE_STDERR_RELAY=0`): a thunk rejected on its own, usually a return-address chain match. Identify it from the staged PE: RVA = pc - 0x900000000 + 0x10000; disassemble `target/stage/retail.exe` at image base (`llvm-objdump -p` prints it) + RVA and read the success path just above the `ud2` (its `jmp` names the stock resume site), or scan backwards for `ff 15` and map the IAT slot to the export name through the import directory. Then read the installer that builds that thunk. A return-chain match is a caller-identity guard: remove it, pass the immediate return word to the export and let the export serve each route (unknown routes observed, not trapped). A new route for a function that used to be called directly is often the same operation arriving through a queue and a virtual call.

Refusals already go to stderr synchronously (`startup_guard_log::log_now` writes through the relay's direct handle), so a missing `refused` line before a thunk `ud2` means the thunk itself trapped; go straight to the thunk disassembly instead of chasing lost log output. For a stack, read the `ret-candidates` line of the Kyty fault report (stack words in the title range, already ELF VAs): the first one or two name the caller chain; map each with the pseudo-C file whose range contains it.

**Startup-phase assumptions.** Owners written while every boot ended in the title's single-buffer startup phase hard-code that phase: render-buffer index `[0E6B6FEC]` == 0, frame epoch advancing by exactly one, scheduler modes limited to the startup table. Once loading works the title enters its double-buffered frame loop and these fire one per boot. When the first one fires, grep the frame/scheduler owners for the same family (`== 0` on an index cell, exact-successor cursor checks, 'untranslated state' tables) and convert them in one pass. A cell read by hundreds of stock functions as `movsxd reg,[cell]; imul reg,stride` is a buffer index, whatever our symbol calls it; scan all rip-relative references and intersect with our patched windows to prove no native owner indexes by it.

When relaxing a sequencing check to adopt the title's value, also publish the adopted value to the state later owners compare against (e.g. `next_frame`), or the next owner refuses on the mismatch you just created.

A class-1 stop at startup with no `refused` line, right after a change that added or removed arena imports, is usually a shifted import slot: a bridge that addresses its IAT slot by bare offset (`iat + N`) now calls the neighbouring export, which returns false. Every bridge must look its export up with `names.index(b"...")`; grep the installers for positional offsets whenever the import list changes.

When a subsystem starts working (streaming, a store load), one-time arms gated on 'resource is loaded' run for the first time and surface as fresh class-2 stops in functions that booted clean for days. Scan the whole function for the same unguarded context store (e.g. `mov byte [ctx+0x12124], 1` after an `fs:[0]-0x28` load) and patch every site in one batch; the byte is a console 'work pending' flag with no native meaning without a context. Check what follows each store: when the next call takes the context as its first argument (e.g. `RecordResourceAccessBookkeeping 0023F890`), skipping only the byte moves the fault one call later, so the null-context arm skips the store and the call together and resumes after it.

`scripts/thunkat.py <pc>` in this skill does that lookup (exports called before the pc, jump targets as ELF VAs); the nearest jump target just after the trap, looked up in column 3 of `retail-1.0-symbols.tsv`, gives the symbol and installer line.

## Stops that arrive once world content loads

**Named job failure that names a missing receipt** (`native pass MV-xx ... refused ["... needs <range> writes ..."]`): the stop is downstream; the cause is the first producer upstream that left work pending. Read upstream in this order, from the boot log only:
1. The producer's per-unit summary lines (e.g. `grep -a 'range54 slice='`): find the unit with a non-empty `pending={...}` and its count.
2. That unit's `observed ...` line for the pending object (`fold -w 300` it): the reason string names the single failing admission term (an unsupported count, a route like `earlier_callback`, a missing program). Fix that term only; the next boot's pending line names the next one.
3. The sibling stage the stop line itself names (e.g. the min/max inputs `resolved=[...] missing=[...]`) shows which of its other inputs already resolve, so the receipt is the only gap.
A refusal that prints all the resolved and missing inputs together is the pattern every native pass should follow; if a pass prints only its first failure, make it print the full set before the next boot.

These three classes replaced each other boot after boot once the loading screen worked; check for all of them when the first appears.

- **Stock CPU code reads a field of a native-built engine object.** A native object that stands in for a stock one (effect, record, shell) must carry every field context-free stock code reads, not only the ones our owners use. A null-pointer fault inside a libc routine (`strstr`, `strcmp`, `memcpy`) with a title return address is this: decompile the caller, turn the Hex-Rays index into the byte offset, and have every constructor of that native object fill the field (one shared helper, so later constructors cannot forget it).
- **Native declaration owners that keep their object private.** An owner that answers an effect declaration (`RequireRetailRegisteredShaderEffect` result) with a private native declaration and leaves the stock root cell null breaks every later reader of that cell (job bodies, copies into other globals). Publish the effect registry's CPU effect object (`serve_literal(name)`, the same object the stock lookup returns) into the stock root where stock stores it, and treat `root == that object` as ours on re-entry. Likewise, an arm whose rejoin skips a stretch of stock code must replay every CPU store in the skipped stretch (pointer copies between globals, selector bytes); diff the skipped bytes against the arm's writes before trusting it.
- **Stock-run job bodies and the consumer tail.** When the native job dispatcher lets a body run stock (status 0), the worker loop's stock completion tail still closes the span on the null context. Route status 0 through the same native tail as status 1 (call the body, then the native tail), never back into the stock tail.
- **Warm-up primitives.** Functions that only intern console pipeline/render configurations of an effect's technique into a caller's table (prewarm) have no native meaning: native pipelines are built at first use. For a native effect they return what stock returns for a technique without passes (0, nothing appended); when the function dereferences a lookup into a map only a replaced initializer fills, return at entry while that map's count is zero. Confirm from the decompile that callers read no other result. Old thunks at these sites reject with a bare trap; the fix is a few installer lines the integrator writes directly.
- **Dedicated 'cold' owners of rotating buffers.** An early owner that replaces a `02F3FB60` factory call (CreateRetailRotatingSlotTableChildren) with a private native bank leaves the title's shell null or its lane slots empty, and therefore had to trap every consumer: the per-frame map through the generic lock `0133E600`, the CPU writers, the unmap, the readers, the retirement. The stop reads `unlowered CPU map/writer`, is a silent `cmp qword [shell],0 ; ud2` thunk, or is a pre-placed `ud2` from the blanket stamp list in `attach_ps5_arena.py` (comments like 'untranslated root update producers') on a `call 0133E600` site. Confirm by xref-ing the root cell's writer (`qpool.sh <out> x:<cell>`): if the only writer sits inside a window an installer replaces with a native `skylinevice_create_*` export, it is this class. Do not serve the map natively. Migrate the buffer to the shared owners so the stock factory, lock, writers and readers run:
  1. Read the factory call's arguments from the disassembly (mode, count, stride, kind, flags, tags). Flags bit 7 set means typed-grid lanes (`053260E0` -> `025D58D0`, shared owner `prim/startup_prim_grid_roots.rs`: lane `+0x18` is the persistent mapping of a native buffer). Bit 7 clear means structured children (`05326140` -> `014C9990`, shared owner `sv-prim startup_prim_misc.rs`: lane `+0x18` stays title CPU memory, native record keyed by the aux view, so a CPU rewrite needs a refresh hook after the title's copy).
  2. Disassemble every site the dedicated installer patches (map, copy, unmap, each reader, retire) and state in the brief what each does in stock and that its trap goes.
  3. Trace where each reader's output goes before promising the worker a route: if no native consumer exists for any root, the brief says to stop at a log-once observation there and report what the consumer needs.
  4. Ask the worker to list (not change) every other root still guarded the same way, with cell and site, so the next migrations are diagnosed in advance instead of one per boot.
  5. Expect the retire path to need a look: the shared destroy hook can be inlined on a different release path and never fire, leaving lanes registered until a reused address stops a later boot.

## A native model that keeps disagreeing with the game

When a native owner replaces an engine mechanism above its primitives (an allocator, a request processor) and its refusals change shape from run to run, do not relax checks from live values. Each relaxation moves the mismatch one step further and one wrong one crashes in the thunk.

1. Decompile the stock producer and list exactly which fields of the record it reads and which it overwrites. Checks on fields stock never reads (leftover content of recycled nodes, an 'expected region' word, an incoming address) are ours and go; fields stock does read define the model.
2. Read the stock release/free side as well before specifying the native one. Rules taken from live values only must be labelled as such in the brief.
3. Find the mechanism's CPU half and console half. If the CPU half is complete engine code (free lists, split/merge, sub-allocation) and the console half is a few import calls, let the CPU half run as title code and put the native owner under it at those imports. For memory and streaming I/O the provider under it is ours, never the base's (see `stock-on-base.md`); the base's implementation in `third_party/KytyPS5/src/libs/` is the ABI reference. Decide this yourself and dispatch; the user does not want it put to them as a question.
4. Never `continue` past a row inside a planned/credited admission: the plan and the title's credit count must stay equal. A row that needs no native work is still planned and accounted, as a no-op.

## State the replaced initializer used to create

A native stage that replaces a stock init function also removes every CPU table that function allocated (descriptor pools with intrusive free lists, allocator tables, default slots). The first stock pop then asserts 'exhausted' (`head == count`, both 0). When a title assert tests a pool or table global, xref the global's writers: if the only writer is inside a replaced initializer, read that initializer's block and recreate the table exactly (capacity cells, stride, total bytes, free-list fill, mirrors), through the title's own allocator when stock shutdown frees it. Then remove native code that predicted the empty-pool trap.

The same applies to native loaders that return before a stock parse (the FXDB bridges return before `LoadMountedEffectDatabase` parses): every registry the stock parse filled stays empty and its readers fault frames later on a null row (`[row+8]`). Map the parse's writers first (record loop, dedup, hash insert, allocator), then publish by replaying the stock loop on the same title thread inside the bridge: allocate through the title allocator, insert through the stock hash/grow helpers (never reimplement them: layout and u32 arena-relative offsets must match), keep the native catalog in file order with duplicates. Log once how many keys the readers need resolve (`k/N`); that line proves the publication.

Publishing data that a stock function's early exit tested (`if (!row) { flag = 1; return; }`) makes that function run its full body for the first time: its console half is the next stop. When specifying a publication, read the consumers' full bodies too and brief their native owners in the same batch.

## Stale descriptor words

A stock slot release (pool push) zeroes the 32-byte T#; a GPU sampling it reads 0 in every channel. A native draw that finds a published descriptor word whose slot was released must sample the engine's transparent-black default (log once), not refuse: stock does not fail there. Before concluding 'released', re-read the record's live word (`record+0x18`): the owner may have re-minted it after publication.

## Guard policy (also in AGENTS.md, 'Let the game's code run')

- No refusal on the shape of engine state in front of context-free stock code: list contents/lengths, counts and invented caps, object or vtable identity, 'unchanged' settings words, 'first observation', caller/route identity.
- Replace with `sv_core::startup_guard_log::observe_once(site, key, || ...)` (logs each distinct key once, never blocks) and let stock continue.
- Keep a refusal only where native code would draw/bind/free the wrong thing, or where the stock continuation would touch the absent console context or an AGC import.
- A bridge that recognises a closed list of kinds (stores, callers, record types) defaults to 'run stock, observe once' for an unknown kind, never to a trap: the unknown kind is the next piece of content the game loads (the first world model arrived as an 'untranslated store'). Look the object up in the canonical IDA names before briefing; it is usually a sibling of a kind already owned and can reuse that owner's walk.
- A cap copied from a console ring or table (e.g. an operation limit applied to a credit count) is not the game's limit: read the stock function to see what it actually compares.
- Loading a profile-settings save changes settings words at startup and takes different paths than a clean boot; any 'unchanged since startup' assumption breaks there first.

## After removing guards: integrate one batch at a time

- A removed stop can have been holding back stock code that is not safe on our build; it then shows as intermittent heap corruption (the title's own asserts in its allocator or a garbage pointer in a string copy, at varying pcs), not as a named stop. Merge guard-removal batches one per boot so a regression is attributable; do not stack several batches on an unexplained crash.
- Rust-side relaxations log `SkylineVice observed ...`. Installer-thunk changes (a dropped caller test, a frontier that now continues into stock, an admission that became an unconditional jump) change control flow silently: when no `observed` line precedes the crash, suspect the thunk edits first.
- Bisect without rebuilding: every gate leaves `target/kyty-plan/<prefix>.svkp` + `<prefix>-arena.dll`. Rerun an older pair several times with `target/boot-only.sh <new-prefix> <old-prefix>` and a short `BOOT_SECS` cut just past the failure point. For an intermittent failure run each arm at least four or five times before leaning either way.
- To bisect inside one commit, `git checkout <commit>^ -- <one installer file>`, gate + export under a scratch prefix, `git checkout HEAD -- <file>`, then boot both arms.

## Hangs (window alive, nothing advances)

- Take a non-invasive thread dump of the live title; attaching normally kills it. `~*e` with several commands fails in `-pv` mode, so build one command per thread index: `for i in 0..95: "~${i}s; .printf \"THREAD %x rip=%p rsp=%p\\n\", @$tid, @rip, @rsp; dps @rsp L120;"` passed to `cdb -pv -p <pid> -c "<cmds> q"`.
- Guest frames are not unwound: scan each thread's stack words for values in `0x900001000..0x909200000` and subtract `0x900000000`. Stack words are residue, not a call chain: confirm each candidate against a `call` ending at that address, and read the loop predicate of the usleep/condvar site before naming what the thread waits for.
- Read the log tail for a line that repeats just before the silence. A native owner returning 'refused, retry' (result 0) to a title retry loop hangs the game without any crash: the main thread sits in a drain/poll loop while the same refusal line repeats.

## Script hygiene

- Never pipe a runner script that leaves a background `sleep` (PNG trigger timer) into `grep`/`cut`: the pipe stays open until the sleeper exits and the tool call times out. Redirect the script to a file and read the file.
- A boot started under `-CdbScript` writes the title's stderr only when the run ends; judge progress from the user's report or the final log, not from a mid-run tail.
- A runner that merges and then boots can lose the merge to `.git/index.lock` and boot the old tree without failing. Before reading a boot result, confirm the commit is in: `git merge-base --is-ancestor <commit> HEAD`.
- Do not end the turn with only a boot pending: a boot that stops early has its result long before the completion notice. Wait in the foreground (`sleep` then read the log) or diagnose the next item meanwhile; end the turn only when the remaining work is a worker result.

## Trace-first technique

- Decompile with the private IDA copy: `idat -A -L<log> -S"target/wk-r77-me/q.py <out> d:<ea> x:<ea> a:<ea>:<n>" target/wk-r77-frameseq/retail-ro.i64` (never `-c`). If a custom script dies before `qexit`, delete the leftover `retail-ro.id0/.id1/.nam/.til` sidecars before the next run. `idautils.CodeRefsTo` yields plain addresses; `XrefsTo` yields objects with `.frm`.
- For a global that gates behaviour, run a census before changing it: count xref sites and functions, split classifier-only functions from the ones that mutate legacy tables, then probe the entry of each mutating function on our build to see whether it is ever reached. That turns 'is it safe to enable' into a measured answer.
- Read vtable slots from ELF relocations (`target/vtrel.py <addr>...`), not from guessed layouts.
- svtrace probes: one probe per site, site on unpatched bytes; a probe with a low `limit` in a per-frame function is exhausted long before the event of interest: add an `if=` condition on the failing state (e.g. the tested register being zero at the assert's compare).
- Hunting an intermittent crash: load the probe in every boot of a loop (`for i in ...; run-kyty ... -TraceProbes`), stop the loop on a real hit by matching `"k":"probe","name":"<probe>"` (the tracer's 'installed' status line also contains the probe name), and include bytes around the pointer plus the start of its 64 KiB block (`hex[(rbx&0xFFFFFFFFFFFF0000),64]`). Use the same boots to read how far the non-crashing runs get.
- A 'random' bad pointer whose low bits repeat across crashes (same offset, different 64 KiB-aligned base) is one deterministic pointer into a loaded blob, not heap corruption: identify the caller from the probe chain and what data it parses (obfuscated path strings in the function prologue decode with the loop that follows them) before blaming a recent merge.
- Before theorising about register state from Hex-Rays output (`_RT0`, ymm halves), read the disassembly and work out which stack slot the bad value actually came from.
- Do not conclude cause from one A/B boot. A crash that moved when a save was added fired again without it; rerun both arms before telling the user what triggers it.

## Specifying a native resource owner from one probe boot

For a resource class the title streams (textures, buffers), measure before reading thousands of decompiled lines:

1. Probe the creation call (arguments, description bytes, the placement/config struct) and the entry of the function the title calls when the data is complete (record bytes, request bytes, call chain), with `limit` high enough for a few dozen objects. The completion function is the one called after the read lane retires; count its callers (four or fewer means it is the sink for the whole path).
2. Decode the record from the hex against the description you already know (w, h, count, kind, format, mips), and find the data pointer, element count and byte size fields.
3. Check the layout by arithmetic on several records: byte size versus the expected full mip-chain size for that description. A size match proves only what the record DESCRIBES, not what is resident: streamed textures describe the whole chain at the allocated size while only the levels from the request's dropped-level count upward are backed. The console chain is stored smallest level first, so the resident levels are a prefix of the span and the rest is unbacked address space (often a neighbour's slab slot). Read per-level spans from the layout plan, never `count * bytes`, and give binders a view whose base level is the first resident one. Say in the brief which facts are by size only, and have the owner's read-failure line print the description, span and first unreadable page (state/protect from `VirtualQuery`): that one line settles residency questions a size table cannot.
   Decode request/record offsets by writing the dwords out with their offsets before naming a field; a one-dword misread costs a worker round.
   The description byte after the engine format is the console tile mode in addrlib swizzle numbering (0 linear, 5 = 4 KiB S, 9 = 64 KiB S); kind 0 is 1D. A layout planner that only admits the modes seen in startup data refuses the first world asset: extend it from the vendored Kyty tiler, with golden vectors generated by building that tiler unchanged as an oracle (`tools/kyty-tile-oracle`), and check planned totals against the live totals from the probe dump.
4. The brief then has three parts: create the native object at the creation call (no content yet), consume the bytes inside the completion hook (the title may release the pages later without notice), release on the title's own release. Stock descriptor encoding keeps running. An unmappable format is observed and left without a native object, not refused.

## Known mechanisms worth checking early

- **Streamed-resource range.** The engine classifies pointers with `[RendererAmprOwnerRangeBase 0E546058, +0x617000000)` enabled by byte `0E546060`; its free routine (`RetailTlsAllocatorFree 003A4CA0` and inlined copies) skips in-range pointers and asserts `int 41` for unowned out-of-range ones. If native memory hands out resource pages while the range is unpublished (both cells 0), any in-page pointer the game frees asserts. Native pages must sit at window base + logical offset inside one reserved window and the base/enable byte must be published.
- **Null-context draw paths.** A native owner written for the old live-context mode may read back from the console slot table; with the null context its captures record nothing. Before telling a worker 'the native draw takes X from our capture', open the capture code and check it runs with `[HAL+9BA0] == 0`.
- **Patch sites.** The stage gate only accepts patches on bytes that are still stock ELF bytes. `mov rax, fs:[0]` reads are already rewritten by the converter (TLS shim): put a guard on the next stock instruction, where RAX already holds the thread pointer.
- **Recorders.** `host_services::deferred_recorder` proves a live legacy context and refuses a null one by design; context-free owners record through `startup_reader_chokes::with_recording`. `Recording.dynamic_rendering` is a capability flag, not 'a pass is open'. When removing a refusal built on a misread flag, grep every crate for the same test (`rg 'dynamic_rendering'`) and remove all copies in one change: a second copy in a sibling helper is the next boot's stop.

## Briefing workers from a diagnosis

- State which of your facts are measured (probe, log line, disassembly) and which are inferred; workers correctly stop when an inferred step does not fit, and each stop costs a round.
- When pointing at an existing helper as the model, check its preconditions against the new case first (single-stage plan, live context, hand-written shader pair).
- Give expected constants as 'read it from the bytes at <range>' unless you read them yourself.
- Guard-removal or other wide mechanical passes: split by directory across workers, give each a shared helper committed beforehand, and require a table of everything they KEPT with a reason.
