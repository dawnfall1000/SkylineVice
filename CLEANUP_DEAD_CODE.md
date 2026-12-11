# Dead-code removal (task t_14774348)

Branch `wt/t_14774348`, cut from `main` at `461e7a9d`. Input: `CLEANUP_AUDIT.md` (commit `e3569de6`, branch `wt/t_632a9ed3`), findings C1, C9 and C12.

## Branch choice

`main` is 130 commits behind `integ/r267`. To stay mergeable into both, only files whose content is identical on `main` and `integ/r267` were edited, and every removed Rust name was also searched in the `integ/r267` tree. `git merge-tree integ/r267 HEAD` reports no conflict.

## Rule for removal

- Rust item: `rustc` reports it unused in both the plain build and the test build (`cargo check --workspace` and `--all-targets`), its name has no other occurrence in its crate (covers the fixture cfgs that are not compiled), and none in `tools/`, `census/`, `src/`.
- Rust import: unused in both builds, removed with the compiler's own machine-applicable fix.
- Dependency: no reference in the crate's sources on either branch; confirmed by build.
- Python import: standard-library module, module-level single-line statement, name occurs nowhere else in the file (strings and comments included), no other file imports the name from this module, and the file is not the source of an `exec()`/`runpy` call in another script.

## Result

| Check | Before (`461e7a9d`) | After |
|---|---|---|
| `cargo check --workspace --locked` | pass, 592 distinct warnings (293 dead-code, 14 unused imports) | pass, 546 (252 dead-code, 10 unused imports), none new |
| `cargo check --workspace --locked --all-targets` | pass, 462 distinct | pass, 417, none new |
| `cargo clippy --workspace --locked -- --cap-lints warn` | pass, 1,449 | pass, 1,432 |
| `cargo build --release --locked -p skylinevice-arena-host` | links, 907 exports | links, same 907 export names |
| `crates/sv-elfmap`: `cargo check --locked --all-targets` | pass | pass |
| `tools/title-startup/tests/run_gpu_free.py 60` (no local inputs) | 30 of 170 | 30 of 170, same per-test results |

Not run: `cargo test` and GPU/window fixtures (project rule: the integrator runs them), `tools/boot/stage-gate.sh` and a title boot (need `target/` and `_decomp/` inputs that a worktree does not have), `community-site` (untouched).

## Removed

### Dependencies
- `crates/skylinevice-arena-host/Cargo.toml`: `skylinevice-native-streaming` (still linked through `sv-stream-bridge`, which uses it).
- `crates/sv-vkcore/Cargo.toml`: `sv-core`.
- `crates/sv-elfmap/Cargo.toml`: `memmap2` (and its entry in `crates/sv-elfmap/Cargo.lock`).

### Rust items (41 in 24 files) and unused imports (12 statements edited)

- `crates/skylinevice-arena-host/src/effects/startup_curve_textures.rs`: `startup_curve`
- `crates/skylinevice-arena-host/src/effects/startup_meshlet_resources.rs`: `startup_meshlet_buffer`
- `crates/skylinevice-arena-host/src/effects/startup_mode_two_particles.rs`: `particle_completion_recipe`
- `crates/skylinevice-arena-host/src/effects/startup_output/startup_trail_geometry.rs`: `trail_geometry`
- `crates/skylinevice-arena-host/src/effects/startup_turbulent_displace.rs`: `turbulent_displace_inputs`
- `crates/skylinevice-arena-host/src/post/startup_ambient_compute.rs`: 1 unused import fix
- `crates/skylinevice-arena-host/src/post/startup_nested_display_bank.rs`: `acquire_nontransient`
- `crates/skylinevice-arena-host/src/post/startup_nested_display_dimensions.rs`: `acquire_display_mips`
- `crates/skylinevice-arena-host/src/post/startup_output/startup_alpha_resolve.rs`: `alpha_resolve_inputs`
- `crates/skylinevice-arena-host/src/post/startup_output/startup_telescopic_sight.rs`: `telescopic_sight_blur_inputs`, `telescopic_sight_effect_inputs`, `telescopic_sight_sweep_inputs`
- `crates/skylinevice-arena-host/src/post/startup_output/startup_transient_b2_b5.rs`: `record_recipe`, `scene_tail_override`, `SCENE_TAIL_OWNER`, `SCENE_TAIL_PRIMARY`; 1 unused import fix
- `crates/skylinevice-arena-host/src/post/startup_qr_resources.rs`: `startup_qr_dictionary_view`, `startup_qr_data_for_draw`, `QrDataRead`
- `crates/skylinevice-arena-host/src/post/startup_silhouettelayer.rs`: `WATER_COLOR`
- `crates/skylinevice-arena-host/src/post/startup_transient_a9_aa.rs`: 3 unused import fixes
- `crates/skylinevice-arena-host/src/sched/startup_lod_resources.rs`: `lod_marker_recipe`
- `crates/skylinevice-arena-host/src/sched/startup_output/startup_row180_geometry.rs`: `row180_geometry`
- `crates/skylinevice-arena-host/src/sched/startup_row179_lens.rs`: `depth_of_field_resources`
- `crates/skylinevice-arena-host/src/sched/startup_row179_postfx.rs`: `autofocus_resources`
- `crates/skylinevice-arena-host/src/sched/startup_row180_bvh_markers.rs`: `row180_bvh_marker`
- `crates/skylinevice-arena-host/src/sched/startup_row180_c26.rs`: `acquire_view`
- `crates/skylinevice-arena-host/src/sched/startup_row180_named_scopes.rs`: `GENERIC_STOP`
- `crates/skylinevice-arena-host/src/sched/startup_row180_record_operations.rs`: `binning_constants`, `uint_fallback`, `record_table_update`, `BINNING_CONSTANT_SEMANTIC`, `UINT_SEMANTIC`, `TABLE_SEMANTIC`, `BINNING_RELATIVE_VEC4`, `BINNING_RELATIVE_U32`, `UINT_FALLBACK`; 3 unused import fixes
- `crates/skylinevice-arena-host/src/sched/startup_row180_subsurface_buffers.rs`: `dispatch_bindings`, `DispatchBindings`, `DispatchPair`
- `crates/skylinevice-arena-host/src/sched/startup_row181_indices.rs`: `row181_index`
- `crates/skylinevice-arena-host/src/sched/startup_row252_prim_roots.rs`: `deferred_for_placement`; 2 unused import fixes
- `crates/skylinevice-arena-host/src/startup_crenderer_init.rs`: 1 unused import fix
- `crates/skylinevice-arena-host/src/ui/startup_claim_uimap.rs`: 1 unused import fix
- `crates/sv-quality/src/overlay/theme.rs`: `AMBER_FILL`

### Python standard-library imports (48 in 44 files)

- `tools/census/cut_census.py`: sys
- `tools/census/cut_census_modules.py`: subprocess
- `tools/census/indirect_refine_report.py`: struct
- `tools/census/r24_row180_tip.py`: pickle
- `tools/census/r27_t6_gate_table.py`: re
- `tools/census/r31_x3_origin.py`: struct
- `tools/census/r35_b1_wave_census.py`: sys
- `tools/census/r39_f3_row189_prims.py`: bisect
- `tools/census/r41_h1/vt.py`: struct
- `tools/census/r43_j2/nextword.py`: glob
- `tools/census/r51_s3_disp.py`: re
- `tools/census/r52_u7_ida_queue.py`: sys
- `tools/census/r55_n2_ctx_checks.py`: mmap
- `tools/census/r57_n2_water_producer_checks.py`: mmap
- `tools/ida/dump_user_annotations.py`: sys
- `tools/ida/ps5_library_sites.py`: hashlib
- `tools/ida/ps5_postgroup_dfs.py`: sys, collections
- `tools/ida/query/examples/kids.py`: struct
- `tools/ida/query/threads.py`: collections.Counter
- `tools/ps5-color-picker/isa_sim.py`: sys
- `tools/restructure/audit_w1_frame.py`: csv
- `tools/shader/extract_inventory.py`: mmap
- `tools/title-startup/installers/sched/attach_ps5_row180_c08_triple.py`: struct
- `tools/title-startup/installers/sched/attach_ps5_row180_semantic_fallback.py`: struct
- `tools/title-startup/installers/sched/attach_ps5_row180_tailB.py`: struct
- `tools/title-startup/installers/sched/attach_ps5_row252_placement.py`: struct
- `tools/title-startup/knobs52/lis2.py`: json
- `tools/title-startup/tests/post/test_ps5_spline_bake.py`: struct
- `tools/title-startup/tests/prim/test_ps5_grid_roots.py`: ctypes
- `tools/title-startup/tests/prim/test_ps5_prim_misc.py`: subprocess
- `tools/title-startup/tests/prim/test_ps5_prim_rawview.py`: json, tempfile
- `tools/title-startup/tests/prim/test_ps5_rawview_pool.py`: json
- `tools/title-startup/tests/prim/test_ps5_reader_deferred.py`: subprocess, tempfile
- `tools/title-startup/tests/prim/test_ps5_reader_draws.py`: subprocess
- `tools/title-startup/tests/prim/test_ps5_reader_pipelines.py`: shutil
- `tools/title-startup/tests/prim/test_ps5_state_registry.py`: subprocess
- `tools/title-startup/tests/prim/test_ps5_toolkit_ops.py`: subprocess
- `tools/title-startup/tests/rt/test_ps5_rt_trace.py`: os, re
- `tools/title-startup/tests/rt/test_ps5_sr_enable.py`: tempfile
- `tools/title-startup/tests/sched/test_ps5_color_picker_contract.py`: pathlib.Path
- `tools/title-startup/tests/sched/test_ps5_color_picker_owner.py`: pathlib.Path
- `tools/title-startup/tests/sched/test_ps5_postgroup_p6_rows.py`: re
- `tools/title-startup/tests/sched/test_ps5_row180_sr_tracing.py`: json
- `tools/title-startup/tests/sched/test_ps5_row180_weathering.py`: hashlib

## Skipped, and why

Compiler warnings left in place (counts from the first pass, 298 of 338 warning spans):

- 119: the same warning is not reported for the test build: a `#[cfg(test)]` module or fixture uses the item, or uses part of a group the warning covers.
- 87: name occurs elsewhere in the crate (common method names, or code under a fixture cfg): use cannot be ruled out by search.
- 48: never-read struct fields and never-constructed variants: removing them means editing constructors and possibly `repr(C)` layouts, which is not pure removal.
- 35: file differs between `main` and `integ/r267`: an edit here would conflict or be redone.
- 9: name occurs in `tools/` (Python tests read Rust sources).
- `StartupMeshletBuffer::uint_view` (`effects/startup_meshlet_resources.rs`): restored, because removing it alone only reworded the warning it shares with `binding`.
- 2 unused macros in `ui/startup_ui_draw.rs` (`resolve_ordered_ui_slot`, `record_ordered_ui_batch`): each has a `pub(crate) use` re-export next to it, so the name check kept them. They are unused and can go together with their re-export lines in a follow-up.
- Items behind `#[allow(dead_code)]` (289 attributes): the compiler does not report them, so nothing there is proven unused.

Python imports left in place: 16 in files that another script loads with `exec()`/`runpy` (among them `tools/census/r37_d1`), 7 in files that differ on `integ/r267`, 3 whose name another file imports from the module, 1 multi-line statement, and every non-standard-library import (may have import-time effects).

Audit findings not acted on:
- C4, C5, C10, C13 (round scripts in `tools/census` and `tools/ida`, AnyPS5-era `.cdb`/witness tooling, tracked files under `target/`, `docs/history`, excluded dev crates, the root `skylinevice` package): unreferenced is not unused here, several are run by hand, and the audit marks their deletion as a user decision.
- Commented-out code: the audit found none.
- `unused_parens`, `unused_mut`, formatting, clippy items (C2, C3): reformatting, not removal.

Stale mentions: `docs/history/ps5-native-row179-nested-display-bank.md`, `ps5-native-row180-authored-geometry.md` and `ps5-native-row180-record-update-bindings.md` still name six removed functions (`acquire_nontransient`, `acquire_display_mips`, `row180_geometry`, `binning_constants`, `uint_fallback`, `record_table_update`). They are superseded round notes and were left as written.
