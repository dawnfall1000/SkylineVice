# Measured optimizations, 2026-12-10

Task `t_10c4e94f`, branch `wt/t_10c4e94f` (cut from `main` `461e7a9d`). Input: `CLEANUP_AUDIT.md` (commit `e3569de6`), findings O1 to O5.

The five changed files are identical on `main` and `integ/r267`, so the commits apply to either branch unchanged.

## Conditions

- Windows 11, 16 logical CPUs. The machine was shared with other sessions (a title process and builds were running for part of the time), so wall-clock numbers vary by 10 to 20 percent between runs. Each number below lists every run.
- Python suite inputs: `_decomp/ps5-retail/eboot.elf` and `target/ps5-boot-current/retail.exe` were copied into the worktree for the measurement and removed afterwards. With them present the baseline is **74 pass of 170** (the audit's 30 of 170 was without inputs). The pass/fail result of every one of the 170 tests is the same before and after.
- Suite command: `unset PYTHONPATH PYTHONHOME; time py -3.12 tools/title-startup/tests/run_gpu_free.py 120`
- Rust tests were not run (project rule for workers). No Rust source was changed.

## Applied

| Commit | Change | Before | After | How measured |
|---|---|---|---|---|
| `193f9755` | `rip_hits` in `tests/sched/test_ps5_row180_c08_readers.py` (used by the c08 readers, triple and lanes tests): one pass per segment and phase with a lookup of all `cell - immediate` values, replacing a full ELF scan per cell and per immediate size | 27.04 s (5 cells), 17.48 s (4 cells) | 0.68 s, 0.52 s | old and new function called in one process on the real ELF; results compared equal (36 hits each) |
| same | effect on the whole suite, 4 workers | 38.1, 42.1, 45.0, 42.0, 41.1 s | 14.3, 14.9 s | suite command |
| `0479fd32` | `census_rows` in `tests/prim/test_ps5_default_cells.py` (also used by `frame/test_ps5_nested_display_grid_cells.py`): identical 4 KiB blocks are skipped with one slice comparison, replacing a byte-by-byte Python loop over the PE | 5.85 s, 5.68 s | 0.73 s, 0.62 s | old and new function on stock PE against two staged PEs; rows equal (3,169 and 3,243) |
| `49b8b4b5` | `rip_refs` in `tests/sched/test_ps5_row180_p2_c11_cont.py`: immediate size derived from one subtraction, replacing five full-array comparisons per phase | 5.37 s | 1.87 s | old and new function on the real ELF; results equal (4 references) |
| both | effect on the whole suite, 4 workers | 14.3, 14.9 s | 11.8, 11.8 s | suite command with `SV_TEST_JOBS=4` |
| `d3bd5a1f` | `run_gpu_free.py`: worker count from `SV_TEST_JOBS`, default = logical CPU count (was fixed at 4) | 11.8, 11.8 s (4 workers) | 8.5, 7.6, 9.2 s (16 workers) | suite command with `SV_TEST_JOBS=4` and unset |
| `06a8b4f6` | `tools/boot/stage-gate.sh`: no longer forces `CARGO_BUILD_JOBS=4`; cargo uses all cores unless the variable is set | 94, 88, 120, 97 s (median 95.5) | 126, 65, 76, 83, 67 s (median 76) | `find crates -name '*.rs' -exec touch {} +; CARGO_BUILD_JOBS=<4 or 16> cargo build --locked --release -p skylinevice-arena-host`, alternating, `CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target` |

Suite total: about 41 s before, about 8.5 s after (same 74 passes).

Notes on the two weaker results:

- The worker-count change gave nothing measurable while the two 40-second tests dominated (41.5 s at 4 workers against 34 to 39 s at 16); it only pays off after the hot functions were fixed.
- The build-jobs result is noisy: one 16-job run (126 s) was slower than every 4-job run. The medians differ by about 20 percent. If the cap of 4 was there to keep the machine responsive during parallel worker builds, set `CARGO_BUILD_JOBS=4` in the environment or revert `06a8b4f6`.

## Skipped, with reason

| Finding | Reason |
|---|---|
| O1 frame rate on the loading screen (pacing, label pump polling, `wait_idle` sites, registries, `eprintln!`) | Needs title boots for before/after numbers; only the orchestrator boots. Not touched. |
| O2 uncached environment lookups | Same: the call counts that decide whether a site matters come from a boot. Not touched. |
| O3 batching `cargo test` filters in `integrate-boot.sh` | Workers do not run `cargo test`, so no before/after number could be produced. Still a likely win for the integrator: `cargo test -p <crate> --lib -- f1 f2` links once per crate. |
| O3 release profile settings (`codegen-units`, linker, per-package `opt-level`, incremental) | They change the shipped DLL's code generation, and a profile change rebuilds `sdl3-sys`, which fails from scratch on this machine. Not attempted. |
| O4 `attach_ps5_arena.py` start-up (203 imports, per-site byte checks) | Measured: a full attach takes 3.25 s wall, 1.5 s under cProfile, of which about 0.9 s is imports (0.19 s compiling because of `-B`). Against a 75 to 95 s build this is not worth a change. |
| O4 memory-mapping the ELF/PE once per process | After the fixes above no test spends more than about 2 s, and file reads are 0.2 to 0.6 s per test. No change. |
| O5 repository weight (`_decomp-text` export layout, worktree pruning) | Changes the generated export format and touches other sessions' worktrees; needs a user decision. |

## Side effects to know about

- The build measurement compiled this branch (`main` sources) into the shared worker cache `D:/SkylineVice-wt/r197-u16lanes/target`; its `release/skylinevice_arena.dll` is now a `main`-based build. The boot cache `target/wk-r57` was not touched.
