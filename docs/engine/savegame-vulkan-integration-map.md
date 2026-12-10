# Savegame entry and native Vulkan implementation map

Investigation `t_24214512`, 2026-12-10. This is a source/build/preflight map, **not an in-game rendering claim**.

## Revision boundaries — integrate existing work, do not start a parallel renderer

| Surface | Inspected revision | What exists |
|---|---|---|
| This checkout / starting main | `461e7a9d52db32dce5b44a058eb4abb90e53e462` | Older native arena, engine-boundary/spec documentation; no native render-job implementation or selected-save CLI. |
| `integ/r267`, `D:/SkylineVice-wt/integ` | `b8e25a5d46158c36aa9f805bad4f1ebe73f5299b` | Native frame graph and pass registries, but `native_geometry::submit` still only logs/skips. |
| `wt/t_e3ff938e` | `91105b388126e8e7105d08bac31393a50e10f745` | Actual world-list, material, geometry-item and mesh-route integration. See its `docs/engine/renderer-world-interface.md`. Incomplete boundary coverage; not a verified world render. |
| `wt/t_5c2cf570` | `ed3e0a2bb1c10ab58784cd52752619a491f90b1e` | Includes world integration and persistent constant-ring lease correction; `docs/engine/loaded-world-spatial-contract.md`. |
| `wt/t_198ec132` | `61be21abf862faa0c9afb75f0c74ca1739f2d9fb` | Existing selected-ASAV preparation and launcher, header verifier, tests, static loader map; `docs/howto/load-savegame.md`. |

These are separate branches, not capabilities available by building starting main. Reconcile them in the downstream integration checkout; do not overwrite another worktree or rebuild a new `World`/renderer factory. No application changes were made by this investigation.

## Actual save assets

Installed root: `D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500`.

| Asset | Path below root | Status |
|---|---|---|
| Selected original manual story | `SAVEDATASARC0001/SARC0001` | ASAV, `Blood Sweat and Gear`, 645008 bytes; SHA-256 `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf`. |
| Earlier manual story | `SAVEDATASARC0000/SARC0000` | ASAV, `Recalibration`, 376000 bytes. |
| Live autosave | `sce_sdmemory/1000/memory.dat` | ASAV internal slot `SARC0015`, 2 MiB file; currently newer than either manual save. |
| Required profiles | `SAVEDATAPlayer`, `SAVEDATASettingsProfileSettings` | Both present and pass preflight. |

Read-only `verify_save_set.py --json` passed with no errors/warnings. It validates **headers and Kyty metadata only**, not save-body decoding, world position or player/camera state. Header floats are not established coordinates. Do not select by an old assumption that slot 1 remains newest: isolate an explicitly selected save using the existing launcher branch. No source save was modified.

`tools/boot/install-decrypted-save.py` extracts the ASAV body from a `SLAYER1\0` chives.dat export and builds Kyty metadata from param.sfo. The starting-main version deletes an existing destination before copying: **do not rerun it on the live save set** merely to test loading. Do not feed decoded JSAV or encrypted sdimg to the title.

## Retail save-loading flow

The selected-save branch documents its canonical static evidence in `docs/howto/load-savegame.md:95–138` and queues names in `docs/engine/save-launch-names-queue.tsv` (canonical single-writer apply still required).

1. `03DAEDD0` chooses the startup Continue branch using normal content-mode/save-enumeration state.
2. `0656D5B0` submits enumeration (`084057E0`) and normalizes 312-byte records by `SARC%04d`, slots 0–15. A singleton SARC0001 is valid; do not renumber its header.
3. `06572AD0` ranks existing slots; `06590450` requests the top one, formats its name, starts normal game loading state 9 and polls `06573070(2)`.
4. `06573070` owns read/transform/body expansion; size and read helpers are `06573F20` / `06574290`. Directory versus memory reads route through `08408E20` / `08408FB0`. Loader result 0 means success, 1 pending, 2 failure; the title retains its terminal failure/state-reset path.
5. Loaded world, scene, player, streaming and camera remain title-owned. There is **no** application-level `load(path) -> WorldState` or `set_world` handoff to invent. Native rendering consumes the original engine queue, camera/constants, draw lists, materials, placement generations and leases.

`prepare_save_launch.py` copies the real Player/settings profiles plus exactly one unchanged selected story container into a unique retained cwd. `save-launch.json` says `state: prepared`, not loaded. SaveData providers resolve in that cwd; original saves remain untouched. Selected-save launch sets `SKYLINEVICE_NATIVE_JOBS=1`, windowed presentation, and unattended input, restoring its environment changes on return. CLI `-SaveGame` wins over `SKYLINEVICE_SAVE_GAME`; `-PrepareSaveOnly` is GPU-free. These options require `61be21ab`, not starting main.

## What “engine producers” means here

It means the **existing retail game-core operations whose arguments still have engine meaning**, before console descriptor/command/GPU-address encoding. The design is `docs/design/renderer-context.md:24–55`; maps/specs live in `docs/engine/renderer-boundary/` and `docs/engine/native-renderer-spec/S1..S6b/`. It does not mean a new generic renderer backend plugin or a mock terrain/entity factory.

Game-core traversal, save decoding, scene lifetime and scheduling remain stock. Native owners replace renderer entry bodies, including their per-thread renderer context; no dummy `[fs:0]-0x28` console context is created. Streamed memory/I/O stay native under the stock title allocator/lanes (`sv-stream-bridge`), not delegated to console unified-memory emulation.

### Existing registration and producer interfaces (renderer branches)

| Interface / file | Contract |
|---|---|
| `sv-frame/src/frame_graph/jobs.rs:58–118` | 48-byte `JobRecord`: function +8, argument +16, flags +24, type +28, serial +32. `NativeJob::run(&mut JobCtx) -> Result<()>`. |
| Same file `JobRegistry::register:167` | Register `fn_va: u32 -> Arc<dyn NativeJob>` by exact verified queued ELF function address, not job type. Duplicate ownership and game-core registrations are rejected. |
| Arena `abi/startup_frame_graph_jobs_facade.rs:39–101` | `SKYLINEVICE_NATIVE_JOBS=1` enables native owners; observe/off replays stock. `register_job_owner` adds an owner before popping jobs. Consumer cut is `08BD23B0`. Unowned bodies may be skipped, so handled is not proof of drawing. |
| Arena `sched/native_mainview/mod.rs` | `install(&mut JobRegistry)` installs MainView body `0369E590`; verify queued thunk `0369E580` coverage in the integrated branch. Never normalize arbitrary tail jumps. |
| `sv-frame/src/frame_graph/pass.rs:13–39` | `NativePass::{id, range, gate, record}`; code-order execution preserves range selection and gate snapshot. |
| Arena `sched/native_mainview/registry.rs:134` | Geometry, lighting and post expose `native_passes() -> Vec<Arc<dyn NativePass>>`, registered under S5 `MV-*` / `PO-*` IDs. |
| `sv-frame/src/frame_graph/ctx.rs` | `JobCtx` supplies engine globals, range/segment recorder, access declarations, bind tables and constant ring; arena services expose the real frame recording. |
| Arena `prim/native_geometry/mod.rs:91–104` | Existing MV-05/range-67 pass and native job owner exports. Do not mistake its legacy skip-only `submit` helper for a working draw path. |
| Renderer branch `opaque_list_jobs.rs`, `material_bind.rs`, `item_entry.rs`, `mesh_route.rs`, `world_pass_provider.rs` | World jobs 69/70/71 at `011FD3C0`, `01200FF0`, `011FC350`; material entry `002EBB00`; items `002E2040`/`002DD270`; direct mesh entry `0001F280`; reader draw fallback. |
| `sv-prim/src/startup_prim_rawview.rs` | `resolve_root(image, root)` returns native buffer/range/generation and lease. Preserve placement snapshot and lifetime; do not reupload static geometry each draw or decode console V# descriptors. |
| `sv-vkcore/src/vk_device.rs:250` | Existing `RendererPool::new(capacity, probe, install, make_resources)` and `DeviceExtras` build the real native Vulkan device/services. Reuse this infrastructure. |

Original camera producers `0196D630` / `011E0630` publish T/P/K data; title camera choice, dirty/delta semantics and pad controls remain authoritative. Persistent bind-table constants must pin page contents until leases retire. Native pass handles are opaque, not stock pass/stage layouts. Real textures come from streamed resource identities; existing checkerboard fallbacks are diagnostics, not acceptable replacement geometry.

## Build and launch reproduction

Commands below are from this worktree unless marked otherwise. Do not use shared `wk-r57` for worker builds, add target junctions, or delete another task's evidence.

```bash
cd D:/SkylineVice/.worktrees/t_24214512
CARGO_TARGET_DIR="D:/SkylineVice/.worktrees/t_24214512/target/baseline-build" CARGO_BUILD_JOBS=4 \
 CMAKE_BUILD_PARALLEL_LEVEL=1 \
 cargo build --locked --offline --release -p skylinevice-arena-host
```

Executed successfully (exit 0), Rust/Cargo 1.98.1. Built DLL SHA-256:
`27028a7da0d7e7a87427a3cc24aebb4150f3530482e517bd5d710da370cba108`.
The root `cargo run` package is a standalone SDL/Vulkan smoke harness (`src/main.rs`), **not the retail title or savegame loader**.

```bash
unset PYTHONPATH PYTHONHOME
py -3.12 D:/SkylineVice/.worktrees/t_198ec132/tools/boot/verify_save_set.py \
 D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500 --json
py -3.12 D:/SkylineVice-wt/integ/tools/census/boundary_coverage.py \
 D:/SkylineVice/target/ps5-boot-current/retail.exe \
 D:/SkylineVice/target/stage/retail.exe
```

Both executed with exit 0. **Census exit 0 does not mean coverage is clear.** The current shared stage reports **2,414 UNCOVERED edges / 274 entries**. It is not a freshly staged version of this baseline DLL. Re-running the renderer branch's newer census against its own `target/te3ff-stage/retail.exe` reports **959 candidate edges / 262 entries**; this tool additionally recognizes console-storage cuts and stock-return entries, so the two totals are not a pure implementation progress delta. Reachability/covered-inside classification and missing owners must be closed before a boot.

The baseline launcher dry-run was actually attempted with the built DLL, real ELF/package and existing Kyty. It failed before launching a process: missing worktree-local plan `target/kyty-plan/8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a.svkp`. Do not borrow a stale unrelated plan to hide this. `stage-gate.sh` builds/attaches/audits the matching PE/DLL; `tools/kyty/export_kyty_plan.py` exports plan/symbol sidecars from the matching ELF and DLL; `run-kyty.ps1` verifies hashes before title startup. Consult each tool's help/current integration script rather than guessing export arguments.

After integrating the existing save and renderer branches, exporting a matching plan and clearing the milestone-path coverage gate:

```powershell
$env:SKYLINEVICE_DUMP = '<local package or extracted dump>'
$env:SV_INPUT_SCRIPT = '<repo>/tools/boot/input-advance-landing.txt'
powershell.exe -NoProfile -File tools/boot/run-kyty.ps1 `
 -Prefix selected-world -Kyty '<built kyty_emulator.exe>' `
 -Plan '<matching .svkp>' -Arena '<matching arena DLL>' `
 -Elf '<unwrapped retail eboot.elf>' -Dump $env:SKYLINEVICE_DUMP `
 -RunDir '<source Kyty run directory>' -SaveGame '<original SARC0001>'
```

No title boot was performed here: the known coverage gate is not clear. `-PrepareSaveOnly` on the selected-save branch can verify staging independently. Normal timeout defaults to 0; keep the window alive, capture its real image and drive input unattended. A claim of success requires selected-container read/loader success, normal in-world updates, real native draw/submission evidence and visible 3D, camera motion, resize and sustained stability. A fixture, receipt, skipped job or clear color cannot establish those facts.

## Environment and remaining failures

Present locally: original retail ELF, built Kyty, installed saves/profiles and the real 1.002 package at `G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg`. `SKYLINEVICE_DUMP` was unset; pass/set it explicitly. Dump/save assets are **not missing**.

`C:/Windows/System32/vulkaninfo.exe --summary` succeeded: NVIDIA RTX 5080, Vulkan 1.4.357, driver 621.47. No unsupported-GPU blocker was established. This checks enumeration, not every renderer feature or WSI configuration. Ordinary layer enumeration lacks `VK_LAYER_KHRONOS_validation`; it lists overlay naming warnings and RTSS API-version warnings, not title validation results. SDK exists at `D:/VulkanSDK/1.4.363.1`; its binary is `Bin/vulkaninfoSDK.exe`, not `Bin/vulkaninfo.exe`. Enable/prove the validation layer before the downstream no-validation-errors claim.

Concrete blockers: branch divergence, missing matching baseline plan, incomplete renderer-boundary coverage, legacy skip-only paths, and no observed actual selected-save deserialization/world render. No independent save-body decoder, synthetic scene, forced success/game-state write or alternative renderer stack is warranted.

Evidence generated here: `target/t_24214512/{build.log,save-preflight.json,boundary-uncovered.tsv,boundary-summary.txt,renderer-branch-uncovered.tsv,renderer-branch-summary.txt,launch-preflight.log,vulkan-summary.txt}`. User save bytes are not committed or attached.
