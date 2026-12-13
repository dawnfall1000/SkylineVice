# Renderer coverage scan design

The question for a build is which engine requests can reach a verified consumer, and what evidence is missing for the rest. The scan publishes **inventory validity**, **open obligations** and **execution evidence** separately. A verified receipt means the listed inputs reconciled. It never grants rendering credit. No static walk can establish that every dynamic callback has been seen.

## What must be counted

| Independent source | Required join | Failure policy |
| --- | --- | --- |
| Original PS5 ELF, converted stock PE and staged PE | Keep ELF VA, image digest, mapping and patch evidence separate. Walk stock and staged code from identical roots. Compare direct edges by caller, site, target and transfer kind. | Reject a stale PE, changed inventory, missing root or substituted edge. Check new VA identities in Zword and canonical IDA before naming. The current census compares two PEs. ELF verification remains a separate analyst step. |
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

## Regression cases

The main-view job registers `MainViewRenderPhase_ExecuteJobThunk` at ELF VA `0369E580`. Its five-byte jump reaches `MainViewRenderPhase_ExecuteJob` at `0369E590`. Zword, the existing canonical annotation and original bytes agree. A body-only inventory missed the registered entry. Preserve both addresses and their separate evidence. A second candidate at `08F2A0DC` remains speculative.

Water effect 850, technique 4, variation 1, pass 12 selects VS6764 and PS6826. The generic pixel export refusal at stage-relative `0x1278` and the specialized acquisition of 45 slots and seven strides describe different checks. Neither establishes execution. Preserve this distinction when adding device receipts.
