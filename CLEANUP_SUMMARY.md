# Cleanup summary, 2026-12-10

Task `t_8a7aa30d`. Branch `wt/t_8a7aa30d` = `main` (`461e7a9d`) + the three cleanup branches:

| Branch | Task | Content |
|---|---|---|
| `wt/t_14774348` | dead code | 9 commits, report `CLEANUP_DEAD_CODE.md` |
| `wt/t_44c89290` | refactoring | 5 commits |
| `wt/t_10c4e94f` | optimization | 6 commits, record `docs/perf-optimizations-2026-12-10.md` |

The three merged without a conflict. The branch also merges without a conflict into `integ/r267` (`b8e25a5d`), where the live work is; that merged tree was built, gated and booted (section 3). Nothing was merged into `main` or `integ/r267` by this task.

Input: `CLEANUP_AUDIT.md` (task `t_632a9ed3`).

## 1. Baseline against final

"Baseline" is `main` at `461e7a9d`, "final" is this branch. Both columns were measured in this task, on the same machine, with the same commands, in two worktrees side by side (`CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target`). Where the audit's number differs from the baseline column, the audit counted differently (distinct messages); the commands are the audit's.

| Check | Baseline | Final |
|---|---|---|
| `cargo check --workspace --locked` | passes, 610 warning lines (293 dead-code, 14 unused imports) | passes, 556 (252 dead-code, 10 unused imports); 54 gone, none new |
| `cargo clippy --workspace --locked -- --cap-lints warn` | passes, 1,449 warnings | passes, 1,392; 57 gone, none new |
| `cargo clippy --workspace --locked` (default lints) | fails: `not_unsafe_ptr_arg_deref`, 3 sites | still fails: same lint, 2 sites left (`sv-stream-bridge/src/ampr_provider.rs:547`, `sv-prim/src/startup_prim_agcdirect.rs:59`) |
| `cargo fmt --all --check` | fails: 7,196 hunks in 542 files | still fails: 7,193 hunks in 542 files |
| `cargo test --workspace --locked --release --lib --no-fail-fast` | 1,167 pass, 3 fail, 39 ignored | 1,167 pass, 3 fail, 39 ignored; same three tests |
| `crates/sv-elfmap`: `cargo test --locked` | passes | passes |
| `run_gpu_free.py` without local inputs | 30 of 170 | 30 of 170, same per-test results |
| `run_gpu_free.py` with ELF and stock PE present | 74 of 170 | 74 of 170, same per-test results |
| `tools/boot/stage-gate.sh` | passes: 0 mismatches, 907 exports, no unresolved import | passes: same; export names identical; attached `retail.exe` byte-identical to the baseline's |

There is no type checker for the Python code and no `community-site` change, so neither was run.

The three failing Rust tests fail the same way on both trees and are not caused by the cleanup:

- `skylinevice-arena-host`: `startup_postfx_splines::bake::fixture::spline_bake_mounted_binder_all_variations` (needs `SKYLINEVICE_DUMP`, which was not set).
- `sv-frame`: `startup_lane_tickets::tests::command_span_keeps_fifo_until_child_retires` and `rtx_5080_receipts_gate_real_nonempty_submit` (assertion failures).

This is the first recorded Rust test baseline; the audit had none. One baseline run hung in seven `sv-frame` GPU tests and was killed after seven minutes; `sv-frame` run again on its own finished in under a second with the result above, and the final tree did not hang. `sv-frame` is not touched by the cleanup.

Per-crate Rust results (identical on both trees): arena-host 567 / 1 failed / 30 ignored, sv-shader 172, sv-prim 153, sv-frame 74 / 2 failed, sv-quality 28, sv-input-remap 28, sv-stream-bridge 26, sv-pkgfs 22, sv-effects 21, sv-rt 17, sv-core 14, sv-input 11, sv-vkcore 11, ps5-shader-input 9, skylinevice 8, sv-av 4, native-streaming 2.

## 2. What changed

### Removed (details: `CLEANUP_DEAD_CODE.md`)

- 41 Rust items the compiler reports as unused in both the plain and the test build, in 24 files, and 12 unused import statements.
- 3 unused dependencies: `skylinevice-native-streaming` from `skylinevice-arena-host`, `sv-core` from `sv-vkcore`, `memmap2` from `sv-elfmap`.
- 48 unused standard-library imports in 44 Python files.

### Refactored

- One shared title-memory read, `sv_core::startup_title_memory::copy_title_span`, replaces nine local `ReadProcessMemory` declarations. The eight `clashing_extern_declarations` warnings and one of the three default-clippy errors are gone.
- The `SKYLINEVICE_UI_FIXTURE_FXDB` lookup and its default path live in `sv_core::dump` (`ui_fixture_fxdb_path`, `ui_fixture_fxdb_for_test`); 11 copies removed. Test-only change in behaviour: a non-Unicode value of the variable is now used as given.
- `sv-quality` overlay `panel.rs` reuses the `banner` of `controls.rs`; the ambient compute and sky tests share one loader; `tools/restructure/audit_hub_frame.py` imports from `audit_w1_frame.py` what it used to copy (125 lines).

### Optimized (details: `docs/perf-optimizations-2026-12-10.md`)

- Three test helpers that scanned the ELF or PE once per value now scan once (`rip_hits`, `census_rows`, `rip_refs`).
- `run_gpu_free.py` starts one worker per logical CPU (`SV_TEST_JOBS` sets the count; it was fixed at 4).
- `tools/boot/stage-gate.sh` no longer caps the release build at 4 jobs (`CARGO_BUILD_JOBS` still caps it when set).

### Added by this task

- Seven lines the refactor touched were laid out as rustfmt wants them (two trailing blank lines, five `ensure!` calls), which brings the fmt hunk count from 7,200 after the merge to 7,193.
- `README.md` has a "Checks" section with the commands above and the two new environment variables; `docs/README.md` links the performance record.

### Reverted

Nothing.

## 3. Smoke test

`main` is 133 commits behind `integ/r267`, so the title was booted on the tree that matters: `integ/r267` (`b8e25a5d`) merged with this branch (merge commit `16b32222`, detached, not pushed anywhere).

- That tree compiles (`cargo check --workspace --locked`) and passes `stage-gate.sh`: 0 mismatches, 924 exports, no unresolved import. Its attached PE is byte-identical to the stage `integ/r267` currently uses, and the exported plan and symbol table are byte-identical to those of a fresh `integ/r267` build. Only the DLL differs.
- Four unattended boots (`tools/boot/flow-check.sh`, scripted Cross on the landing screen): all four passed the landing screen, played the full intro (450 frames, with sound where the sampler ran) and entered loading.
- All four then ended during loading, two on the title's own frame watchdog (ELF `0847C55A`, at about 93 s, black frame at 60 s) and two on an illegal instruction at `pc=0x90ff7d40f` (at about 62 s). Unmodified `integ/r267` ends in the same two ways: one boot of a fresh `integ/r267` build in this task ended at `0x90ff7d40f` with the loading artwork fading in, and nine other boots in this morning's logs under `target/` (other sessions' builds based on `integ/r267`) ended five on the watchdog and four at `0x90ff7d40f`. So the cleanup did not change how far the title gets, and loading on `integ/r267` is not stable with or without it.
- One baseline boot ran the intro at about 5 frames per second while another session was booting at the same time; it is not counted.

Not checked: the landing screen was not looked at in a picture in this task (the flow passing it is the evidence), and nothing beyond loading can be compared because the baseline does not get there.

## 4. Performance numbers, measured again after integration

| Item | Before | After | Notes |
|---|---|---|---|
| Python suite, inputs present, `run_gpu_free.py 120` | 36.3, 35.8, 35.4 s | 6.3, 6.4, 6.6 s | 74 of 170 both; with `SV_TEST_JOBS=4`: 10.9 s |
| Release build of the arena DLL, all sources touched | 4 jobs: 135, 68 s | 16 jobs: 61, 56 s | alternating runs; the 135 s run overlapped another session's work |
| `stage-gate.sh` end to end | 79 s (baseline tree, 4 jobs) | 53 s (final tree) | one run each |

The suite gain holds and is larger than the optimization task recorded (41 s to 8.5 s) because the machine was quieter. The build gain holds but is small and noisy, as that task also found.

## 5. Follow-up work

Open decision first: the cleanup sits on a `main`-based branch while the work continues on `integ/r267`. Merge `wt/t_8a7aa30d` into `integ/r267` (conflict-free today, verified above) or carry it along when `integ/r267` goes to `main`.

Remaining audit findings, by the audit's numbering:

- **C1 dead code**: 252 dead-code warnings remain. Skipped groups: 119 items used only by test or fixture builds, 87 names with other occurrences in the crate, 48 never-read fields and never-constructed variants, 35 in files that differ on `integ/r267`, 9 referenced from `tools/`, 2 unused macros in `ui/startup_ui_draw.rs`, and everything behind the 289 `#[allow(dead_code)]`.
- **C2 formatting**: 542 files differ from rustfmt and there is no `rustfmt.toml`. Needs a chosen `max_width` and a quiet moment; it conflicts with every open branch.
- **C3 clippy**: 2 `not_unsafe_ptr_arg_deref` sites keep default clippy red; about 490 `unused_parens` (`cargo fix`), 90 `unsafe fn` without a Safety section; five more `ReadProcessMemory` copies in files that Python fixture tests compile standalone.
- **C4 one-off round scripts** in `tools/census` and `tools/ida` (188 files) and **C5 AnyPS5-era tooling**: deletions the audit left to the user.
- **C6 test runner**: 30 tests need arguments and 5 need cargo, so they can never pass under `run_gpu_free.py`; `sched/test_ps5_row180_c08_post.py` has a broken import (`DEPS`). The 74 of 170 is therefore not a usable gate until the runner has a skip list.
- **C7 duplication**: about 850 lines in `crates/skylinevice-arena-host/tests/*_fixture.rs`, four `engine_ids`, the `ds` pair in `sv-shader`, and the Python `elf_reader` / `pe_reader` copies.
- **C8 hardcoded `D:/SkylineVice` paths**: 23 in Rust, 214 in Python.
- **C9 manifests**: no `[workspace.dependencies]`, mixed `sdl3` pins, eight lock files, the unused root package as default member.
- **C10 tracked files under `target/`**, the committed `spirv-val.exe`, stray `.gitignore` entries.
- **C11 oversized files and functions**: left alone; the `sched/startup_row*` owners are being retired by design.
- **C12 Python**: 95 of the 143 unused imports remain (non-standard-library modules and files loaded through `exec()`); no linter is configured.
- **C13 docs**: three `docs/history` notes name six removed functions; `PROGRESS.md` header is out of date.
- **C14**: `.unwrap()` and `.expect()` on title threads, not triaged.
- **O1 frame rate** and **O2 uncached environment lookups**: need boots to measure; not started.
- **O3**: batch the `cargo test` filters per crate in `integrate-boot.sh`; release profile settings; `integrate-boot.sh:16` deletes `.git/index.lock` after 60 s, which is a correctness risk with a second session in the repository.
- **O5 repository weight**: `_decomp-text` export layout, 62 worktrees.

New in this task:

- The two failing `sv-frame` lane-ticket tests and the `sv-frame` GPU tests that can hang when another GPU job runs.
- Loading on `integ/r267` ends in one of two faults (section 3); that is the port's current frontier, not a cleanup item.
