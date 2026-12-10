# In-game recon: from launch to the user's savegame in 3D (2026-12-10)

Written for kanban task `t_c1fa884f`. Sources: the integration worktree `D:/SkylineVice-wt/integ`
(branch `integ/r267`, head `01385304`), its boot evidence under `target/`, and the save tree on
disk. No new boot was run for this document: another card (`t_c5d819b3`) was booting the same plan
at the time (`diag-c5d8`, 2026-12-10 09:09), and the project's boot gate (AGENTS.md) forbids a boot
while the boundary census lists uncovered edges. The two latest boots are quoted instead.

## 0. Read this first: the follow-up cards assume a different kind of project

The cards created with this one (`t_a185022c` savegame loader, `t_c4499361` renderer on a mock
world, `t_a5254e5f` wiring, `t_2927a7b6` verification) describe a game we write ourselves. This
project is not that. SkylineVice runs the original PS5 retail executable; the title's own code
reads the save, builds the world and decides what to draw. Two consequences:

- **No savegame parser is needed or wanted.** The save is consumed by stock title code through the
  executing base's `libSceSaveData`. A Rust `load(path) -> world state` would not be used by
  anything. The savegame work is: confirm the title reads the installed set, and fix what stops it.
- **No standalone renderer with a mock world, own camera or placeholder geometry.** The renderer
  is replaced at the game-core call boundary and is fed by the engine (AGENTS.md, "Choose the
  replacement boundary by subsystem"). Camera, entities and terrain arrive as engine records, not
  as a world-state struct.

Sections 5 and 6 restate the two work streams in the form that fits the project.

## 1. What the project is

| Item | Value |
|---|---|
| Target | PS5 retail title `PPSA38500`, update 1.002, ELF sha256 `8864ed04...` (`_decomp/ps5-retail/eboot.elf`) |
| Executing base | KytyPS5, vendored at `third_party/KytyPS5` (pin `d3e3251`) plus `tools/kyty/patches/`; runs kernel, threads, files, libc, audio, save data |
| Replaced natively | renderer, streamed memory and its I/O (native libSceAmpr provider), input |
| Language / build | Rust workspace (root `Cargo.toml`, crates in `crates/`), cargo with the MSVC toolchain; Python 3.12 installers in `tools/title-startup/installers/`; Kyty is C++ built by `tools/kyty/build-kyty.ps1` |
| Graphics / window / input | Vulkan (ash) in `crates/sv-vkcore` and the host crate; SDL3 window and pads (`crates/sv-input`) |
| Entry point | `kyty_emulator.exe --game <eboot.elf> --pkg <pkg>` loads the plan (`.svkp`) and the cdylib `skylinevice-arena-host` (`crates/skylinevice-arena-host`); title code is patched at ELF addresses listed in the plan |
| Package | `G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg` (`SKYLINEVICE_PKG`) |

Branch state: the working code is on `integ/r267` (129 commits ahead of `main`, never built from
`main`); `main` (`461e7a9d`) is 12 documentation commits ahead of the merge base and holds the
renderer specs S1..S6b (`docs/engine/native-renderer-spec/`), which `integ/r267` does not have.
`integ/r267` adds S7 (terrain, decoration), S8 (alternate output) and
`docs/engine/boundary-coverage/`. The two branches must be merged before anyone treats one as
complete.

## 2. Build and run

From `D:/SkylineVice-wt/integ` (full reference: `docs/howto/boot-howto.md`):

```bash
unset PYTHONPATH PYTHONHOME                      # the Hermes venv breaks the plan exporter
export CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r57   # a fresh dir fails in sdl3-sys (cmake)
export SKYLINEVICE_PKG=G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg
py -3.12 tools/census/boundary_coverage.py > target/census/boundary-uncovered.tsv   # boot gate
bash tools/boot/integrate-boot.sh <prefix> "<branches>" "<crate:test-filter ...>"
#   = merge, tools/boot/stage-gate.sh (build + attach + audit), tests, plan export, 200 s boot
bash tools/boot/boot-only.sh <prefix> <plan>     # boot an existing plan again
```

- Input is scripted: `SV_INPUT_SCRIPT=tools/boot/input-advance-landing.txt` presses Cross every
  2 s from 6 s on, which passes the landing screen and starts the intro.
- Native render jobs: `SKYLINEVICE_NATIVE_JOBS=1` (the r435b plan was booted with it).
- Outputs: `target/<prefix>-run.txt`, `target/ps5-kyty-<prefix>.log` (Kyty) and `.log.err`
  (arena DLL), `target/<prefix>-frame.png` (title-extent frame), window pictures through the
  computer-use capture of `kyty_emulator`.
- Only the orchestrator boots. Workers build with `cargo check`/`cargo build` and list their test
  commands. Leftover dead processes: `pwsh tools/boot/reap-kyty-zombies.ps1`.

## 3. The savegame

**Confirmed present.** The user's own decrypted save set was installed on 2026-12-08 with
`tools/boot/install-decrypted-save.py` (commit `b4525a8c`) into the Kyty save tree, which is
shared by the main tree and the integ worktree through a junction:

`D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500/` (user id 1000 = `0x3e8`)

| Path below that folder | Size | Container name | Role |
|---|---:|---|---|
| `sce_sdmemory/1000/memory.dat` | 2,097,152 (686,976 used) | `(Autosave) Blood Sweat and Gear` | autosave (save-data memory) |
| `SAVEDATASARC0001/SARC0001` | 645,008 | `Blood Sweat and Gear` | manual slot 1 |
| `SAVEDATASARC0000/SARC0000` | 376,000 | `Recalibration` | manual slot 0 |
| `SAVEDATAPlayer/Player` | 2,012 | `Player` | player profile |
| `SAVEDATASettingsProfileSettings/SettingsProfileSettings` | 7,520 | `Profile Settings` | settings (JSON text body) |

Each folder also has `sce_sys/param.sfo`, `keystone`, and Kyty's `param.bin` (1,328 bytes) and
`blocks.bin` generated by the installer. sha256: `SARC0001` `6c9429c8...`, `SARC0000`
`fc48b4f5...`, `Player` `0f19409d...`. Copies: `target/kyty-run/_SaveData.own-full` (same set),
`_SaveData.bak-pre-own` (the earlier third-party save). The save tree is under gitignored
`target/` and exists nowhere else in the repo; the original decrypted download is not kept.

Format, read from the headers only (little endian):

| Offset | Field | Story saves | Player / settings |
|---|---|---|---|
| 0x00 | magic | `ASAV` | `ASAV` |
| 0x04 | version | 1 | 1 |
| 0x08 | kind | 1 | 3 (player), 2 (settings) |
| 0x0C | codec or flags | 3 | 1 |
| 0x10 | payload offset | 0x180 | 0 (body at 0x170) |
| 0x14 | header size | 0x170 | 0x170 |
| 0x18 | stored payload size | 0x5BC9A / 0x9D765 / 0x9D80B | 0 |
| 0x1C | decoded size | 0x139EF0 / 0x1DFF30 / 0x1DFF30 | file size |
| 0x20 | Unix time | `0x6B15E0D3` = 2026-12-06 (slot 1) | same form |
| 0x28 | UTF-16LE display name | mission name | `Player`, `Profile Settings` |

Story payloads start with the same 16 bytes (`cf 28 1e c0 fa 4d 65 55 ...`) and are about three
times smaller than the decoded size, so the body is compressed or encrypted; the field names
above are inferences from five files, not from the title's reader. The decoded form (`JSAV`,
returned by the decrypt service) is not what the title reads and was not kept.

**What is not known:** whether the title has read any of these files. The arena log has no
save-data lines, and the Kyty log of r435b is 70 lines with none either. Of the 21
`sceSaveData*` imports the title uses, Kyty implements 18, stubs 2 (`sceSaveDataInitialize3`,
`sceSaveDataDeleteTransactionResource`) and lacks 1 (`sceSaveDataGetConvertProgress`)
(`target/wk-r71-kytybound/boundary.tsv`). It is also not established which save the title enters
after the landing screen (autosave, newest manual slot, or a new game), nor whether the world that
loads in r435b is the saved location.

**Assets.** The save references world content by engine hashes resolved from the package's RPF
archives. The package is mounted and the title streams from it (section 4, stage 5), so the assets
are available; nothing has to be supplied besides the package.

## 4. Launch-to-in-game status

Boot r435b (plan `target/kyty-plan/r435b.svkp`, 2026-12-10 08:00) and its repeat `diag-c5d8`
(09:09, same plan). Pictures: `target/diag-c5d8-shots/{1-landing,2-intro,3-loading}.png`,
`target/diag-c5d8-frame.png`.

| # | Stage | Status | Evidence |
|---|---|---|---|
| 1 | Process start, plan attach | works | `attached r435b-arena.dll ...: 864 imports, 36 TLS fixups, 3277 writes`; `native AMPR provider: 23 of 23 ... GOT slots rebound` |
| 2 | Landing screen ("CONTINUE") | works, drawn natively | `diag-c5d8-frame.png`: dark backdrop and the Continue prompt |
| 3 | Intro movie | works, 450 frames with audio | `bink frames: 450` |
| 4 | Loading screen with artwork | works, about 28 fps instead of the target rate | `3-loading.png` shows the artwork and the overlay at 28 FPS |
| 5 | World content streaming | works with gaps | 386..398 effects served, class-6 scopes with 1,141 native textures; gaps in section 6 (R7) |
| 6 | Save read / session start | **unverified** | no log line either way (section 3) |
| 7 | First in-world frames | reached, nothing 3D is drawn | `native MainView owner for 0369E590 registered`; 51 render-job bodies logged `unowned render job skipped`; `Job74 ... skipped and counted` |
| 8 | Stable in-game frame | **not reached** | two different faults on the same plan, below |

Stops:

- r435b: `Unhandled host exception: type=1 code=3221225477 pc=0x0000000905308d8f access=1
  address=0x000000000001221c`: guest `05308D8F` inside `FinishRetailAlternateOutputRenderCallback
  05308C40` compares a byte at `+0x1221C` of the renderer context `[fs:0]-0x28`, which is null on
  PC. Its native owner (`r436/altout`, spec S8) is merged into `integ/r267` but has never been
  built, tested or booted.
- diag-c5d8: `pc=0x0000000908bd2177 access=2 address=0x0000000000049067`: guest `08BD2177`, inside
  the render-job prologue span `08BD1FE9..08BD23B0` that the native-jobs cut replaces, a write
  through a small integer used as a pointer. Not diagnosed. The same plan stopping at two
  different places means the in-world state is not deterministic yet.

Stock Kyty (unmodified renderer) cannot serve as a reference past stage 4: it dies on the title's
own frame watchdog after the loading artwork.

## 5. Work stream A: savegame loading (title-side, no parser)

Ordered by what unblocks the next item. Each item is a diagnosis task for the orchestrator first;
a worker gets it only as a finished diagnosis.

| # | Blocker | Where | Done when |
|---|---|---|---|
| A1 | No evidence that the title reads the save set | svtrace probes (func+4) on the title's PLT entries for `sceSaveDataMount3`/`Mount2`, `sceSaveDataDirNameSearch`, `sceSaveDataGetSaveDataMemory2`, `sceSaveDataGetParam`; Kyty side `third_party/KytyPS5/src/libs/libSaveData.cpp`, `saveDataMountSlots.h` | one boot log lists each call with directory name, user id and result |
| A2 | Kyty gaps on the save path: `sceSaveDataInitialize3` and `sceSaveDataDeleteTransactionResource` are stubs, `sceSaveDataGetConvertProgress` is missing | same files; skill `skylinevice-kyty-hle-gap` | each is implemented, or shown unreached on the load path by A1 |
| A3 | Metadata Kyty needs is synthesised: `param.bin` (struct `<128s128s1024sIiq32s`) and `blocks.bin` come from `param.sfo`; memory save is at `sce_sdmemory/1000/` with `param.bin` beside it | `tools/boot/install-decrypted-save.py` | A1 shows the title accepting (not rejecting or recreating) each directory; the title must not overwrite `memory.dat` with an empty autosave (keep `_SaveData.own-full` as the restore source) |
| A4 | Which save the session enters is unknown; the input script only presses Cross | `tools/boot/input-advance-landing.txt`; frontend flow in `docs/engine/ps5-main-menu-content.md`, script engine in `docs/engine/ps5-rage-script-engine.md` | the path landing -> story session is mapped statically (which script/native picks autosave vs slot), and the input script selects the user's save deterministically |
| A5 | User identity: save calls are keyed by Kyty's user `0x3e8`; an invented id already broke `sceUserServiceGetGamePresets` once | `crates/sv-input`, Kyty patch `0009`, `docs/howto/input-native-abi.md` | A1 shows user id `0x3e8` on every save call |
| A6 | The save tree lives only under `target/` | `target/kyty-run/_SaveData*` | documented restore step, or a private copy outside `target/` (never in git) |
| A7 | Proof that the loaded world is the saved one | title state after load: player position and mission name read through svtrace from the title's own globals | the reported position/mission matches `Blood Sweat and Gear` rather than a new-game start |

## 6. Work stream B: 3D renderer

The design is fixed: the title's renderer, including its per-thread context `[fs:0]-0x28`, does
not run; native owners replace it at the game-core call boundary (`docs/design/renderer-context.md`
and specs S1..S6b on `main`; S7, S8 on `integ/r267`).

What exists (integ/r267): device, swapchain, windowed output and pacing (`crates/sv-vkcore`,
`crates/sv-frame`), RDNA2-to-SPIR-V shader lowering (`crates/sv-shader`, 2,605 programs pass the
census), effect registry (`crates/sv-effects`), resource primitives (textures, views, buffers,
keyed targets, descriptor heap, streamed textures: `crates/sv-prim`), UI and video
(`crates/skylinevice-arena-host/src/ui`), frame-graph dispatcher and job table
(`crates/sv-frame/src/frame_graph`), MainView owner with its pass list
(`src/sched/native_mainview`), geometry (`src/prim/native_geometry`, 14 files), lighting
(`src/post/native_lighting`), post chain (`src/post/native_post`), terrain virtual texture stages
0/1 (`src/sched/native_terrain_vt.rs`), camera constants (entry cuts at `0196D630`, `011E0630`).

| # | Blocker | Evidence | Scope |
|---|---|---|---|
| B1 | 2,414 game-core -> renderer call edges into 274 renderer entries are still reached with the null context | `tools/census/boundary_coverage.py`; `docs/engine/boundary-coverage/README.md`, `join.tsv` (681 classified rows: cpu-replay 259, new-owner 187, existing-owner 113, stock-ok 75, skip-logonce 18). Largest: `ReleaseRetailBufferRoot 00C95770` (847 sites), `ReleaseTextureBackingReference 00C87990` (337), `RecordResourceAccessBookkeeping 0023F890` (194) | fold `covered_inside`/`stock-ok` into the tool, group the rest by `files_to_touch` into disjoint worker tasks, one wide batch; two chunks (plumbing-a, state-targets) were not returned yet. This is the boot gate. |
| B2 | Alternate-output frame callback `05308C40` | r435b stop; `target/wk-r436-altout/handoff.md` | build, test and boot the merged owner; open: transient mode 0 with released offscreen targets ends in a named refusal; deferred quad bank drawn by `06E38DB0` has no owner (logged and skipped) |
| B3 | Fault at `08BD2177` in the render-job prologue | diag-c5d8 | needs diagnosis (which job record, why the pointer is a small integer) |
| B4 | 51 render-job bodies (47 job types) are skipped as unowned, so no world pass draws | r435b log, `unowned render job skipped`: types 1, 3, 6, 7, 8, 11, 13..19, 23, 27, 30, 32, 36, 40, 42, 44..48, 58, 62, 64..73, 75..83, 90; 18 of them are not in the S5 job table | each job body needs an S5 row and a native owner or a justified skip; the 18 unknown ones need static mapping first |
| B5 | G-buffer fill job 74 runs but draws nothing | `Job74: ... pass lists kind 2 (x5): S4 DS-3 iterator and handlers not native`; `kind 3 (+1040/+1160)` same; `count dispatch (effect B9AAA10): compute pipeline + S3 compute-domain bindings not wired`; `deferred-to-gbuffer fill dispatch (effect 0B3EDCD8 pass 2)` same | `src/prim/native_geometry/gbuffer_fill_job.rs`, `draw_ops.rs`, `model_items.rs`; this is the first visible 3D geometry |
| B6 | MainView pass list: 7 of its pass groups registered (MV-05..09, MV-15, MV-16) against 323 ordered call sites in ranges 62..83; post PO-01..PO-28 are registered | S5 `passlist_mainview_0369E590.tsv`; S6b section 4 gives the minimum set for a first world frame | shadows (cascade draws, classify, composite), deferred/tiled lighting from the G-buffer, sky/scattering, indirect light: owners exist as preparation only (S6b section 3 table) |
| B7 | Streamed textures without native content | `streamed texture without a native image: fmt 0xb ... engine format has no TXD sampled mapping`; cube and 3D kinds (`kind 2`, `kind 3`) `not a thin 2D (array) texture`; `streamed texture without content (layout not served) ... tile mode 5 ... startup TXD tiled footprint differs from original record` | `crates/sv-prim` streamed-texture owner (`0133FEE0`), `vk_formats` table: map formats 0x0A/0x0B/0x36/0x47/0x48/0x57/0x5F/0x60/0x62 for cube/volume kinds, serve the tile-mode-5 mip tail |
| B8 | Terrain: only virtual-texture stages 0/1 are native; stage P+C is a refusal | commit `74ed68dc`, spec S7-terrain | page render, feedback requests with a non-empty set, terrain draw in the main view |
| B9 | Decoration pass: all stages (P, K, G(c), G-copy, B, M, Z) log `GPU work not native yet` | r435b log, spec S7-decoration | after B5/B6 |
| B10 | Ray-tracing acceleration slots fall back to stock | `accel pointer slot: aux ... not admitted (vptr 0x90a398de0, kind 0x2c4); stock pop` | `crates/sv-rt`; needed once lighting passes read the scene structures |
| B11 | Frame rate: about 27..28 fps on the loading screen | overlay in `3-loading.png` | pacing branch `r280/pacing`; not a blocker for the first frame |
| B12 | No Vulkan validation layer is installed on this machine | - | install the SDK before judging "no graphics API errors" |

## 7. The interface between the loaded game and the renderer

There is no save-to-renderer data structure. After the title loads the save, the renderer receives
everything through the engine's own calls, and those are the contract:

| Need | Engine source | Native side |
|---|---|---|
| Camera / player view | camera records (`0x1004dbe910`-style objects, 6 slots), 128-byte transform (semantic `0469`) and 480-byte projection (`0045`) blocks published by `UpdateCameraConstantBinding 0196D630` / `ResetCameraAndDefaultConstantBinding 011E0630` | spec S2b; `src/sched/native_mainview/camera.rs` |
| What is drawn each frame | render-job records consumed at `08BD23B0` (job type, function, argument); MainView job `0369E590` with command ranges 62..83 | `crates/sv-frame/src/frame_graph/{job_table,jobs}.rs`, `native_mainview/passlist.rs` |
| Entities and world geometry | per-frame draw lists built by game code: model items and deferred operations of range 67, G-buffer fill job 74, meshlet dispatch `PrepareGeometryMeshletDispatch 00312A10` | `src/prim/native_geometry/{model_items,range67,mesh_draw,gbuffer_fill_job}.rs` |
| Meshes, textures, materials | streamed stores (Drawable `0E792598`, Fragment, PtFx, texture dictionaries) placed by the title's allocator over the native AMPR window; effects from the FXDB by name | `crates/sv-stream-bridge`, `crates/sv-prim` (streamed textures, class-6 scopes), `crates/sv-effects`, `crates/sv-shader` |
| Terrain | `UpdateTerrainVirtualTextureState 0354A0F0`, terrain callbacks of row 181 | `src/sched/native_terrain_vt.rs`, `startup_row181_terrain_*` |
| Lights, shadows, sky | pass rows of the MainView list (S6b groups G01..G05) | `src/post/native_lighting`, shadow and ambient owners listed in S6b |
| Output | regular frame tail and alternate-output callback `05308C40`, UI composite | `crates/sv-frame/src/startup_regular_*`, S8 owner |

The full list of the 462 boundary entries and 5,116 call sites is
`docs/engine/renderer-boundary/boundary_edges.tsv`.

## 8. How two workers can split this

- **Save stream (A1..A7)** touches Kyty's save library, the boot input script and probes; it does
  not touch renderer crates. It needs one probe boot, which also has to pass the boot gate, so it
  rides on the next integrated renderer boot rather than getting its own.
- **Renderer stream (B1..B10)** is the boundary batch (B1) plus B2/B3 before the next boot, then
  B4..B6 for the first visible geometry, then B7..B10.
- Shared rule for both: the orchestrator diagnoses, workers implement from a finished diagnosis,
  only the orchestrator boots, and every boot is judged by a picture of the window.
