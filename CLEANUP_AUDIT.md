# Cleanup and optimization audit

Task `t_632a9ed3`, 2026-12-10. Read-only audit of branch `wt/t_632a9ed3` = `main` at `461e7a9d`. No source file was changed; this report is the only new file.

## 0. Read this first: `main` is not where the work is

| | |
|---|---|
| `main` (audited) | `461e7a9d`, last commit 2026-12-09 21:10 |
| `integ/r267` (live integration branch) | `3ebbb308`, last commit 2026-12-10 09:10, **129 commits ahead of main** |
| `git diff --stat main integ/r267` | 346 files, +45,096 / -29,537; 155 added, 116 modified, **74 deleted (24,130 lines)** |
| Most-touched areas | `crates/skylinevice-arena-host` (101 files), `docs/engine` (79), `tools/title-startup` (61), `sv-prim` (24), `sv-shader` (21), `sv-frame` (21) |
| Main tree `D:/SkylineVice` | 18 uncommitted paths owned by another session |

Consequence: a cleanup done on a branch cut from `main` will conflict with, or redo, deletions that `integ/r267` already made (example: `crates/skylinevice-arena-host/src/sched/startup_row180_smh_pool.rs` has 11 dead-code warnings on `main` and no longer exists on `integ/r267`). The numbers below describe `main`. **The follow-up tasks should be re-based on `integ/r267` (or wait until it is merged to `main`) and re-run the baseline commands there before touching anything.** This needs a decision from the user; see section 5.

## 1. Survey

- **Languages (tracked files, excluding nothing):** 766 `.rs`, 710 `.py`, 331 `.cpp` + 261 `.h` + 41 `.c` (almost all vendored `third_party/KytyPS5`), 246 `.md`, 47 `.tsv`, 15 `.patch`, 11 `.ps1`, 10 `.sh`, 10 `.tsx/.ts`. 2,751 tracked files, 109 MB.
- **Rust:** edition 2024, cargo 1.98.1. Root `Cargo.toml` is a package (`skylinevice`, `src/`, 2,825 lines) plus workspace with 18 members and 5 excluded crates; `crates/sv-awc` and `crates/sv-elfmap` are standalone workspaces. Product is the cdylib `crates/skylinevice-arena-host` (401 files, 173,849 lines). Other large crates: `sv-shader` 39,830, `sv-prim` 27,318, `sv-frame` 15,515.
- **Python:** `tools/title-startup` (428 files, 92,031 lines: installers and tests), `tools/census` (219 files, 29,963 lines), `tools/ida` (56 files, 17,516 lines), `tools/kyty`, `tools/shader`, `tools/restructure`, `tools/boot`.
- **Other:** `community-site/` (React + Vite + TypeScript, own `package.json`), `third_party/KytyPS5` (vendored, 765 files), `_decomp-text/` (generated IDA export, 47 MB), `external/` (2 submodules).
- **Entry points:** `tools/boot/integrate-boot.sh` (merge, gate, tests, plan export, boot), `tools/boot/stage-gate.sh` (release build of the DLL, attach, audit, loader check), `tools/title-startup/installers/abi/attach_ps5_arena.py` (4,948 lines), `tools/kyty/export_kyty_plan.py`.
- **Tests:** 1,267 `#[test]` functions in Rust; 31 files under `crates/*/tests/`; 170 Python `test_*.py` under `tools/title-startup/tests`, runner `run_gpu_free.py`.
- **Lint/format config:** none. No `rustfmt.toml`, `clippy.toml`, `[workspace.lints]`, `pyproject.toml`, ruff/flake8 config, `.editorconfig` or CI. The only lint table is `[lints.rust] unexpected_cfgs` in `crates/skylinevice-arena-host/Cargo.toml:34`. `ruff`, `pyflakes`, `pytest`, `vulture`, `cargo-machete` and `cargo-udeps` are not installed.

## 2. Baseline

All commands run from the repo root in Git Bash. `CARGO_TARGET_DIR` pointed at the existing worker cache `D:/SkylineVice-wt/r197-u16lanes/target` (a fresh target dir fails building `sdl3-sys`); timings are therefore warm-dependency timings.

| Command | Result | Time |
|---|---|---|
| `cargo fmt --all --check` | **fails**: 7,196 diff hunks in 542 files (arena-host 3,937, sv-shader 1,327, sv-prim 987, sv-frame 281, sv-rt 171) | 5 s |
| `cargo check --workspace --locked --message-format=short` | passes, **636 warnings** (arena-host 553, sv-prim 31, sv-frame 21). 293 are dead-code (`never used/read/constructed`), 264 `unused_parens`, 13 unused imports | 19 s |
| `cargo clippy --workspace --locked --message-format=short` | **fails**: deny-by-default `not_unsafe_ptr_arg_deref` at `crates/sv-core/src/startup_title_memory.rs:22` stops the build | 5 s |
| `cargo clippy --workspace --locked --message-format=short -- --cap-lints warn` | passes, **1,449 warnings** (arena-host 973, sv-prim 143, sv-shader 134, sv-frame 78, sv-rt 32) | 25 s |
| `unset PYTHONPATH PYTHONHOME; py -3.12 tools/title-startup/tests/run_gpu_free.py 60` | **30 pass of 170** in this worktree | 12 s |

Not run, and why:

- **`cargo test`** (the Rust suite). The standing project rule is that task workers do not run Rust tests or GPU/window/audio fixtures; the integrator runs them. The commands are `cargo test --locked --release -p <crate> --lib <filter>` (as in `tools/boot/integrate-boot.sh:39`). The downstream tasks have no Rust pass/fail baseline until the integrator records one.
- **The Python suite with its inputs.** Of the 140 failures here, 84 are `FileNotFoundError` on `_decomp/ps5-retail/eboot.elf` (git-ignored local input, absent in a worktree), 30 are tests that need command-line arguments, 5 are blocked by the runner's own `PARENT_ONLY` guard, and the rest are follow-on errors of missing inputs (`StopIteration`, `IndexError`). I did not junction `_decomp`/`target` into the worktree, because a recursive delete of the worktree would follow the junction into the canonical IDA data. A real baseline needs the same command run in a tree that has the inputs.
- **`community-site`** (`npm run check`, `npm run build`): not run, `node_modules` is not installed in the worktree.
- No type checker exists for the Python code.

Clippy lint classes (top): `unused_parens` about 490, collapsible `if` 122, manual `is_multiple_of`/similar 107, missing `# Safety` docs 90, `chunks_exact` with constant size 57, doc list indentation 40, `needless_range_loop` 32, `type_complexity` 27, `too_many_arguments` 19+.

## 3. Cleanup findings (prioritized)

Risk = risk of breaking behaviour or colliding with running work if the item is carried out.

### C1. Dead Rust code: 293 compiler dead-code warnings, 289 `#[allow(dead_code)]` (risk: medium)
- 85 unused functions, 43 unused constants, 37 unused methods, 17 never-constructed structs, 67 never-read field groups, 7 unused statics, 13 unused imports.
- Worst files: `crates/skylinevice-arena-host/src/sched/startup_postgroup_map.rs` (20), `sched/startup_row180_record_operations.rs` (15), `ui/startup_ui_restore.rs` (14), `sched/startup_row180_smh_pool.rs` (11, already deleted on `integ/r267`), `post/startup_decoration_resources.rs` (10), `sched/startup_row180_subsurface_buffers.rs` (8), `sched/startup_row180_smh_registry.rs` (8), `prim/startup_bank_ring.rs` (7).
- Suppressions: 251 of the 289 `allow(dead_code)` are in arena-host; `crates/skylinevice-arena-host/src/lib.rs` alone has 34 (module-level), `sched/startup_row181_rest.rs` 14. The module-level allows hide more dead code than the 293 reported.
- Why medium: items can be reached only from `cfg(test)`/fixture cfgs (`reader_chokes_fixture`, `c07c08_fixture`, ...) or by name from the Python installers. Gate after removal: the export count and attached-PE checks in `tools/boot/stage-gate.sh`.
- Reproduce: `grep -E 'never (used|read|constructed)' check.txt` on the `cargo check` output.

### C2. Formatting is not enforced: 542 of 766 Rust files differ from rustfmt (risk: low for behaviour, high for merge conflicts)
- No `rustfmt.toml`; code is written at mixed widths (many files use about 120 columns, rustfmt default is 100).
- A repo-wide `cargo fmt` rewrites 7,196 hunks and will conflict with every open worker branch. Do it only at a quiet point, as one commit, after choosing a `max_width` (a `rustfmt.toml` with `max_width = 120` would shrink the diff considerably; not measured).

### C3. Clippy is red by default (risk: low)
- `crates/sv-core/src/startup_title_memory.rs:22`: public safe function passes a raw pointer argument to `ReadProcessMemory`. Fix by marking it `unsafe` or by taking an address integer. Three such sites in the workspace.
- 8 `clashing_extern_declarations`: `GetCurrentProcess`/`ReadProcessMemory` are redeclared with differing signatures in `sched/startup_row180_semantic_fallback.rs:64-65`, `sched/startup_row180_c07c08.rs:63-64`, `sched/startup_row180_c26.rs:842-843`, `sched/startup_row180_c26_planner.rs:56-57`. One shared declaration (the one in `sv-core`) removes all four copies.
- About 490 `unused_parens` hits in the clippy output (264 in plain `cargo check`), concentrated in `abi/startup_regular_finish_facade.rs` (26), `sv-prim/src/startup_prim_texfamily.rs` (25), `sched/startup_row180_c26.rs` (21); `cargo fix` handles them mechanically.
- 90 `unsafe fn` without a `# Safety` section.

### C4. One-off round scripts in `tools/census` and `tools/ida` (risk: low)
- 188 of 219 tracked files in `tools/census` are named after a single round (`r24_*` ... `r62_*`, `r205_*`), 23,600 lines. Examples: `tools/census/r24_g7_gates.py`, `r37_d1/analyze.py`, `r53_g2_shadow_bytes.py`, `r54_p11_gates.py`. Many hardcode stage directories that no longer exist (`target/wk-integ-r21`, `wk-integ-r15`: 11 references in 8+ files) and `D:/SkylineVice-wt/...` worktrees (20 references).
- 137 non-test Python files are referenced by no other tracked file (list reproducible with the script in section 6), among them `tools/ida/ps5_wave1_findings.py`, `ps5_wave1b_findings.py`, `ps5_wave1c_findings.py`, `ps5_wave3_findings.py`, `ps5_wave4_findings.py`, `ps5_entry.py`, `ps5_library_sites.py`, `tools/title-startup/bind_witness_sites.py`, `bind_rust_image_operands.py`, four files in `tools/title-startup/knobs52/`, `tools/restructure/phase_d_tools.py`, `resolve_removal_conflicts.py`.
- `tools/ida/ps5_boot_arena.py` is 9,450 lines / 1 MB of applied findings.
- Suggested action: move finished round scripts to `tools/census/archive/` or delete them; they are evidence generators whose results already live in `docs/` and `_decomp-text/`. "Unreferenced" does not mean unused: several are run by hand (`cut_census_modules.py`, `check_precedence_lists.py`, `install-decrypted-save.py`). Those must be kept.

### C5. AnyPS5-era remnants (risk: medium)
- `PROGRESS.md:23` already lists "AnyPS5-era witness/cdb tooling is still in the tree until the deletion pass".
- Files: 11 `.cdb` scripts (`tools/boot/ps5-survey.cdb`, `ps5-row180-loader-gate.cdb`, `ps5-row183-camera-gate.cdb`, `ps5-scaleform-store-load.cdb`, `watch-write.cdb`, `tools/census/r28-u2-rollover.cdb`, `r29-v6-rollover.cdb`, `r43-j4-command-span.cdb`, `r51-s6-command-span.cdb`, `r52-u12-memory-witness.cdb`, `tools/title-startup/ps5-color-picker-raster-witness.cdb`), `tools/boot/ps5-survey.js`, `ps5-survey-run.ps1`, `tools/providers/*.patch` (two AnyPS5 patches), `tools/title-startup/coverage/` (DynamoRIO coverage build; the title must not run under DynamoRIO on this machine), env names `APS5_TRACE_AUDIOOUT*` in `crates/sv-av/src/audio_out2.rs:29` and `startup_audioout_adapter.rs:45`, `ANYPS5_TLS_INDEX_RVA` in `attach_ps5_arena.py:2472`.
- `external/AnyPS5` submodule must stay: it regenerates the stock PE (README), and `tools/title-startup/tests/av/test_ps5_audioout_adapter.py` reads it.

### C6. Test runner reports permanent false failures (risk: low)
- `tools/title-startup/tests/run_gpu_free.py` runs every `test_*.py` with no arguments, but 30 tests require arguments (`av/test_ps5_ajm_opus_split.py`, `post/test_ps5_ambient_compute.py`, `post/test_ps5_spline_bake.py`, `prim/test_ps5_display_bank_w2_02.py`, `rt/test_ps5_rt_scene.py`, `sched/test_ps5_postgroup_sites.py`, ...) and 5 need `cargo`/`rustc`, which the runner's guard blocks (`prim/test_ps5_prim_misc.py`, `test_ps5_rawview_pool.py`, `test_ps5_state_flush.py`, `test_ps5_state_registry.py`). They can never pass under this runner, so its pass count is not a usable gate.
- `sched/test_ps5_row180_c08_post.py` fails on `ImportError: cannot import name 'DEPS' from tests.prim.test_ps5_prim_misc`: a real broken import.
- The docstring (line 6) still names `target/wk-integ-r21/retail.exe`.
- Suggested action: a skip list or per-test default arguments, and a distinct "skipped: missing input" result.

### C7. Duplicated code (risk: low)
- Rust test fixtures: `crates/skylinevice-arena-host/tests/startup_menu_providers_fixture.rs`, `startup_reader_draws_fixture.rs`, `startup_reader_pipelines_fixture.rs` share identical `add_native` (47 lines, :332/:531/:289), `read_texel` (40), `create_image` (38), `paint` (36), `setup` (72), `recorder`, `host_buffer`, `submit`, `binding_for`, `fixture_setup`; `startup_prim_misc_fixture.rs` and `startup_row180_c08_post_fixture.rs` share `fixture_read_back` (50), `dev` (27), `fixture_descriptor` (22). 19 identical-body groups, about 850 duplicated lines; a `tests/common/mod.rs` removes them.
- `crates/sv-shader/src/harness/refinterp.rs:415` and `crates/sv-shader/src/sr/interp.rs:652`: identical 77-line `ds`.
- `engine_ids` duplicated in `prim/startup_reader_pipelines.rs:493` / `ui/startup_menu_providers.rs:453` and `prim/startup_terrain_pass.rs:262` / `prim/startup_water_draws.rs:233`; `mounted` in `post/startup_ambient_compute.rs:2651` / `post/startup_ambient_sky.rs:3958`; `banner` in `sv-quality/src/overlay/controls.rs:1416` / `panel.rs:1022`.
- The `SKYLINEVICE_UI_FIXTURE_FXDB` loader with a hardcoded fallback path is written out 12 times (`sched/startup_row180_intern_alt.rs:524,593`, `startup_row180_late_im.rs:271`, `startup_row180_passtables.rs:1040`, `startup_row180_unlit_warmup.rs:349`, `post/startup_composition.rs:1056`, `ui/startup_ui_composite.rs:1123`, `ui/startup_ui_context.rs:1482`, `ui/startup_ui_restore.rs:2233`, `sv-effects/src/startup_full_effects.rs:275,302`, two `*_tests.rs`).
- Python: 41 identical-function groups, about 700 lines. `tools/restructure/audit_hub_frame.py` and `audit_w1_frame.py` are near copies (`scan` 102 lines, `reg`, `visit`, `resolve`); `elf_reader`/`pe_reader` are copied into at least 8 tests (`tests/prim/test_ps5_prim_keyedextra.py:34`, `test_ps5_water_readback.py:30`, `test_ps5_default_cells.py:61`, `tests/sched/test_ps5_row180_ph_phase2.py:107,122`, ...); `set_ctx`/`preflight`/`call` between `tests/av/test_ps5_menu_providers.py` and `tests/prim/test_ps5_reader_pipelines.py`.

### C8. Hardcoded machine paths (risk: low)
- `D:/SkylineVice` appears 23 times in Rust and 214 times in tracked Python; `D:/SkylineVice-wt` 20 times. Non-test Rust sites: `crates/skylinevice-bvh-convert/src/bvh4_tables.rs:102`, `crates/sv-rt/src/startup_rt_sr_lower.rs:66,83`, `crates/skylinevice-arena-host/src/ui/startup_ui_restore.rs:2269`, the fixture fallbacks in C7, and `tools/boot/integrate-boot.sh:14` (default `G:/PS5DumpV1-002/...pkg`).
- These break any checkout that is not `D:/SkylineVice`, including every kanban worktree. Replace with repo-root resolution (`CARGO_MANIFEST_DIR`, `Path(__file__)`) or the existing `SKYLINEVICE_*` variables.

### C9. Unused dependencies and manifest inconsistencies (risk: low)
- No Rust source reference found for: `skylinevice-native-streaming` in `crates/skylinevice-arena-host/Cargo.toml:25`, `sv-core` in `crates/sv-vkcore/Cargo.toml:17`, `memmap2` in `crates/sv-elfmap/Cargo.toml:20`. Found by identifier search, so confirm with a build after removal.
- Root `Cargo.toml:10` pins `sdl3 = "0.23"` while six crates pin `"=0.23.0"`; no `[workspace.dependencies]`, so `ash`, `anyhow`, `sdl3` versions are repeated per crate.
- Eight separate `Cargo.lock` files for the excluded/standalone crates.
- `crates/skylinevice-bvh-convert` is referenced by no other tracked file; `sdk-fingerprints`, `sdk-index`, `overlay-fixture` only by `tools/restructure/phase_a_layout.py`. They are dev tools; keep or archive is a user decision.
- Root package `skylinevice` (`src/*.rs`, `build.rs`, `shaders/`): the early standalone host. It is still the workspace default member, so a bare `cargo build` builds it and not the product. Nothing under `tools/` builds or runs it.

### C10. Files tracked that should not be, and oversized tracked files (risk: low)
- 11 files under `target/` are tracked although `target/` is ignored (`target/handoff-r19-a.md`, `handoff-r21-p7.md`, `-p9.md`, `-p11.md`, `handoff-survey-stop-r19-1a.md`, four `ida-queue-*.json`, `target/census/memory-ownership-map.tsv`, `r33-row252-stock-textures.tsv`), plus a lone `census/r78-sfhal-map.tsv` at the root. Move to `docs/history` or untrack.
- `tools/shader/spirv-tools/windows-x64/spirv-val.exe` (2.7 MB binary) is committed.
- `IDA-Names-PS5-Retail.md` (326 KB, root) overlaps the generated `_decomp-text/ps5-retail/names.tsv` (11.7 MB); the community-site importer reads the `.md`, so it cannot be dropped without changing `community-site/scripts/import-ida-names.mjs`.
- `.gitignore` carries stray entries `/x` and `/NUL`.

### C11. Oversized files and functions (risk: high to refactor, listed for awareness)
- Files: `crates/skylinevice-arena-host/src/startup_output.rs` 6,554 lines (110 `eprintln!`), `sv-prim/src/startup_prim_texfamily.rs` 5,077, `post/startup_ambient_sky.rs` 4,910, `post/startup_ambient_compute.rs` 3,931, `sched/startup_row252_placement.rs` 3,535, `ui/startup_ui_restore.rs` 2,967, `tools/title-startup/installers/abi/attach_ps5_arena.py` 4,948 (203 import lines).
- 43 Rust functions of 250 lines or more; the longest are `sched/startup_row252_placement.rs:1841 build` (1,011 lines), `sv-shader/src/reflect.rs:1166 reflect` (563), `sv-shader/src/sr/spv.rs:1766 lower` (508), `sv-rt/src/startup_rt_scene.rs:514 record` (485), `post/startup_ambient_sky.rs:279 decode` (449) and `:1479 step` (443).
- `crates/skylinevice-arena-host/src/sched/` holds 145 files / 62,658 lines of per-row owners (`startup_row180_*`, `row181`, `row252`), which the design in `docs/design/renderer-cut-rework.md` and `docs/design/renderer-context.md` is retiring. Splitting or polishing them is wasted effort; deletion follows the design, not this audit.

### C12. Python hygiene (risk: low)
- 143 unused imports in 105 files (63 in `tools/title-startup/tests`, 15 in `tools/census/r37_d1`, 7 in installers). Examples: `tools/census/cut_census.py:1 sys`, `cut_census_modules.py:1 subprocess`, `tools/census/inline/ext2.py:5 struct, bisect, sys`.
- No formatter or linter is configured for 710 Python files.

### C13. Documentation volume (risk: low)
- `docs/history/` has 105 files, 6,214 lines of superseded per-round notes; root holds `Renderer-Engine-Knowledge-PS5-Retail.md` (104 KB) and `Renderer-Engine-Knowledge-Series-1.0.2.1.md` (86 KB). `PROGRESS.md` status header is dated 2026-12-08 and describes a stop that is two days old.

No `TODO`, `FIXME`, `HACK`, `XXX`, `todo!()` or `static mut` were found in the Rust crates or the Python tools. Two `unimplemented!` sites exist (`crates/sv-shader/src/mem/lower.rs:1137,1216`).

### C14. Panicking calls inside a DLL loaded into the title (risk: medium, not triaged)
- `.unwrap()` appears 2,117 times in the Rust crates, 1,787 of them outside files named as tests or fixtures; `.expect(` 189 times outside such files. An unknown share sits in inline `#[cfg(test)]` modules, so these are upper bounds. A panic on a title thread unwinds into guest code. I did not separate runtime from test sites; `cargo clippy -- -W clippy::unwrap_used` on the lib targets gives the exact runtime list.

## 4. Optimization findings (prioritized)

Nothing here was profiled. Each entry names how to measure before changing anything.

### O1. Frame rate on the loading screen: about 27 fps (project's own open item)
- Source: `PROGRESS.md:18`. The frame-time graph is expected to be one flat line at the title's rate.
- Suspects on the frame path, all unverified:
  - Window pacing: `crates/skylinevice-arena-host/src/abi/startup_window_present.rs:396-413` sleeps `interval_ns.unwrap_or(DEFAULT_INTERVAL_NS)` when a present is skipped; line 332 does `queue_wait_idle` before a swapchain rebuild. A 60 Hz assumption on a 164 Hz display was already identified (branch `r280/pacing`).
  - Label pump thread polling every 1 ms when busy, 10 ms idle: `crates/sv-frame/src/startup_sync_owner.rs:533-541`; host gate polling at `:1078`.
  - 29 `device_wait_idle`/`queue_wait_idle` call sites outside tests; the ones that are not teardown need checking: `sv-prim/src/startup_prim_keyedtarget.rs:2163,2571,2600,2627`, `sv-frame/src/startup_clear.rs:623`, `sv-frame/src/startup_lane_tickets.rs:923`, `sched/startup_postgroup.rs:635`, `post/startup_composition.rs:1156,1333`, `ui/startup_font_atlas.rs:300`, `sv-vkcore/src/startup_default_textures.rs:1090`. Some are inside `#[cfg(test)]` modules in the same file.
  - 55 `Mutex<HashMap|BTreeMap>` registries and 831 `eprintln!` in non-test code; `startup_output.rs` alone has 110. Stderr goes through the in-memory relay, but formatting still costs on a hot path.
- Measure: boot with the overlay frame-time graph and a capture of the real window; for CPU attribution use svtrace probes off the heap paths or a sampling profiler (ETW/`wpr`) on `kyty_emulator.exe`. Do not run the title under DynamoRIO.

### O2. Uncached environment lookups on runtime paths
- `crates/sv-prim/src/startup_prim_texfamily.rs:1576` reads `SKYLINEVICE_TRACE_VIEWS` on every texture-view creation (one asset creates 1,141 native textures per PROGRESS.md).
- `crates/sv-frame/src/startup_acb_stream.rs:225` (`stream_opt_in`, called at `:232` and `:382`), `crates/skylinevice-arena-host/src/sched/startup_row189_readers.rs:96`, `crates/skylinevice-arena-host/src/vkcore/startup_sr_enable.rs:57`, `crates/sv-frame/src/startup_regular_blit.rs:239` (cache-miss path only).
- Cost: a process-environment lock and UTF-16 conversion per call on Windows; small each, relevant only if per-draw. The project already has the pattern (`OnceLock<bool>` in `crates/sv-input/src/guest.rs:193`, `crates/sv-av/src/startup_audioout_adapter.rs:43`).
- Measure: count calls with a temporary counter or an svtrace probe during loading; fix only the sites that are hit per frame.

### O3. Integration loop time (`tools/boot/integrate-boot.sh`, `tools/boot/stage-gate.sh`)
- `integrate-boot.sh:39` runs one `cargo test --locked --release -p <crate> --lib <filter>` per filter, serially; each links a release test binary of a crate up to 174k lines. Batching filters per crate into one invocation saves one link per extra filter.
- `stage-gate.sh:39` builds release with default profile settings; there is no `[profile]` section in the root manifest (only `crates/sv-elfmap/Cargo.toml:26`). Candidates: `debug = "line-tables-only"` or `split-debuginfo`, `codegen-units`, a faster linker (`rust-lld`), `opt-level` overrides per package for bring-up.
- `skylinevice-arena-host` is a single 174k-line crate, so every edit recompiles all of it; the extraction into `sv-*` crates is the real fix and is already under way.
- `sdl3` is built from source in six crates' feature sets; a fresh target directory fails outright on `sdl3-sys`, which forces every worker onto shared caches.
- `integrate-boot.sh:16` deletes `.git/index.lock` after waiting 60 s. That is a correctness risk, not a speed item: another session works in the same repository.
- Measure: `cargo build --release -p skylinevice-arena-host --timings` (report in `target/cargo-timings/`), and wall-clock per phase from the existing `<prefix>-gate.txt`/`-run.txt` logs.

### O4. Python tool start-up and repeated parsing
- `run_gpu_free.py` starts one interpreter per test file with a fixed pool of 4 (`:31`) and each test re-reads the retail ELF and PE from disk. With inputs present the suite cost is dominated by that I/O; the dump/`target` volume is a DrivePool disk.
- `attach_ps5_arena.py` imports 203 installer modules and byte-checks sites one by one through `read_instructions` (`:358`).
- Measure: `py -3.12 -X importtime tools/title-startup/installers/abi/attach_ps5_arena.py ...` and `py -3.12 -m cProfile -o attach.prof ...` on a real attach; time the suite with `run_gpu_free.py` in a tree that has inputs. Candidate fixes: memory-map the ELF/PE once per process, raise the pool to the core count.

### O5. Repository weight
- `_decomp-text/ps5-retail/comments.tsv` (35.6 MB) and `names.tsv` (11.7 MB) are rewritten on each IDA batch export, so every batch adds tens of MB of history. Splitting by address range or module would keep diffs local. Measure with `git count-objects -vH` before and after a batch.
- 62 registered worktrees, 67 branches, and about 80 directories under `D:/SkylineVice-wt` (some, like `cleanup-dead`, are leftovers that are no longer git worktrees). `tools/restructure/prune_worktrees.sh` exists.

## 5. Out of scope, or needs user confirmation first

1. **Which branch to clean.** `main` or `integ/r267` (section 0). Everything in sections 3 and 4 should be re-measured on the chosen branch.
2. **Repo-wide `cargo fmt` / `cargo fix`** (C2, C3). Mechanical but touches 542 files; it will conflict with every open worker branch and with the uncommitted edits in `D:/SkylineVice`.
3. **Deleting legacy renderer owners** (`sched/startup_row*`, per-callsite arms, C11). Governed by `docs/design/renderer-cut-rework.md` and `renderer-context.md` and by the boundary-coverage gate; not a hygiene task.
4. **Anything that changes the attached PE or the export set.** The gate compares exports and the staged PE; installers byte-check prologues and depend on install order (`AGENTS.md`, "Install order"). Dead-code removal must pass `tools/boot/stage-gate.sh`.
5. **Diagnostics that look like clutter but are deliberate:** log-once observations (`sv_core::startup_guard_log`), the null sink (`abi/startup_null_sink.rs`), svtrace, title PNG capture, the stderr relay, the heartbeat witness.
6. **Vendored and generated trees:** `third_party/KytyPS5` (changes go through `tools/kyty/patches`), `external/*` submodules, `_decomp-text/` (generated by `tools/ida/export-db`), `community-site/data/entries/imported/`, `docs/engine/**/*.tsv`.
7. **Runtime performance work** (O1, O2) needs title boots, which only the orchestrator runs; a kanban worker cannot produce the before/after numbers that task `t_10c4e94f` requires. Build-time and Python-tool items (O3, O4) are measurable by a worker.
8. **Rust test baseline** is missing (section 2) and must be recorded by the integrator before any cleanup lands.
9. Deleting `tools/census` round scripts, `docs/history`, the excluded dev crates or the root `skylinevice` package removes evidence or tools the user may still want; ask first.

## 6. Reproducing the scripted counts

The ad-hoc analysis scripts were kept out of the repository. Their logic:

- Dead code, warnings: `cargo check` / `cargo clippy` output from section 2, grouped with `sed 's/.*: warning: //' | sort | uniq -c`.
- Unused dependencies: for each `Cargo.toml` dependency name, search that crate's `.rs` files for the identifier (`-` replaced by `_`).
- Unused Python imports: `ast` walk, imported names not appearing as `Name`/`Attribute` base; files with `__all__` and `__init__.py` skipped.
- Unreferenced Python files: module basename not found in any other tracked text file (tests excluded).
- Duplicates: SHA-1 of normalized function bodies (Rust, 15 lines or more; Python `ast.dump`, 7 lines or more) appearing in more than one file.
- Marker and pattern counts: `git grep -n <pattern> -- 'crates/*.rs'`.
