# Independent cross-family review — t_049e452f

## Verdict

**CHANGES REQUIRED.** This completes a review, not the native-lighting implementation or T2/world milestone. Commit `3521dd4e6bb342e8965a1768cf62d1f1a636a550` is not approved as a source-ordered drop-in for the existing MainView registry, nor as complete even for all of its claimed admitted paths. Compilation does not change this verdict.

Reviewed in clean private `D:/SkylineVice/.worktrees/t_049e452f`, initially checked out at that exact commit with verified ancestor `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. No legacy mirrors, main-tree source or wk-r57 cache used. Original source evidence was read from the explicitly authorized retail pseudo-C/ELF evidence, not from a legacy runtime mirror. Two independent **Reviewer-Claude** readers reviewed Codex-authored integration: CPU/numerical/ABI, and GPU/shadow/hook lifecycle. Findings below were then checked against the actual local code. Neither reviewer edited or executed code.

Authority: `docs/engine/native-firstframe-lightpost-contracts/README.md` supersedes old shard guesses; its contracts.tsv, worklist-cut and shadows contracts apply. Task0's `native_lighting/contracts/{cpu,lighting,shadow,async-finalize,reveal-native-index}.md`, pinned assembly, shader load tables and source evidence refine the original open seams. The original infinite-shade-versus-transition-clear correction is retained, not the old unconditional clear-then-shade guess.

## Blocking findings

### R1 — HIGH: published factory cannot preserve the original source sites in the existing registry

`integration.rs:891-910,942-975` publishes seven `NativePass` objects using group IDs, but `native_mainview/plan.rs:70-82,120-125` executes registered groups only at their first anchor and silently treats every other non-T0 row in that group as owned. `native_mainview/job.rs:300-307` runs **all** registered passes for that ID at the anchor.

| Hook | Actual group anchor | Required source row |
|---|---:|---:|
| Tiled | MV-08 / 36 | 86 |
| Classification | MV-08 / 36 | 87 |
| Composite | MV-09 / 103 | 147 |
| Context | MV-15 / 235 | selected 252–257 sequence |
| Reveal | MV-16 / 265 | 275 |

This moves tiled/classification before probe/GI/SR/RT rows53–84 and camera row69. Reveal moves before camera274/weathering268. Registering MV-08 also removes row54 (`RecordIndirectLightProbeComputeSequence`) and row58 (`RecordRetailSrComputeSequence`) from the unowned plan without supplying those owners. IDs/ranges being sorted is insufficient. The existing factory test checks only IDs/ranges, not placement. The new placement regression deliberately probes the published group-only adapter: because two hooks share MV-08, changing a single group anchor cannot satisfy it. When introducing the correct source-site-aware parent API, migrate this fixture to exercise that actual planner's per-hook placements rather than changing the expected source sites or forcing two group-anchor values. `native_mainview/registry.rs:137` still installs the old fallback, so this is an unsafe publication/integration contract, not evidence that a misordered GPU frame has already executed.

**Required change:** parent must provide genuinely source-site-aware placement and exact row ownership, preserving intervening native producers and T0 operations. Do not simply replace the old vector as INTEGRATION.md recommends, register both factories, or claim a whole group from one lighting hook. No scheduler edits were made by this review: that is a parent-owned boundary outside the allowed repair files. Two authored regressions assert placement and no silent ownership of unrelated GI rows.

### R2 — HIGH: legacy body selection drops the original settings byte gate

`title.rs:125-155` captures only intensity; `select.rs:82-89` treats positive intensity as the complete legacy selection. `integration.rs:151-162,198-200` requires a Legacy operation from that result. Original `019850A0.c:325-328` checks **settings byte+120 decimal (0x78)==1**, otherwise jumps to LABEL_233 without entering child+144 item/mip work. This is also explicit in `contracts/lighting.md:140`.

Positive intensity with byte+120!=1 is admitted as required legacy work, forcing the parent either to manufacture an invocation or falsely refuse a valid source-off body. Capture and preserve that gate independently; retain any pre-body numeric/binding publications instead of treating the whole original function as inert. One authored regression exercises the real snapshot reader with positive intensity and a disabled byte.

### R3 — HIGH: admission accepts work at source-off hooks and misses mandatory ordering

`integration.rs:202-246` admits Processing in ranges69/71 while the same validation insists the prepass is Disabled and composite is not selected. `record_hook:507-512` checks source-off only when no commands were emitted; manufactured work therefore counts as success. Classify in range71 also passes the range predicate, but `Hook::Classification` consumes only range70. At runtime the Classification hook then fails after preceding Legacy/Tiled work, contradicting whole-plan admission. AsyncOther does not preflight Initialize before Classify (only AsyncReveal does).

**Required change:** derive exact supported invocation sites/kinds from the frozen source contract; enforce both directions of source-off/work equivalence before commands, require classifier row87/range70 for the currently supported path, and validate init/classify order on every applicable branch. Three authored regressions cover disabled Processing, misplaced Classify and reversed AsyncOther init/classify. The caller's `expected == actual` list is not independent source-selection proof.

### R4 — HIGH: shared-root reader closure is circular; empty publication can erase the real owner

`integration.rs:535-547` passes `cpu.batch.consumer_manifest` back to `uploads.publish_shared` as the purported actual shared reader set. `integration_cpu.rs:124` similarly passes the batch manifest to private upload. Private exact owner joins later in `PreparedFrame::prepare:366-375` are useful, but they do **not** census unrelated readers of the shared root. An extra live shared-root reader cannot be discovered by this API. `record_uploads.rs:188-230` also binds Null into the numeric semantic when the new batch is empty.

**Required change:** a shared publication must receive an independently obtained complete bound-reader census, compare it before any mutation, and preserve the actual existing numeric owner on an empty source batch. Do not authorize shared ABI replacement from the producer's own manifest, or substitute a dummy buffer/unsupported null descriptor. The optional shared path is currently uncalled in runtime; that limits current exposure, not the API defect.

### R5 — MEDIUM: shadow initialization/reduction and Base/Trinity selections are not joined

`PreparedInitialization` (`cascade_record.rs:1506-1549`) accepts CS121 or CS122 but loses the selected kernel in `ArgumentsInitialized`. Classification selects raster/ray reductions independently (`1595-1622`), always simulates a raster clear in preflight (`1650`), and joins initialization only by allocation Arc (`integration.rs:391-396`, `cascade_record.rs:1751-1754`). A matching allocation is not the selected clear-branch proof.

`PreparedDirectional::prepare:2150-2166` takes caller-selected bvh8/source fields, but integration never checks its frame/path against Selection.ray_path; the existing directional fixture even uses OffByTitle. Preserve typed source path/frame in prepared owners and receipts; compare before the first command and on token consumption. Neither issue invalidates the recovered 800-byte allocation identity; they invalidate source-branch admission.

### R6 — MEDIUM: presence of an enabled service receipt is not a GPU-consumer join

`record.rs:967-991` and `integration.rs:343-347,430-435` require role/publication/frame/completion/lease presence or equality. They do not prove that the selected GI/RayScene service output is actually bound/read by an owning GPU step with its exact range. A retained/queryable but unused receipt can satisfy these checks. Runtime ray_path and gi_selected are supplied fields, not proved by matching another copy of themselves. The resource2 AS Arc join at integration:349-363 is a real improvement, but does not close every enabled service access.

Require the source-selected service access contract and join it to real descriptor/resource/read ranges and ordering, not just role membership. Preserve Base versus Trinity and independent RT-laser selection; do not make a missing read contract into a gate-off default.

### R7 — MEDIUM: same-frame processing publication is not composable with whole-frame preparation

`record_processing` (`cascade_record.rs:2290-2307`) returns only a command count; downstream prepared image inputs require WrittenDependency before recording. Only scene13 has a reserve-then-fulfill path. `ShadowResult.written` is by-value, while InputUse consumers require Arc-backed dependency ownership. A parent cannot close a selected processing→same-frame reader join by inventing unsafe after_write before its writer runs.

Generalize the existing local promise contract for actual processing outputs: exact frame/resource/publication/range/writer-site reservation, unfulfilled is never ready, fulfill only after successful real recording, share the resulting dependency and lease with actual consumers. Keep one existing owner/registry. Cross-segment dependencies currently require actual retirement (`cascade_record.rs:643-650`); this fails closed but may prevent an accepted-prefix→later-suffix path until a real dependency mechanism is supplied.

## Required unfinished paths and source facts (not successful work)

- Selected cascade prepass setup, synchronous raster composite, range81 im/fullscreen/diverted, nonempty RT laser, and legacy tail are explicitly refused. This is better than required Skip, but remains unfinished required implementation whenever source-selected.
- Zero-light CS124 remains unadmitted: numeric upload is None (`record_uploads.rs:86-90`), ClassifierN1 requires nonempty input (`record_n1.rs:27-35`), and classification join rejects it (`cascade_record.rs:1700-1706`). Original bound-owner lifetime is independent of count. Supply the actual existing numeric owner/range; do not suppress CS124 or create fake records. Likewise zero-quad classification requires the real existing plane owner, not omitted image work.
- `source_off(Prepass)` ignores the scene-mask2 preamble call `sub_8212500` in 0644F760 before the view-enable test. The callee's effects must be statically identified before declaring that entire hook no-work. No irrecoverable source loss was found; this is a remaining diagnosis frontier.
- LightHistory privately commits count/parity (`worklists.rs:375-394`), but no final hook routes that publication to all required consumers. Original062F6D30:1250-1251 writes B3EFB10/B3EFB14; original0091B310:267 gates on B3EFB14. Parent must route native consumers to accepted count/parity, and prove whether any permitted stock CPU reader remains requiring source continuation writeback. Do not claim a private field automatically updates original readers, and do not resurrect renderer-context emulation merely to publish it.
- `previous_infinite_count` is caller supplied and range checked, not joined to the actual previously accepted count owner. BoundsReset validation currently checks grid only **if present**, not mandatory presence when the source count selects it. These need explicit admission/state fixtures.
- Source bit B536D30 is captured as source_bit_a but unused in the port. The original stores it into sort row+1C; a dead-field proof or actual consumer join should be recorded, not invented.
- A second lower-level upload API in light_resources.rs still differs in capacity contract from actual prefix ring uploads. Clarify one owner/capacity-versus-initialized-prefix contract instead of treating both APIs as independent evidence.
- Host vrcpps/vrsqrtps retain instruction-level approximation but do not alone establish bitwise cross-CPU equivalence to Zen2. No differential kernel/sort execution was permitted here. Record that limitation and define the intended oracle/tolerance explicitly.

## Positive static findings (not runtime parity)

- Numerical/bin/flag/history source paths were checked against pinned original assembly/pseudo-C: 512-byte N1 prefix, 0x1002 bins/footer (not a fabricated footer halfword), two0x30 flags, source interval clamp/exceptional paths, reciprocal/FMA ordering, sort singleton pre-fold and original CPU sort ABI, duplicate-key last-wins, empty flip/reset and abort preservation.
- Selected CS124 transform handles resource word+0x30 separately while preserving numeric+0x34; source header/code digests, branch relocation and native ordinal-minus-one fetch semantics exist. All-absent variant avoids fake sampled resources. Broader runtime descriptor-array/device support is still subject to admission; this review did not rerun original shader lowering.
- Legacy owner contains actual six-vertex-per-item chunks, separate three-vertex prepass and distinct ranged mip producers. The missing gate above is not evidence that these recorded operations are stubs.
- Shadow argument allocation is distinct800-byte25×32 storage. Mandatory123→124→matching reduce→127→matching list plus selected130 is represented; reveal consumes18 indirect slots, not a label-ready boolean. Shared backend dispatch_indirect retains resources and emits an actual12-byte write→DRAW_INDIRECT/INDIRECT_COMMAND_READ barrier per slot (`startup_deferred_tiled_vk.rs:1512-1534`); shader storage access tracking is separate. Checked against the existing authoritative Vulkan reference receipts in contracts/vulkan-reference.md and cascade_record/vulkan-reference.md, not guessed from a shader name.
- Scene13 reservation is joined to the exact selected CS280 USER2+130 storage descriptor/backing/view/range/content/Arc (`record.rs:1155-1227`). It rejects duplicate writers/later tiled overwrite; integration fulfills only after actual successful record and reveal uses that same sampling Arc.
- Pending outputs are restricted to the actual writer segment or proved retirement, aborted outputs cannot escape, acceptance checks final Pending/Retired status rather than accepting a Recording prefix, history pending ownership/version is checked before mutation, and retirement retries do not consume the needed token on failure.
- No new global resource/effect loader registry or dummy render context was found in the reviewed integration. Its own17-file commit diff is wholly post/native_lighting/**. Shared deferred-tiled and scene13 service changes belong to inherited prerequisite commits, not hidden review edits. This reviewer changed only a test file and local review reports/manifests.

## Actual private verification and parent execution

All commands ran in this review's private worktree with `CARGO_TARGET_DIR=D:/SkylineVice/.worktrees/t_049e452f/target/private-review`, PYTHONPATH/PYTHONHOME unset, CMAKE_BUILD_PARALLEL_LEVEL=2:

1. `cargo check -p skylinevice-arena-host --lib --tests` — exit0, repeated after authored fixtures.
2. `cargo build -p skylinevice-arena-host --lib` — exit0, actual DLL link.
3. `cargo test -p skylinevice-arena-host --lib --no-run --message-format=json` — exit0, repeated after formatting; one compiler-artifact test executable and build-finished success=true.
4. `git diff --check` — exit0.
5. Static binary-string filter audit — all143 original manifest filters and six new review filters are present in the compiled executable. This does not execute or enumerate the binary and does not prove assertions pass.

**No test executable was run, even --list. No test/helper/numeric kernel/original sort, GPU/window/audio/title/boot or discovery execution occurred.** New ignored fixtures are intentionally REQUIRED-behavior regressions predicted to fail3521dd4e, not passing tests. They are separate from the existing140CPU+2shader+1GPU manifest so they cannot silently change its advertised pass count. Exact names, command template and actual artifact hashes are in review-fixtures.json and review-verification.json. Remove their ignores only after corrections, then parent runs each with --exact and requires exactly one executed test. Existing run-parent-fixtures.ps1 remains the parent runner for original fixtures; GPU/shader options remain explicit opt-ins.

## Routing

Review verdict is changes-required, with no production repair concealed in a review approval. Follow-up `t_d4a8fc0f` owns shadow typed path/processing receipts; `t_64710f38` owns source admission/publication and consumes its API first. Both gate the existing implementation root `t_8f8a6199`. Root/parent owns source-site scheduling, actual frame bridge, remaining static prepass diagnosis/required owners and final fixture/GPU/title validation. No required fact was shown irrecoverable; unfinished implementation is not an external-capability excuse and must not be relabeled success.
