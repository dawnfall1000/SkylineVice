# Documentation index

Start static analysis with [Zword](howto/zword.md). The [project skill](../.agents/skills/skylinevice-zword/SKILL.md) covers guest addresses, source checks and the handoff to [canonical IDA](../tools/ida/export-db/README.md). Historical tool names and evidence IDs identify prior observations.

Current docs sit in `design/`, `howto/` and `engine/`; `audits/` holds dated verification evidence. `history/` preserves historical evidence, not current procedures: build/address identities, provider statements and acceptance limits must be checked against the cited revision. Project rules: [AGENTS.md](../AGENTS.md). Status: [PROGRESS.md](../PROGRESS.md).

Rules for docs: a new doc goes into an appropriate section and gets one line here; `py -3 tools/restructure/check_doc_links.py` must pass before a commit that moves or adds docs; evidence that matters is kept in the repo, not only under `target/`.

[December 14 renderer checkpoint and PS5 IDA verification](engine/boundary-coverage/README.md#december-14-checkpoint) covers the last boot, static inventory and canonical records.

Session closeout: [local integration and canonical IDA receipts](engine/closeout-20261211/README.md), [merge decisions](engine/closeout-20261211/merge-decisions.md), [remaining review findings](engine/boundary-coverage/batch2-open-findings.md) and [frame-end evidence](engine/boundary-coverage/stall-frame-end.md).

Branch integration: [receipt](history/branch-integration-2026-12-11.md) and [ledger](history/branch-integration-2026-12-11.csv); neither is a cleanup-completion claim. Save-to-renderer [audit](audits/savegame-renderer-audit-2026-12-10.md) and [evidence](audits/savegame-evidence-2026-12-10.json); historical [boot state](history/boot-state-2026-12-10.md).

Canonical knowledge synchronization: [2026-12-11 reconciliation matrix, source snapshots and IDA receipts](engine/metadata-reconciliation-2026-12-11/README.md). This is a source-pinned, scoped synchronization, not proof that all unmerged renderer work or the full pseudo-C corpus is current.

Status audit: [ingame-recon.md](ingame-recon.md): path from launch to the user's savegame in 3D as of 2026-12-10 (save location and format, stage status, blockers for the save path and the renderer).

## design/ (decisions and target designs)

- [renderer-cut-rework.md](design/renderer-cut-rework.md): rule set for the renderer cut: one native owner per primitive for every caller, admission by arguments. Current.
- [executing-base.md](design/executing-base.md): what Kyty runs, what SkylineVice replaces, the attach path and its stock-PE input. Current.
- [vulkan-world-streaming.md](design/vulkan-world-streaming.md): design target for the world read/decode/upload pipeline (IOCP, GDeflate, upload slices). Target, not what runs today.
- [vulkan-rtx-io-options.md](design/vulkan-rtx-io-options.md): DirectStorage / RTX IO / memory-decompression options for the same pipeline. Study.
- [rsf-integration-design.md](design/rsf-integration-design.md): ReScaleFrame integration design. Static design, nothing built.
- [ps5-upscaler-boundary.md](design/ps5-upscaler-boundary.md): the title's temporal reconstruction and where ReScaleFrame would sit.

- [renderer-context.md](design/renderer-context.md): current game-core/renderer boundary; replaces the renderer and its console context rather than supplying a dummy context. Supersedes the earlier inline-console plan.

## howto/ (procedures and tool references)

- [boot-howto.md](howto/boot-howto.md): build, gate, plan export and unattended Kyty boot; reading a stop.
- [load-savegame.md](howto/load-savegame.md): select an ASAV with `-SaveGame`, isolated title-owned loading, preflight checks and the renderer handoff.
- [discovery-boots.md](howto/discovery-boots.md): what discovery boots were, and their status on Kyty.
- [debug-view.md](howto/debug-view.md): `SKYLINEVICE_DEBUG_VIEW`, show a scene target (G-buffer, motion) on the primary.
- [kyty-trace.md](howto/kyty-trace.md): svtrace, the ground-truth tracer and probes.
- [input-native-abi.md](howto/input-native-abi.md): native input ABI and Kyty user identities.
- [title-symbols.md](howto/title-symbols.md): dump configuration and the hook symbol table.
- [vulkan-capture-harness.md](howto/vulkan-capture-harness.md): frame capture and replay harness.
- [Vulkan validation on a title boot](howto/vulkan-validation.md): switch, log format, symbolised call sites, open findings.
- [native-stream-replay.md](howto/native-stream-replay.md): opt-in comparison of a sequential reader and the bounded IOCP reader over local archives (the `stream_replay` tool).
- [ps5-pkg-format.md](howto/ps5-pkg-format.md): FIH v3 package layout read by `crates/sv-pkgfs`.
- [perf-optimizations-2026-12-10.md](perf-optimizations-2026-12-10.md): measured speed-ups of the Python test suite and the gate build, with the commands used.

## engine/ (engine contracts that remain true)

- [renderer-world-interface.md](engine/renderer-world-interface.md): real-title world lists, native material/item entry cuts and current limitations; not a rendered-world milestone.
- [world-draw-path/implementation-status.md](engine/world-draw-path/implementation-status.md): te3ff implementation and verification receipts, open console-frontier gates.
- [ps5-ampr-memory.md](engine/ps5-ampr-memory.md): AMPR memory producer; the current native libSceAmpr provider (r152) section.
- [ps5-startup-apr-app-owner.md](engine/ps5-startup-apr-app-owner.md): APR command bank and streaming-memory owner contract.
- [ps5-world-streaming-evidence.md](engine/ps5-world-streaming-evidence.md): observed world-streaming behaviour of the retail title.
- [ps5-streamed-texture-assets.md](engine/ps5-streamed-texture-assets.md): streamed world textures: formats that load, reduced mip chains, consumer lookup, logged placeholder textures.
- [ps5-main-menu-content.md](engine/ps5-main-menu-content.md): main-menu ordered UI layers and movie load.
- [ps5-r94-ordered-content.md](engine/ps5-r94-ordered-content.md), [ps5-r94-scaleform-cpu-uploads.md](engine/ps5-r94-scaleform-cpu-uploads.md), [ps5-r94b-user-identity-and-prompt.md](engine/ps5-r94b-user-identity-and-prompt.md), [ps5-r99-scaleform-format-catalogue.md](engine/ps5-r99-scaleform-format-catalogue.md): Scaleform content, CPU texture updates, user identity, format catalogue.
- [ps5-rage-script-engine.md](engine/ps5-rage-script-engine.md): RAGE scripting in the PS5 retail build.
- [ps5-weathering-tiled-generators.md](engine/ps5-weathering-tiled-generators.md): weathering generators, engine contract and native owners.
- [ps5-shaders.md](engine/ps5-shaders.md): PS5 shader census and workflow.
- [ps5-bvh8-rayquery.md](engine/ps5-bvh8-rayquery.md): BVH8 ray-query contract (dormant ray tracing).
- [ps5-instance-culling-contract.md](engine/ps5-instance-culling-contract.md), [ps5-instance-culling-bindless.md](engine/ps5-instance-culling-bindless.md): InstanceCulling producer contract and descriptor-array ABI.
- [ps5-startup-sampler-default.md](engine/ps5-startup-sampler-default.md), [ps5-startup-slot-buffer.md](engine/ps5-startup-slot-buffer.md): default sampler and startup slot table.
- [ps5-retail-audio-out2.md](engine/ps5-retail-audio-out2.md), [ps5-retail-awc-opus.md](engine/ps5-retail-awc-opus.md), [ps5-retail-ajm.md](engine/ps5-retail-ajm.md): historical audio output, AWC/Opus and AJM contracts. Current ownership, downstream migration and QA: [engine-native PCL / SDL3 audio](engine/audio-native/README.md); the Kyty audio layer has been removed. Exact downstream entry points, old settings and missing equivalents: [API/config migration](engine/audio-native/api-migration.md).

- [native-world-resource-contract](engine/native-world-resource-contract/README.md): constructor-proved registry receivers, Type30 predecessors and image-map lifetime; static evidence, not installed ownership.
- [terrain texture contract](engine/terrain-texture-contract-handoff.md) and [save-launch names](engine/save-launch-names-queue.tsv): source-specific contracts; queue dispositions are recorded in the reconciliation matrix.
- [renderer-decomp](engine/renderer-decomp/README.md), [renderer-boundary](engine/renderer-boundary/report.md), [inline console census](engine/inline-console-census/report-complete.md): original static walks and edges. Historical implementation recommendations do not override the renderer-context design.
- [native renderer specs](engine/native-renderer-spec/): subsystem contracts and explicit remaining frontiers. Untracked S7/S8 owner work is not published by this reconciliation.
- [heap slab](engine/ps5-main-heap-slab.md), [native heap-touch audit](engine/native-heap-touch-audit.md), [SMH pool](engine/ps5-smh-instance-pool.md), [C25](engine/ps5-vehicle-2lyr-compute-c25.md), [Scaleform draw audit](engine/scaleform-draw-audit/report.md): recovered engine contracts and scoped audits.

## Source-embedded evidence

These are integrated evidence leaves, **not enabled renderer functionality**. Names/aliases are synchronized only within the linked reconciliation scope.

- [Light CPU numeric recipe](../crates/skylinevice-arena-host/src/post/native_lighting/contracts/cpu-numeric/README.md).
- [Scalar depth copy](../crates/skylinevice-arena-host/src/post/native_post/depth_copy_evidence/CONTRACT.md), [depth initialization](../crates/skylinevice-arena-host/src/post/native_post/output_initialization_evidence/CONTRACT.md), [temporal access](../crates/skylinevice-arena-host/src/post/native_post/temporal_access_evidence/README.md), [temporal/exposure lifecycle](../crates/skylinevice-arena-host/src/post/native_post/lifecycle_evidence/SEAM.md).
- [PS27 public opcode lineage](../crates/sv-shader/evidence/ps27-public-opcode/README.md), [local toolchain](../crates/sv-shader/evidence/ps27-local-toolchain/README.md), [source closure](../crates/sv-shader/evidence/ps27-source-closure/README.md), [texture semantics](../crates/sv-shader/evidence/ps27-texture-semantics/README.md): shader acceptance remains unresolved.
- [Historical clean-build/blocked-runtime verification](../verification/t_98844fad/REPORT.md).

## history/ (dated evidence and historical procedures)

- [progress-until-2026-12-06.md](history/progress-until-2026-12-06.md): PROGRESS.md as it was before the restructure.
- Startup contract notes by round: `ps5-native-*`, `ps5-startup-*`, `ps5-first-*`, `ps5-primary-*`, `ps5-mode-zero-*`, `ps5-post-*`, `ps5-row180-*`, `ps5-renderer-*`, `ps5-clear-*`, `ps5-default-*`, `ps5-fxdb-*`, `ps5-full-fxdb-*`, `ps5-temporal-*`, `ps5-upscaler-*`. Each cites ELF addresses that are still valid; pins and validation recipes are not.
- AnyPS5 flow: [ps5-boot-architecture.md](history/ps5-boot-architecture.md), [ps5-current-provider-handoff.md](history/ps5-current-provider-handoff.md), [ps5-first-boot-flow.md](history/ps5-first-boot-flow.md), [ps5-r56-menu-witness.md](history/ps5-r56-menu-witness.md).
- Retired by r152 (native AMPR bank and lanes): [ps5-native-apr-bank.md](history/ps5-native-apr-bank.md), [ps5-native-streaming-fxdb.md](history/ps5-native-streaming-fxdb.md), [ps5-full-fxdb-mounted-io.md](history/ps5-full-fxdb-mounted-io.md).
- Scarlett comparison and startup reachability: [producer-evidence.md](history/producer-evidence.md), [ps5-comparison.md](history/ps5-comparison.md), [renderer-startup-edges.md](history/renderer-startup-edges.md), [title-preentry.md](history/title-preentry.md).
- Stream faults seen on Kyty r77: [ps5-kyty-r77-stream-faults.md](history/ps5-kyty-r77-stream-faults.md).
- One patch kept for the record: `history/ps5-row180-nested-subsurface-integration.patch`.

Other repo-level knowledge files stay at the repository root: `IDA-Names-PS5-Retail.md`, `Renderer-Engine-Knowledge-PS5-Retail.md`, `Renderer-Engine-Knowledge-Series-1.0.2.1.md`. HTML mockups of the community site live in `../community-site/mockups/`.
