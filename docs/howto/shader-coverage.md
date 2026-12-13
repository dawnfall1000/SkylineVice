# Shader archive coverage

See the [renderer coverage design](../design/renderer-coverage.md) for root reconciliation, shader identity checks, failure ranking and the remaining runtime evidence contract. Use a fresh boundary census and mounted probes for the expanded scan. Older receipts lack these reports.

## Inspect open coverage questions

Strict boundary scans use Python 3.12 with `tree-sitter==0.27.0` and `tree-sitter-rust==0.24.2` alongside Capstone. Run the existing strict archive and receipt commands below in a fresh batch. The new receipt also checks Rust source additions, removals and content changes. Recreate it after edits. Use the same tool versions for comparisons.

Read `archive/verified.json` field `open_questions` first. For the current RT and particle branches filter `archive/native_failures.tsv` on `cascade_route.rs` and function `begin`. Compare both refusals with `archive/mainview_branches.tsv` and the call occurrences in `archive/mainview_transfers.tsv`. Follow the producer and its actual resource consumers before changing a refusal. Review `syntax_gap` rows against source. See the [coverage contract](../design/renderer-coverage.md#coverage-contract-for-continuation) for scope and proof requirements.

For payloads use `archive/payload_ledger.tsv` keyed by member and stage. The world72zb replay checked main 5-3145 (`weathering:CS_Accumulate`, effect 908 pass 0), main 1-299 (`PS_clearRipple`, effect 42 pass 4) and init 0-0 (`VS_AIFPassthrough`). CS3145 has 2,072 reachable bytes in a 2,512-byte payload. Of 14 reflected bindings, five are writable 2D storage images at USER[2] offsets 0xc0, 0xe0, 0x80, 0xa0 and 0x60 in reflection order. Check all five image generations and consumers. ClearRipple has four instructions in 28 reachable bytes, two packed literal loads followed by export and termination. It has no reflected descriptors. These are offline properties.

## Inspect an actual shader

Use the member and stage from the pass row. The extractor checks the sealed summary, index hash, member bounds, full local archive and payload SHA-256. It creates a new file and refuses to overwrite an existing one. Keep extracts and disassembly under ignored local output.

```powershell
py -3.12 -B tools/census/extract_shader.py target/world72s main 1-299 --archive F:/GTAVIPS5/shaders.rpf --output target/world72s/clear-ripple.bin
```

For strict scans inspect `archive/elf_transfers.tsv.gz` alongside `archive/closure_delta.tsv`. Start with original-only sites, then conversion differences and unresolved indirect transfers. Filter `archive/mainview_transfers.tsv` for `row=unlisted`. Join the listed rows by site to `archive/mainview_sites.tsv`. Neither list grants ownership. Strict receipts now require both new inventories and fingerprint the census Python modules. Rebuild previous receipts in a new batch.

For the world72x cascade example, use the extraction command above with `main 0-28`, `main 1-83` and `init 0-0`, each with a separate output path. Compare the digest and byte length with the member index, the reachable span in `decode.tsv`, the ordered pass references and the route results in `coverage.tsv`. The two main samples belong to different pass variants. Never pair them by effect name alone.

For strict scans read `archive/mainview_sites.tsv` by group and compare each occurrence with the actual installed owner. For MV-06 check both alternate triples. Check `archive/producer_contract.tsv` for the reviewed stock sequence and the reverse list of unmapped passes. Check `archive/ripple_contract.tsv` for the expected operations from each MV-06 preflight, including empty streams and unlinked selectors. Read the original evidence column for target failures. A recorded ripple marker gets a separate counts_match only when its draw count agrees with the active wind, item chunks and mandatory border and it reports five blits per selected six-level chain. This comparison cannot establish ordering, submission or completion. Older receipts predate these two required reports.

## What the scan can certify

The scan checks inventory completeness separately from execution. The denominator comes from each original input, including records that no native implementation recognizes. A successful audit means that every expected identity in the checked inventories has a result. It can succeed with thousands of unresolved operations. Read the failure counts and unknown fields even when the command succeeds.

| Boundary | Identity and check | What remains open |
| --- | --- | --- |
| Archive | SHA-256, member, effect, pass, variation and ordered stage references. Compare record ranges and reference multiplicity in both directions. | Dynamic engine selection, material and geometry variants |
| Compiler | Per-stage ISA ranges, decoder gaps, lowering outcomes and per-pass route probes. Preserve failures and untested routes. | Concrete pipeline state, attachments, device limits and shader-visible values |
| Engine | Compare original and installed control flow from the same roots, check uncovered sites and patch interiors against the staged PE. | Unresolved indirect control flow, dynamically registered callbacks and unreachable candidates |
| Producers | Pair related operations within member, effect and variation. Keep unmatched producers and consumers. Rank observed dependencies ahead of comparison-only leads. | Resource identity, generation, byte ranges, formats, write visibility and last use |
| Runtime | Preserve every line and its byte location. Match explicit pass identities, report unjoined markers separately and keep the latest boot distinct. | Logging omissions and ambiguous, interleaved or sampled events |
| Execution | Keep submission, completion, consumer and retirement unknown until tied to the same operation. | A display path also requires visible output. An intermediate path needs a downstream result. |

For a new producer family, derive both sides independently from the catalog or original binary. Include sibling variations, optional stages, empty operations and failure continuations. Add a report to the receipt hash list. Exercise missing, duplicate, stale and ambiguous identities in tests. Require a producer and consumer to share a resource generation and a compatible range before claiming a live dependency. Link recorded commands to the submitting queue and completion value before advancing execution status. Never use a matching stage ordinal, a nearby log line or a Scarlett request as that proof.

## Scan all available boots in a period

Run the boundary census first. Populate the mounted probe files as described below, then use an explicit start and end log. This example includes the six previously omitted boots between world70za and world70zi.

```powershell
py -3.12 -B tools/census/archive_coverage.py target/world72l --boot-window target/ps5-kyty-world70za.log.err target/ps5-kyty-world72l.log.err --archive F:/GTAVIPS5/shaders.rpf --scarlett E:/SkylineVice-Scarlett --require-shallow --require-boundary
py -3.12 -B tools/census/coverage_receipt.py target/world72l --require-contracts
```

A strict boundary audit checks the full local world log window even when given individual paths. Use a fresh batch for a new build. The last selected error log determines the current draw and prewarm fields. Companion streams contribute diagnostics. Check the local file timestamps before using copied logs.

Read these reports under the batch's `archive/` directory.

| File | How to use it |
| --- | --- |
| `descriptor_obligations.tsv` | Filter by member, effect ID, pass and stage. Each reflection result retains a row, with repeated rows per matched compute diagnostic. Use the summary for unique inventory counts. |
| `compute_mentions.tsv` | Inspect unparsed and ambiguous CS tokens, scalar errors and origin details that did not join. A CS token alone gives no execution credit. |
| `job_events.tsv` and `draw_events.tsv` | Filter on the exact stream name for the current run. Check the offset when several events share a line. |
| `writer_mentions.tsv` | Start here for all recognized missing-writer markers. Use `writer_gaps.tsv` and `image_gaps.tsv` for narrower record and image matches. |

## Finding the next missing operation

Start with `archive/technique_families.tsv`. Each row groups all passes under the mounted member, effect ID and technique ID. Its priority starts at the most urgent sibling's priority. The latest log can raise it to priority 1 through a technique-name token of six or more characters or a verified producer marker. The water draw marker at 065143DD uses callback 062D9FD0 and technique ID even when no pass was selected. Name matches can be ambiguous. See `last_log_lines` for the candidate lines. The pass and variation lists are parallel. The lead list identifies the highest-ranked individual passes before any family promotion. Each reason names its own affected pass ordinals. The first Scarlett candidate is a scheduling hint only. Use `priorities.tsv` for each pass's own arrival and evidence. A missed or duplicated sibling invalidates the batch even if its replacement has the same stages.

1. Read the primary and fragment results in the member's `passes.tsv`, then the individual refused rows and descriptor origins in `bindings.tsv`. A stage marked `ready` passed the input adapter. It can still fail lowering, reflection, linkage or recording. Check both the generic result and the exact producer-specific options. Keep a specialized success separate from a generic refusal.
2. Follow the stage back through `isa.tsv` to the SHA-256 and exact byte interval in the mounted archive. Use `isa_ranges.tsv` to distinguish reachable code from unreached spans and payload tails. Preserve unclaimed instructions, skipped wrappers and CFG errors. Keep local extracts and generated SPIR-V out of git.
3. Use `walk.tsv` for per-root attribution and `direct_closure.tsv.gz` for recursive reachability across calls. The latter is a tab-separated stream of image, site, kind and target, with one visit per instruction start per image. It follows direct near calls and their fallthroughs, tail jumps and both conditional arms in the mapped .elf0 bytes. It retains indirect sites, invalid decodes, special exits and out-of-section destinations. A return from an indirect call is explored conservatively. The transfer list omits ordinary sequential instructions. The patch-interior check still applies to the per-root walk.
4. Resolve indirects using the original ELF, registration records, vtables and producer evidence. Add verified callbacks to the root inventory. Inspect transfers to other sections against the installed hooks. The direct walk can include infeasible paths and cannot identify new dynamically computed targets by itself.
5. For each selected operation preserve boot, producer, variation, stage hashes, resource generation and range, command span, queue submission and completion value. Verify visibility, downstream consumption and retirement separately. Where evidence is missing, keep the field unknown. A family with a recorded sibling still needs every other sibling checked.

The receipt seals the compressed transfer stream and the ranked family report. Recreate both censuses on a fresh batch for current contract checks. Historical reports predate those checks.

## Coverage contract for each batch

Use the original ELF, the installed PE, both mounted databases and the ordered boot logs as independent inputs. Inventory before filtering on supported routes. Keep all siblings even when only one technique variation has ever run. A missing row is a scan failure. An observed gap or an unresolved choice stays in the work queue and does not prevent a verification boot.

1. Reconcile the raw selectors with the mounted catalog. The scan in `model_census/archive.rs` decodes and reflects resources independently of lowering. Cache by member and stage, adding the exact vertex producer for a pixel stage. Emit `init/bindings.tsv` and `main/bindings.tsv`. Each selected reference produces consecutive binding indices and a repeated total in `detail`, or one explicit `empty` or `refused` row. Preserve origin, resource kind, access, dynamic indexing and first instruction. A refused adapter includes its reason.
2. Walk selectors again in order in `binding_coverage.py`. Reject missing, extra, foreign, truncated and inconsistent rows, including an out-of-range first instruction. Check the per-member totals against the independent raw inventory. Use `binding_coverage.tsv` to find every affected pass, including passes with zero selectors. A successful reflection leaves ownership unknown. A writable binding alone cannot establish which bytes were initialized.
3. Keep the complete byte index in `runtime_lines.tsv`. Search both streams independently of pass matching and rank in `operation_gaps.tsv`. Preserve repeated markers, including skipped compute entries and recoverable errors before the fatal stop. Match the per-log line counts against the byte index. Marker counts include possible false positives and overlapping symptoms. Suppressed diagnostics remain invisible.
4. Read `writer_gaps.tsv` first for explicit compute writer failures. Split each reported record, preserve root and generation when present, then join stage and origin against **both** member inventories. Emit all candidates or an unmatched row, including unparsed CS writer lists. A unique candidate identifies a possible consumer. It cannot prove the selected member or identify the writer. New diagnostic formats need an extractor and a regression fixture.
5. For each unresolved read, trace the reflected origin back through the engine slot and all enabled, fallback and cache-hit routes. Identify the stock caller, installed replacement and publication point. Require a matching allocation generation, view range, format, subresource contents, upload or prior writer, and dependency into the consuming queue. Detect missing calls by comparing expected operations from the stock branch with observations even when no failure was logged. This branch comparison still requires a producer-specific map.
6. Keep the runtime proof scoped to a boot, frame epoch, job invocation and command span. Join selected pass, pipeline state, descriptors and write set to queue submission, completion value, downstream read or visible presentation, then retirement. Preserve unmatched and ambiguous edges. A cached result needs the prior producer and valid lifetime. Log-only estimates, cross-boot matches and Scarlett order supply investigation leads. The general lifecycle columns remain unknown pending these joins.

Run the normal world batch and repeat the archive audit with the new log last. Recheck with `py -3.12 -B tools/census/coverage_receipt.py target/<batch> --require-contracts`. The current receipt includes the staged PE when boundary coverage is present, both binding files and all three new reports. The flag rejects older inventories. Rerun the mounted census to upgrade them. Run `py -3.12 -B -m unittest discover -s tools/census` for omission and ambiguity tests.

### First full reflection run

`world72scan` reran mounted reflection against the world71w comparison and boot inputs. For archive SHA-256 `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788`, the result was 23,224 references with descriptors, 1,321 explicitly empty and 28,202 refused. There were 271,994 descriptor occurrences across passes. Repeated stage uses count separately. Of 29,912 passes, 8,062 had a complete generic reflection. This says nothing about engine-specific overrides or GPU completion.

One diagnostic accounts for 14,840 main references. The generic reflector requires a dominating aligned V# table load for `USER[0]{0x20}+0x0[]`. Separate access forms and native binding policies before treating these as one fix. For the immediate boot failure, inspect `writer_gaps.tsv` for CS2909 and join the two resource generations independently. The earlier compute skip in `operation_gaps.tsv` is a lead only.

## File and instruction coverage

The retail scan partitions the entire file before interpreting either database. In `verified.json`, `regions` lists each range in file order. The two opaque regions are pinned by offset, size and digest. All space between regions must be zero. A changed envelope, extra tail or nonzero gap requires reviewing the new archive layout even if no shader signature appears. This check does not interpret opaque container metadata.

In `decode.tsv`, `unreached_ranges` lists comma-separated half-open byte intervals as decimal `start:end` relative to the stage's first instruction. An empty field means the decoded span is fully reachable. A dash means reachability is unknown. To inspect an interval in the archive, add the matching member and stage's `archive_code_start` from `isa.tsv`. Check the tail separately in `isa_ranges.tsv`.

For every reachable instruction without a handler, `decode.tsv` now records the mnemonic, hexadecimal program counter and decimal byte width in `unclaimed_sites`. A row such as `op@0x4:4,op@0x8:8` retains both instances. An empty field means all reachable instructions have handlers. A dash means decoding or control flow failed and the entire payload stays unresolved. Python rebuilds the summary counts and first offsets from these sites and checks alignment, overlap, unreachable ranges and the remaining instruction budget. The receipt counts occurrences per stage record, including repeated payloads. Handler selection alone cannot establish that lowering or device creation succeeded.

For example, the mounted CS2906 shader reads two unsigned images at offsets `0x5b8` and `0x5c0`. A pipeline check rejected the entire mixed stage because it also used a floating-point border sampler. Inspecting the actual image loads and SPIR-V sample pairs distinguished those independent uses. Keep the mounted Vulkan test in the batch even when the entire stage has ISA handlers.

The Rust scanner checks contiguous instructions in each block and disjoint block ranges. Python checks alignment, ordering, bounds and the sum against independently counted instruction bytes. Identical payloads across records must agree on the complete decode result. Each record retains its own pass references. The world71h rescan located 841,124 bytes across 9,940 gaps. These bytes could include unreachable code or data. No execution credit follows from classifying them.

## Recheck an existing scan

Run `py -3.12 -B tools/census/coverage_receipt.py target/world71d` before using saved results. From world71d the verifier checks the summary totals against a full receipt checksum and includes both frame job source tables. Rebuild older receipts. The verifier rehashes the original archive, the ordered boot inputs, comparison files, census inputs and the exact report list committed by the audit. It rejects missing reports, changed content and reordered log identities. Paths are local. Regenerate the audit after moving inputs or when using a receipt from before this check. The checksum detects accidental edits. It cannot authenticate the author or establish that a newer boot has been included.

The runtime index also includes each available Kyty companion `.log` beside its `.log.err`. Both files enter the input hashes. A host exception on the companion stream now appears in the latest blocker list even if the last renderer message looks successful. The two streams have independent line positions. Check `runtime.companions` for missing files.

## Untracked image reads

Read `archive/image_gaps.tsv` after a missing tracked producer. The scanner preserves each marker, including malformed ones, and lists earlier scene target creations with the same handle in that stream. Multiple creations stay ambiguous. An image handle can be recycled, so these rows never grant content credit. For the first writable float target at PE RVA 042486AA, the scan checks the mounted deferred_tiled pass and its writable CS280 binding. It includes a preceding job 82 skip line if present. Require an actual same-generation write and synchronization before using the image.

## Water input coverage

Use `water_receipts.tsv` to distinguish preparation from recording and consumer acceptance. A paired T0 row needs a unique earlier producer in the same log with the same frame owner, slot, generation, frame epoch, game epoch, output ticket and count. Repeated producers make the result ambiguous. Missing markers may reflect log suppression. Neither a pair nor the dispatch count establishes queue submission or GPU completion. The world71g audit pairs world71gb lines 10615 and 10639 for seven outputs and 22 dispatches.

`wet_packets.tsv` expands each type 82 preflight by log, line, character offset and compact record index. The engine selects four fixed records and up to three optional records with mask bits 1, 2 and 4. Never infer the optional source from a compact index alone. A malformed, truncated or out-of-order batch gets an unresolved row. A new record spelling remains unknown. Check the last log separately from the historical totals in `runtime.last_wet_packets` and `runtime.wet_packets`.

In world70zvb line 11629 the full seven records expose four write-to-sample barriers, two unavailable source uploads and one placed image without a writer dependency. The recorded compute writers cover inputs only. The wet dispatch, mip chain, signal and T0 consumer still require separate evidence. A boot without a packet diagnostic supplies no coverage for this path.

## Tessellated mesh dependencies

`tessellation.tsv` joins techniques ending in `tessellatedmeshlets` and `tessellatedsetup` using their common stem, member, effect and variation. This includes skinned and depth-only variants. It retains missing, ambiguous and unexpected routes. The main flush identity is BuildTessellationGroups variation 1, CS674. The final log supplies setup bins and subsequent flush intervals. A later tier 12 refusal promotes candidates in `priorities.tsv` without assigning an unnamed refusal to a specific pass. A missing log sample leaves the static pair visible.

In world70zs all 73 draws paired with 73 setups. The sole candidate was standard_uber_4lyr_dpm_dfm_dm_hbb pass 9. Line 9485 recorded setup pass 10 (CS2312, bin 0), line 9486 flushed [0,2), and line 9515 refused phase 2. CS674 at +0xD8 through +0xE0 sets v22..24 to 1,0,0. At +0x1A4 it computes v21 and at +0x1B0 stores v21..24. Interpreting the first three words as Vulkan XYZ would give Z=0. Verify the engine command layout and GPU conversion before claiming indirect consumption. The scan leaves generation, command ABI and consumption unknown.

Run the full scan for renderer batches in Git Bash at the repository root. Set the Scarlett directory to include the saved comparison trace. It is optional for a PS5-only run.

```bash
export SKYLINEVICE_SHADERS_RPF=F:/GTAVIPS5/shaders.rpf
export SV_SCARLETT_CENSUS=E:/SkylineVice-Scarlett
bash tools/boot/world-batch.sh <new-label> <previous-stage/skylinevice_arena.svsym> <prior.log.err>
```

The runner compiles and tests the mounted catalog while staging. Follow the normal [boot procedure](boot-howto.md) including the staged PE boundary census. After boot, add the current log to the same batch without rebuilding the title host. Cargo checks the standalone ISA scanner on each run. For example, the following reproduces the world70zb audit.

```powershell
py -3.12 -B tools/census/test_archive_coverage.py
py -3.12 -B tools/census/archive_coverage.py target/world70zb target/ps5-kyty-world70za.log.err target/ps5-kyty-world70zb.log.err --archive F:/GTAVIPS5/shaders.rpf --scarlett E:/SkylineVice-Scarlett
```

## Cross-checks and investigation order

Read **both** `archive/blockers.tsv` and `archive/priorities.tsv` after every boot. The first ranks unassigned markers from the last log, even on lines containing a recognized pass. Priority 0 flags explicit stops, 1 flags broader failure language and 2 flags missing dependencies or skipped work. There is one row per candidate marker. Substrings such as “trap” in “bootstrap” can match the broad search. Verify the raw line in `runtime_lines.tsv` before assigning ownership. Historical unassigned markers remain in `runtime_gaps.tsv`. A clean list cannot rule out unlogged paths.

In world71d the only explicit unassigned stop was the type 17 surface input failure at line 17907. The pass ranking had zero priority 0 rows. The two rankings share no implied shader identity.

The pass ranking uses `archive/priorities.tsv`. Every mounted pass has a row, even when it has no stage, no matching Scarlett request or no runtime evidence. Keep the member in every identity. An ordinal can refer to different shaders in the two members.

| Priority | What put the pass here |
|---|---|
| 0 | A parsed refusal or failed prewarm in the last supplied log |
| 1 | Other last-log draw or prewarm evidence, or a candidate shader mention |
| 2 | A candidate in the Scarlett trace, ordered by earliest possible request |
| 3 | Remaining archive passes, including unobserved variants |

Use `archive/coverage.tsv` for historical refusals and `archive/request_order.tsv` for repeated requests. The first possible request can identify several stage sets. A shared stage set can identify several effects. Keep every possibility until the engine resolves it. The scanner compares the ordered references, per-stage counts, pass identities and variations across the generated reports. It rejects missing and extra rows even if totals balance. It checks every handout occurrence and its candidate count against the mounted groups.

`archive/shader_mentions.tsv` indexes CS, VS, MS and PS ordinal tokens and expands inclusive ranges such as CS1432..1434. For this catalog MS and VS lead to family 0. Check the actual launch mode separately. Each hit retains its source line and character offset. Look up all matches in `stage_consumers.tsv` across both members. A unique mention can describe preparation, a failure, or another operation's input. It earns no draw or submission credit. On interleaved lines a recognized event can own one marker. The remaining markers keep their own offsets in `runtime_gaps.tsv`, even when `runtime_lines.tsv` calls the line joined.

`archive/isa_ranges.tsv` partitions every payload into reachable bytes, bytes inside the decoded span outside reachable blocks, trailing bytes and wholly unresolved payloads. Treat failed control-flow or decode results as wholly unresolved. The length partition does not prove that the tail is padding. A handler claim still needs lowering, pipeline creation, binding and execution evidence.

`archive/ui_draws.tsv` checks sampled Scaleform diagnostics against the init member by effect, technique, variation, ordinal and both stages. The priority report keeps last-log UI counts separate from world draws. Truncated diagnostics or mismatched pairs fail verification.

### Detecting broken alternate entries

Install the Python `iced-x86` decoder in the scanner environment. The boundary scan walks both converted stock and staged `.elf0` from renderer and mixed entries, reviewed callers and callees, and the declared job enqueue and execution functions. `walk.tsv` records both conditional arms through their reachable control transfers, follows jumps, keeps the return path of calls and stops at sibling roots. Filter by image, root and site. Repeated sites under different roots are intentional. Unexpanded calls, indirect jumps and calls, invalid instructions, special exits and transfers outside the section remain open. The walk cannot identify every dynamic registration, infer every callee or prove execution through native thunks.

Check `patch_interiors.tsv` before boot. For every walked staged direct transfer, inspect the previous four possible starts for a changed five-byte call or jump. A displacement can decode as valid instructions. `decoded_patch=1` means a walk also found the candidate start as a transfer. Inspect even the unconfirmed rows against the actual instruction boundaries. On world70zq, 00512F1C was a displacement inside a jump starting at 00512F1B. In contrast 00B874A5 really entered the displacement at 00B8613C+3. Check the original live registers before redirecting any alternate entry.

The batch requires `--require-boundary`. Use the same switch on the postboot audit. It checks the sibling stage executable digest, boundary report hashes, stock and staged root sets, transfer counts and the full set of uncovered edge identities. Archive-only runs without a census report the boundary as unscanned. A failed scan invalidates its receipt. A successful scan still reports unresolved operations. Only the engine consumer can prove a rendered result.

## Coverage contract

Use the mounted archive as the denominator, even when the game never reaches a world draw. Maintain three independent inventories and join only on verified identity.

1. Enumerate both PS5 FXDB members, every family and ordinal, every technique and variation, and every reference. Verify wrapper extents, ISA hashes, raw launch mode and exact pass records independently of the compiler. Compare all marker offsets with parsed offsets. Keep skipped stages and stages without consumers. This covers the known uncompressed SGD5 format. A new archive layout, embedded program, generated shader or external library needs a separate inventory. A marker scan cannot establish that compressed members contain no shaders.
2. Enumerate producer roots, branch conditions, installed edges and callback targets. Keep unresolved indirect calls in the frontier. Include stock paths, native failures and jobs seen only at runtime. Link the selected operation to the PS5 member, effect, pass and ordered stages. Scarlett request order sets investigation priority. One Scarlett key may map to several PS5 passes. Preserve every candidate.
3. Enumerate live operations separately for each run. Order logs explicitly, with the boot under test last. A preboot scan describes the last supplied historical run. Use the log digest in verified.json to identify that run. Preserve failed attempts even when a later attempt succeeds. Missing joins stay unknown.

After a boot expected to reach shallow water initialization, append `--require-shallow` to the archive command. An empty or truncated current log, absent batch, unsupported receipt version, duplicate or omitted variation, changed hash, wrong stage or inconsistent total fails verification. Older aggregate-only logs carry no variation evidence. The expected set comes from selector zero in the mounted catalog, including compute passes on both sides of graphics variations. An indexed result still needs live table sizes. A failed result can lack identity and earns no build credit.

**Use pass_evidence.tsv to inspect individual obligations.** Each member, effect and pass has its own row. The gaps column lists simultaneous loader, ISA, adapter, generic compiler, reflection refusal, unknown descriptor ownership and applicable mesh route issues. A dash means no issue detected by those probes. Specialized compilers can succeed where a generic probe fails. Current draw and prewarm fields summarize only the last log, with conflicting outcomes preserved. See coverage.tsv for draw locations and pass_evidence.tsv for individual prewarm locations. Use stage_impact.tsv to rank loader and ISA gaps by distinct dependent passes. Join stage_consumers.tsv by member and stage to recover the exact consumers. Counts overlap across causes.

### Execution evidence still required

The scanner cannot yet certify an executed frame. Keep the last four columns unknown until the following joins exist.

| Evidence | Required identity and checks |
|---|---|
| Selection and pipeline | Run, frame epoch, job serial, queue, operation ordinal, member, pass, variant, ordered shader digests, specialization, pipeline layout, attachment state and sample count |
| Bind and record | Same operation, descriptor range, generation, view format, subresource, upload or prior writer, access transition and command segment. Check all independent slots on failure. |
| Submit and complete | Segment to queue submission, semaphore and timeline value or fence generation. Retain cancelled and failed submissions separately. |
| Consumer and retirement | Matching downstream read of the written generation or acquired swapchain image with visible frame evidence. Retire only after the last dependent queue completes. |

Check these joins per operation before aggregating by pass. One pass may have several pipelines and thousands of draws. A completed instance cannot clear a sibling failure. For consecutive boots compare only like inputs and branches. Track missing observations separately from explicit regressions. Add a negative fixture for each new join, including stale generations, cross-run collisions, reordered records and partial logs.

## Scope and trust boundaries

The scan answers four questions independently. Which programs exist? Which combinations did a compiler or route probe accept? Which engine operations can still reach console code? What actually ran? Keep the evidence for each question separate. A missing input produces an unknown or fails the accounting check. It never grants execution credit.

The batch writes the staged PE census to the batch root. To repeat the expanded check on an existing stage, use the same converted baseline the installer used.

```powershell
py -3.12 -B tools/census/boundary_coverage.py target/ps5-boot-current/retail.exe target/world70ze-stage/retail.exe target/world70ze > target/world70ze/uncovered.tsv
```

- **Static edges** — Check the reviewed map digest, site uniqueness and each direct branch opcode and destination against the baseline. A changed call site needs a direct call or jump into mapped `.svtext` for site credit. A dispatcher intercept earns no job ownership. See `edges.tsv`, `uncovered.tsv` and `boundary.json`. Review changes to the inventory against the original ELF before replacing the digest.
- **Independent search** — Search the entire converted `.elf0` section for overlapping relative calls, tail jumps, short and near conditional branches and loop branches targeting the renderer and mixed function inventory. Rediscover every reviewed site. Put other matches in `frontier.tsv` for disassembly and caller classification. This includes internal renderer calls and possible data bytes. Expand through constructor stores, vtables, callbacks and registration tables with Zword. The separate instruction walk retains unresolved indirect transfers.
- **Jobs** — Reconcile every declared enqueue row and stock body with every logged type and function pair. Keep disabled or unobserved routes unverified. Inspect `archive/jobs.tsv` for skips, stock routes, failed owners and missing rows. Log-once counts are reports, never dispatch totals. Check the first location per outcome against the relevant boot before prioritizing.
- **Runtime** — Partition every supplied log line into joined pass evidence, unjoined markers in `archive/runtime_gaps.tsv`, or unclassified text. Marker matches include diagnostic counters and can be false positives. Check the original line using the log hash and line number. No supplied logs means no live evidence. Repeated observations of a pass do not increase the number of unique passes.
- **Completion** — Require a common operation identity across selection, bindings, recording, submit, fence or timeline completion, downstream read or visible present, and retirement. Include frame, queue, pass, attachment formats, dynamic state, resource generation, ranges and producer dependencies. The current text logs lack a complete join across those phases. Leave these claims open until correlated receipts exist. Review new and disappearing failures per boot even when the offline totals improve.

## How to read the expanded scan

Use the reports together. Each one answers a separate question.

| Question | Report | What stays open |
|---|---|---|
| Can an engine function address escape through a registration or table? | `addresses.tsv` enumerates RIP-relative 64-bit LEA byte candidates in .elf0 and aligned 64-bit ELF values and preferred PE pointers in file-backed .elf sections. | Decode the original instruction, relocation, table and caller with Zword. Data coincidences, unaligned entries, runtime writes, relative tables, indirect jumps and targets outside the reviewed inventory require independent analysis. |
| Can the generic translator follow the program? | `archive/decode.tsv` has one result for every member and stage ordinal, even retail skips. The Rust scanner checks the raw SHA-256 before decoding, builds reachable blocks and checks every reachable instruction for a handler. | A handler can still refuse operands, memory access, wave semantics or a particular interface. A CFG error can hide further opcodes. Inspect the first stop and rescan after each shared fix. Code spans exclude trailers. Reachable bytes can exclude holes. |
| Which passes inherit a gap? | `archive/stage_consumers.tsv` retains every stage reference with effect, technique, variation, ordinal and loader state. `archive/isa_gaps.tsv` counts distinct stages, stage sets and pass consumers per cause. | Counts overlap across causes. Check `coverage.tsv` for the pass-level adapter and probe results, including passes with no stage references. Specialized lowerers need separate verification. |
| What arrived on Xbox? | `archive/request_order.tsv` keeps each request and occurrence. `all_handouts.tsv` retains every inventory key, including builders and clears. Only unique stage-set mappings contribute to the first arrival in `isa_gaps.tsv`. | A shared set may serve multiple passes. Ambiguous options stay separate. Arrival order is a prioritization aid. Missing Scarlett input leaves the ranking unknown. |
| What did the boot show? | `archive/runtime_lines.tsv` indexes every input line by source, byte offset, length and digest. Marker offsets count decoded characters. A joined line retains independent failure and skip markers. | Inspect unclassified lines and markers against the original log. Treat log-once skips and recorded suboperations separately. An ocean dispatch can coexist with an unowned job remainder. |

A batch is usable only with fresh `boundary.json` and `archive/verified.json` for the relevant inputs. Compare the report hashes before reusing outputs. Both scans invalidate their own previous receipt on entry. Changed boot or Scarlett input during an audit, duplicate keys, missing results, mismatched hashes, invalid ranges and new unrecognized mappings invalidate accounting. Known failures remain in the reports so independent work can continue.

For future proof of execution, emit a stable operation ID at the producer and carry it through command recording, queue submission and retirement. Join by run, frame generation, job serial and operation index. Use submission IDs for multiple command buffers and queue timeline values for completion. Track resource identity, subresource range, generation, access and prior writer per dependency, including previous-frame and alias reads. Require a downstream reader or the matching presented image. Preserve refusal and cancellation as terminal outcomes. Missing links, repeated identities, overwritten generations or mixed runs leave the operation unverified. Keep evidence for each route distinct even when code bytes match.

## world70zi scan

The December 13 run used the mounted 246,563,760-byte archive, world70za, world70zg and world70zi logs, and the saved Scarlett trace. The two members contain 18,272 records with 17,549 distinct ISA hashes, 29,912 passes and 52,747 stage references. The scanner counted 34,141,078 reachable instructions in programs with a valid CFG. Of all stages, 17,133 had handlers for every reachable instruction, 851 had missing handlers and 288 failed CFG construction. Loader and ISA gaps together touch 2,717 distinct passes. This count excludes additional failures during lowering, binding or execution.

The first mapped CFG gap was MIMG opcode 0xe5 at request 50,825. Missing handlers were s_setreg_b32 (45 stages, 113 passes), v_lshrrev_b64 (188 stages, 679 passes) and s_quadmask_b32 (618 stages, 1,172 passes). The trace has 84,239 requests for 83,549 keys, including 471 ambiguous keys, 52 builders and 20 clears. Across three logs 115 of 42,264 lines joined to pass events, including two refusals. The PE scan still has 2,414 unresolved reviewed sites. Address candidates touch 452 targets and require disassembly before classification.

## Accounting rules

1. Read the local base and final-init FXDB members at 0x40000 and 0xE980000. Independently parse SGD5 with Python and the engine's Rust readers. Match every visible SGD5 and sgaProg marker in this retail RPF to its table offset. Reject unexpected markers, short reads, out-of-range references and unparsed member tails. This is a build-specific check. Review new layouts or packed members before accepting another build.
2. Identify stages by member, family and ordinal. Keep every wrapper including retail skips and unsupported programs. Resolve all six raw local selectors before applying graphics or compute precedence. Verify the effect, technique, variation, pass record, stage tuple and reference counts. Hash the raw ISA locally with SHA-256 and independently recompute the runtime FNV-1a hash for every non-skipped stage. Never merge duplicate code at different ordinals.
3. Probe the primary and fragment independently for every link the adapter can expose. Reuse a pixel probe only with its producer in the same member. A generic lowering refusal may require material-specific reflection. Keep it alongside route results. Report unsupported linkages and adapter failures explicitly.
4. Read VGT_SHADER_STAGES_EN independently from each ready vertex header. Require both model and proxy results for **every** main fast-launch pass. Reject new register configurations, adapter disagreements, duplicate or absent results and wrong stage pairs. Opcode patterns can explain refusals but cannot exclude candidates. The model TSV also exercises ten aggregate compute cases.
5. Compare supplied normal boot logs with the mounted pass and stage identities. Coverage records observed model direct and indirect draws, primary, private and cleared proxy draws, meshlet material dispatches and named model pass refusals. Unnamed failures, other jobs, dynamic state combinations, bindings, submission, retirement and presentation need their own evidence. Compare [Scarlett requests](scarlett-pipelines.md) separately. A shared stage set can serve multiple PS5 effects and pipeline states.

## Reading a batch

Use `target/<label>/archive/verified.json` only after a successful run. The audit removes the previous receipt first. The receipt identifies the archive SHA-256, report and log hashes, untested route counts, disjoint fast-launch outcomes, probes and optional Scarlett totals. Missing outcome buckets have zero entries. It certifies accounting. A shader refusal is a result, and a missing result fails verification.

| File under archive/ | Purpose |
| --- | --- |
| main/ and init/ stages.tsv, isa.tsv, references.tsv | Raw ranges, SHA-256, readiness, refusal reasons and selection counts, including zero references |
| main/ and init/ passes.tsv | Every variation, its original pass offset and exact stages with independent compiler results |
| coverage.tsv | Both catalogs with route results and observed log line numbers. Named refusals come first. Untested means the route was outside that probe's scope. |
| techniques.tsv | Sibling effects and distinct stage sets sharing each technique |
| handout_gaps.tsv | First request order for unambiguous Scarlett mesh mappings without a passing model or proxy check, when the trace is supplied |

## Patch recording across boots

`archive/patch_receipts.tsv` joins CS2902 to CS2904 or CS2906 by frame owner, epoch, slot, generation, primary command and patch count. CS2907 must follow in that log with the same frame and command, arguments at +20h and both capacities matching. Check `next_observed` for incomplete chains. Log-once suppression can hide later commands. Malformed, ambiguous and unmatched observations remain visible. A chain establishes recording only.

The cull reset uses a separate block. For a nonempty list, `cull_reset_paired` requires matching generation through CS2907. Empty lists require the two resets without an intervening generator. A subsequent `cull_chain` requires CS2909 on that primary with adequate output capacity. A lone cull reset remains visible as `cull_reset_without_successor`. The world71v receipt demonstrates this case.

The world71s receipt includes three useful regression cases. World71q stopped after reset, world71r after direct generation, and world71s recorded all three before the T0 refusal at line 14251. The scan lists that refusal in `blockers.tsv` even though the next culling shader CS2909 has handlers for all 970 reachable instructions. CS2907 has 368 reachable bytes in a 408-byte span. The remaining 40 bytes stay explicitly unvisited.

## world70ze recheck

Using world70za and world70ze logs, 52 declared job pairs grew to 66 observed or declared pairs. Forty distinct pairs were skipped, including 13 outside the table. The other additional pair was the failed T0 owner. Jobs 17 and 66 were skipped inside the table and job 82 outside it. The final T0 failure appears at world70ze line 10340. The PE scan found 2,414 unresolved sites into 428 entries and 13,999 additional candidate byte matches across 1,389 target addresses.

The main and init catalogs contain 18,272 stage records across 29,912 passes. For 20,749 main fast-launch passes the model probe planned 4,043 and the proxy probe accepted 513, with zero overlap and 16,193 passing neither. These are offline pass counts. The earlier world70zb totals describe an older compiler.

For a concrete shader check, main terrain pass 9 of `standard_uber_4lyr_dpm_dfm_dm_hbb` selects MS5142 and PS5116. The mesh code uses LDS writes and reads at +0x1C and +0x4C. Its debugger branch at +0x25A8 becomes a NOP in the general decoder (`sv-shader/src/decode.rs`). The pixel program stores an image at +0x3880, where the generic compiler lacks a typed feedback declaration. A comparison of decoded instruction starts with raw ISA must account for deliberate decoder transformations.

Keep these outputs local. For the verified counts and known gaps see [world70zb](../engine/boundary-coverage/world62.md#world70zb-complete-shader-archive-accounting).

## world72o archive and recording check

The local PS5 `shaders.rpf` SHA-256 is `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788`. Init contains 941 stages and main contains 17,331. The 29,912 passes contain 52,747 references to 18,272 stage records with 17,549 distinct payloads. Of those stage records, 663 have unclaimed instructions and 288 have control-flow errors. Reflection refused 28,195 references across both members. Keep these records in the denominator.

The following main payloads were independently sliced from the archive and checked against the SHA-256 values in `main/isa.tsv`. Offsets are absolute decimal bytes.

| Stage | Archive offset | Bytes | Consumer |
| --- | ---: | ---: | --- |
| CS280 | 149721565 | 8608 | deferred_tiled pass 14 |
| VS6764 | 50676225 | 25360 | water_micro_geom_renderer pass 12 |
| PS6826 | 141756133 | 5408 | water_micro_geom_renderer pass 12 |

Regenerate older receipts to include `recording_order.tsv`. In the world72o scan, world72m and world72n each show only the reset. World72o shows all three recording markers in order. See [the evidence limits](../design/renderer-coverage.md#recording-order-and-blind-spots).
