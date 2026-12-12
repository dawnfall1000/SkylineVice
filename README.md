# SkylineVice

SkylineVice is a private, educational work-in-progress Windows runtime for the PS5 retail title. The title's original ELF runs on a vendored KytyPS5 (the executing base). Two subsystems are replaced at the engine: the **renderer** (resources, descriptors, views, command spans, shader/state, GPU memory) with a Rust/Vulkan implementation, and **input** with native SDL3. Streamed memory and its I/O run as stock title code over a native libSceAmpr provider. Title audio imports route to the native Rust `sv-audio` owner over SDL3 (output, AJM, ACM, AvPlayer and Voice); see [architecture and migration](docs/engine/audio-native/README.md) and [executed QA results](docs/engine/audio-native/verification.md). Everything else (kernel, threads, files, libc, save data, system services) is Kyty. No game data, shaders or generated title variants are in this repository; they stay local.

## Status

The [December 11 closeout](docs/engine/closeout-20261211/README.md) records the source consolidation and IDA refresh. Normal startup now reaches [job 70 and records indirect model draws](docs/engine/boundary-coverage/world62.md#world66s-particle-grid-and-cascade-selection). The [progress log](PROGRESS.md) tracks the latest boot and first unresolved operation. In-game presentation remains unverified.

Earlier integrated builds showed the landing screen, the full intro movie with audio and the title's loading screen; that historical audio observation is not verification of the newly migrated native audio path. Current native-audio coverage and remaining title-playback gates are in the [QA report](docs/engine/audio-native/verification.md); world loading is in progress and the main menu has not been reached. Current stop, open items and log: [PROGRESS.md](PROGRESS.md). Design in force for the renderer cut: [docs/design/renderer-cut-rework.md](docs/design/renderer-cut-rework.md).

## Layout

The [subsystem map](AGENTS.md#where-existing-work-lives) includes standalone tools outside the Cargo workspace, including the [baked BVH converter](crates/skylinevice-bvh-convert/) and its [Vulkan RT consumer](crates/sv-rt/src/startup_rt_baked.rs).

| Path | Contents |
|---|---|
| `crates/` | Rust workspace: `skylinevice-arena-host` (the DLL attached to Kyty), `sv-prim`, `sv-frame`, `sv-vkcore`, `sv-shader` (renderer), `sv-input`, `sv-audio`, `sv-stream-bridge` (native libSceAmpr provider), `sv-pkgfs` (package reader), `sv-av`, `sv-core`, `sv-effects`, `sv-quality`, and dev tools |
| `tools/boot/` | build gate, boot and capture scripts ([how-to](docs/howto/boot-howto.md)) |
| `tools/kyty/` | Kyty build, plan export, vendoring, patch stack, bridge ([README](tools/kyty/README.md)) |
| `tools/title-startup/` | installers that attach the arena to the stock PE, and the Python tests |
| `tools/zword/` | [Zword analysis, named pseudo-C and ELF byte checks](docs/howto/zword.md) |
| `tools/census/`, `tools/ida/` | census and IDA scripts; `tools/ida/query/` read-only query helpers |
| `docs/` | `design/`, `howto/`, `engine/`, `history/`; index in [docs/README.md](docs/README.md) |
| `third_party/KytyPS5/` | vendored KytyPS5 at `d3e3251` plus `tools/kyty/patches/0001..0013` |
| `external/` | submodules: `AnyPS5` (only to regenerate the stock PE), `ReScaleFrame` (reference) |
| `community-site/` | separate community knowledge site |

Project rules and the division of work: [AGENTS.md](AGENTS.md).

## Prerequisites (Windows)

- Rust MSVC toolchain, Visual Studio C++ Build Tools, CMake, LLVM (`clang-cl`, `llvm-readobj`), Ninja, `pwsh`, Python 3.12 (`py -3.12`), Git Bash, a Vulkan 1.3 GPU and driver, `glslang` (Vulkan SDK). Cargo builds SDL3 from source.
- Local inputs (all git-ignored): your PS5 retail package or dump (`SKYLINEVICE_PKG` / `SKYLINEVICE_DUMP`); the unwrapped retail ELF `_decomp/ps5-retail/eboot.elf`; the stock converted PE `target/ps5-boot-current/retail.exe`; the canonical IDA database `_decomp/ps5-retail/retail.i64` for analysis.
- Regenerating the stock PE is the one place AnyPS5 is still needed: initialize `external/AnyPS5`, build its relinker at the pinned revision and convert the ELF (recipe: [ps5-boot-architecture.md](docs/history/ps5-boot-architecture.md#reproduce-the-converted-image), written for the AnyPS5 era). The result is only an input to the attach step; it is not booted.

- Native media deployment: FFmpeg 7.x x64 shared DLLs (not Kyty's static FFmpeg); pass `run-kyty.ps1 -Ffmpeg <directory>`. See [audio setup and API migration](docs/engine/audio-native/api-migration.md).

## Build, gate, export, boot

```powershell
pwsh tools/kyty/build-kyty.ps1          # once, and after any bridge or patch change
```

```bash
export CARGO_TARGET_DIR=<your cargo target dir>
export SKYLINEVICE_PKG=<path to the title .pkg>
bash tools/boot/integrate-boot.sh <prefix> ["branch1 branch2"] ["crate:filter ..."]
```

`integrate-boot.sh` is the whole cycle: it merges the named branches, runs `tools/boot/stage-gate.sh --label <prefix>` (builds the arena DLL in release, attaches it to the stock PE, audits the staged PE, checks the loader), runs `cargo test --locked --release -p <crate> --lib <filter>` for the named filters, exports the plan with `tools/kyty/export_kyty_plan.py` and boots unattended through `tools/boot/boot-only.sh` and `tools/boot/run-kyty.ps1` (scripted input `SV_INPUT_SCRIPT`, default `tools/boot/input-advance-landing.txt`). Stop before the boot with `SKIP_BOOT=1`; run only the gate with `bash tools/boot/stage-gate.sh --label <name>`; boot an exported plan with `bash tools/boot/boot-only.sh <prefix> [<plan>]`. Details, environment switches and how to read a stop: [boot how-to](docs/howto/boot-howto.md). Probing the title on stock Kyty and on our build: [svtrace](docs/howto/kyty-trace.md).

Where logs land (all under `target/`): `<prefix>-gate.txt`, `<prefix>-plan.log`, `<prefix>-run.txt`, `ps5-kyty-<prefix>.log` (stdout) and `.log.err` (stderr, arena DLL output), `<prefix>-frame.png` (window capture at `SHOT_AT` seconds), `kyty-plan/<prefix>.svkp` and `-arena.dll`, `stage/cycles/<prefix>/` (gate logs).

## Checks

Run from the repo root in Git Bash, with `CARGO_TARGET_DIR` set to an existing cargo target directory (a fresh one fails building `sdl3-sys`).

```bash
cargo check --workspace --locked --message-format=short
cargo clippy --workspace --locked --message-format=short -- --cap-lints warn   # plain clippy stops on a deny-by-default lint
cargo test --workspace --locked --release --lib --no-fail-fast                  # opens Vulkan devices; run one at a time
unset PYTHONPATH PYTHONHOME; py -3.12 tools/title-startup/tests/run_gpu_free.py 120
bash tools/boot/stage-gate.sh --label <name> [--stage <dir>]
```

- The Python runner needs the local ELF and stock PE under the repo root (see Prerequisites); without them most tests fail on a missing file. It starts one worker per logical CPU; `SV_TEST_JOBS=<n>` sets the count.
- `stage-gate.sh` builds with all cores; set `CARGO_BUILD_JOBS=<n>` to cap it.
- `SKYLINEVICE_UI_FIXTURE_FXDB` points the UI fixture tests at a mounted `sga_ps5_final_init.fxdb` capture (default path: `sv_core::dump`).
- Reference results and what was cleaned up on 2026-12-10: [CLEANUP_SUMMARY.md](CLEANUP_SUMMARY.md); the audit behind it: [CLEANUP_AUDIT.md](CLEANUP_AUDIT.md).

## Contributing

Read [AGENTS.md](AGENTS.md) first. Use the [Zword skill](.agents/skills/skylinevice-zword/SKILL.md) to trace a producer before changing its owner. Follow the [renderer development rule](AGENTS.md#development-rule-for-renderer-work). Get the complete engine operation working before AGC. Verify its output through normal startup, then optimize measured costs using the lower-level findings. Keep the game's decisions and resource lifetimes intact. Commit implementation, tests, documentation and verified IDA exports together.
