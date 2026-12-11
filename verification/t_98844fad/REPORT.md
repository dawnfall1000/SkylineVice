# Independent launch/save/runtime verification — t_98844fad

**Verdict: NOT VERIFIED IN-GAME. Runtime checks are blocked; this is not a rendering or stability pass.**

Test date: 2026-12-10, Europe/Zurich (CET). This task made no application-code changes and did not launch the title, delete/restore user data, or substitute a mock scene. A real isolated Release build completed successfully. The mandatory pre-boot census still lists uncovered renderer boundaries, and the purported completed launch integration is actually pending. This report is the verification artifact for repair task `t_155b296b` and final integration `t_2927a7b6`, not evidence that the overall goal is complete.

## Revisions and isolation

- Tested clean application checkout: `461e7a9d52db32dce5b44a058eb4abb90e53e462`, branch `wt/t_98844fad`, workspace `D:/SkylineVice/.worktrees/t_98844fad`. Initial `git status --short` was empty, before creating this verification directory.
- Build outputs: **private** `target/verification-clean`; no shared build cache used or overwritten. The only task-created tracked files are verification receipts/harness/report. Submodules `external/AnyPS5` and `external/ReScaleFrame` were uninitialized at the recorded gitlinks (see initial tool receipt); the arena build nevertheless succeeded.
- Integration reference observed separately, not built or booted: `integ/r267` at `b8e25a5d46158c36aa9f805bad4f1ebe73f5299b` in `D:/SkylineVice-wt/integ`.
- `docs/ingame-recon.md` is absent from both this clean checkout and the integration worktree. Retrieved the real document from `D:/SkylineVice/.worktrees/t_a185022c/docs/ingame-recon.md`, commit `96b0b9d3`. Its SHA-256 is in `input-identities.json`.
- Read task `t_a5254e5f` directly: **todo, no completed integration handoff**; implementation children `t_198ec132` and `t_5c2cf570` were still running. The assumed already-completed loader/mock-world renderer are explicitly disclaimed in recon. The original title, not a standalone world-state loader, owns save decoding and world creation.

## Environment and dependencies

Measured, not inferred from prior runs:

| Item | Observed value |
|---|---|
| OS | Windows 11 Pro, 10.0.26200, build 26200 |
| CPU | AMD Ryzen 7 9850X3D, 16 logical processors |
| GPU | NVIDIA GeForce RTX 5080, Windows driver 32.0.16.2147; Vulkan driver 621.47 |
| Vulkan | instance/device API 1.4.357, `vulkaninfo --summary` exit 0 |
| Rust | rustc 1.98.1, x86_64-pc-windows-msvc, LLVM 22.1.8 |
| Cargo / CMake | cargo 1.98.1; CMake 4.4.4 |
| Python | scripts invoked with `py -3.12`; `PYTHONPATH` and `PYTHONHOME` removed |
| Native dependencies | SDL3 (`sdl3` 0.23.0 compiled during this fresh build), Vulkan/ash and the locked Rust dependency graph; see workspace-metadata.json and build logs |
| Dependency pin | Cargo.lock SHA-256 `46678c447752cd86bf1b10e13f43ce1a3c6994946c6b068f15051e4593225fda` |
| Title ELF | 195,233,998 bytes; SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` |
| Package | `G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg`, present, 211,819,529,661 bytes; full package hash not computed |
| Existing Kyty | `D:/SkylineVice/target/kyty/build/kyty_emulator.exe`, present; SHA-256 `86336ae9479769bd8239f72c5816989bc05539b77312693b478712b56eb81bed`; not rebuilt or executed here |

The interactive desktop is available: computer-use `list_windows` succeeded, listing normal application windows. It listed **no Kyty title window**. This is not a missing-GPU/headless-environment blocker.

The Khronos validation DLL exists at `D:/VulkanSDK/1.4.363.1/Bin/VkLayer_khronos_validation.dll` (hash in manifest), but `vulkaninfo` with its ordinary environment did **not** enumerate `VK_LAYER_KHRONOS_validation`. Existence is not proof the layer was enabled. Any future validation run must explicitly configure its layer search path and verify activation.

Environment probe `versions.log` returned 1 because optional `Get-Command` names were missing (`cl`/`glslangValidator` were not found on that PowerShell PATH); the OS/GPU data were returned. This did not prevent the actual Cargo build.

## Savegame identity — read-only acceptance, not gameplay proof

Save root: `D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500`, user `1000` (`0x3e8`). The original installed backup is `_SaveData.own-full/PPSA38500`.

| Current installed file | Bytes | SHA-256 |
|---|---:|---|
| `sce_sdmemory/1000/memory.dat` | 2,097,152 | `37c6981e416108ed822985f983a0a0891aeccdfef0ea078e6809777b6c6a71ff` |
| `SAVEDATASARC0001/SARC0001` | 645,008 | `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf` |
| `SAVEDATASARC0000/SARC0000` | 376,000 | `fc48b4f51f580df358df554993820de6d9cd8d9a9c2cb77132e67543194b80bc` |
| `SAVEDATAPlayer/Player` | 2,012 | `0f19409d3af5945f2bfea838e7d3af65093a5079e79396171865b026bea15c79` |
| `SAVEDATASettingsProfileSettings/SettingsProfileSettings` | 7,520 | `6fd788003eb9287195eb97c91b91e831bf4db84792d029b02d38b11bd8e5ab84` |

`verify_save_set.py --json` returned 0, `ok: true`, no errors or warnings. All five headers/metadata pass that tool's title/Kyty checks. It does **not** decode story-save bodies or prove any runtime save read, map dimensions, entity counts, saved player position, or selected session.

**Important reproducibility defect:** the current autosave differs from the original backup. Current autosave header time is **2026-12-10 11:23:30 UTC**; backup autosave hash is `8ce269ec8627cfc22d89bccadae9818cbc9202740ef681f571497d4182ab7c1b`. The verifier now predicts order **autosave SARC0015, manual SARC0001 “Blood Sweat and Gear”, SARC0000 “Recalibration”**. Recon's manual-slot-1-first claim is stale. Pressing Continue cannot be treated as proof the original manual save was chosen. No restore was performed. Before/after SHA-256 checks confirm all ten inspected live/backup files remained unchanged during this task (`final-checks.json`).

## Exact commands and results

From the isolated workspace:

```bash
cd D:/SkylineVice/.worktrees/t_98844fad
python verification/t_98844fad/collect.py
# The collector records its individual argv/cwd/start/exit in commands.json.
# First clean build was interrupted at its 240 s harness limit; not a compiler failure.

unset PYTHONPATH PYTHONHOME
export CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/verification-clean"
export CARGO_BUILD_JOBS=1 CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_NET_OFFLINE=true
cargo build --locked --offline --release -p skylinevice-arena-host \
  > verification/t_98844fad/clean-build-resume.log 2>&1
# exit 0, Finished release profile in 3m 43s on this continuation.

cargo metadata --locked --offline --no-deps --format-version 1 \
  > verification/t_98844fad/workspace-metadata.json
vulkaninfo --summary > verification/t_98844fad/vulkan-summary.log 2>&1
# both exit 0
```

When not dispatcher-launched, replace the `CARGO_TARGET_DIR` above with the absolute workspace `D:/SkylineVice/.worktrees/t_98844fad/target/verification-clean`.

Built DLL: `target/verification-clean/release/skylinevice_arena.dll`, 23,972,352 bytes, SHA-256 `1b5faa22a7a247ccb9d47dcef860356b6fda6de95094859d91787be954f435b4`. This is a build result, **not an attached/tested runtime**. No stage attach, plan export, Kyty rebuild, or clean title launch is claimed.

Read-only save verification:

```bash
py -3.12 -B D:/SkylineVice/.worktrees/t_a185022c/tools/boot/verify_save_set.py \
  D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500 --json
# exit 0; save-verification.log
```

Mandatory pre-boot census:

```bash
cd D:/SkylineVice-wt/integ
py -3.12 tools/census/boundary_coverage.py
# captured into this task's verification/t_98844fad/boundary-gate.log
```

It returns **exit 0 but reports 2,414 UNCOVERED edges into 274 renderer entry points**. Exit 0 means the census ran; it is **not** an approval to boot. Representative uncovered entries include `RecordResourceAccessBookkeeping 0023F890`, `SubmitAcbSpanAndReserveTicket 01316EF0`, and `BindRetailRegularCallbackTargets 053084E0`.

Provenance limitation: this script compares its default on-disk staged PE, **not the clean DLL just built and not necessarily the current integration HEAD**. Staged PE is `D:/SkylineVice/target/stage/retail.exe`, SHA-256 `fc5af48d2deda930102f0b501949b6f50883b2b2f2f111543508f78c4c51f41a`, modified 2026-12-10 08:49:28 UTC. Baseline PE hash is in `input-identities.json`. The boundary edge TSV fell back to the main checkout because the integration-worktree copy is absent. Thus this independently confirms the **available stage is not gate-clean**, not that 2,414 edges remain in every unbuilt branch. No newer gate-clean, provenance-pinned stage or completed integration receipt was supplied by the task graph.

### Run instructions located, but not executed

Recon describes this existing sequence from the integration worktree:

```bash
unset PYTHONPATH PYTHONHOME
export SKYLINEVICE_PKG=G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg
export SKYLINEVICE_NATIVE_JOBS=1
export SV_INPUT_SCRIPT=tools/boot/input-advance-landing.txt
py -3.12 tools/census/boundary_coverage.py
# Only after milestone-path uncovered boundaries are closed and a matching stage/plan is audited:
bash tools/boot/boot-only.sh <unique-prefix> <matching-plan-name>
```

`boot-only.sh` expects `target/kyty-plan/<matching-plan-name>.svkp` and `-arena.dll`, with matching symbol/JSON sidecars. Do not mix the clean DLL above with an older plan. The default 200-second runner kills at timeout and therefore cannot demonstrate a clean application exit. The new explicit-save isolated launch option was still being implemented by `t_198ec132`; this report does not advertise an uncommitted command as tested.

## Results matrix

| Requested check | Result |
|---|---|
| Clean checkout / isolated build | **PASS for arena DLL build only**; actual output and complete logs captured |
| Save availability and header/metadata validity | **PASS offline**, not runtime consumption |
| Graphical environment available | **PASS discovery**, Vulkan device present; no game window launched |
| Clean application launch with matching stage/plan | **NOT RUN**, mandatory census not clear and integration not delivered |
| User's original manual save actually loaded | **NOT VERIFIED**; current default save order differs |
| Actual 3D in-game view / correct saved location | **NOT OBSERVED** |
| Move camera / verify changed scene | **NOT RUN** |
| Resize / aspect and swapchain correctness | **NOT RUN** |
| Several minutes in-world | **NOT RUN** |
| Clean exit | **NOT RUN** |
| Repeat load at least twice | **0 loads attempted**, not a pass |
| Approximate in-game FPS | **Not measured**; no runtime exists to measure in this run |
| In-game API errors / crashes / warnings | **Unknown**; no title execution or enabled validation run |
| Screenshots / concrete 3D scene description | **None from this task**; no title window existed during desktop discovery |

Recon quotes historical loading-screen images and 27–28 FPS plus guest faults at `05308D8F` and `08BD2177`; those are explicitly **historical** and were not reproduced here. A loading artwork image, renderer-registration log, process lifetime, or successful header check is not proof of an in-world 3D frame.

## Defects and repair handoff

1. **P0 — Runtime artifact/integration not delivered to this clean revision.** Reproduce: checkout `461e7a9d`; observe missing recon/census, inspect integration task `t_a5254e5f` (todo). Expected: a pinned integrated revision and matching audited stage/plan with explicit save invocation. Actual: buildable old main plus unfinished separate work. Finish existing integration tasks, merge their documented outputs, and provide exact commit/plan/DLL/symbol hashes. Do not fabricate a `WorldState` or mock-scene path.
2. **P0 — Available stage fails mandatory renderer-boundary gate.** Reproduce the census command above; parse TSV rows, not process exit alone. Expected: owned/classified milestone-path boundaries. Actual: 2,414 uncovered edges / 274 entries for the available staged PE. Affected: stage provenance, census ownership join and native renderer boundary owners. This task does not diagnose each uncovered row as a live-path bug. Repair/integrator must close or justify them against a freshly attached stage before a title run.
3. **P1 — Save selection is not reproducible from current recon instructions.** Reproduce read-only verifier; autosave now ranks first and differs from original backup. Expected: explicitly selected original manual slot with pinned bytes and isolated runtime save tree. Actual: implicit Continue selection is ambiguous/stale. Affected: `docs/ingame-recon.md`, `tools/boot/run-kyty.ps1`, selected-save staging being implemented by `t_198ec132`. Never restore/delete the user's live tree merely for testing.
4. **Build warnings, not established runtime defects.** Continuation log contains 611 `warning:` lines across workspace compilation (including Cargo summary lines); arena Cargo summary says 553 warnings. Examples include `GetCurrentProcess`/`ReadProcessMemory` declarations with differing pointer/isize signatures. No crash was attributed to these warnings. Reproduce with the clean build command; retain the full log for prioritization rather than claim a warning-free build.
5. **Environment warnings, not established application API failures.** `vulkaninfo` reports Galaxy overlay naming-policy warnings and RTSS API 1.3 older than requested 1.4. Khronos validation is not in ordinary enumeration despite the SDK DLL existing. Enable/verify the intended validation environment on the later real title run; do not report absence of VUID output from this task as success.

### Required follow-through after repair (unperformed here)

Use a new isolated selected-save run directory, snapshot save hashes, build/attach/export matching artifacts, clear the mandatory boundary gate, then run the normal title path. Capture actual 3D images before and after camera input and resizing, record frame-rate samples, keep several minutes of gameplay and enabled validation logs, request application-owned exit, verify process termination, and repeat the same selected save twice. Record the loaded mission/player-location witness from the title, not inferred header floats. These remain acceptance checks for the repair/final integration tasks.

## Evidence index

- `commands.json`, `head.log`, `integration-head.log`, `revision.log`: executed collector argv/results and revisions.
- `clean-build.log`: first fresh compilation interrupted by harness limit.
- `clean-build-resume.log`: completed actual Release build, warnings and success line.
- `workspace-metadata.json`, `rustc.log`, `cargo.log`, `cmake.log`, `versions.log`: build environment/dependencies.
- `manifest-before.json`, `input-identities.json`, `final-checks.json`: input/binary/save hashes and unchanged-save verification.
- `save-verification.log`: current offline save validation and predicted order.
- `boundary-gate.log`: complete captured census output, including summary.
- `vulkan-summary.log`: driver/layer enumeration and environment warnings.
- `collect.py`: reproducible artifact-only probe harness. It never boots or changes saves. Its first build is bounded; use the documented continuation command to complete it.
