# Gameplay transition and pre-AGC producer contracts

Task `t_2e6d66f8`, 2026-12-10. This is a static architecture/handoff map, **not a claim of playable gameplay**. No title boot was performed. A real selected-save preparation was executed and independently read back; see `verification.json`. The representative scene below is a reproducible acceptance target, not a captured gameplay scene.

## 1. Revision identity is part of every contract

| Source key | Revision | Meaning |
|---|---|---|
| docs | `461e7a9d52db32dce5b44a058eb4abb90e53e462` | This task's starting tree and main: renderer-boundary maps, S1–S6b specs, converter. Not the current runnable renderer. |
| runtime | `b8e25a5d46158c36aa9f805bad4f1ebe73f5299b` | `integ/r267`: actual native runtime; geometry submit still logs/skips. |
| geometry | `ed3e0a2bb1c10ab58784cd52752619a491f90b1e` | `wt/t_5c2cf570`: later material/item/list/mesh/camera integration, not in runtime ancestry. |
| resources | `f9b7c12db753e3db233788c70b7ee2f6e0ceca93` | `wt/t_19e4e55c`: entity asset resolver, not a new asset loader. |
| save | `61be21abf862faa0c9afb75f0c74ca1739f2d9fb` | `wt/t_198ec132`: selected-save launcher. |
| rt | `2a62b4f8957dc09d3c870502c7ee6b6a5f2f913d` | `skylinevice/t_32e0866f-start-work-on-attaching-vulkan-raytracin`: RT scene/lifecycle integration. |

Use `git show <revision>:<path>` for references below. File:line citations belong to the stated source, not a union checkout. `manifest.json` pins a selected subset of evidence paths and semantic anchors; `tools/census/audit_ingame_contracts.py` checks those substrings and records source hashes without building or booting. It does not validate every citation, line range or semantic conclusion. Do not merge every branch wholesale: resource and geometry branches share ancestry and edits; reconcile per-file changes once in the integration worktree. Keep this map on the docs branch until the orchestrator integrates it.

**Boundary decision:** current project rules prevail over the proposed engine-layout thread-state amendment in geometry's `docs/engine/world-draw-path/implementation-status.md:101–109`. Reuse its decoded layouts only until its context-dependent consumers are re-cut; do not admit stock renderer bodies against an emulated/dummy console context. Native owners must replace renderer operations at game-core entry points. Running a title CPU scene/allocator routine is different from running console command preparation. This conflict must be resolved by native ownership, not silently by enabling the amendment.

## 2. What is observed versus inferred

- **Historical runtime evidence:** runtime `docs/history/startup-flow-e2e-2026-12-10.md:8–25,49–58` describes landing → Cross → 450-frame intro → loading artwork/music, with ped-sampler failures in two of four e2eb runs. `save:docs/ingame-recon.md:165–195` describes earlier r435b/diag-c5d8 world-job scheduling with no drawn 3D geometry, including distinct failures at `05308D8F` and `08BD2177`. These are different plans, not proof of one deterministic stop.
- **Verified in this task:** pinned source availability/anchors; selected manual ASAV and its private staged copy have identical size/hash; exactly one story directory plus actual Player/settings profiles is exposed. Source save files were not edited.
- **Static facts:** the load state machine and producer layouts below are recovered code contracts. A callback registration or `handled=1` is not a GPU draw or loader success.
- **Not verified:** the selected save has completed a title-side load, its player/location/mission state, a rendered first world frame, navigation, visual camera correctness, Vulkan validation cleanliness or stable frame time. No screenshot is presented as gameplay evidence.

## 3. Transition from frontend into world work

All addresses are **retail ELF VAs**. The converted PE relation is RVA = VA + `0x10000`; Kyty's runtime mapping must be taken from its log/symbol sidecar, not this PE relation.

```text
04495F80 application-loop predicate
  → 0183A540 lifecycle runner → 04498740 phase handler
  → 041E2DC0 startup group; 041E4C7F requests stage three
  → 04498840 enter / 01848C70 tick → 0449A460 game-state pump
06590450 continue/load state machine
  → case 1: 0656D5B0 enumeration → 084057E0 save search worker
      publishes save count consumed by 03DAEDD0 startup-content/Continue selection
  → case 2: 06572AD0 ranked slot
  → C045230 = SARCxxxx; C05C058 = 1; game state = 9
  → 06573070(2) poll
      1: pending; 2: retry/error branch; 0: 044A4F70(1, selected context)
  → stock world/session/streaming producers
  → consumer 08BD10E0, instruction cut 08BD23B0 → native owners
  → MainView 0369E580 / 0369E590 and its ordered ranges
  → geometry / lighting / post → native present
```

Sources: `docs:docs/history/ps5-lifecycle-walk.md:7–41`; canonical exported pseudo-C `target/pseudoc/06/06590450.c:66–119,152–211` (directly inspected here); `save:docs/howto/load-savegame.md:95–138`. This diagram combines calls and data dependencies, not one uninterrupted call chain. Case 0 admission failure resets game state 0; case 2 with no ranked slot completes without a read or `044A4F70`. The body reader/expand path includes `06573F20`, `06574290`, `08477270`, and workers `08408E20` / `08408FB0`. Loader return zero and `044A4F70` are the next concrete transition witnesses, not a fabricated `load_save() -> World` API. A `9→10` pump transition alone is insufficient proof of player control.

Search uses Kyty's primary user **1000 / `0x3e8`**, directory metadata and save-data memory. A live autosave can outrank the imported manual save; file order and an old “newest save” report are not selection guarantees. Selected-save preparation exposes one unchanged story entry in a private cwd. Native input must use the same user identity. Do not decode/reconstruct the ASAV body in Rust or replace the title's state machine.

## 4. Engine producers immediately upstream of console output

Path convention in the table: unqualified frame/camera/lifetime/AMPR/texture paths are **runtime**; `native_geometry` and `world_pass_provider.rs` are **geometry** (the latter at `crates/skylinevice-arena-host/src/prim/world_pass_provider.rs`). Specs/boundary maps are **docs**. Section 6 inherits this convention except its explicitly marked resources additions.

The AGC import list is a **sink inventory**, not the desired draw API. Plain label/wait operations can share a PLT native owner; renderer calls with console descriptors, hardware registers, wave64 output or command records require a higher engine cut. See `docs:docs/design/renderer-context.md`, `docs/engine/renderer-boundary/boundary_edges.tsv`, and S1–S6b.

| Contract | Engine producer / input | Native owner and consumer | Proof / remaining gap |
|---|---|---|---|
| Scene scheduling | `08BD23B0`, queued function pointer, type and argument; MainView `0369E590` | `sv-frame/src/frame_graph/{job_table,jobs}.rs`; host `sched/native_mainview/{registry,passlist}.rs` | Preserve exact queued aliases, range ordering, dependencies and original continuation; `08BD23B0` is an instruction cut, not a function entry. Unknown/skipped jobs are incomplete coverage. |
| Scene lists | Jobs 69/70/71 at `011FD3C0`, `01200FF0`, `011FC350`; title phase object | geometry `prim/native_geometry/opaque_list_jobs.rs` | List headers at record +280/+320/+360; signed count +28 and array +32; 32-byte entries contain proxy +8, pass/class masks +18/+20, batch key +28, lane bits +30. Preserve their engine-semantic ordering and two-pass selectors; do not replay slot-6 stock renderer callees against a context mirror. Current geometry owners depend on that mirror and must be re-cut. |
| Draw items | `002E2040`, `002DD270`; group, item index | geometry `item_entry.rs`, `model_items.rs`, `mesh_route.rs` → existing native draw service | `item = *(u64*)(*(u64*)(group+8) + 8*index)`; VB root +8, IB root +0x10, vertex declaration +0x20, optional meshlet selection +0x38, wrapper +0x40. Unresolved E4 Path A is a named gap, not permission to guess a different item. |
| Buffer layout | title root record count +8, stride `(u16 +0xC)&0xFFF`, aux +0x28, vertex layout +0x40 | `sv-prim/startup_prim_rawview::resolve_root(image, root)` | Acquire native buffer/base/size/generation/lease together. Do not reupload static VB/IB at draw time or resolve a root as an auxiliary-view record. |
| Material/pass | `002EBB00`, binding set +0 effect, +8 constants, +16 textures, +48 optional 16-byte prebuilt records; title technique byte at TLS `-0x944` | geometry `material_bind.rs:1–63`, `world_pass_provider.rs`; mounted FXDB, `sv-effects`, `sv-shader` | Effect +C68 is the technique-word table, +C70 the 24-byte fixed-state recipe rows, +C78 the pass table. Native pass handle is opaque; stock pass+0x79 or stage-pointer reads are invalid. Storage-relative prebuilt scalar path remains unsupported. |
| Shader program | FXDB effect + technique + pass + stage + variation, authored bindings/workgroup | `sv-shader/src/reflect.rs`, existing RDNA2 lowering and host binder | Join reflection to S3 semantic slots. Do not equate total census-lowered programs with valid pipelines for every live pass. Capability-gate NGG/mesh routes; unsupported stages are surfaced and counted. |
| Camera | title camera CPU record C from `019678A0`, `01969FC0`, `0196C4A0`; K binding update `0196D630`, reset `011E0630` | runtime `sched/native_mainview/camera.rs`; `sched/native_renderer_context.rs` | S2b T/P/K below. No independent application camera, guessed handedness or forced full publication on clean activation. |
| Texture | title TXD placement / streamed view publication `0133FEE0`, record identity and resident range | `sv-prim/startup_txd_ingress.rs`, `startup_streamed_texture.rs`, `startup_prim_texfamily.rs`; existing sampled-view registry | Resolve the real registry. Cube/volume/mip-tail/format coverage is distinct from a checkerboard placeholder. One `sv-vkcore/vk_formats.rs` format table. |
| Streamed memory/I/O | title allocator/lanes and placement over native AMPR window | `sv-stream-bridge/src/ampr_provider.rs` → GPU upload owners | Title CPU buddy allocator remains stock; native reserve/back/unback and bounded IOCP remain native. Kyty handles path/package resolution, not unified GPU memory. |
| Lifetime | title release `002F2630` and root/view release primitives | `sv-prim/startup_lifetime.rs:49–76`, `sv-frame/src/lifetime.rs:66–120`; frame retention | Unpublish immediately; address can be reused. GPU leases retain old generation until every lane completion. No GPU handle alone conveys ownership. |
| Synchronization | engine resource declarations, CPU completion labels, ordered ranges | `startup_resource_access::{declare,replay,resolve}`, frame-completion ledger, upload queue | Translate access/ordering to actual native resource uses; CPU I/O completion, decoded visibility, upload visibility and GPU last use are different events. |
| Output | title frame targets + selected pass formats; alternate output `05308C40` | frame target registry, native lighting/post, UI composite, present | Geometry into an unseen target or debug blit is not lit-world integration. Preserve attachment STORE→LOAD hazards even for unchanged layouts. |

Geometry source owners (`material_bind`, `item_entry`, `mesh_route`, `opaque_list_jobs`) currently require the proposed engine-layout thread-state scope. Their decoder evidence is reusable; their existing execution path is NOT admitted by this map. Re-cut them to native context-independent services before integration.

Detailed geometry offsets and current limitations: `geometry:docs/engine/renderer-world-interface.md:13–105,121–136`. Baseline runtime `crates/skylinevice-arena-host/src/prim/native_geometry/mod.rs:77–88` **still skips all `submit` operations**. The later geometry branch adds real material/item/mesh consumers, so “material binder absent” applies to runtime, not to that later branch. Neither branch proves a rendered world.

### Camera / constants

`docs:docs/engine/native-renderer-spec/S2b/spec.md`, runtime `sched/native_mainview/camera.rs`:

- T semantic hash `0x1D970B17`, class 0, 0x80 bytes: C+0x240..0x27F followed by C+0x340..0x37F.
- P semantic hash `0x07487391`, class 3, 0x1E0-byte per-camera ambient/projection record.
- K semantic hash `0x0AFC9DFB`, class 3, `16 * CameraConstantReflectedVectorCount`; initial reflected count 1. Zero-mask source `0E3D03A0`; preserve the title's dirty/delta conditions.
- S3 semantic ID is u16: slot `id >> 2`, lane `id & 3`; graphics and compute domains are distinct. CPU sources are copied to leased transient constants. Persistently bound ring slices must pin their bytes, not just the allocation, across retirement/reuse.
- Retain title-visible active-camera identity at TLS `-0x20`. The rendering replacement's state need not and must not be a console-layout object supplied to stock renderer bodies.
- Per-variant camera/material field-to-reflection census and mixed camera-helper ownership remain incomplete. Native bytes alone do not prove shader use or visually correct transforms.

## 5. What the prebaked “BHVs” actually are

The available local files/code identify **BVH4 and Trinity BVH8 `PSR_BVHL` acceleration-hierarchy carriers**, not a generic world/terrain scene. They contain packed hierarchy-related data and geometry/primitive references for console population/expansion. This is not a claim that every hierarchy node or live instance has been decoded. The converter's output `BVHN` is a private versioned cache, not a Vulkan AS serialization.

### BVH4: sampled base-populate layout only

Authoritative semantic implementation is `docs:crates/skylinevice-bvh-convert/src/bvh4_prims.rs:82–196`, not the older diagnostic A/B tail split in `bvh4_tables.rs`. Physical offsets are relative to the magic, **not a universal file offset**; `0xD0` is a sampled wrapper offset.

| Physical field | Meaning established by the admitted decoder |
|---|---|
| +0x10, +0x28, +0x60 | capacity, payload end, end in qwords; high halves validated zero by this decoder |
| +0x18 | `(flags & 0x200400FF) == 0x20000068`; optional geometry-table layouts excluded |
| +0x58, +0x68, +0x6C | combined 64-byte units, leaf-group count, geometry count |
| +0x7C | leaf base in 64-byte units |
| +0x8C | reference base in 8-byte units |
| +0x90/+0x94, +0x98 | header triangle-count terms; six float bounds (older header view) |

The decoder also rejects present leaf slots with no reference (`UnreferencedLeaf`). Header +0x90/+0x94/+0x98 labels come from the older header view, not reads in `bvh4_prims::decode`. Each leaf group is 64 bytes. First u32: low two bits pivot slot, high bits geometry advance. Geometry/anchor restart every 64 groups; advancing geometry resets anchor. Four words at +4..+16 encode one-based geometry-local primitive IDs relative to the pivot anchor; absent slots are zero before subtracting one. The rest of the 64-byte record is not a decoded tree topology.

Eight-byte references contain `(token, attributes)`: every 256th token absolute, others zigzag signed deltas accumulated modulo u32. Locator `0xFFFFFFFF` is absent; otherwise `leaf=locator>>2`, `slot=locator&3`. Attributes 0..3: bit 0 opacity; bit 1 maps to output bit 31 and **is not winding**. Preserve aliases, holes, multiplicity and serial reference order. `PRIM` output is 16 bytes `(geometry, primitive, group, slot|attributes<<8)`; `PGRP` is 20 bytes `(geometry,id0,id1,id2,id3)` (`bvh4_prims.rs:206–249`).

The raster join fixture (`tests/bvh4_raster_join.rs:40–81,138–255`) pairs assets by TOC hash and tests geometry-local assignments against decoded raster triangles. Counts alone and a universal flattened primitive ordinal are insufficient. This task did not rerun these asset fixtures; their assertions are static evidence, not new results. Material identity, alpha policy, verified winding and the live producer join remain open.

### BVH8: bounded directory, opaque record payloads

`bvh8_tables.rs:13–107`: header 0x100 bytes; u64 flags +0x18 require Trinity bit 0x40000; low 48 bits of +0x10 are expansion size; u64 +0x20 slot start; u32 +0x58 slot count; +0x98 finite ordered bounds. Flag 0x10 enables +0x100 prefix with `u32[+0x6C] * 32` bytes; align prefix size to 128 for the pre-node span. Four offsets +0x38/+0x40/+0x48/+0x50 remain raw. Admitted subtype requires flag 0x40 and `slot_start + 64*slot_count == expansion_size`. Tail bytes are retained, not assumed zero.

The narrow carrier parser (`bvh8_carrier.rs:12–61`) additionally recognizes exact flags `0x220C2068` and uses a u32 suffix offset at +0x20. Do not conflate this narrow carrier view with the directory's u64 slot field or generalize either to all variants. BVHN kind 2 contains META/BNDS and lossless VHDR/RAWP; semantic NODE/PRIM/INST/GEOR/TRIS sections are **not decoded** (`bvh8_blob.rs:24–88`). A 64-byte slot stride proves framing, not a Vulkan node representation or instance transform layout.

### Native RT interface and conversion rule

`sv-rt/src/startup_rt_build_seam.rs:95–157,299–483` already defines:

```rust
// Existing interfaces, abbreviated: reuse their actual definitions.
trait BakedDecoder {
    fn decode(&self, packed: &[u8], live: &mut dyn FnMut(Primitive) -> Result<()>) -> Result<()>;
}
// Primitive { geometry, primitive, index_triple, opaque }
// Row { key: GeometryKey, revision, material, raster: &[Raster], input: Input }
// Raster: leased source VB/IB bytes, offsets/strides/counts, Xyz/IndexTriple,
//         source primitive count, opacity, evaluated 3x4 geometry-local transform.
// Input::Baked { packed, reservation, slot_transform } | Input::Dynamic
```

Do not pass `BVHN` bytes into a `packed: PSR_BVHL` seam without an explicit adapter. Resolve geometry-local IDs against the same-generation engine raster leases; independently prove winding, material and local/slot transforms. Preserve original IDs and inactive slots when canonicalizing aliases. Publish canonical triangles and actual engine instances into the existing native scene registry. Build native BLAS/TLAS; replace console population/expansion/builders rather than emulating them. For BVH8, if semantic references cannot yet be recovered, build from verified engine geometry/instance producers and label this **geometry reconstruction**, not decoded BVH8 conversion. Keep raw baked data for later lossless semantic conversion; Pro tier is not dropped.

Khronos reference semantics checked 2026-12-10 against official `KhronosGroup/Vulkan-Docs` source `chapters/accelstructures.adoc` (the HTML refpages returned HTTP 403; content extraction backend was unavailable). Source retrieved from `https://raw.githubusercontent.com/KhronosGroup/Vulkan-Docs/main/chapters/accelstructures.adoc`, cached locally under `.Vulkan-Encyclopedia/docs/github.com/`. Related official API reference locations:

- `https://docs.vulkan.org/refpages/latest/refpages/source/vkCmdBuildAccelerationStructuresKHR.html`: builds take geometry/range inputs; no implicit ordering between builds in one call; synchronize dependent BLAS/TLAS work and keep inputs/scratch alive through execution.
- `https://docs.vulkan.org/refpages/latest/refpages/source/vkCmdCopyMemoryToAccelerationStructureKHR.html`: deserialize accepts Vulkan-serialized AS output, not arbitrary Sony node memory.
- `https://docs.vulkan.org/refpages/latest/refpages/source/vkGetDeviceAccelerationStructureCompatibilityKHR.html`: compatibility query is for serialized acceleration structures; it cannot bless a PSR carrier.

RT-only feature absence must not break rasterization. Actual title gates still decide which passes/dependencies are required. The current ray-query ABI's explicit `AlphaTested` refusal is a material-policy blocker, not solved by confirm-all intersections (`docs/engine/ps5-bvh8-rayquery.md`).

## 6. Implementation ownership and interfaces

These decisions apply to BOTH raster and resource workers; neither may invent another scene/asset registry.

- **Resource owner**: runtime `resolve_root(image, root) -> Result<Option<RootBacking>>` and resources-branch texture registry path. `streamed_binding_quiet` is resources-only and `pub(crate)`; external consumers use the public resolver facade or an explicitly reviewed visibility change. Root returns `{buffer, base, size, generation, lease}`; sampled binding returns image/view/range and `Arc<NativeImage>` plus explicit placeholder state. Register real uploads at TXD/placement producers; do not make a filename loader at draw time. `resources:crates/sv-prim/src/entity_assets.rs:89–210` is a bounded diagnostic facade, not a resource cache or production call-site integration.
- **Geometry owner**: first re-cut the geometry branch's context-mirror-dependent material/item/list/mesh owners into native services (decoded layouts only are approved for reuse). Then consume those leased roots and title item/phase records, current native material/pass identity, reflected bindings and copied camera/model constants; plan/record through existing reader/binder/pipeline services. Keep mesh prefix/range/descriptor/lease in one generation snapshot. Unknown/unresolved assets are explicit skips/refusals with bounded diagnostics, never fake successful draws.
- **Completion owner**: `FrameCommands::retain(frame, Arc)` or `startup_frame_completion::retain_until(stamp, Arc)` for each lane using a resource. Synchronous unpublication at title release; actual destruction only after last lease/completion. Resolver reset/cleanup clears diagnostics only, never loader ownership. Do not drop resources while holding registry/ledger locks.
- **Access owner**: declare/replay actual accesses against registered object identities; worker logs replay in execution order. Partial texture uploads must not incorrectly publish a whole-image layout. Check subresource tracking and the unresolved S1 kind table, rather than assuming a whole-image tracker is sufficient.
- **RT owner**: reuse `Row/Raster/BakedDecoder` and native scene lifecycle; no second streaming path or per-callsite console builder arms. Maintain stable source primitive remaps and explicit material/alpha policy.

Stream uploads already have `UploadArena::reserve` → WriteLease → FilledLease → `flush_for_recording`; `UploadQueue` exposes timeline completion/collection (`runtime:sv-vkcore/src/vk_upload_ring.rs:99–179,363–530`). Native AMPR uses `AprFiles` for file identity and IOCP submission/wait (`sv-stream-bridge/src/ampr_provider.rs:556,1186–1322`). Extend missing archive/codec/deadline/generation request semantics within these owners, not by returning I/O to Kyty's libAmpr.

## 7. Reproducible baseline and representative scene

### Preparation executed here (GPU-free)

From this task's workspace in Git Bash; the source script is from the pinned save branch:

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 -B D:/SkylineVice/.worktrees/t_198ec132/tools/boot/prepare_save_launch.py \
  --save-game D:/SkylineVice/target/kyty-run/_SaveData.own-full/PPSA38500/SAVEDATASARC0001/SARC0001 \
  --run-dir D:/SkylineVice/target/kyty-run \
  --output-parent D:/SkylineVice/.worktrees/t_2e6d66f8/target/save-launches
```

Audit command executed after preparation and after review corrections:

```bash
py -3.12 -B tools/census/audit_ingame_contracts.py --session target/save-launches/save-n6j19l_5 --evidence-root D:/SkylineVice/target
```

Result: `state=prepared`, `SARC0001`, “Blood Sweat and Gear”, **645008 bytes**, SHA-256 `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf`. Private session `target/save-launches/save-n6j19l_5`. The expected warning is no autosave in that singleton session; the title may create an empty one there. Original source and profile hashes were checked against the staged files afterwards. Do not commit save contents or delete a published live session.

### Normal launch procedure (conditional on integration; not executed here)

1. Integrate docs + runtime + relevant save/geometry/resource/RT changes coherently. Runtime alone lacks the docs boundary-edge input required by its census. Resolve the renderer-context conflict by native cuts; close all milestone-reachable console frontiers, including indirect callbacks. Run `tools/census/boundary_coverage.py` against the **fresh staged PE**, classify candidates and install owners as one batch. Do not reuse the older 2414/959 edge counts as today's result. S6b loading-phase gate sample is not a gameplay gate proof.
2. AGENTS names `coverage-capture.ps1` plus `coverage_resolve.py`, but neither exists at these six pins; DynamoRIO also has a documented machine-specific corruption issue. Do not invent that harness or silently claim compliance: the boot orchestrator must reconcile the capture method with current project rules. The direct Kyty template below is conditional, not approval to bypass that gate. From the integration worktree use its tracked stage/attach/audit/export workflow. Do NOT use `integrate-boot.sh` as a merge/build-only command: its branch loop performs wholesale merges, can remove an index lock, and normally boots without selected-save arguments. Use reviewed targeted integration and separate stage/export actions. Unset PYTHONPATH/PYTHONHOME before exporter. Keep private build outputs separate from the live DLL; don't overwrite a running plan/arena.
3. Use a matching `.svkp`, `-arena.dll`, `.svsym`, and `.json` whose recorded ELF/symbol hashes pass launcher preflight. The following PowerShell launch template needs `$plan` assigned to the newly exported basename, not a stale known-working menu plan:

```powershell
$root = 'D:/SkylineVice'
$run = "$root/target/kyty-run"
$save = "$run/_SaveData.own-full/PPSA38500/SAVEDATASARC0001/SARC0001"
# Set $plan to the stage's exported basename after the coverage/audit gate.
# -SaveGame scopes/restores native jobs, window mode and landing input itself.
# Use a fresh PowerShell process; do not leak input overrides into later launches.
# After geometry/resources integration, configure SKYLINEVICE_VK_VALIDATION=1
# and VK_ADD_LAYER_PATH for the installed SDK per geometry:docs/howto/vulkan-validation.md.
$prefix = 'saved-world-sarc0001-' + (Get-Date -Format 'yyyyMMdd-HHmmss')
pwsh -NoProfile -File tools/boot/run-kyty.ps1 `
  -Prefix $prefix `
  -Plan "$root/target/kyty-plan/$plan.svkp" `
  -Arena "$root/target/kyty-plan/$plan-arena.dll" `
  -Elf "$root/_decomp/ps5-retail/eboot.elf" `
  -Pkg 'G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg' `
  -RunDir $run -SaveGame $save -TimeoutSeconds 0
```

`-TimeoutSeconds 0` waits indefinitely and requires explicit manual/orchestrator stop; it keeps the diagnostic window alive. Landing input is unattended. Replace the advance-only script with the existing camera-only witness phase once loader success/player readiness is confirmed; do not keep injecting Cross into gameplay. Capture the real Vulkan window via computer-use and title-frame readback; PrintWindow black surfaces are not reliable. Keep input, selected-save receipt, plan identity, per-job draw/skip counters, validation messages and pictures together. `-PrepareSaveOnly` proves preparation, not loader execution.

### Representative scene SARC0001-first-view

Source identity is the hash above, original slot 1 and actual profiles. Scene is **the first controllable player view after successful title load, before movement**. Camera-only witness then changes view while preserving player translation. Location, XYZ, orientation, visible assets, mission-in-progress and time/weather are unknown until read from the title; do not infer them from the display label or replace them with a mock terrain grid. Acceptance capture records the actual values and resolved resource generations. This target becomes the representative gameplay scene only when the runtime witness is produced.

## 8. Blockers and acceptance checks for released workers

| ID | Owner / exact unresolved contract | Acceptance, not a current pass |
|---|---|---|
| B0 | Integration identity + renderer-thread-state conflict | One reviewed revision; native game-core cuts own console work. No stock renderer executes with a fake console context. Fresh stage attach/audit and all reachable boundary owners proven. |
| B1 | Title load/session witness | Search receipt uses user 0x3e8; selected SARC0001 size/read/hash identity; `06573070` success and `044A4F70`; actual player/session ready, not only state 9/10 or a prepared manifest. |
| B2 | Scene geometry path | Real phase lists invoke native material/item/mesh pipeline, not runtime's skip-only `submit`. Re-cut context-mirror-dependent owners; complete `0009B250`, `00301320`, related flush/frontier and active meshlet selection or prove branch unreachable in the chosen scene. Actual native recorded/submitted draws >0 with source IDs. |
| B3 | Resource worker | Actual scene VB/IB/TXD content, not placeholder checkerboards, resolves with correct generation. Repeated placement/retirement and address reuse cannot return old data; all used leases survive every consuming lane. Bound diagnostics remain bounded. |
| B4 | Shader/camera worker | Selected title shaders lower/validate and compile on the real device; reflected material/camera slots match. Nonidentity model, texture orientation, depth overlap, reverse-Z opaque state and camera-only motion visibly correct. A fixture is useful but not title integration. |
| B5 | Synchronization worker | Upload→sample/storage/vertex/index/indirect, attachment STORE→LOAD, compute→draw and build→trace dependencies match actual consumers. Partial mips/subresources and persistent bound constants tested through retirement plus later writes. No synchronization VUIDs. |
| B6 | Full first frame | S6b minimum T0+T1+T2+T5: camera/state/queue + geometry/depth + lighting/required shadows + composition/present. Enabled GI/RT dependencies cannot be silently disabled. Terrain job 72/VT feedback and other selected world jobs have native owners. Debug blit or UI-only present is insufficient. |
| B7 | Baked RT semantic join | BVH4 primitive IDs/winding/material join proven on real same-generation raster leases. BVH8 primitive/node/instance semantics still unknown: recover them or explicitly use engine-geometry reconstruction. Compare known ray hits/misses/primitive remaps/transform and alpha cases; retain raster fallback on unsupported hardware. |
| B8 | Runtime integration/soak | Normal startup reaches selected-save world; capture before/after camera-only input; no crashes/stale handles/validation errors. Repeated load/unload + resize/shutdown retire resources; memory reaches a bounded steady state. Measure actual workload FPS/frametime, not a fixture or loading artwork. |

Raster and resource workers can work independently after adopting section 6's shared interfaces. RT uses their same leases/scene identities. Subsequent integration/QA child owns live acceptance, not this mapping card. No new implementation tasks are created here because the board already contains `t_b8d40a4a`, `t_d86dc2a5`, `t_de95c756`, their QA/integration children and the root goal.
