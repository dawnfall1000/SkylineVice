# Gameplay integration resume — implementation still incomplete

Source **7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542**, branch `wt/t_f72de62d`. This report supersedes the earlier attempt's current-status statements, not its historical evidence. Machine receipt: `gameplay-integration-resume-verification.json`.

**No title boot or gameplay acceptance.** The new code supplies CPU list/selection/scissor services and the merged title-pass raster bridge; no concrete live world-list sink or scene producer currently calls the complete chain. The boot coverage gate remains open. Real title shaders, textured scene, player/camera input, reload, exit and streaming soak are unobserved.

## Integrated and implemented

- Selectively integrated all three completed prerequisites onto the coherent no-mirror renderer: list/proxy/selector static contracts (`88abcde0`), lighting/post static contracts (`da9d7533`), mounted title FXDB/raster bridge (`3e1fbb7b` + `c8069528`). No legacy context-mirror branch imported.
- `world_list`: checked signed-count snapshot and fresh per-stage title reads; exact class/pass/null/LOD/predicate/batch ordering; two full Prepare/Execute traversals; same sampled LOD forwarded into params; caller bytes preserved; explicit abort after partial setup/barrier/transition/end/proxy errors. Reports CPU selection, explicit-empty, owner refusal and recorded **proxy invocations**, not GPU submission counts. Snapshot bytes do not lease pointed title objects; live caller must hold the real producer lifetime. Removed invented count cutoff; allocation failures return errors.
- `world_select`: load-admitted profile keys over owned readiness, ordered first-match hash selection, fallback only on an actual miss, no fallback on zero count or material failure; caller-specific kind normalization and explicit-u32 selector bounds. Phase saved-profile is one consumable slot; nested remap and non-remap subpasses share outermost restoration and clear fallback as stock. Material plan checks readiness identity/effect row. This is not a new effect/resource registry; actual load-boundary publication remains the live-owner prerequisite.
- `world_scissor`: exact recovered bit3 transition/default policy, float32 FMA and constant bit patterns, x/y/width/height conversion, logical pending/committed dirty state. Invalid native conversion inputs fail explicitly rather than silently saturate. No unconditional list/job reset.
- Corrected readiness `_smXX` admission from original ELF `0851F632–0851F644`: byte arithmetic then signed `JG`, not two-digit validation. Rejects the still-unimplemented rewrite branch, including non-digit suffixes; does not rewrite names or substitute techniques. Exhaustive suffix-pair test plus anchor cases pass.

Independent read-only cross-family reviews found real defects; fixes and regressions were applied and executed. A second full independent pass was **not** performed. Parent also corrected four initially wrong test vectors against the recovered rules; the first failed run is not presented as success.

## Executed on the committed source

| Check | Result |
|---|---|
| `cargo test -p skylinevice-arena-host --lib native_geometry::world_ -- --test-threads=1` | **114 passed**, 0 failed |
| Breakdown | list38, selector16, scissor17, material19, item8, raster bridge16 |
| `cargo test -p skylinevice-arena-host --lib startup_native_pass_slots::tests -- --test-threads=1` | **6 passed**, 0 failed |
| `cargo test -p sv-effects --all-targets` | library **30 passed / 1 ignored**; two dump-dependent integration tests ignored; example targets zero tests |
| Release build/attach/audit/loader (`stage-gate.sh`, label `gameplay-native-list`) | **Passed**; 2,902 retarget rows, zero stock-byte/map/staged-patch mismatches, no window overlaps or unresolved armed imports |
| Fresh boundary census against that staged PE | **2,414 UNCOVERED candidates / 274 entries**; contains inside-body-cut false positives, **milestone not closed** |

Existing compiler/linker warnings remain. Stage: `target/gameplay-stage`; exact logs/hashes under `target/gameplay-integration` and the machine receipt. The PE reconstruction hash is unchanged because no new live hooks were installed. A changed DLL/service is not changed title reachability.

No new GPU fixture was run in this attempt. Earlier authored RTX5080 raster-fixture pixels and selected-save preparation remain historical component/input evidence, **not** title-world validation.

## Blocking implementations, routed in parallel

These are new prerequisites linked **into** integration, not descendants waiting on it. They start at this coherent source; existing QA `t_5d9de319` remains gated on actual integration. Each card requires implementation, not another partial-map-only completion, with static seam closure before a GPU-owner brief and no worker title boots/tests.

| Card | Required owner |
|---|---|
| `t_ecf3cb67` | Concrete jobs69/70/71, source-proven proxy dispatch, load-admitted FXDB selectors, native mode2/meshlet visibility and real list/material/item/camera-to-raster consumer. Unknown nested receivers remain exact static frontiers, not stock callbacks. |
| `t_8f8a6199` | Required native lighting/shadow production and actual shader resource ABI, including correct light/bin/flag uploads, independent legacy/tiled paths and real cascade indirect arguments. |
| `t_5586e7e1` | Required temporal/post recorders, exact history rotation/feedback lifetime, tuple permutations and primary/HDR/secondary output before independent UI composition. |
| `t_acad2de6` | Selective coherent RT-base uplift and conversion integration, native completion/leases/capability-first collection, same-generation metadata and actual source-ID remap contract. |

**RT incompatibility verified:** applying only `71a44096` conflicts because the coherent tree has an older dormant timeline-only RT registry, whereas the upstream conversion assumes newer frame leases, `Completion::External`, scene collect/publish/bind APIs and an existing lifecycle fixture. The cherry-pick was aborted; no RT changes remain. A wholesale baseline merge would reintroduce the rejected mirror and is not the fix. The new RT card owns selective API uplift.

**Known list adapter limitation handed to its owner:** fresh traversal entries are used after the barrier, but `begin_stage` still receives initial `call.list` metadata. Production wiring must pass the fresh stage call/snapshot consistently and test2→1 entry shrink from the sink's viewpoint. No live sink is installed against that limitation. Scissor FMA/upper-threshold tests are not independently discriminating of every alternative implementation; that is a test-strength limit, not a title witness.

**Collision ownership:** row180 `startup_row180_passtables.rs` admission changes belong to `t_ecf3cb67`; lighting/post consumers must not independently rewrite it. Shared installer-list integration remains with the parent. Canonical IDA names from static prerequisite queues have not been applied in this attempt; no database-write claim.

## Remaining acceptance and unsupported features

Actual SARC0001-first-view title readiness, textured3D/depth, camera-only changes/input, correct streamed-resource synchronization in that scene, exit/reload and bounded-growth soak remain **unmet**. Do not waive these with a prepared save, a fixture, skip counts or successful hook returns. Native required-output refusals stay until real producers exist; enabled GI/RT gates are not forced off.

Resource gaps remain streamed cubes, D>0 volume origins, format0x0B and ambiguous reduced footprints. Classic raster does not close raw/NGG/meshlet/indirect work, unproved vertex formats0x16/0x1A, unknown inline/scalar/sampler encodings or full lighting/post/RT. BVH8 packed semantics and deformed/alpha material contracts are not supplied by static reconstruction. Required selected gaps block gameplay acceptance; unrelated optional unsupported work is recorded separately.

## Resume procedure

Integrate only each prerequisite's explicitly owned patch onto this branch; inspect/reconcile shared interfaces, run exact authored tests once at integration, refresh stage/coverage and resolve every milestone-path uncovered edge. Only after that gate closes may a normal unattended selected-save boot run with native jobs, real window pictures, title resource/shader identities and input/reload/exit witnesses. Preserve private save sessions and do not touch the installed source save set. No source renderer bodies or fake console contexts are an accepted shortcut.
