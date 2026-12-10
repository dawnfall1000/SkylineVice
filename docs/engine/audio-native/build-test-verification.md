# Clean build and complete-test verification after Kyty audio removal

**Task:** `t_c5f540f6` · **Date:** December 10, 2026 · **Verdict:** builds verified locally; **full tests and all-platform acceptance are NOT green**.

This report supersedes earlier build-only/library-only checkpoints for the configurations below. It does not certify title playback or audio parity. Runtime/audio regression and consolidated acceptance remain with the existing task graph.

## Revision and clean-build provenance

- Removal/QA parent integrated in full: `5cce4d74a4316ef9455a64cb075849f4a3564a71` (includes migration and deletion `e10dd7bd`).
- Initial verification revision: `556585bd60eb23357b2ca1a651e5cffffb08124e`, adding only the evidence recorder. The checkout was clean before builds. All compiled production sources are identical to the parent.
- Final code/fix revision: **`68f3b59a8da7438dbb742b377924d78e063d4dfb`**, branch `wt/t_c5f540f6`. Full all-feature Rust build/test commands in both profiles, both repaired standalone manifests, and the repaired complete-target Kyty Release helper plus full Release CTest were rerun here, with empty tracked status captured at command start.
- The final fix changes only an excluded standalone manifest, its independent tool lockfile, and QA scripts. It changes no Rust runtime source, vendored C++ source, audio algorithm or title hook. Debug and upstream-style IPO C++ results below were built/executed at `556585bd`; they are not falsely labelled clean builds of `68f3b59a`.
- Initial private Rust and Kyty trees were empty. No compiled outputs, rlibs, DLLs, Ninja object caches or prior boot target were reused. Pinned **dependency source Git objects** were cloned from the previous QA checkout; Qt/glslang tooling was reused. Later repairs/reruns are explicitly incremental.
- Two first-attempt Cargo builds hit SDL's CMake/MSBuild `generate.stamp` regeneration race. A **second empty** Rust target, `target/build-verification/cargo-clean-serial`, built Debug and Release successfully with **Cargo jobs=1**. Initial failed logs are retained, not overwritten with a pass.

The evidence archive contains exact command arrays, UTC start times, elapsed time, exit codes, selected environment, revision, output logs and log hashes for **146 executed commands**. `build-test-results.json` is the structured result; `build-configuration-inventory.json` inventories targets/features. Neither an exit-zero build nor a zero-test binary is counted as runtime coverage.

## Environment

Windows 11 Pro x86-64, build `10.0.26200`; AMD Ryzen 7 9850X3D, 16 logical processors; NVIDIA GeForce RTX 5080, driver `32.0.16.2147`. Rust/Cargo `1.98.1`, Rust LLVM `22.1.8`; CMake `4.4.4`; clang-cl `22.1.8`; Visual Studio Build Tools 2026 `18.12.2`; VS Ninja `1.13.2`; glslang `16.7.0`; Qt `6.10.3 msvc2022_64`; Node `24.22.3`, npm `11.19.1`. Compiler build IDs and tool paths are in the environment logs.

All builds are local Windows runs, **not executions on the hosted `windows-2025` CI image**. Compiler/image/sccache differences remain explicit. Installed Rust targets are Windows x86-64 MSVC and Android aarch64; the installed Android target is **not** a configured SkylineVice/CI target and was not claimed as supported/tested.

## Configurations recovered from the repository

There is no root GitHub build workflow. The vendored workflow is `third_party/KytyPS5/.github/workflows/build.yml`; its matrix is:

| Configured CI platform | Toolchain/options | Local exercise |
|---|---|---|
| Windows x64, `windows-2025` | Release, clang-cl, IPO ON, Qt 6.10.3 `win64_msvc2022_64`, launcher, named test targets, CTest selection, install | Separate clean **IPO/no-bridge/no-pkgfs** approximation built; full targets/tests/install exercised. Hosted image/sccache not reproduced. |
| macOS x86-64, `macos-15` | Xcode 26, Release, IPO ON, Qt `clang_64`, MoltenVK 1.4.2, signing, packaging | **NOT RUN**: no macOS runner or SDK. No macOS build/test/signing/package pass. |
| Linux x86-64, Ubuntu 24.04 | LLVM 23/lld, Release, IPO ON, Qt `linux_gcc_64`, ALSA/PulseAudio/Wayland/X11/udev/dbus, install/package checks | **NOT RUN**: no matching runner. Docker CLI exists but engine API pipe is unavailable. WSL starts, but its only registered distribution is the Docker Desktop Alpine appliance, without clang/CMake/Ninja/Cargo; this is not Ubuntu CI. The managed appliance was not repurposed as a development runner. |

Additional configured local surfaces:

- Root Cargo workspace: **20 packages, 65 declared targets**, including arena cdylib, binaries, examples and integration fixtures. Both Debug and Release were built with all targets. Default and all-feature suites were executed; features are `sv-shader/{fxdb,toolkit}`, `sv-prim/fixture-support`, `sv-vkcore/test-support`, `sv-input-remap/c-abi`.
- Native Kyty bridge/pkgfs: Debug and Release, Qt launcher ON, BUILD_TESTING ON. Both configurations built from private empty trees; optional Qt fixtures were also linked.
- **Eight standalone manifests**: BVH converter, overlay fixture, wave-lowering probe, SDK fingerprints, SDK index, ELF mapper, AWC probe, and census ripscan. All were built/test-invoked in both profiles after the two small repairs below.
- `community-site/package.json`: clean npm dependency install, generated-data check, TypeScript check and Vite production build.
- CMake contains executable fixtures excluded from its aggregate. The actual configured Ninja graph has **54 distinct `*_tests` executable targets** in each Windows configuration. All 54 compiled/linked. Full CTest registers **79 cases**, using several shared executables with different arguments. Another **17 executable fixtures** are not registered with CTest and were run separately. Two root `.exe` phony aliases for the actual launcher-subdirectory executables were deduplicated; they are not missing binaries.

Full package/target/feature lists and platform-specific workflow selections are preserved by the inventory and the source workflow. Generic CMake option combinations, RelWithDebInfo/MinSizeRel, clang-tidy and every possible Cargo feature subset are not claimed as exhaustively exercised.

## Results

| Check | Result | Exact scope |
|---|---|---|
| Second-empty-target Rust Debug and Release workspace/all-target builds | **PASS** | `rust-build-serial-clean-{debug,release}`; Cargo jobs=1; 649.410 s and 1117.255 s respectively. Existing warnings remain. |
| Workspace/all-target/all-feature builds, both profiles | **PASS** | Baseline plus final-revision incremental reruns; all declared root targets compile. |
| Full Rust default-feature and all-feature suites with real matching inputs, both profiles | **FAIL** | Each final run: **1308 passed, 1 failed, 54 ignored**, **78 completed binary/doc-test results**. Includes integration and doc tests, not only `--lib`. Failure: `recorded_mode5_thin_layout_matches_legacy`, missing real TXD inventory. |
| Original no-input Debug full Rust suite | **FAIL** | 1299 passed, 10 failed, 54 ignored. Provisioning matching symbols, real shaders and format census removes nine failures. Original Release no-input run stopped in SDL dependency build; it is not a completed-suite pass. |
| Native bridge/pkgfs Kyty Release + Qt | **PASS build/link/install** | Fresh aggregate/launcher followed by all 54 executable targets; final repaired helper independently rerun. |
| Native bridge/pkgfs Kyty Debug + Qt | **PASS build/link/install** | Fresh private Debug tree, then all 54 targets; Debug Qt compilation/deployment was exercised. |
| Upstream-style Windows IPO Release, bridge/pkgfs OFF + Qt | **PASS build/link/install** | Separate empty build/dependency trees. Actual installed files staged locally; hosted workflow upload/release was not attempted. |
| Full Release CTest, native and upstream-style IPO | **FAIL: 74/79 pass, 5 fail, 0 not run** | 180-second deadline. Native full suite repeated at final fix revision with the same result. |
| Full Debug CTest | **FAIL: 67/79 pass, 12 fail, 0 not run** | 180-second deadline after every executable was built. |
| Unregistered C++ fixtures, each of three configurations | **16 PASS / 1 TIMEOUT** | 17 actual executables, 30-second deadline each. `launcher_game_views_tests` times out offscreen; `launcher_cheat_tests` executes and passes. No interactive launcher-runtime pass inferred. |
| Standalone manifest builds, Debug and Release | **PASS: all eight manifests** | Two initial manifest/lock failures repaired and rerun. Test commands pass, but see zero/ignored cases below. |
| Community site | **PASS** | `npm ci --ignore-scripts`; `npm run check`; `npm run build` (data + `tsc --noEmit` + Vite). No site test script exists. |
| Native audio boundary/source checks | **PASS** | 61 PLT/GOT identities and 122 direct sites against the real retail ELF; source migration and removal gates pass. |
| Actual clean Debug/Release arena DLL exports | **PASS** | Each linked DLL exposes all 63 required native-audio/lifecycle exports. This is linkage evidence, not playback. |
| Ninja removal graph / vendor reproduction | **PASS** | No retired audio sources/targets/exclusive dependencies; pristine pin plus 13 patches reproduces vendored sources. |
| Historical AV Python defaults/preflight | **NOT GREEN / INPUT GAP** | Four commands fail: old AnyPS5 adapter/provider requirements; missing required Opus fixture arguments; display preflight needs ELF/stock/attached arguments; menu preflight expects private ELF at worktree-local path. New native boundary passes separately. These CLI invocations do not prove algorithm defects. |

The 54 ignored root tests are listed individually with reasons in `ignored-tests.txt`. They include explicit private-capture, real-device and opt-in GPU cases; none was counted as passing. The BVH converter passes four tests per profile and retains two ignored archive/doc cases. SDK fingerprints passes two tests per profile; overlay fixture runs nine. SDK index, ELF mapper, AWC, wave probe and ripscan have zero default executable tests: their test commands succeed but provide no behavioral regression coverage. The wave probe executable itself was not manually launched.

### Failures and corrected interpretations

- **Release remaining five:** `shader_cfg` (interpolation assertion), `vdecsw` (`!output.valid`), `common` (`last_write_time`, Windows invalid parameter), `kernel_file_system` (mutex waiter progress), `user_service` (terminate expectation versus initialization state). XML contains exact outputs/locations. No causality to audio removal is inferred.
- **Debug additional failures:** `shader_recompiler_compute`, `graphics_pipeline_rasterization`, `virtual_memory_allocation`, `compute_meta_clear_classification`, `texture_cache_image_overlap`, `texture_cache_htile_clear`, `buffer_cache_ranges`. Actual failure/segfault/assert outputs are retained; they are not marked unsupported or passed.
- A **30-second Release shader-compute timeout was a harness limit**, not a proven defect: a 180-second targeted retry passed in 40.129 seconds. Both subsequent complete Release runs allow 180 seconds and pass that case. The older 73/79 result must not supersede the current 74/79.
- The first fresh aggregate omitted registered `psml`; its NOT_RUN is retained in history, then resolved by building the complete graph. One initial GPU command-lane failure did not recur in subsequent complete runs; the first result is retained rather than erased.
- Qt game-view remains **TIMEOUT**, not a passing UI test. A longer prior parent timeout is not reused as a result of this checkout.

## Small repairs, with reruns

Commit `68f3b59a`:

1. Added an independent `[workspace]` to excluded `crates/ps5-wave-lowering/Cargo.toml`. Otherwise Cargo escapes to the ancestor checkout and reports that this package believes it belongs to another workspace. Its existing lockfile is retained. Both profiles now build and test-invoke successfully.
2. Added the dependency-free census `ripscan/Cargo.lock`; `--locked` previously refused to create it. Debug/Release all-target builds and test commands pass.
3. `audio-qa-build.ps1` now discovers actual configured test executable targets from Ninja instead of equating `kyty_tests` with the full graph. The repaired helper builds **54** test executables and passes its final Release rerun.
4. Recorder defaults serialize Cargo, preserve command-start revision/dirty status, record relevant shader/temp/Qt variables, accept explicit local-input/all-feature modes, use a 180-second CTest deadline, and return a nonzero CLI result if any executed command fails. Per-command results remain authoritative; early wrapper exit-zero results were never treated as green suites.

`CMAKE_BUILD_PARALLEL_LEVEL=1` alone was insufficient for SDL: cmake-rs passed Cargo's NUM_JOBS as explicit `--parallel 4`. The clean jobs=1 retry is an environment/harness correction, not a fabricated dependency-source patch.

## Inputs and exact reproduction

The runtime symbol file was generated from **all 11658 rows of this revision's** `tools/title-startup/installers/retail-1.0-symbols.tsv`, then checked against the previously generated same-revision table. It was not borrowed from a newer incompatible plan. Format census and real retail `shaders.rpf` were supplied; their paths, sizes and SHA-256 values are in `inputs.json`. No title archive, decoded shader payload or compiled proprietary asset is included in the verification attachment.

Missing input: `SKYLINEVICE_TXD_INVENTORY` must point to a real retained `ps5-txd-frontier-inventory.tsv` with at least 28 qualifying recorded layouts. Searches of the main/sibling worktrees found no retained inventory. The test failure remains visible. Synthetic rows, weakening the count, or silently skipping the test would not establish this archive-coverage contract.

Representative commands (the attachment retains every actual command and environment):

```powershell
$env:CARGO_TARGET_DIR = "$PWD/target/build-verification/cargo-clean-serial"
$env:CARGO_BUILD_JOBS = '1'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '1'
$env:GLSLANG_VALIDATOR = 'D:/SkylineVice/target/kyty/tools/glslang/bin/glslang.exe'
cargo build --locked --workspace --all-targets
cargo build --locked --workspace --all-targets --release
# Set matching SKYLINEVICE_RUNTIME_SYMBOLS / FORMAT_CENSUS / SHADERS_RPF;
# supply real SKYLINEVICE_TXD_INVENTORY to close the remaining fixture gap.
cargo test --locked --workspace --all-features --no-fail-fast -- --test-threads=1
cargo test --locked --workspace --all-features --no-fail-fast --release -- --test-threads=1
powershell -NoProfile -File tools/kyty/audio-qa-build.ps1 -Config Release -Launcher -QtPrefix <Qt-6.10.3-prefix> -Glslang <glslang.exe> -SubmoduleCache <pinned-source-cache>
ctest --test-dir target/audio-qa/kyty-Release --output-on-failure --timeout 180 -j 1
# Standalone: repeat each manifest in Debug and --release.
cargo build --locked --all-targets --manifest-path crates/ps5-wave-lowering/Cargo.toml
cargo test --locked --manifest-path tools/census/r43_j2/ripscan/Cargo.toml
```

The archive also retains the separate IPO configure script, all-target graph discovery, bounded unregistered-fixture runner and result summarizer. Commands that need unavailable inputs or hosts are not reported as passing. Physical audio/device fixtures and actual title startup are deliberately left to the parallel audio-regression task; this verification did not boot the title or bypass renderer coverage gates.

## Follow-up routing and acceptance

| Finding | Required next work | Existing owner/handoff identifier |
|---|---|---|
| Real TXD inventory missing | Recover/reproduce the actual archive inventory, record provenance, rerun full Rust suites without suppressing the test | `t_6fc55c0b` orchestration; consolidate at `t_b596449b` |
| Five Release / twelve Debug CTest failures | Use attached exact XML/log reproductions to assign the shader/video/filesystem/user/fiber/GPU owners; distinguish baseline defects from removal regressions | `t_6fc55c0b` |
| Offscreen Qt game-view timeout | Establish a bounded UI-capable fixture or fix the event-loop hang, then rerun both profiles | `t_6fc55c0b` |
| Linux/macOS coverage | Provide matching runners or explicitly change platform acceptance; then execute their actual CI build/test/install/package steps | `t_b596449b` / `t_6fc55c0b` |
| Historical Python fixture inputs | Supply historical provider/PE fixtures or explicitly retire/migrate those tests; do not relabel CLI failures as passes | `t_6fc55c0b` |

No new follow-up cards were fabricated or self-assigned: only the `default` profile exists locally. Reproductions are posted on the real orchestration card and in this artifact for specialist routing. This build-verification subtask hands off completed measurements; **it does not approve the root's all-platform/full-test/audio-parity acceptance criteria**. Consolidation must integrate the complete commit chain and rerun checks affected by the other parallel workers' changes.
