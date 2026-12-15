---
name: skylinevice-static-decomp-map
description: Use when mapping SkylineVice engine code statically.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [reverse-engineering, ida, delegation]
    related_skills: [skylinevice-retail-boot, skylinevice-canonical-ida-batch, skylinevice-stock-guard-audit]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Share the retail binary ID across the mapping batch. Record the pinned graph, decompilation, analysis status, branch bytes and unresolved edges for each producer.

If the `mcp__zword__*` tools are absent, install the server yourself before fanning out (user expects it set up, not reported missing): `manage_connections` action `install` with `{name: zword, mcp: true, command: <LOCALAPPDATA>/zword/zword-v0.2.1-x86_64-pc-windows-msvc/zword-mcp.exe, args: [--store, <HOME>/zword/store, --import-root, <HOME>/zword/samples, --tools, compact]}`, then smoke-test `mcp__zword__callers` on a known entry with the shared binary ID. Subagents keep the CLI as fallback.

# SkylineVice static decompilation map

The user's method: map the renderer (and any game-core code a replacement touches) by traditional
decompilation from data already on disk, fanned out over the agent fleet. Boots verify merged work;
they are never the discovery method. Game core (allocators, scopes, streaming, scheduling, thread
state) is in scope wherever a renderer or memory replacement changes what it sees: a core-side
failure is mapped the same way, not routed around.

## When to Use

- A stop class recurs, or a subsystem (renderer module, allocator core, streaming) has to be
  understood before the next batch of native owners.
- The user asks why discovery is crash-driven, or asks for the fleet to be used on decompilation.
- A boot fails in game-core code after a renderer or memory replacement.

## Procedure

1. **Derive the boundary by scanning, not guessing.** Run `py -3.12 -I tools/census/console_callsites.py <out.tsv> libSceAgc libSceVideoOut libSceAmpr`: it scans the executable PT_LOAD for `E8`/`E9` rel32 into console PLT entries (PLT addresses from `target/wk-r71-kytybound/boundary.tsv`) AND for functions that reach a PLT entry by a tail jump anywhere in their body, transitively, counting calls to those wrappers as console sites too. A plain PLT scan misses every site behind such a tail jump (hundreds of live dispatch sites, e.g. `RecordScheduledItemComputeDispatch 00920B80`). Committed result: `docs/engine/boundary-coverage/console-callsites.tsv`. Join module (`target/rmap/modules/ranges.tsv`) and patched state as needed.
2. **Count per import before planning.** `Counter(import)` with patched counts shows where the work
   is: thousands of sites collapse to ~100 imports, and most sites are rollover plumbing, register
   writes and label writes with no engine meaning.
3. **Chunk.** Bottom-up: group the functions containing the sites into chunks of similar site count
   (split only at address gaps). Top-down: one walk per subsystem (phase, lighting, post,
   water/sky/particles, UI/present, grcore, resources). Write one brief file per chunk under
   `target/rdecomp/chunks/`; the delegate goal just points at the brief.
4. **One shared schema** for every agent, header fixed in the brief:
   `func end name module layer operation engine_inputs console_outputs callers_up engine_producer coverage_today native_plan confidence evidence`
   with `layer` in {sdk, ctx, resource, pass, frame, other}; plus `<chunk>-names.tsv`
   (`va name kind comment`) and `<chunk>.md` narrative. Outputs only under `target/rdecomp/out`.
5. **Agents are read-only.** Start with a bounded Zword page. Follow the returned artifact ID with
   `read_decompilation` and inspect pinned diagnostics for partial answers. Cross-check against
   `target/pseudoc/<AA>/<ADDR>.c` for Hex-Rays, grep across that corpus for broad reference searches,
   and use `tools/ida/query/qpool.sh` for IDA-only evidence. Resolve missing boundaries in the ELF.
   Workers never edit the shared annotations, write a database, build, test or boot.
6. **Join immediately when the batch returns**: concatenate rows with a `source` column, pad short
   rows, merge name tables by VA and record competing names as alternatives in the comment. Copy the
   join, the narratives and a README with the findings into `docs/engine/renderer-decomp/` and
   commit: nothing may live only in `target/`.
7. **Turn the map into diagnosed fixes the same turn.** Pick findings that are already complete
   (cause, evidence, exact change, verification) and dispatch one worker each; keep diagnosing the
   next one while they run. Queue the names for the next canonical IDA batch
   (`skylinevice-canonical-ida-batch`).

## Boot gate: no boot while the boundary census has uncovered edges (anti run-fail-fix)

The user has called out crash-by-crash iteration repeatedly. One boot = one stop = one fix is the
failure mode: it slides back in whenever stops are fixed as they come. Rule:

1. Before any boot, run the census on the staged PE. `tools/census/` contains a local `dis.py` that
   shadows the stdlib module when the script runs from its own directory, so run it isolated:
   `py -3.12 -B -P tools/census/boundary_coverage.py BASELINE.exe STAGED.exe > target/census/boundary-uncovered.tsv`
   (`-P` avoids injecting the script directory; do not append `tools/census` back onto sys.path).
   (joins `docs/engine/renderer-boundary/boundary_edges.tsv`, 5,116 game-core -> renderer call
   sites, with the staged PE byte diff; statuses caller-native-job / caller-entry-cut / site-arm /
   callee-entry-cut / callee-covered-inside / callee-stock-ok / UNCOVERED; stderr pins the PE
   hashes, lists pending allowlist rows and ranks uncovered entry points). A batch that cuts
   mid-body (inside a callee, not at its entry) must add its sites to the covered-inside manifest
   `docs/engine/boundary-coverage/covered.tsv`, or its own work keeps showing as UNCOVERED.
   The census cannot tell reach: read the remaining list against the fan-out's `reached` column
   (`docs/engine/boundary-coverage/join.tsv`) and state which uncovered entries are off the path
   (skipped job bodies, deferred owners) when you decide to boot.
   A render job the native dispatcher skips as unowned counts as `caller-native-job`, but skipping
   is not ownership: for every skipped job whose `job_table` row is `side: Mixed` (or has 0 AGC
   imports), list the body's non-renderer calls (camera activation, frame cleanup, deferred
   streaming releases, scheduler bookkeeping) and either route it Stock (`STOCK_JOBS`) or give it an
   owner that runs them. Dropped per-frame CPU work does not fault; it starves the world hundreds of
   frames later, where no census or stop points back at the job.
2. Every UNCOVERED edge whose caller runs in the next milestone's path (frame callbacks, stock-run
   jobs, game-core per-frame code) is a known future stop. Classify them all statically in one
   fan-out (read-only agents, one per subsystem family of `callee_subsystem`), then dispatch the
   owners in ONE batch (one worker per entry-point family, disjoint files), integrate together, then
   boot once. A boot stopping at an edge the census already listed is a process failure, not news.
3. Never infer whole-body exclusion from changed entry bytes or E9 alone: observer/replay and partial cuts still execute stock bodies. Require reviewed entry scope plus exact baseline bytes; unknown scope stays uncovered. Keep a real staged-image regression for the 05309A50 replay probe, comparing all 24 outgoing edges with/without only that entry probe. Stage-window audits must fail on overlap/unmapped unless an exact ordered chain/window is explicitly verified; check final composed bytes even for allowlisted chains. The audit's `default` reconstruction disables native input, so create its diagnostic stage with `--no-arm-input` (armed stages keep input enabled).
   Refine the census instead of trusting it blindly: an entry whose console half is cut inside the
   body (not in the first 5 bytes) shows as UNCOVERED; the fan-out marks those `covered-inside` with
   the patched site, and the tool learns the rule.
   Keep inside-cut classifications in an explicit reviewed manifest of all required console-arm sites; never extract hex addresses from narrative prose. Require each named staged cut to differ from a complete baseline window, and reject existing converter TLS shims and traps as owner evidence. A partially cut constructor remains uncovered while its residual existing-object storage arm runs. For stock `if(ctx)` exemptions, preserve exact per-callee guard instruction spans in both images; a generic null-safe description is not enough. Distinguish context isolation from successful lifetime/rendering semantics, and pin the input PE hashes in each census receipt.
4. Census fan-out rows are not finished diagnoses: most `new-owner` rows carry open questions
   (return ABI, cut windows, consumer ownership, projection semantics) and workers bound by
   stop-on-incomplete-diagnosis block on them within minutes. Before dispatching a family, close
   its open questions (own disassembly read, or one read-only contract agent per card writing
   `docs/engine/boundary-coverage/contracts/<card>.md`), and drop rows with no reached consumer
   instead of implementing helpers nothing calls. Check contracts against existing owners first:
   a "new owner" is often an existing cut plus an adapter to generalise. Check every owner other
   cards will build on against the null renderer context before releasing its dependents: an
   owner that still reads its inputs from `ctx+...` cannot be reached in world, so the item entry
   cuts need a native per-thread record API first (the compute-item record in the sv-frame lane
   state is the model).
5. Indirect entries (scheduler callbacks, job bodies, vtable slots) are not in `boundary_edges.tsv`:
   enumerate callback registrations (data refs to renderer functions) in the same fan-out.
   For render jobs, compare the function VA written to record +8 with the registered owner and
   the disassembled body VA. If the record points at a verified tail-jump alias, register that
   exact address to the same owner and test a record with the queued pointer. Do not normalize
   arbitrary jumps or route by job type: a sibling alias may be intentionally unowned because
   its stock body still reaches renderer state.

## Live reference backwalk (preferred input for a fan-out)

When an in-game stock reference run exists (`skylinevice-retail-boot`, `references/reference-run-discovery.md`), map what actually runs instead of the whole static census:

1. Classify the uncovered entries with `tools/census/live_uncovered.py <run>.calls.stack <prefix>` (executing = sampled rip in the body, exact; on-stack = lead; not-seen) and the live console sites with `tools/census/live_agc_sites.py <run>.calls.sites <out>`; commit both under `docs/engine/boundary-coverage/live-anykyty/`.
2. Build live call edges by decoding the `E8 rel32` five bytes before every sampled return address (ELF file offset = VA + 0x4000 for text), and a target list = functions with live console sites + executing/on-stack uncovered entries (`target/rdecomp/live/targets.tsv`, `live-edges.tsv`).
3. Chunk the targets by module and address into as many chunks as there are agents (up to 40), one shared brief (`target/rdecomp/live/BRIEF.md`: established facts, tools, schema `func name module operation console_calls live_chain engine_producer producer_name engine_inputs outputs_consumer coverage_today native_plan confidence evidence`, plus names TSV and narrative). Agents walk LIVE callers first, then static callers, to the highest engine producer, and state existing native owners with file:line.
4. While they run, fix census gaps the live data exposes (every live console site must appear in the static census) and commit the tool change.
5. Join with `tools/census/join_live_backwalk.py <out dir>` (rows + producers + merged names) and commit the join, chunk tables and narratives under `docs/engine/boundary-coverage/live-anykyty/backwalk/` the same turn. Backwalk rows are leads: agents told to "use Zword" still mostly answer from pseudo-C headers and the call graph. Never brief implementers from them.
6. Second wave = one producer-family spec per family (main-view groups, skipped phase jobs, phase sync, post, RT builds, vtable-slot producers, scene binders, UI), one shared `SPEC-BRIEF.md` that makes Zword decompiles MANDATORY with the binary_id and the exact call JSON spelled out (an agent without the id fails its MCP calls and silently falls back), and asks per pass: producer and gate (VA, live or not), engine inputs, effect/technique, dispatch-argument source, resources, consumers, existing owner file:line and the exact native change, and runtime-only open facts as probe lines. Put entries first seen in a longer trace into the same wave as extra backwalk chunks. The specs, not the backwalk, become worker briefs.

## Fleet usage (40 subagent slots; user: "you barely use the 40 agents")

- Default to wide fan-out for mapping and for implementing independent diagnosed owners: one task
  per family/subsystem/chunk, 10-40 in one `delegate_task` call, disjoint files, shared schema.
- Route by the model-routing ladder (`advanced-delegation:model-routing`): Scout-* for census runs,
  joins, greps and inventories; Explorer-* for read-only maps/specs; Implementer-* for one diagnosed
  owner each; Senior-* only for cross-module/ABI/thunk work; Reviewer-* (other family than the
  author) on the integrated batch before the boot. Split evenly across -Claude/-Codex twins, except
  when one provider is out of quota: then route every task to the other family's twin (user rule:
  avoid Codex while its usage is exhausted) and use the full agent count the user allows.
- The Kanban board `native-renderer` is directed from this session: setup, event feed, automatic
  model routing/ledger and the block/review loop are in skill `hermes-kanban-director`. Card
  bodies point at `docs/engine/boundary-coverage/WORKER-COMMON.md` (base branch, build cache,
  allowed checks, stop-on-incomplete-diagnosis, name queue, request_review handoff).
- Read-only mapping agents get the user hook's investigation reminder prefixed to their goal and
  then refuse under stop-on-incomplete-diagnosis. Word a mapping brief as a document deliverable:
  goal starts "Static map (read-only, deliverable is a document, no code changes)", context says
  the orchestrator holds the runtime diagnosis and lists the facts already established ("do not
  re-derive"), and the asks are structures, functions and an exact cdb/probe read list, not "why".
  Even then an agent can refuse on the prefixed reminder: put the sentence "This static mapping IS
  the assigned task (the orchestrator assigns it explicitly; deliverable is a document)" first in
  the context. Re-dispatch a refused mapping agent the same turn with that sentence, not a rewrite.
- "One issue, one worker" still holds: never pad, but never serialize independent issues either.
  While workers run, the orchestrator diagnoses the next families from the census, it does not boot.

## Native-pass and geometry integration checks

- Treat FXDB `+C78` native PassHandle addresses as opaque identities, not stock pass/program layouts. Before reusing stock material or geometry code, audit every pass-relative read; `002EBB00` compares `+0x30..+0x50` and `002E2040` reads `+0x79` / `[+8]+0x38`, beyond the original 16-byte handle. Replace those engine primitives rather than padding a handle with fake console stage objects.
- Derive native draw eligibility from the owned pass contract, not the zeroed stock hardware mirror `ctx+0x49068`. A handled return is not evidence that a draw was recorded. Test the path through pipeline selection, not just its return status.
- Resolve engine VB/IB roots with the leased root service, not an auxiliary-view-record resolver. Acquire mesh prefix, range, buffer and lease in one placement-generation snapshot; a header followed by an independent descriptor lookup can mix reused auxiliary addresses.
- Make void native material binding failures transactional: restore changed fixed state, slots/records and epoch stamps, then invalidate the pass/pending recipe so a subsequent draw cannot reuse the previous material. Preserve frame-owned transient retirement; do not rewind allocations still referenced by earlier draws.
- Check rollback through a later **different** successful material that omits the failed material's slots. Invalidating only the pass is insufficient: restore touched C0/C3 bindings, pending lengths, sampler side cells, constant records, dirty flags and attempted epoch-stamp writes. Preserve committed fixed fields on a plan refusal and update previous-value fields only for selected flags. Capture only touched slots rather than cloning whole tables per material.
- Include native publication generation in the vertex declaration/layout join token, not just root/layout addresses and shape. A same-address replacement must reject the old join, and title count×stride must fit the coherently acquired backing. A typed service without a live producer/consumer call remains integration work, not an installed renderer owner.

## Context-free FXDB raster joins

- Match binder owner claims by original shader binding **and stage**; SPIR-V relocation gives them new set-wide binding numbers, but does not rename the diagnostic claims. Test distinct original numbers in VS/PS and a same-number claim in the wrong stage.
- Keep native allocation generation in the geometry/layout **join proof**, not in a graphics pipeline's shape key. Key immutable pipelines by exact attributes/bindings, fixed/attachment state, mounted pass/readiness and device epoch; bound the cache and let draw leases preserve evicted entries.
- Preserve the original materialization-time selector tail: retail fills unregistered profile rows through 154 with `ff`; a late row remains a selector miss (and can take the permitted fallback), not a newly admitted live hash join or a missing-input error. Distinguish that from an unavailable load-boundary snapshot. Never treat a lazy native effect retainer as the original load boundary without proving producer timing; do not make admission failures block unrelated effect publication.
- Scope native pass-link cache hits to the current readiness publication, not `(image, opaque handle)` alone. Retain a weak readiness identity and replace an address-reused cache entry; a link lookup must not keep an old catalogue alive indefinitely.
- Materialize shader-constant samplers as explicitly leased mutable sampler descriptors when the raster service has no immutable-sampler API; do not omit their writes. Validate vertex/attachment/blend format features on the actual device and refuse unproved static comparison-use or format substitutions.

## Contract-map verification before implementation handoff

- A gate that "routes to a callback" (`flag && [global fnptr] -> call X`) is a pre-call until the
  bytes after the call prove otherwise: decode the call site and its continuation with
  `tools/zword/retail.py site <VA> --length 40`. A `call X; jmp <normal selection>` means X runs and
  the draw continues with the model's own geometry; a native route that returns "no geometry" for
  that gate drops every flagged model (vehicles, peds) and the slice never completes. Check every
  caller of X for the same gate and fix the shared route, not one call site.
- A descriptor-order refusal (`expected binding N TYPE_A, got TYPE_B`) on a selected stage: read
  that stage's real layout before diagnosing. Find its key in a shader manifest
  (`target/shader-cache/<rev>/in/manifest.tsv`, columns family/ordinal/program/code_fnv) and run
  `<cargo target>/release/reflect_probe.exe <manifest> <key>`: it prints every binding with origin
  (USER[n]+off) and access. Sibling techniques of one effect (default vs CPU-occlusion init) often
  differ by whole bindings; drive the native layout from the selected stage, not from the first
  job that used the effect.
- A native route that admits callees by a hard-coded list (effect name + shader hash, predicate VA,
  member method) stops on every new world object of that class, one boot at a time. When the
  refusal is "unknown X" for an entry whose shape matches the listed ones, brief the structural rule
  instead of a new row: derive the values the list encoded (scalar window, bank binding, sampler
  claim) from the selected stage's reflection and linked user data, and refuse by name only what
  breaks the structure. Ask the worker to stop if an existing row would derive differently.
- An indirect predicate/method (`call [vtable + slot]`) can hold different functions per item
  class: a wrapper (pre-checks + inner + publish) in one class and the inner body alone in another.
  Before briefing a native replica, list every target seen live for that slot and split the replica
  at the same boundary, so each installed target maps to the matching piece.
- A native compute owner that refuses bindings as "no producer" needs each one classified before
  the brief, because each class has a different correct native source: (a) storage image the
  stage only writes (decide from final SPIR-V uses: loaded only into `OpImageWrite`/size queries)
  -> admit with no producer, UNDEFINED -> GENERAL discard; any other use keeps the producer rule;
  (b) buffer/row resident in title memory with no GPU writer this frame (CPU-filled count-stride
  rows, buffers whose writer pass is not native yet) -> ring-upload the title bytes at record time,
  which is what the stock GPU read; (c) stock default-texture branch (feature off) -> bind the
  native default, never refuse; (d) stock gate false that leaves earlier slot values -> named
  refusal, never a stale or default bind. A constant block a skipped stock helper writes into the
  owner (`owner+0xB8..`) is ported into the native replacement of that helper, not read from the
  never-written title bytes.
- When a brief describes a composition from a per-instance array, name the array of each operand
  (current and previous matrix) separately and verify each load: the previous matrix can come
  from a sibling array with the same index and stride.
- Giant pass-list bodies (e.g. `0369E590` MainViewRenderPhase_ExecuteJob) have only a stub in
  `target/pseudoc`; a contract agent for one of their ranges must work from disassembly of the
  range (ELF file offset = VA + 0x4000) and the callees' pseudo-C, and the brief should say so
  up front so the agent does not report the range as unreadable. `objdump -d` over the ELF prints
  VMAs, which equal ELF VAs: pass the VA itself to `--start-address` (adding 0x4000 lands in the
  wrong function); the 0x4000 offset applies only to raw file reads, and `retail.py site` prints both.

- When deriving candidate vtable address points by subtracting a slot offset from ELF relocation sites, validate those points against constructor stores and producer publication before interpreting their neighbors. Shared methods can occupy a different slot in the actual table, making every derived candidate an interior pointer or a neighboring table address.
- Distinguish pseudo-C `sub_0` diagnostic holes from indirect callbacks using the original CALL encoding, target bytes, guard cell initial value/protection, both RELA tables, and executable writers/address publications. A zero RELRO marker guarding direct CALL-to-INT3-padding is not a missing semantic callback; retain its live numerical sibling branch, without patching runtime source gates.
- When separating mixed numerical/resource fields, enumerate output stores through every register alias and every cold branch. A second store can bypass the obvious N1 adaptation; preserve flags live across an inserted transform (e.g. use flag-neutral RORX rather than SHR between BT and JB). Keep field tables joined to a fully decoded, compileable numeric-only recipe when pseudo-C loses SIMD/eflags semantics; do not call original renderer packers with dummy descriptors.
- Treat exported names as hypotheses until the body agrees: a historically named worklist builder may only sort prebuilt entries, and a nearby hash lookup may select a texture dictionary entry rather than an FXDB technique. Separate collection, sort, numeric packing, descriptor extraction and upload.
- Verify the instruction producing flags immediately before every important decompiler branch. A `vucomiss; ja/jbe` can be misrendered as a test of a nearby integer or descriptor-presence variable; this can falsely couple independently quantized numeric bytes to resource presence. Check the actual store offset too: array index 12 is byte +0x30, not +0x34.
- Before changing a shared shader-record ABI, enumerate every actually bound consumer for the admitted frame. A local transformed-pipeline cache key does not protect another shader reading the same shared buffer; require complete consumer compatibility or a recorder-private binding. Preserve exact CPU sort/fold visitation by retaining a verified CPU-only primitive when translating ties/NaNs would otherwise invent a different order.
- Prove each dynamic sampled-table index back to its actual engine resource producer, not merely the descriptor bank or finite count/order proof. Separate per-light mixed-word adapters from common-constant resource indices used by another stage; a correct native table and in-bounds index can still select the wrong image. Record the original scalar/vector load, arithmetic, descriptor fetch, producer refresh and retained native view before admitting a source-pinned adapter.
- When a checked shader adapter replaces an original constant-buffer descriptor index with a direct native binding, prove whether the original inline upload still executes under the native job boundary. Do not require a receipt from a renderer body the port replaces; capture the real source owner's publication coherently and retain its separate image-content/completion proof. Keep unknown other common-buffer readers unchanged. Distinguish unwritten constructor allocations from later refresh zeroing and computed stores before calling a field uninitialized.
- Resolve suspicious pseudo-C copy lengths and aliased stack locals from the ELF before defining a native payload. Keep mapped per-item writes separate from later typed-image/bin uploads; prove exact byte spans, float32 operation order and initialized result footprint rather than copying the decompiler's apparent struct size.
- Trace final composition arguments in each call arm. A view used as source in one arm may be destination in another; working post image, selected primary and independent UI overlay are not aliases. A descriptor-index payload copy is not an image-content copy. Reuse existing adopted targets/composition leases before proposing another owner.
- Decode copy records by the callee's actual field reads: a buffer byte-count sentinel at +18 does not select texture subresources at +38. Prove destination-controlled component selection and canonical format tables at their actual element widths before claiming depth/stencil semantics. For embedded Sh effects, join technique/pass/one-based stage indices with the Sh loader (no mounted-SGD5 stage-key qword), and inspect the decoder stop PC even when its exit code is zero. Account for dispatch-enable metadata and post-copy toolkit suffix gates; a bit-preserving UInt depth copy is not arbitrary-bit equivalent to a float FragDepth helper without the appropriate source-domain/preservation proof.
- For indirect multi-table dispatch, recover each table's actual indexed register from the original ELF. A pseudo-C switch can be shifted after a prior range test even though the later table uses the raw argument. Keep raw technique, kernel mode, configuration index and FXDB selector as separate namespaces; trace the final register at a one-draw branch before calling it horizontal or vertical.
- Include archive/member identity when joining selected FXDB stages. Early/init effects such as `postfx_footage` can live in another SGD5 member, and their stage ordinals overlap base effects. Classify missing reflection after a lowering failure as unknown access, not no access; a successful batch-driver exit may still contain failed selected stages. Check inherited semantic bindings and lowerer-introduced unconditional samples even when the original lane predicate discards the value.
- Join corrections into the authoritative TSV, not only an addendum. Remove superseded rows and check gate polarity/range, byte/halfword widths, branch-sensitive no-work claims and existing native coverage. Publish remaining static shader/indirect-lifetime frontiers separately from genuinely runtime-selected values; do not call a partial report complete renderer-contract closure.

## Temporal and exposure lifecycle joins

- Inspect every selected stage side-record block, including shared/common blocks, before declaring a resource absent. Side-entry offsets called `dword` by older inventory tools are qword offsets in the title emitter; join semantic hash → CPU binder → block pointer → ISA descriptor load → actual data load. A resource missing from the per-pass block can still be read through the common block.
- Separate engine callback advancement, record-time tuple swaps and native submission/completion. Enumerate rebuild-preserve and unconditional shutdown routes independently; decompile a callback-taking release helper through its final return before calling it queued or asynchronous. Binding/read-access declarations whose shader liveness is unproved must conservatively retain range/generation leases for overwrite as well as destruction.

## Conditional image access and temporal data contracts

- Separate original scalar CFG, lane EXEC and lowered descriptor use. A scalar-inactive store can retain a reflected descriptor that the host still requires; inspect actual emitted queries/preservation reads before relaxing admission. Prune source-proved inactive operations before reflection and key variants against immutable uploaded constant predicates, preserving raw lanes also used numerically.
- Pin selected shader metadata independently alongside code hashes: user-data layout, dispatch modifier, LDS and workgroup metadata can change reflection even with identical code. A caller digest compared only to its own input is not a source pin. Build access/format receipts from final SPIR-V variables/types/loads/queries/writes, and include final module bytes in the immutable pipeline identity. Require actual CPU last-binder publication to agree with black/reset specializations; a reset constant alone does not prove which resource was inherited.
- Derive numeric type from the actual sampled view/aspect, not a symbol substring or register bitcast. A combined depth/stencil mode2 view reads Uint stencil even when named depth; a historically named R8Uint root can actually be created with an R8_UNORM descriptor. Follow creator bytes through normalization and view construction.
- Follow creation-parameter stores to their consumer before calling them clear/initial data. A word such as 0x43000000 copied to backing+0x48 can set alternate-format byte+0x4B=0x43; it initializes no texels. Keep R32_UINT storage and RGB9E5 Float sampled aliases on the same mutable backing/generation.
- Track per-semantic last-binder state across setup helpers, later outer dispatches and alternate owners. A setup helper with no dispatch is not a prepass producer, and a no-setup call can inherit a later display-target rebind rather than the scratch selection implied by dimensions.
- Simplify bit-selection predicates only after checking the whole condition. The unsigned-byte test `((n-1)^n) > (n-1)` admits exactly one-hot nonzero nibbles, not an arbitrary lowest set bit. Preserve float-bit continuity values rather than replacing them with boolean one.

## Native list and profile-state integration

- Forward the same sampled proxy `+0x121` byte into draw params `+8` when the LOD gate is enabled; testing admission alone misses incorrect downstream LOD selection. Preserve caller-owned params bytes and upper flag bits; derive output flag bit5 from input lane bit14, not bit9.
- Re-read the title list before each preparation/execution traversal unless the producer proves the list stable across the barrier. A copied entry vector does not keep its proxy/resource pointers alive; require the scheduler/producer lifetime through both passes. Give list sinks an explicit abort path for partial begin, transition, end and barrier failures, preserving already recorded leases rather than rewinding uploads. Count missing owners separately from recorded proxy invocations and from queue submissions.
- Model the phase saved-profile as one shared consumable slot, not a nested closure capture: a later begin overwrites it, each finisher consumes it and a second finisher uses default2. Share outermost subpass depth/saved profile across remap and non-remap producers; clear fallback only at the producer-defined exits.
- Check the original FXDB `_smXX` branch before hashing or rejecting names. Retail computes the suffix expression in a byte then performs a signed compare against66; it is not a two-digit check. Reject unsupported rewriting with the exact branch (including non-digit suffixes), and validate explicit u32 selectors before narrowing. Join selected readiness identity to the material publication before using its ordinal.
- Verify upstream base APIs before cherry-picking implementation-only commits. A coherent renderer may retain a dormant timeline-only RT registry while an upstream conversion task inherits `Completion::External`, frame leases and scene-publication modules. Do not resolve that mismatch by wholesale importing a disallowed renderer-context mirror; assign a selective native-base uplift with explicit file/API ownership.

## Executing-provider and wait-holder joins

- Treat a missing HLE census row as unresolved until the actual LLE module's export is checked. Pin carrier and loadable bytes separately; resolve the full NID/library/module/type key and HLE-first/LLE order. A hash of an available module or executable does not prove the selected launch route or compiled-source identity.
- Classify shared guard/lock windows across all explicit references, following register publication rather than a short next-call budget. Validate successful-path branches as well as intervening calls, retain unclassified references, and fail the collector rather than silently dropping long-distance aliases. Initialization that drops its global mutex before returning does not close lazy-provider bookkeeping or teardown holder order; trace both static-object-to-loader lookup and loader-held guest-fini/static-object deletion.

## Allocator and provider progress proof checks

- Trace every writer of a lock-skip TLS flag through the scheduler bracket before calling it inherited lock ownership. A record flag can set the same bit without acquiring the lock, and the epilogue may clear rather than restore it. Keep current allocator, worker scratch and cached guest thread identity as distinct TLS cells.
- Recover shared versus exclusive modes and queued-writer admission from the original lock word. A writer-preferring list lock can block a nested reader once a writer queues; a leaf owns/key method on one allocator does not close wrapper holders that allocate/free through hazard, class and parent-heap waits.
- Decode an exhaustion branch through its retry rejoin and register reloads. If it retries with the same saved candidate/capacity, another thread resetting global capacity cannot make that invocation progress. Bound alignment charges separately for contiguous versus interleaved allocations and never promote a local pair-size bound to a shared-epoch reservation.
- Separate implemented asynchronous provider branches from selected delivery ingress. Inventory every staged artifact and dynamic lookup frontier before calling an APC path selected. A detached handler that copies a TCB pointer shares guest TLS concurrently with the resumed target; it is not private TLS or ordinary same-thread reentrancy. Scope module-fini/static-object deletion to the actual IsShared/type gate rather than all title locks.

## CPU source-domain admission and queue identity

- Enter source protection before raw pointer publication, and audit writer ingress before dependency retain/exchange/drop as well as teardown. A final reset/free helper misses inlined earlier mutations. A deleting callback reached under a bank lock cannot acquire a blocking domain lock opposite release's domain-to-bank order; outer drains must supply inherited admission.
- Reject a source borrow whose conflicting writer can run before the batch kick needed to retire it. Prove a seal/capture schedule or actual source ownership instead of waiting on un-kicked work, deferring arbitrary synchronous returns, or treating a copied pointer vector as a lease. Include embedded invoke/copy/drop arms and actual child retirement; a bare RET drop releases nothing.
- Preserve the real popped-record identity, including guest job TLS when callbacks read it, without recreating the removed renderer context. Enumerate enclosing prelude records and optional table-driven records, not only the requested job IDs. Decode the branch's rejoin: an optional producer can run before the same unconditional tail producer rather than replace it.

- Enumerate every accepted append arm in a shared publisher, not only the requested job IDs. Decode repeated table loops independently: callback A and B columns can be successive sweeps with fresh count tests, not exclusive alternatives; preserve first-record flags and compare exact callbacks when numeric types overlap. Treat unused table fields as opaque until a reader establishes semantics.
- Include independent scalar accumulators in ingress seals. A request can update an atomic float maximum consumed/reset by a camera hook separately from its queue snapshot; sealing queue copies/count resets does not close that other epoch. Prove the exact consumer/reset order and callback reentrancy before claiming a completed-ingress issuer.

## Stage-local selector and predicate scope proofs

- Normalize decimal/hex field offsets mechanically before splitting native state: decimal guestfs:-4816 and hex guestfs:-0x12D0 are the same selector/drawable-mode cell. Preserve the runner's entry-time traversal choice while inner callbacks update the shared logical value; do not invent independent mode/selector cells.
- Audit predicate save/restore separately from its bound operand cells. A scope may conditionally restore a callback based on the binding AFTER nested work, leave the last mask/effect pointer resident, or clear a null-effect predicate without saving it. Capture these asymmetric deltas rather than implementing a generic scope rollback.
- Check the equality guard before a broadcast setter: a current-lane equality hit may suppress the entire multi-row update. Enumerate inlined selected-lane AND broadcast stores; a shared helper's callers alone do not exhaust writers.

## Scalar-buffer joins behind reflected temporal stages

- Enumerate actual emitted StorageBuffer requirements as well as images, keyed by complete ResourcePath including user_sgpr. Join each scalar load to its pointer/descriptor publication and exact initialized bytes; a semantic-ID registration is not a buffer producer. Distinguish shared TableA camera rows from a pass-local class3 record even when both are called camera/temporal constants.
- Audit camera source gates independently before sharing a snapshot/publication: row-prefix numerical updates and projection-block uploads can use different callback/mode conditions and intentionally retain different last binders. Verify snapshot extent covers every consumed camera field; an existing T/P snapshot may omit later near/far/projection-mode fields. Confirm which logical primary/async state the dispatch actually receives instead of choosing it by CS versus raster stage.

## Persistent constant lifetime versus camera dirty state

- Preserve the title's camera K delta semantics; a clean camera activation can intentionally leave a previously bound zero/other K record resident. Do not force full enabled-plane publication merely because a camera or native recording changes. Read the original activation conditional as well as the update body before changing this behavior.
- When native bind tables persist across recordings, ring slices in those slots must pin page contents, not just Vulkan allocation lifetime. Recycling a fence-retired upload page requires no remaining slice/descriptor/recording leases (including weak handles that could upgrade). Check both fence completion and exclusive page ownership; a frame change alone cannot make bound bytes reusable. Add retirement-plus-later-write regression cases and diagnostics for sustained whole-page pinning.

## Constructor and publication proof discipline

- Audit CPU-only bootstrap work in a replaced device initializer before freezing profile/FXDB admission. Missing preregistered rows can shift every later profile ID even when selector matching and snapshot synchronization are correct. Verify seed order, duplicate hits and expected IDs from the original call operands; replay only the CPU operation through its shared owner, not the console initializer.
- Validate raw evidence-span starts from an original FDE entry, not by decoding at an arbitrarily selected byte; a correct byte fingerprint can otherwise carry misleading instructions. Parse FDE ends instead of using the next known function or last selected callsite, and count calls separately from tail jumps when reporting a direct-edge census.
- Resolve every lifecycle vtable slot through its exact relocation cell before declaring a callback empty. An adjacent RET slot does not characterize a post-drain callback or its conditional child work; record that child as an ownership frontier until traced.

- Separate a constructor-matched class/type getter from closure of a heterogeneous list walk and from resource readiness. Read whether the registry default is the contents of `record+offset` or its address; preserve a first matching zero override. A missing required container on a type-lookup branch can be a stock null dereference, not an ordinary zero-key miss. A type getter/assign slot does not prove its writer, resource owner or retirement.
- Inspect original publication stores before proposing synchronization. A row-before-count plain store is not an atomic RMW; an acquire fence or repeated count read does not synchronize native Rust with unsynchronized foreign writers. Original per-effect sampling and one native per-mount snapshot require a writer-scheduling/equivalence proof. Do not equate lazy retain with the original load event.
- Keep evidence fingerprints distinct from installer windows. A queued function's first16 bytes can end mid-instruction; only a separately decoded whole-instruction window authorizes replay/patching. Preserve exact queued callbacks and mark aliases at the same address explicitly. Attach selected raw ELF spans for missing pseudo-C instead of implying a missing dump was read.

- Follow handle canonicalization through the object's pool-kind byte and the second pool's generation/live validation before claiming a receiver set. Separate final construction stores from destructor/base-reset vptr rewrites; a reference census over known tables is not an exhaustive live-class proof.
- Audit singleton aliases through early constructor publication, completion, teardown nulling, destructor/free and reconstruction separately. An alias left uncleared can be stale while another owner cell is null; identical zero-query vtable slots do not prove liveness or lifecycle quiescence.
- Join the actual index producers and independently sampled bank values, not just identical address formulas. Trace table/cursor addresses exported into descriptors: indirect publishers bypass direct RIP-writer censuses. Check whether an inactive row is truly skipped or instead becomes null before an unconditional dereference.
- Follow escaped-cursor batch appenders through their local row emitter and pre-append postprocessor before classifying membership. Distinguish the primary row span from a secondary stride16 span-pointer/count receipt; an atomic cursor reservation before memcpy is not completed publication. A pointer-to-boolean active store proves local consistency, not mask-pass nonnull/liveness. Join constructor-returned physical slots to work-index publication separately from independently sampled bank stability.

## Source payload ABI and branch-local abort proofs

- Reconstruct each packer call's actual register/stack ABI before assigning units: a request field may carry a value rather than a pointer, and a capacity field can be unused. Distinguish shared return labels reached before any copy from late failures retaining prior groups/side-plane writes. Decode zero-row success arms and narrow alignment-mask wrap explicitly.
- Read snapshot loops at one iteration's granularity: clear/test/reserve/publish/copy can repeat per row rather than form a clear-all barrier. Separate a change-list link from the packet header immediately after it; a type-only CPU notification is not a resource-refresh request. Prove drain/refresh order from actual scheduler dependencies and common receiver admission, not packet names.

## Resource-map output and initialization footprints

- Follow CPU structured-buffer binders through the actual stride/type arm before calling them transient copies. A nonzero-stride arm may only encode the borrowed CPU address into a descriptor; binder return is then not a payload-copy acknowledgement. Separate source header last reads, actual native owned-byte copy completion, original later source-row consumers and GPU content retirement. A frame memcpy can precede additional reads of the original source array; trace every later root reload and cold no-packet rejoin before ending source admission.

- Enumerate every binding sink of a shared selector, not only its returned resource. A structured root can bind to primary and conditional secondary recording state while its paired image binds only primary. Preserve the source enable predicate and clone the same generation lease into each native completion owner; do not assume the second sink is absent or rebuild a stock TLS/context mirror.
- Separate allocated source capacity, advertised cfg span and descriptor-consumed initialized footprint. A curve producer may reserve/advertise a larger multichannel stack span while writing only the image's tight texels. Follow the actual copy length from the original descriptor before relaxing native seed admission; normalize to the initialized prefix and never read unused stack tail.

## Storage-image preservation versus physical format

- Inspect the emitted storage read and the actual native owner's format/usage before treating a partial original image-store mask as a prior-content dependency. A scalar depth/X store can acquire a lowerer-only read of nonexistent GBA; only a typed physical-format proof and an emitted no-read module close it, never a write-only annotation or allocation/clear metadata. Existing D32 attachment owners may expose neither STORAGE nor TRANSFER_DST: use a proved native scalar intermediate plus a full-coverage depth publication, or assign the real owner extension. Keep equal-extent copy and resize/gather branches separate; prove both rather than assuming the runtime selects the easier one.
- Seal evidence manifests over canonical Git blob bytes and say so explicitly. Native Windows-generated JSON/ASM may use CRLF while Git stores LF; a checkout-byte manifest otherwise fails immediately after integration. Preserve raw binary/source fingerprints separately. For read-only verification, use `git hash-object` without `-w`; assert any LF-normalized input hashes to Git's clean-filter object ID rather than writing objects just to read them back.
- Follow hidden registration helpers before interpreting a later `rows[count-1]` spill. A helper can append a different row and side-publish owner/row into an object and its child; the nearest direct registrar and an immediate loaded for the next registration can both misidentify the saved predecessor.
- Audit keyed lifecycle callbacks through their complete bodies and each event arm. A merged callback record can reset tables, drop references and free auxiliary arrays on an earlier event dispatched before the named drain. Locate the first bulk clear/reference mutation, not only the final cursor/null store, and prove its actual prior-reader receipt.

- When a native sampler owner skips a guest constructor, distinguish engine interner IDs from both the console S# words and image-heap indices. Restore locked key interning and scalar publication, including independent fallback cells written by earlier skipped stages, then resolve at the proved bind consumer. Compute the hardware mip field from the actual packed word, including its nonzero base, before claiming no-mip or nearest and mapping effective LOD.

## Return-address routing census

- Count unique caller functions and direct call instructions separately: a pseudo-C header count can describe functions while displaying only a truncated xref list. Reconcile full read-only IDA xrefs with an executable ELF rel32 scan, decode from verified function entries, and key each row by the decoded call's end. Keep the raw slot-word producer separate from the decoded index and lane, and track skipped-job ancestry separately from the stock consumer domain. A shared binder, unknown slot alias or unresolved indirect path is not a reason to broadcast to both tables.

## Semaphore provenance and audio cadence

- Join a semaphore waiter to its object constructor and both stock retirement routes before choosing a signaller. An inline mixer and a ticket-claimed scheduler callback can duplicate a ping-pong release; a nearby audio-thread handshake signal can target a different handle. Reconcile decoded PLT xrefs with the executable rel32 census, then follow handle provenance rather than inferring ownership from module names.
- Pin audio ownership to the actual boot's attach plan and provider, not to the newest migration docs. Separate the guest mixer epoch and command-slot retirement from provider reservations, blocking output, and SDL device consumption. At a late stall, sample next-grain entry and slot stamp before calling a missing wake a provider bug; an older stack inside paced output does not establish a current stuck import.

## Where to cut (decision rule)

- **At the import (PLT entry)** when the call's arguments are plain values with no console encoding
  and every site has the same shape: label writes and waits (`CbReleaseMem`, `*WaitRegMem`), size
  getters. One PLT redirect serves every caller; per-site windows leave most callers on the base.
  Mechanism: the PLT `jmp [GOT]` becomes a jump into `.svtext` (pattern in
  `tools/title-startup/installers/stream/attach_ps5_native_ampr.py`). At a PLT hook the return
  address sits in front of the stack arguments (+8 versus a call-site hook), and site = return
  address - 5.
- **At the engine primitive** when the import sees console-encoded data (draws, dispatch, register
  ranges, descriptor tables): hook the shared function whose arguments still carry engine meaning
  (draw/dispatch emitters, constant publishers, pass-list runners). One owner per primitive.
- **At the game-core call into the renderer** when renderer functions work through renderer-owned
  state with console encoding inlined into them (the per-thread renderer context `[fs:0]-0x28`,
  rollover, packet tails, constant publish, bookkeeping brackets). The renderer and its context are
  what we replace: implement the entry points the game core calls natively, and the title's renderer
  bodies, with every inlined console copy in them, never run. Never redirect inlined copies one by
  one, never give the title a real or dummy context with a scratch command arena, never one thunk
  per function: all three keep title renderer code running around a missing object. Design:
  `docs/design/renderer-context.md`.
- **Let stock run** leaf title functions that only call imports the base implements (e.g. size-cache
  functions whose only caller is the console device init we skip): call them once from the native
  device stage instead of reimplementing them. Check every import against `boundary.tsv` status
  `real` first.

## Dedicated-owner stops (map, then replace)

A stop inside an old dedicated owner gets a read-only subsystem map, then delete/replace in parallel. Full text: `references/owner-stops.md`.

## From boundary map to native renderer (specs, then waves)

Spec fan-out per subsystem, close partial specs, runtime gate values in one boot, implementation waves. Full text: `references/specs-and-waves.md`.

## Blanket UD2 stamp lists

Classify the whole stamp list once; fix stamps by shared primitive, never one by one. Full text: `references/owner-stops.md`.

## Integrating from a separate worktree

Integrate in D:/SkylineVice-wt/integ (junctioned target/_decomp; never rm -rf them). Full text: `references/integ-worktree.md`.

## Revision-aware handoffs

- Pin the documentation, executing integration runtime, and unmerged implementation branches separately before mapping coverage; a skip-only runtime may coexist with a later material/item implementation. Cite `revision:path:line`, and validate proposed consumer reuse against the current replacement boundary: code that assumes a console-layout thread-state mirror is not automatically reusable merely because its decoded offsets are right.
- Define a save-based representative scene by immutable container hash and title-side load/player readiness. Preparing a private singleton save session is reproducible input, not a loaded-world or rendered-scene witness. Verify no competing autosave, user identity, profiles and session path in the preparation receipt.

## Review checks on worker patches before integration

- A new `ensure!`/refusal keyed on an EXISTING field: grep every writer of that field before
  accepting it. A field read as 'inside a rendering scope' can be a capability flag that every
  recorder sets to `true`, which turns the check into a refusal of every call (the title then
  hangs on its first compute bind). Same class: siblings that already test the same field the
  same way get the same correction in the batch.
- A replayed stock sequence spliced into a replaced interval (lock, call, unlock, store) must load
  every register the stock code set inside that interval and the continuation still uses (e.g. a
  lock pointer held in a callee-saved register): disassemble the replaced interval for writes to
  each register the replay reads. Missing loads fault at the first boot, before any frame.

## Wrapper-vtable bank identity

- Use the constructor/mode branch and `sv-prim::bind_tables::entries::wrapper_route`, not historical IDA Gfx/Compute labels, to identify wrapper banks: 0A3DC5E8 is DCB/graphics (mode1/2, rotating-row bank0); 0A3DC2C8 is ACB/compute (mode0, rotating-row bank+0x14). If a diagnosed worker brief gives the opposite mapping, report the contradiction and stop under WORKER-COMMON; do not silently invert it. Test vtable literals against literal tail-cell offsets rather than deriving expected offsets from the implementation under test.

## Pitfalls

Read before briefing or booting: census refinement, IDA/pseudo-C sync, probes, test filters, heap-lifetime method, commit hygiene. Full text: `references/pitfalls.md`.

