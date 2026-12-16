# Renderer coverage scan design

The question for a build is which engine requests can reach a verified consumer, and what evidence is missing for the rest. The scan publishes **inventory validity**, **open obligations** and **execution evidence** separately. A verified receipt means the listed inputs reconciled. It never grants rendering credit. No static walk can establish that every dynamic callback has been seen.

## City179 row 22 textures

Both 02349709 and 02349ED2 call the shared 02349720 publication. The first is the outer row callback after 02349940 and the second is inside 02349940. The entry replacement preserves both calls. It selects the fourteen C0 slots using the worker's previous bank, optional wrappers and the two distinct water flag tests. Two already selected records go directly to the tables. The others use texture +28h when present. Graphics and the available companion receive the same ordered updates. Absent wrappers leave their slots alone. A present null texture clears its slot.

The direct native row and the installed entry share the selector. The latter snapshots the records before enqueueing into the running job or updating the active frame's existing tables. The binder requires an owner on the same thread. See [selection](../../crates/skylinevice-arena-host/src/sched/native_mainview/water_row_textures.rs) and [entry](../../crates/skylinevice-arena-host/src/sched/native_mainview/water_row.rs).

On ec056a3b969431b54783150d712af79b913e47b38313d5cd3e9d58475a7aaaae the new entry jumps to RVA 100F2855. The 29-byte thunk calls IAT 0FF03E78 and returns only on status 1. Comparing the previous stage with this one verified all old import names and addresses, every prior .svtext byte and all other original section contents outside the entry and .svboot import layout. Of 5,116 edges, exactly the fourteen in 02349720 changed from uncovered to caller-entry-cut. This measures installed bindings. It does not certify draws or presentation.

## Device context review on the City176 stage

The original ELF has one direct call or tail jump to 08517CA0. At 0854399C the staged call instead reaches 0417C103 and the import `skylinevice_initialize_device_stage`. The false return still reaches INT 41. City176 logged generation 1 on worker 7 after the native context installation in startup_output.rs. The stock context constructor 03B2A590 and console backing setup 03B2A820 survive inside the bypassed body. Only 0851BEBC and 0851BECC receive caller-block credit. The teardown at 084E5998 remains open.

The paired test pins both PE hashes, the original call pair, the redirect, thunk, import identity and failure branch. Changing any reviewed instruction removes both credits. This moves the inventory to 3,715 of 5,116. The two calls establish no new draw or presentation evidence.

## City166 unlinked storage

The City165 color constructor protects the owned prior release at 01BC7EFE.
64 sites now pass the paired review. Two legacy temporal AA calls contain
UD2 and remain open. See [the branch map](../engine/boundary-coverage/live-anykyty/color165-names.tsv).

At 03E93563 native retirement still replays the original request removal.
The return shim preserves 03E9356B. Selector 15 at 03E935C2 requires the
actual guest storage check even after the lease drops. Pool storage and
missing bucket allocators stop before an invalid release. Valid allocator
callbacks still tail-call slot +10. See [the release map](../engine/boundary-coverage/live-anykyty/unlink166-names.tsv).

Row 180 roots at 064DFEC6 and 064DFF35 use wider load-and-call detours.
Dropping the alias precedes dropping the root. Commands keep their leases.
The scan requires the 00C95770 storage bridge for the guest fallback.
The paired test removes the caller and fallback evidence separately.

The 24 open lifetime edges comprise 18 dynamic keys at 0386BC10, two
Scaleform materializations at 01A1AFD0, two legacy AA traps at 062B7290
and 062B7488, the camera teardown trap at 084E585E and one companion
destructor at 08536B80. The paired census establishes static isolation.
The City162 fade stop precedes runtime verification of these changes.

## City161 through City164

The weathering entry and the MainView RT call bring Resource access to
747/747. The latter preserves the other two users of 064137D0. Both
bridges have paired import and continuation checks. The recorded native
MainView path alone cannot establish that the guest fallback ran.

[Keyed buffer review](../engine/boundary-coverage/live-anykyty/buffer-replay.md)
adds 84 calls to Resource lifetime. The paired test walks each caller
in the original and staged PE and checks every predecessor from the last
literal key assignment through the call. The check rejects intervening
RDI writes, alternative entries and unresolved jumps. The production scan
pins both images and checks the exact bridges and key windows. This leaves
91 lifetime sites open and 1,672 across all categories.

## City160 frame constant writers

Three more stock CPU writers account for eight Render jobs calls, now
121 of 370. The full scan covers 3,358 of 5,116 (65.64%). The writes
to context +20 OR bit 40 only after testing the corresponding primary
or companion pointer. The following table lists both indexed and broadcast
stores, including the cold joins into each final companion write.

| Entry | Primary and companion writes | Pinned TLS shims |
| --- | --- | --- |
| 0164B890 | 0164B993, 0164B9DC, 0164BB53, 0164BB9C | 32 |
| 065597C0 | 06559881, 065598A8, 065599A6, 06559BBB | 27 |
| 0395AD50 | 0395ADB6, 0395ADDD, 0395AF72, 0395B199 | 29 |

Each rule requires the full function, its converter range and four zero
callback cells on both images. The similar 016478C0 also has a tail to
01648150 at 01647A66 and remains open pending review of that path.

## City159 worker camera and cascade constants

The paired scan covers 3,350 of 5,116 calls (65.48%). State & targets
gains 27 calls to 00136AE0. The worker keeps the camera swap and CPU
projection updates. The non-null TLS -28 test at 00136B86 controls the
arm containing rollovers 00137C44 and 00137D11. The viewport comparison
checks again at 001373BF. Calls at 001379DD and 00139084 require the
installed 0196D630 and 040A7040 owners. Removing either withdraws credit.

Render jobs gains three calls to 0260C740. The flag and dirty masks
remain CPU work. Primary and companion context writes at 0260C803/C82A,
CA28/CA67, CDE5/CE0C and CF3C/CF7B require the corresponding non-null
TLS pointers. The manifest pins both full bodies, 108 and 61 converter
TLS shims respectively, and their zero weak callback cells. These checks
establish static safety on this pair. They add no GPU completion evidence.

## City137 frame constant guards

Seven calls to 0164BE20 and 02603D00 retain CPU writes. Four context ORs
per helper require a non-null primary or companion pointer. The manifest
pins each full body, the four zero callback cells and the contiguous TLS
shims. This includes the weak tail at 0164C076. The earlier phase-job-1
description of 02603D00 as taking an XMM payload was incorrect. The stores
at 02603E57/3E9C and 02603F91 invalidate +74 and +78 with all ones. The
vector operations merge dirty bits. The paired review now covers 3,320 of
5,116 calls (64.89%).

## City136 frame constant writer

Five calls to 038B01D0 retain the CPU constant and dirty-mask stores described in
[binds-2](../engine/boundary-coverage/chunks/binds-2.tsv). Indexed writes to
context +20 at 038B0236 and 038B025D require non-null TLS pointers at -28
and -3F0. The broadcast loop tests the same pointers at 038B0547 and
038B0565 before branching back to 038B0397 and 038B03D6. The four weak
callback cells are zero on this pair. The manifest checks them, the complete
body and all 28 contiguous converter TLS shims. Mutations of either pointer
path, weak cells or a shim revoke the rule. This brings isolation to
3,313/5,116 (64.76%). Consumption by a GPU shader remains a separate check.

## City134 configured dimensions

The converted and staged images both use the zero weak callback cell at 0A3E9CC0. The [manifest](../engine/boundary-coverage/covered.tsv) pins it alongside both complete helper bodies and the converter TLS shims. When TLS[-0x28] is null, 05E78239 branches to 05E7825F and takes both configured dimensions. In 06527AB0 the width branch at 06527B37 clears RAX at 06527B4B. The height check at 06527BC1 therefore keeps the configured height. The [tests](../../tools/census/test_caller_block_review.py) corrupt these decisions independently.

The two calls from 0600AFF0 and two from 06AA2950 raise isolation to 3,308/5,116 (64.66%). No other call changed class.

## City133 viewport guards

The [phase job review](../engine/boundary-coverage/chunks/phase-job-2.tsv) identified two CPU viewport functions. The [manifest](../engine/boundary-coverage/covered.tsv) now pins the null paths, including the converter TLS helpers, in both PE images. Three calls to 036DD1C0 use configured output dimensions when TLS[-0x28] is null. Five calls to 036DD280 update the viewport object before the null check at 036DD32B returns through 036DD38D. The wrapper also depends on the setter, so changing the setter withdraws both entries. The [regression test](../../tools/census/test_caller_block_review.py) mutates the jumps, setter call, return and TLS rejoins.

The stock-guard count increased from 13 to 21. Total isolation reached 3,304/5,116 (64.58%). The CPU evidence establishes no Vulkan viewport consumption. Job 36 runs behind the existing dispatcher and adds no PE isolation credit.

## City125 review of existing caller blocks

The City124 converted and staged images remained unchanged. The census now verifies 17 additional direct calls against the same 5,116-site inventory. The count of caller block cuts rose from 35 to 52, bringing isolation to 3,289/5,116 (64.29%). These are newly verified routes through existing owners. No new GPU completion follows from the count.

| Caller | Sites | Evidence and limits |
|---|---:|---|
| 06F64750 first scheduler callback | 6 | [Primary and camera](../../tools/census/first_frame_primary.py). Three target calls, worker defaults and the mode switch are inside replaced spans. The camera call at 06F64D78 targets an inline bridge in .elf0. The second camera call and scheduler tail remain in place. |
| 0318C870 initial frame | 1 | [Queued copies](../../tools/census/frame_compute_copies.py). The count test and converter TLS load precede the handoff. The native copy owner rejoins at 0318D894. City124 reported a 144-byte entry on both buffers. |
| 0113C130 regular UI | 3 | [Mode 15 prepass](../../tools/census/regular_prepass.py). The native rectangle replaces the input setup, transient vertex reservation and draw. City124 selected pass 26h with drawing enabled. The earlier clear behind a trap remains uncovered. |
| 0354A0F0 terrain | 7 | [Feedback](../../tools/census/terrain_feedback.py). Three compute sites, the clear and three cold rollover sites lose their incoming paths. City124 logged the empty request path. Page rendering still has a named refusal and earns no credit. |

Run `py -3.12 -B -m unittest tools.census.test_caller_block_review` with the local pair, Capstone and pefile. This [review](../../tools/census/test_caller_block_review.py) checks the imported owners and walks both outcomes of direct branches from each caller. It compares an isolated replacement in the converted image with the actual staged control flow. This prevents a different trap in the same function from supplying the proof. Calls are assumed to return to the next instruction. An unresolved jump fails the review. The live census also requires both image pins and the reviewed code windows.

The MainView dispatcher registers 0369E580 and 0369E590 to the same native owner, but observation mode can still run the original body. Neither the registration nor the trap at 038389B7 in the post chain earns blanket coverage of the original bodies.

## Compare staged builds

Run `py -3.12 -B tools/census/boundary_delta.py target/city21b-coverage/edges.tsv target/city22-coverage/edges.tsv --top 10` with the two saved inventories.
The comparison requires identical call sites, callers, targets and branch kinds.
Review the individual transitions even when the percentage stays flat.
The final ranking counts sites uncovered in both builds. A change to an
existing native implementation may affect runtime results without changing
any of these classifications.

## Camera transform publication

The City104 review of the unchanged City103 executable verifies 25 more
incoming calls. The census now covers 3,268 of 5,116 sites (63.88%).
The [camera verifier](../../tools/census/camera_transform.py) checks both
image pins, each complete function body, the installed jump and its full
native thunk. The three thunks match the installer at IAT RVA 0FF03B30.
All require the whole 0196D630 camera constant owner and its tail jump
through IAT RVA 0FF03A38.

| Producer | Calls | Native branch and original continuation |
|---|---:|---|
| 002EB080 | 23 | After the CPU matrices and clip planes, 002EB37D sends inactive cameras to 002EB52F. The active branch at 002EB38C captures transform and projection for a native job and rejoins at 002EB510. |
| 036640F0 | 1 | At 0366444C the thunk compares RDI to the worker camera. Active rejoins at 036645E1 and inactive at 03664600. Both clear camera +715h. |
| 0198C9D0 | 1 | An already set +715h bypasses the rebuild. Otherwise 0198CBE8 rejoins at 0198CD6A after CPU writes and the common tail sets +715h. |

The three dirty checks still call 0196D630 at 002EB928, 036647E3 and
0198CD88 respectively. [The ELF walk](../../tools/census/test_camera_paths.py)
follows both branch outcomes. It retains the conditional constant calls,
weak calls and stack checks. The unmodified control reaches rollover
011F7180 and slot replacement 009308D0. Neither remains reachable after
the camera substitutions. No credit applies to the separate 00136AE0
activation family.

City103 logged 002EB38C. The entry log alone does not establish that the
job consumed the constants. The other two paths have static evidence.
Run the ABI check with `py -3.12 -B tools/title-startup/tests/frame/test_ps5_camera_cache_cuts.py --staged-pe target/stage/retail.exe`.

## Frame publication and hair compute

The City97 review accounts for 13 previously unclassified calls on the
same staged image. Both checks require the reviewed PE hashes. They
measure isolation from console work. Dispatch, GPU completion and
visible output still need runtime evidence.

* In 0318C870, the two adjacent blocks at 0318CAC5 and 0318D557 replace
  nine calls. The first publishes frame constants through IAT RVA 0FF02088.
  The second binds rotating roots through 0FF02090. Both use the current
  worker's TLS and refuse on failure. The second rejoins at 0318D661.
  [The verifier](../../tools/census/frame_publication.py) checks both
  original spans and both replacements together, including their padding.
* In 06F684C0, the installer relocates the bind and dispatch pairs at
  06F6D5CF / 06F6D5E8 and 06F6EBCA / 06F6EBE6 into scoped item runners.
  [The verifier](../../tools/census/hair_pairs.py) checks both runners,
  their calls to 085425C0 and 08542770, the native thunks at those entries
  and the returns to 06F6D5ED and 06F6EBEB. Both entry cuts must be whole.

## Regular resource access and startup curves

City107 checks three calls inside longer replacements on the same staged PE.
The [resource access verifier](../../tools/census/regular_access.py) follows
0113CD86 and 0113DA3A in 0113C130. Both detours skip bookkeeping for a
null context. For a live context they restore the dirty byte and range
merge, push the original continuation and tail-call 0023F890. Both sites
require the native resource access chain to be installed.

The [curve verifier](../../tools/census/startup_curve.py) checks 0408F836
inside 0408F720. The replacement hands each generated row, descriptor,
clear value and previous image to `skylinevice_publish_startup_curve`.
Failure traps. Success resumes the original 26-row loop at 0408F847.
These checks establish isolation of the three calls. Frame-specific use
and GPU completion require separate evidence.

City109 also checks 0113D4BE. The selected-primary branch replaces the
12-byte block starting at 0113D4B7. Its thunk calls
`skylinevice_regular_attachment_state` with the image, R13, R14 and phase
3. This checks the colorless rebind against the selected depth and saved
viewport. Success reloads R13B and resumes UI setup at 0113CF44. Failure
restores the saved state and traps. The verifier pins all 606 thunk bytes
and the staged rejoin. It credits only this edge through the block.

## Terrain indirection block

City95 adds `caller-block-cut` for exactly 18 direct edges in
`UpdateTerrainVirtualTextureState` (0354A0F0). The cut at 0354D2FD
retains row 54, calls `skylinevice_terrain_vt_indirection` through IAT
RVA 0FF03AA0 and restores the stack guard before 0354E68B. The native
owner in `sched/native_terrain_vt.rs` records pending clear, remap and
update work for FXDB 2691 through 2694. Its error branch traps.

The original ELF direct control-flow walk follows both conditional arms,
falls through calls and follows tail jumps. Model the page cut at 0354BC2E
as rejoining 0354D2F4 first. This excludes the side entrance from 0354D1FF
to 0354E1A7. All 18 sites remain reachable. Adding the indirection cut
removes all 18, including the cold rollovers at 0354F1D1 and 0354F200.
The three feedback rollovers and the refused page work remain open. The
scanner pins both reviewed PE hashes and checks the complete indirection
thunk. A different image needs another walk and import check. This proves
isolation on this build only. It gives no credit for GPU completion.

## Coverage contract for continuation

Start with the union of the stock operation inventory, mounted selections, native source candidates and observed work. A log provides one observation of this union. Loss of a log line must never shrink the expected set. Track three outcomes separately.

| Outcome | Rule | Consequence |
| --- | --- | --- |
| Invalid inventory | Missing or changed inputs, duplicate or omitted identity, contradictory counts, malformed range or stale report | Reject the receipt. Rebuild the affected inventories. |
| Open question | Unresolved branch, missing producer, failed reflection, unknown generation, unavailable observations or unverified execution | Keep the row, identify which evidence would resolve it and continue independent analysis. |
| Verified occurrence | A branch witness and complete causal chain for that occurrence in one run | Credit that occurrence only. Recheck all siblings, zero iterations and other enabled configurations. |

The strict receipt records overlapping counts under `open_questions`. Never sum these to obtain a renderer completion percentage. The current scanner has no general end-to-end verifier. It conservatively keeps every pass open in that category, including passes that have narrower tests. A title need not execute every archived variation in one run.

### Inputs that expose failures before a boot

* `mainview_branches.tsv` covers the full MainView body, independent of the grouped call list and recursive walk. Key edges by instruction VA and arm, including two distinct arms when both destinations coincide. Validate destinations against instruction starts. Preserve external, invalid and indirect targets. A valid target still needs branch semantics and a live witness.
* `native_sources.tsv` lists every file matching `crates/*/src/**/*.rs`, including files with zero matches. `native_failures.tsv` identifies candidates by path and byte interval with enclosing function, line, kind and a short preview. Review all siblings in the selected function before implementing one. Include propagation, checks, explicit errors, panic paths and parser recovery. The scan includes tests and unlinked modules. Check the actual build, installer and caller before assigning a blocker. Macro expansion, generated code, custom error conventions, installer Python and foreign code are outside this syntax scan. The source snapshot describes the workspace at audit time. A historical PE cannot establish which current source sites it compiled.
* `payload_ledger.tsv` reconstructs each ordered partition from decoder gaps. It reconciles the wrapper end, size, hash, status and reference count against the mounted indexes. A reachable interval may contain unclaimed instructions. A tail can contain padding or data. Keep failed CFGs separate. Read `isa_gaps.tsv` and `stage_consumers.tsv` before assigning work.

### Reproducing the world72zb audit

The local `target/coverage-zb` replay uses the world72zb staged executable, boundary census and 74 error logs with companions. It reuses world72n mounted route and reflection tables and reruns the decode and archive checks. Those tables are historical probe results. A matching archive digest establishes identity of the shader bytes. A new compiler, lowering option or binder needs fresh probes. For comparable future runs retain the probe executable digest, source revision and dirty diff, options, mounted digest, device features, driver and pipeline cache UUID with each probe. Treat missing provenance as unknown freshness.

The first linear pass left one indirect jump in MainView. The canonical label `ReadUnlitBoxShapeSelector` and table `jpt_36B7E0C` already describe it. Zword MCP could not read this execute-only segment. The local retail site check and the original ELF agree on the 36 bytes at 036B7DEA. The unsigned check at 036B7DF1 branches to 036B87A5 for selectors above three. Otherwise the jump at 036B7E0C uses signed offsets relative to 09D2F714. The scanner validates the selector instructions, reads all four entries and checks each instruction boundary. In order they lead to 036B7E0E, 036B8681, 036B8498 and 036B85A5. The four edges replace one unresolved jump in the branch report. The independent linear transfer report retains the original indirect instruction.

For this body 3,821 conditional instructions yield 7,642 arms. Another 647 unconditional jumps yield 650 destinations after expanding the switch. All 8,292 destinations are statically accounted for. The scan does not resolve indirect calls by this method. The wider ELF walk has its own unresolved inventory. In this replay 1,393 MainView calls or exits remain outside the grouped plan. The reviewed producer contract links five ripple passes and leaves 29,907 passes open. These numbers measure mapping work.

### Contract for closing a producer family

1. Derive a manifest from the original build before inspecting runtime results. Key by build, root, entry, site, arm, operation and occurrence. Specify predicates, repeat bounds, zero-work behavior, callbacks, dependencies, expected writes, cleanup and successor. Follow indirect registrations and cold bodies. Keep each unresolved target as a work item. Diff the manifest against both PEs and the installed owner. Include operations without shaders.
2. Expand each selection into member, effect ID, technique ID, variation, pass and ordered selectors. Keep actual stage hashes, specialization, vertex layout, attachment state, sample count and required device features. Model fallback, disabled, skipped and cache-hit paths explicitly. Carry the original operation identity through replacements that split or fuse commands.
3. At runtime assign a boot ID, frame epoch, invocation ID and per-stream sequence number. Emit start and terminal records and loss counters. Check sequence continuity and flush receipts. A missing terminal, a dropped stream or an unobserved predicate leaves affected events unknown. Do not infer a disabled branch from silence.
4. Instantiate expected occurrences from witnessed branch decisions and loop counts. Full outer join with observed IDs, preserving duplicate, unexpected, missing and contradictory occurrences. Validate predecessor order and exactly one allowed terminal outcome per occurrence. On a stock failure require the matching cleanup path. On a cache hit require the original generation and proof of unchanged inputs.
5. For GPU work join allocation generation, view format, byte or subresource interval, last writer, visibility dependency, command span, queue submission and completed timeline value. Check the actual downstream read or visible presentation, then last-use retirement. A barrier alone cannot prove initialization. Keep queue timelines separate. Require all child operations before crediting a parent.
6. Test the verifier by deleting one sibling, swapping equivalent hashes between members, truncating a range, interleaving frames, duplicating an event, dropping a terminal, recycling a generation and retiring early. A successful inventory with any such open execution question must not close that family.

Steps 1–2 have partial producer-specific coverage. Steps 3–6 describe the acceptance contract for runtime instrumentation. Existing text logs cannot satisfy it globally.

## Original executable as a third, independent inventory

The converted stock PE can lose reachability before our installer runs. For example, the world72x stock walk from MainView jumps outside the scanned section at 0369E5C7. Comparing only the two PEs cannot recover the rest of that function.

Strict audits now start from the reconciled roots and decode the pinned retail ELF executable segment as well. `elf_transfers.tsv.gz` is a full outer join by site. Preserve each image's transfer kind and target, including returns, traps and unresolved edges. The following partition is exhaustive in priority order.

| Status | Interpretation and follow-up |
| --- | --- |
| outside_elf_walk | Only converted code reached this site. Check conversion thunks, additional roots and staged jumps. |
| elf_only | Neither converted walk reached this original site. Trace the earliest divergent predecessor before assigning an owner. |
| conversion_difference | Original and converted stock differ. Check the staged columns independently, including reversions. |
| stage_difference | Conversion agrees with the original. Check the installed handoff and original continuation. |
| unresolved | All three walks terminate or transfer here with the same unresolved classification. Recover the actual target or exception path. |
| same | The transfer kind and direct destination agree. Operands, surrounding instructions and behavior still require verification. |

Check that the union equals both the PE union plus ELF-only sites and the original count plus sites outside the ELF walk. Compare totals per kind and report unmatched roots. Never collapse multiple sites by target. For indirect transfers the generic walk preserves the site and kind only. The detailed MainView scan also preserves the operand. A decoded direct destination of zero remains a candidate requiring review. Do not equate it with a resolved function.

For a replaced body, add a second independent inventory covering its **whole verified extent**, even where control flow stops at an unresolved branch. MainView uses Capstone over the original bytes and compares against every grouped row at an instruction boundary. Keep cold blocks and unlisted sites. Require an explicit disposition per occurrence before closing a family. Valid dispositions need evidence of a native handoff, stock CPU continuation, engine failure or disabled branch, or a decoding artifact. Record the branch, predecessor, multiplicity, resources and successor. Unreviewed occurrences stay open even when their siblings have owners. A linear candidate alone cannot prove reachability.

### world72x review

The strict replay in `target/world72x-review` used 1,971 roots. Of 882,009 union sites, 460,344 were reached only in the ELF walk. This includes 0369F581, 0369F586 and 0369F58B, the three lighting and weathering calls. A single early conversion jump can remove thousands of descendants from a walk. These counts measure differences in reachability, not the number of missing implementations.

The MainView linear scan found 1,823 direct calls (476 with destination zero), 11 indirect calls and one outgoing jump. The grouped plan names 442 occurrences. The remaining 1,393 transfers require classification. The separate producer contract currently links five archive passes out of 29,912. This is the extent of that reviewed mapping alone.

The mounted RPF reconciled 18,272 stages, 17,549 distinct payloads and 52,747 ordered references. Local extracts under `target/coverage-review` included init 0-0 (336 bytes), main 0-28 (1,648 bytes, 186 reachable instructions in 16 blocks) and main 1-83 (432 bytes, 28 instructions in three blocks). Effect 16 uses 0-28 alone in passes 0, 3 and 5. Fading pass 4 uses 0-31 and 1-83. The pixel stage reflects two read-only storage buffer references. All 12 cascade passes lack a proven list selector in both offline route probes. The replay reused the prior mounted model and proxy probes. It did not establish runtime branch selection.

## How to detect an operation that never logged a failure

Build the expected work from the stock engine before reading any native log. Use four independent inventories. A new entry on either side of a join must produce a row. A zero denominator must have a reason. Keep the following keys and obligations even when there is no corresponding shader.

| Inventory | Stable identity | Required coverage |
| --- | --- | --- |
| Stock control flow | Build digest, registered entry, body, call site, branch and occurrence | Both arms, loop zero and nonzero, callback targets, fallback, cancellation, publication, cleanup and original return. Keep unresolved indirect targets as open entries. Include removed edges behind a hook. |
| Engine work | Parent operation, site, guard, sequence, repeat index | Draw, dispatch, bind-only, clear, resolve, copy, mip chain, transition, allocation, release, present and CPU-only changes. Order siblings by execution. A skipped branch needs an observed predicate. |
| Shader choice | Archive digest, member, effect ID, technique ID, variation, pass, ordered selector index, stage hash | Preserve aliases and repeated selectors. Expand all applicable vertex layouts, linked stages, attachment formats, sample counts, fixed state and device features. Track generic and producer-specific compilation separately. |
| Live work | Boot and build, invocation ID, parent, frame generation, command span, queue and signal | Track input snapshot, branch choice, actual work, result and retirement. Each read needs a producer with matching allocation generation, compatible subresource or byte interval and visible contents. Include indirect counts, sampled aliases, uploads and external imports. |

### Reconciliation and acceptance

1. Freeze the inputs and tool versions. Reconcile roots in both directions against registrations, installed cuts and observed callbacks. Give every unresolved frontier an owner and an evidence location. Reuse an offline probe only when the archive, probe binary, options and relevant lowering sources match. Existing copied probe tables still need that provenance check.
2. Enumerate the stock branch alternatives before consulting installed code. Mark infeasible alternatives only with evidence. For an unknown guard keep both possible outcomes. For loops compare counts and ordered identities, including the final partial chunk. Preserve operations that have no stage or descriptor. Match the installed continuation and list each lost stock side effect.
3. Independently enumerate every archive pass and reverse join to reviewed sites. A pass can have several producers. A site can select several passes. Preserve both multiplicities. Report unused candidates separately from confirmed missing work. Never infer ownership of other variations from one observed pair.
4. For a live invocation evaluate guards from the producer snapshot. Compare the resulting ordered multiset with the actual command spans and all resource accesses. Report missing, extra, duplicate, reordered, ambiguous and mismatched entries. A missing end marker, sequence gap, dropped record counter or log-once stream makes negative evidence inconclusive. Keep unrelated failures in the same report.
5. For each read, intersect the requested interval with all prior visible writes of that generation. Subtract overwritten and discarded ranges and check queue ownership, access masks, layout, mip, layer and aspect. Report every uncovered interval. Verify timeline or fence completion, the downstream result and last use before reuse. Presentation needs a visible frame from that submission. Validate intermediate output at its first real consumer.
6. Reject invalid inventories and stale or contradictory evidence. Publish remaining unknowns with counts by build, root, site, family and first handout. Rank live blockers first, then shared dependencies by affected operations. Keep an unresolved inventory available for triage and normal verification boots. A release claim requires no unknowns in its stated scope and a successful consumer check.

### Main-view call inventory

Strict scans join the original S5 main-view table and generated Rust plan by row, first and last call site, callee label, repeat count and command range. Decode the actual direct calls in the original retail ELF for each span. Count only calls to the same target as its first instruction and require the last occurrence at the recorded end. Reject duplicate sites. The pinned inventory has 323 rows and 442 occurrences. The report preserves group and placement and defaults execution to unknown. This detects drift between the two inventories and original bytes. Both lists could still omit the same new operation. The independent stock walk and indirect frontier remain necessary.

MV-06 illustrates the gap between a group and its constituent calls. The viewport at 0369F4D3 precedes two alternate triples of lighting and weathering calls. A single lighting recording cannot close the two weathering operations. A matching ripple draw and blit count checks cardinality only. It cannot prove order or GPU completion.

### Implemented scope and next instrumentation

The first machine-readable site map in `producer_contract.py` covers the positive-intensity ripple path at 019850A0. The scan writes `producer_contract.tsv` even with no runtime markers. The five pass links describe world72s. All other mounted passes remain explicitly unmapped in this map, including passes with evidence in other reports. The tail test is an open frontier. Site counts are independent of pass counts.

`ripple_contract.tsv` independently expands the live branch marker. The order is wind, first stream, first mips when active, then second stream, mandatory rectangle, optional third stream and second mips. Three empty streams still require the wind draw when selected, the rectangle and both selected mip operations. The receipt checks marker multiplicity against a separate byte count. Regression tests compare all eight first, third and tail combinations with stock order. Neither table proves an issued command.

Next, give every engine handoff a monotonic invocation ID and log its parent and guard snapshot before validation. Emit ordered begin, child, resource access and end records including failure and cancellation. Carry the ID through command span, submission, completion and retirement. Count lost records at the producer. Test by removing a whole silent sibling, changing one stage while keeping totals constant, dropping a mip write, reusing a generation early and swapping queue signals. Each mutation must either fail reconciliation or leave the corresponding claim explicitly unknown. Generic root discovery, dynamic target resolution and this end-to-end event stream remain incomplete.

## What must be counted

| Independent source | Required join | Failure policy |
| --- | --- | --- |
| Original PS5 ELF, converted stock PE and staged PE | Keep ELF VA, image digest, mapping and patch evidence separate. Walk stock and staged code from identical roots. Compare direct edges by caller, site, target and transfer kind. | Reject a stale PE, changed inventory, missing root or substituted edge. Check new VA identities in Zword and canonical IDA before naming. Strict scans include the original ELF. Verify semantic differences separately. |
| Renderer and mixed entries, job enqueue and body tables, direct callers, jump candidates and observed job callbacks | Reconstruct the root set independently of the walk. Retain all roles for each address. Intersect both images with observed jobs by actual entry VA. | Reject lost roots even if both walks lost the same ones. Keep dynamic-only roots visible as `observed_outside_walk`. Add proven registration paths to future scans. A tail candidate can start inside data. |
| Direct closure and address materialization | Compare every decoded transfer site in the union. Retain unresolved calls, jumps, invalid instructions, special transfers and exits from the scanned section even when unchanged. | A removed edge might mean lost reachability. A new trap might be intentional. Require a reviewed replacement and continuation before closing either. Do not equate reachability with ownership. |
| Original RPF bytes and both independently parsed FXDB catalogs | Partition the file, check wrapper bounds, hash each ISA range, reconcile every stage, pass, ordered selector and reflected binding. Rejoin payload digest, decode outcome, diagnostic, loader state, technique and variation to the consumer multiset. | Fail on substitutions, duplicates, omissions, stray records and range escapes. Keep skipped stages, zero-selector passes, unreferenced stages, unresolved spans and opaque bytes explicit. Deduplicate work by hash only where context is identical. |
| Compiler and device probes | Keep primary, fragment, model and proxy results separate. Group exact failures by route. Count distinct affected passes, techniques and stage sets. Rank reflection refusals independently. | A generic refusal may coexist with a successful specialized path. Preserve both. A compiled shader does not establish a bindable pipeline. |
| Boot and comparison traces | Index both log streams, retain unmatched events and ambiguous candidates. Keep the latest normal startup separate from historical sightings. Scarlett arrival order prioritizes PS5 candidates. | Do not merge a successful prewarm in one run with a draw from another. No event means unknown. A comparison match cannot establish PS5 identity. |

## How to triage one batch

Run the [batch and receipt commands](../howto/shader-coverage.md). Use a new directory and fresh mounted probes after shader, compiler, reflection or adapter changes. Hash verification can detect edits to saved probe tables. It cannot prove which executable generated copied tables. Keep raw and generated game payloads local.

1. Check `archive/root_sources.tsv` for observed callbacks outside the walk and `archive/closure_delta.tsv` for newly unresolved and persistent sites. Read `uncovered.tsv`, `frontier.tsv`, `addresses.tsv` and `patch_interiors.tsv` alongside them. The delta compares transfer kinds and targets. It cannot see changed register values on the same edge.
2. Start with current refusals, skipped jobs and missing writers. Follow each to all siblings in `technique_families.tsv`. Use `probe_failures.tsv` and `refusal_impact.tsv` for the shared causes affecting the most passes. The example columns identify one affected selection. Filter the original per-member passes and bindings by the exact diagnostic for the full set. Counts across diagnostics overlap.
3. For each selected pass follow `stage_consumers.tsv` to the member's `isa.tsv`, `decode.tsv`, `isa_ranges.tsv` and the binding origins. Keep dynamic arrays, sentinel rules, counters, immutable samplers, typed pushes, writable aliases and attachments in the same review. Verify both the direct and indirect work producers before changing the binder.
4. Re-run the scan after a normal boot. Record the last confirmed consumer, the first failure and all independent unresolved inputs. Missing evidence stays open. An invalid inventory invalidates the report. An implementation gap does not prevent a verification boot.

## Remaining instrumentation contract

The following joins still require runtime evidence. Keep these fields unknown until their producers emit it. Existing human-readable logs cannot supply a complete ledger.

- **Selection** needs a run ID, frame epoch, job instance, operation sequence, producer VA, member digest, effect ID, technique ID, variation, pass and ordered shader identities. Record empty and failed branches with their actual continuation. Each producer instance can create multiple work items.
- **Pipeline** needs the device capabilities, specialized shader and layout hashes, vertex or mesh path, render target and depth formats, samples, topology, fixed state and dynamic state used. Cache hits need the same identity checks as new builds. Keep specialization failures independent of generic lowering results.
- **Resources** need a stable owner and allocation generation, view format, byte interval or aspect/mip/layer range, access and layout, producer write, upload readiness, dependencies and final use. Join aliases by backing interval. Require every read range to be covered by ordered initialized writes or a verified external input. Track CPU publication and GPU visibility separately.
- **Execution** needs command buffer generation and span, submit ID, queue, waits, signals and completion. One submission can contain many operations. Resource reuse requires completion of every dependent queue. Present needs the acquired swapchain image generation, presentation result and visible inspection. Intermediate work needs its actual consumer and a checked result. Aborts, resets, device loss and failed submits cannot advance the chain.
- **Completeness** needs per-stream sequence numbers and end totals, including dropped records. Detect missing prefixes, interior gaps, missing endings, duplicate identities and conflicting continuations. Keep incomplete traces available for diagnosis without claiming complete observation. Dynamic target sightings must feed back into the static root inventory with build identity and original bytes.

## Completeness checks for each scan

Define the observation period before ranking failures. For a strict local world scan, select the first and last normal boot error logs in the same directory. Enumerate the intervening world logs independently by file modification time and include their available companion streams. Check the list again at publication and during strict verification. A handpicked list with a missing interior boot must fail. Preserve the explicit endpoints and use filename order to break interior ties. Modification times are a local discovery aid. They cannot recover deleted files, reconstruct copied timestamps, prove a log is complete or establish which executable generated each historical event. A bounded historical run deliberately excludes later boots.

Use three independent units of accounting.

1. **Selections** come from the mounted bytes. Check every member, effect, pass, technique, variation and ordered stage list against the catalog in the route, reflection and pass evidence reports. Consume each key exactly once. A duplicate cannot pay for an omitted sibling. Preserve zero-stage selections at pass level.
2. **Resource requirements** come from each reflection result. Every stage reference yields a refusal, an empty result or its full ordered binding list. Classify each binding as read, writable or embedded sampler. A writable declaration may also read. Track kind, origin, dynamic indexing and first instruction. Dynamic array bounds, per-element publication and read-before-write still need independent proof. Never deduplicate requirements across selectors by shader hash.
3. **Runtime occurrences** come from individual messages. Retain the stream, physical line and character offset for each recognized draw, job, compute token and missing-writer diagnostic. Multiple events on one line get separate rows. Leave the line-level credit empty for conflicting attributions. Keep unnamed writers even when the narrower record parser has no match. A skip from an earlier boot remains historical evidence.

For compute diagnostics, retain the raw bounded excerpt when the paired error and resolution lists cannot be decoded. Keep scalar failures separately from resource slots. Associate a slot only when the stage has a single catalog selector and the origin has one binding. Preserve collisions and unmatched records in the source report. A matched diagnostic describes a candidate binding at one observation. It grants no content, ownership or execution credit.

### Acceptance and remaining instrumentation

Reject missing inputs, dropped identities, contradictory counts, duplicate keys and stale digests. Publish unresolved renderer work even when the scan passes. Prioritize a current failed consumer, then walk its candidate writers and sibling requirements. Report unknown counts per execution phase. A current failure takes precedence over any older success. Never combine a build from one run with submission or presentation from another.

Full runtime verification still requires loss-detecting events at the engine selection, resource publication, command recording, queue submission, completion and consumer sites described above. For each producer instance require a terminal disposition for every selected child, including empty, rejected and cancelled operations. Correlate by run, frame generation, operation and child ID. Require a producer manifest and stream end counts before treating absence as meaningful. Derive expected resources from the exact specialized layout and fixed-function attachments, including indirect arguments, counters, acceleration structures and copies. Compare this against the actual resource access history in both directions. Report undeclared accesses, missing bindings, unused declarations and partial range coverage separately. Retain a diagnostic path for commands outside shader passes. A skipped callback can produce zero shader events.

Stop claiming completeness at the first unverified boundary. A reflection refusal hides the binding set. A missing runtime writer is independent of shader translation. A layout transition alone cannot establish initialized contents. A completed queue signal cannot prove that the correct pixels were presented. Reconcile recovered dynamic targets into the next static walk and add a regression fixture for each new omission.

## Regression cases

The main-view job registers `MainViewRenderPhase_ExecuteJobThunk` at ELF VA `0369E580`. Its five-byte jump reaches `MainViewRenderPhase_ExecuteJob` at `0369E590`. Zword, the existing canonical annotation and original bytes agree. A body-only inventory missed the registered entry. Preserve both addresses and their separate evidence. A second candidate at `08F2A0DC` remains speculative.

Water effect 850, technique 4, variation 1, pass 12 selects VS6764 and PS6826. The generic pixel export refusal at stage-relative `0x1278` and the specialized acquisition of 45 slots and seven strides describe different checks. Neither establishes execution. Preserve this distinction when adding device receipts.

## Recording order and blind spots

The strict receipt now requires `recording_order.tsv` and an event count for every selected log and companion, including streams with zero matches. For the job 82 depth and water path, group by stream, owner, epoch, slot and generation. Require exactly one observed weathering reset followed by CS280 and then pass 12 VS6764 PS6826. Count all occurrences before assigning status so a second candidate also invalidates a seemingly unique earlier match. Report duplicates as ambiguous, absent steps as incomplete and inversions as out of order. An unrecognized record retains its source location. The output counts events. When the optional grid list records pass 27, require it after the first three steps in the same stream and frame. A missing grid marker leaves selection unknown. The frame key does not identify a shared Vulkan command buffer.

These are log-once sites. Zero matches leave the path unknown. An incomplete group can reflect suppression or an unselected branch. The report checks observed order only. It cannot infer a queue dependency, buffer contents, dispatch dimensions appropriate for a particular target, or a common invocation from a shared frame key. Keep recorded arguments for inspection. For repeated invocations use explicit operation IDs from the producer and link each command span to its submission and fence or timeline value. Check attachment writes and downstream reads independently before granting consumer credit.

For each additional route, derive the expected steps from the engine branch before adding markers. Record the branch decision even when it emits no commands. Test a missing sibling, reversed order, a duplicate after a complete sequence, malformed data, a different frame key and a different stream. Keep alternative routes separate. Run the full boot window again after changing extractors. The digest check authenticates report contents against the saved receipt and cannot detect an omitted extractor by itself.
