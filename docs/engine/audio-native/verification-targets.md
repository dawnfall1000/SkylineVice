# Configured audio-removal verification target matrix

Companion to [the consolidated report](verification.md) and [machine results](verification-results.json). Combined runtime revision: `6242b5df621103a8a70121a9c0883abfcd5aeb53`. `P/F/I` means passed/failed/ignored, not all tests passed. Parent evidence is inherited only where source identity was verified; full commands/logs are in the nested build artifact. Final root default-feature reruns and second-empty-target combined builds were not performed (BQ-07).

## Root Cargo — 20 packages / 66 declared targets

All rows built in Debug and Release with `--workspace --all-targets --all-features`. Test columns are actual final `--workspace --all-features --no-fail-fast` results. Build scripts are not tests; examples were build-only; zero-test and ignored-only targets are not behavioral passes. Source-path and exact executable filenames/counts are in JSON. Feature surface: `sv-vkcore/test-support`, `sv-input-remap/c-abi`, `sv-prim/fixture-support`, `sv-shader/{fxdb,toolkit}`.

| Package / target | Kind | Build D/R | Debug tests (P/F/I) | Release tests (P/F/I) | Issue |
|---|---|---|---|---|---|
| `skylinevice-arena-host` / `skylinevice_arena` | cdylib | PASS/PASS | PASS (568/0/30) | PASS (568/0/30) | BQ-06 |
| `skylinevice-arena-host` / `row180_named_scope_fixture` | test | PASS/PASS | PASS (4/0/0) | PASS (4/0/0) | — |
| `skylinevice-arena-host` / `startup_menu_providers_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_prim_misc_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_reader_chokes_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_reader_draws_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_reader_pipelines_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_row180_c08_post_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_state_flush_fixture` | test | PASS/PASS | PASS (7/0/0) | PASS (7/0/0) | — |
| `skylinevice-arena-host` / `startup_state_registry_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_toolkit_ops_fixture` | test | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-arena-host` / `startup_upscale_fixture` | test | PASS/PASS | PASS (2/0/0) | PASS (2/0/0) | — |
| `skylinevice-color-picker` / `skylinevice_color_picker` | lib | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-color-picker` / `gpu_fixture` | test | PASS/PASS | IGNORED_ONLY (0/0/2) | IGNORED_ONLY (0/0/2) | BQ-06 |
| `skylinevice-color-picker` / `reference_vs_isa` | test | PASS/PASS | PASS (1/0/0) | PASS (1/0/0) | — |
| `skylinevice-native-streaming` / `skylinevice_native_streaming` | lib | PASS/PASS | PASS (2/0/0) | PASS (2/0/0) | — |
| `skylinevice-native-streaming` / `stream_replay` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `skylinevice-render-capture` / `skylinevice_render_capture` | lib | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-audio` / `sv_audio` | lib | PASS/PASS | PASS (104/0/3) | PASS (104/0/3) | BQ-06 |
| `sv-audio` / `device_regression` | test | PASS/PASS | IGNORED_ONLY (0/0/1) | IGNORED_ONLY (0/0/1) | BQ-06 |
| `sv-audio` / `device_routes` | test | PASS/PASS | IGNORED_ONLY (0/0/1) | IGNORED_ONLY (0/0/1) | BQ-06 |
| `sv-av` / `sv_av` | rlib | PASS/PASS | PASS (4/0/1) | PASS (4/0/1) | BQ-06 |
| `sv-core` / `sv_core` | rlib | PASS/PASS | PASS (14/0/0) | PASS (14/0/0) | — |
| `sv-pkgfs` / `sv_pkgfs` | rlib,cdylib | PASS/PASS | PASS (22/0/0) | PASS (22/0/0) | — |
| `sv-pkgfs` / `pkgfs` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-effects` / `sv_effects` | rlib | PASS/PASS | PASS (21/0/1) | PASS (21/0/1) | BQ-06 |
| `sv-effects` / `r43_j3_effect_readiness` | example | PASS/PASS | NOT_RUN_BUILD_ONLY | NOT_RUN_BUILD_ONLY | BQ-06 |
| `sv-effects` / `r45_l1_fxdb_census` | example | PASS/PASS | NOT_RUN_BUILD_ONLY | NOT_RUN_BUILD_ONLY | BQ-06 |
| `sv-effects` / `r63_effect_techniques` | example | PASS/PASS | NOT_RUN_BUILD_ONLY | NOT_RUN_BUILD_ONLY | BQ-06 |
| `sv-effects` / `color_picker` | test | PASS/PASS | IGNORED_ONLY (0/0/1) | IGNORED_ONLY (0/0/1) | BQ-06 |
| `sv-effects` / `color_picker_dump` | test | PASS/PASS | IGNORED_ONLY (0/0/1) | IGNORED_ONLY (0/0/1) | BQ-06 |
| `sv-frame` / `sv_frame` | lib | PASS/PASS | PASS (76/0/0) | PASS (76/0/0) | — |
| `sv-vkcore` / `sv_vkcore` | rlib | PASS/PASS | PASS (11/0/0) | PASS (11/0/0) | — |
| `sv-vkcore` / `vk_formats` | test | PASS/PASS | PASS (5/0/1) | PASS (5/0/1) | BQ-06 |
| `sv-vkcore` / `vk_formats_fallback` | test | PASS/PASS | IGNORED_ONLY (0/0/3) | IGNORED_ONLY (0/0/3) | BQ-06 |
| `sv-vkcore` / `vk_formats_usage_probe` | test | PASS/PASS | IGNORED_ONLY (0/0/1) | IGNORED_ONLY (0/0/1) | BQ-06 |
| `sv-input` / `sv_input` | lib | PASS/PASS | PASS (11/0/0) | PASS (11/0/0) | — |
| `sv-input-remap` / `sv_input_remap` | rlib | PASS/PASS | PASS (28/0/0) | PASS (28/0/0) | — |
| `sv-prim` / `sv_prim` | lib | PASS/PASS | PASS (153/0/2) | PASS (153/0/2) | BQ-06 |
| `sv-stream-bridge` / `sv_stream_bridge` | rlib | PASS/PASS | PASS (26/0/3) | PASS (26/0/3) | BQ-06 |
| `sv-stream-bridge` / `startup_surface_layout_fixture` | test | PASS/PASS | FAIL (1/1/0) | FAIL (1/1/0) | BQ-01 |
| `sv-stream-bridge` / `txd_surface_cpu_lock` | test | PASS/PASS | PASS (2/0/0) | PASS (2/0/0) | — |
| `sv-stream-bridge` / `txd_tile_oracle` | test | PASS/PASS | PASS (5/0/0) | PASS (5/0/0) | — |
| `sv-quality` / `sv_quality` | rlib | PASS/PASS | PASS (28/0/0) | PASS (28/0/0) | — |
| `sv-shader` / `sv_shader` | rlib | PASS/PASS | PASS (172/0/1) | PASS (172/0/1) | BQ-06 |
| `sv-shader` / `disasm` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `dump_prog` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `exec_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `io_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `lower_all` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `menu_pass_io` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `mesh_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `ngg_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `pk16_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `reflect_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `sga_code` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-shader` / `title_mesh_probe` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `ps5-shader-input` / `ps5_shader_input` | lib | PASS/PASS | PASS (9/0/0) | PASS (9/0/0) | — |
| `ps5-shader-input` / `ps5-shader-input` | bin | PASS/PASS | ZERO_TESTS (0/0/0) | ZERO_TESTS (0/0/0) | BQ-06 |
| `sv-rt` / `sv_rt` | rlib | PASS/PASS | PASS (17/0/1) | PASS (17/0/1) | BQ-06 |
| `sv-rt` / `startup_rt_sr_lower_fixture` | test | PASS/PASS | SKIPPED_MISSING_INPUT | SKIPPED_MISSING_INPUT | BQ-06 |
| `sv-rt` / `startup_rt_trace_fixture` | test | PASS/PASS | PASS_FIXTURE | PASS_FIXTURE | — |
| `sv-rt` / `startup_rt_trace_srt_fixture` | test | PASS/PASS | PASS (7/0/0) | PASS (7/0/0) | — |
| `skylinevice` / `skylinevice` | lib | PASS/PASS | PASS (8/0/0) | PASS (8/0/0) | — |
| `skylinevice` / `skylinevice` | bin | PASS/PASS | PASS (1/0/0) | PASS (1/0/0) | — |
| `skylinevice` / `build-script-build` | custom-build | PASS/PASS | BUILD_SCRIPT_NOT_A_TEST | BUILD_SCRIPT_NOT_A_TEST | — |

`startup_rt_sr_lower_fixture` prints `SKIP: no local program dump ... (set SR_PROGRAM_DIR)` in both profiles despite exit zero. `startup_rt_trace_fixture` prints `FIXTURE PASS` in both profiles. These custom-main results are **additional to** the 79 printed libtest/doc-test summaries. The full default suite retains **56 ignored cases**, listed individually in `evidence/ignored-tests.txt`; explicitly run audio cases remain separate records, not subtracted from that default count.

## Doc-test targets (19)

| Doc target | Debug (P/F/I) | Release (P/F/I) | Coverage |
|---|---|---|---|
| `ps5_shader_input` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `skylinevice` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `skylinevice_color_picker` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `skylinevice_native_streaming` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `skylinevice_render_capture` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_audio` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_av` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_core` | 0/0/1 | 0/0/1 | IGNORED_ONLY — BQ-06 |
| `sv_effects` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_frame` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_input` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_input_remap` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_pkgfs` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_prim` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_quality` | 0/0/2 | 0/0/2 | IGNORED_ONLY — BQ-06 |
| `sv_rt` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_shader` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_stream_bridge` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |
| `sv_vkcore` | 0/0/0 | 0/0/0 | ZERO_TESTS — BQ-06 |

## C++ configured executables — inherited, unchanged source

All 54 test executables build in native Release, native Debug and upstream-style IPO Release. These are source-identical parent results, not new combined-commit executions. Runtime columns aggregate associated CTest cases **and** direct unregistered-fixture runs; a binary can have multiple CTest cases. `FAIL` is an observed assertion/exception/test failure, not unsupported coverage. `TIMEOUT` remains a failure to verify. Exact per-case statuses follow.

| Target | Build (all 3) | Release runtime | Debug runtime | IPO Release runtime | Issue |
|---|---|---|---|---|---|
| `agc_tests` | PASS inherited | PASS | PASS | PASS | — |
| `archive_file_tests` | PASS inherited | PASS | PASS | PASS | — |
| `bit_array_tests` | PASS inherited | PASS | PASS | PASS | — |
| `build_flags_tests` | PASS inherited | PASS | PASS | PASS | — |
| `ces_tests` | PASS inherited | PASS | PASS | PASS | — |
| `common_tests` | PASS inherited | FAIL | FAIL | FAIL | BQ-02 |
| `controller_settings_tests` | PASS inherited | PASS | PASS | PASS | — |
| `dlss_tests` | PASS inherited | PASS | PASS | PASS | — |
| `event_queue_lifetime_tests` | PASS inherited | PASS | PASS | PASS | — |
| `font_tests` | PASS inherited | PASS | PASS | PASS | — |
| `fsr_tests` | PASS inherited | PASS | PASS | PASS | — |
| `gpu_blit_shader_tests` | PASS inherited | PASS | PASS | PASS | — |
| `host_input_tests` | PASS inherited | PASS | PASS | PASS | — |
| `http_uri_parse_tests` | PASS inherited | PASS | PASS | PASS | — |
| `image_page_table_tests` | PASS inherited | PASS | PASS | PASS | — |
| `ime_dialog_tests` | PASS inherited | PASS | PASS | PASS | — |
| `jpeg_dec_tests` | PASS inherited | PASS | PASS | PASS | — |
| `jpeg_enc_tests` | PASS inherited | PASS | PASS | PASS | — |
| `kernel_event_flag_tests` | PASS inherited | PASS | PASS | PASS | — |
| `kernel_file_system_tests` | PASS inherited | FAIL | FAIL | FAIL | BQ-02 |
| `kernel_module_info_tests` | PASS inherited | PASS | PASS | PASS | — |
| `kernel_thread_tests` | PASS inherited | PASS | PASS | PASS | — |
| `launcher_cheat_tests` | PASS inherited | PASS | PASS | PASS | — |
| `launcher_game_views_tests` | PASS inherited | TIMEOUT | TIMEOUT | TIMEOUT | BQ-03 |
| `lru_cache_tests` | PASS inherited | PASS | PASS | PASS | — |
| `memory_tracker_tests` | PASS inherited | PASS | PASS | PASS | — |
| `movrel_pruning_tests` | PASS inherited | PASS | PASS | PASS | — |
| `net_resolver_tests` | PASS inherited | PASS | PASS | PASS | — |
| `occlusion_queries_tests` | PASS inherited | PASS | PASS | PASS | — |
| `page_manager_tests` | PASS inherited | PASS | PASS | PASS | — |
| `playgo_tests` | PASS inherited | PASS | PASS | PASS | — |
| `png_enc_tests` | PASS inherited | PASS | PASS | PASS | — |
| `psml_tests` | PASS inherited | PASS | PASS | PASS | — |
| `resource_materialization_tests` | PASS inherited | PASS | PASS | PASS | — |
| `resource_tracking_tests` | PASS inherited | PASS | PASS | PASS | — |
| `rtc_tests` | PASS inherited | PASS | PASS | PASS | — |
| `save_data_dialog_tests` | PASS inherited | PASS | PASS | PASS | — |
| `save_data_memory_tests` | PASS inherited | PASS | PASS | PASS | — |
| `scalar_provenance_tests` | PASS inherited | PASS | PASS | PASS | — |
| `shader_cfg_tests` | PASS inherited | FAIL | FAIL | FAIL | BQ-02 |
| `shader_recompiler_compute_tests` | PASS inherited | PASS | FAIL | PASS | BQ-02 |
| `shader_structurize_tests` | PASS inherited | PASS | PASS | PASS | — |
| `shader_vertex_metadata_tests` | PASS inherited | PASS | PASS | PASS | — |
| `slot_vector_tests` | PASS inherited | PASS | PASS | PASS | — |
| `splash_animation_tests` | PASS inherited | PASS | PASS | PASS | — |
| `svtrace_probe_tests` | PASS inherited | PASS | PASS | PASS | — |
| `svtrace_tests` | PASS inherited | PASS | PASS | PASS | — |
| `sync_on_address_tests` | PASS inherited | PASS | PASS | PASS | — |
| `trophy_system_tests` | PASS inherited | PASS | PASS | PASS | — |
| `user_service_tests` | PASS inherited | FAIL | FAIL | FAIL | BQ-02 |
| `vdecsw_tests` | PASS inherited | FAIL | FAIL | FAIL | BQ-02 |
| `video_dec2_tests` | PASS inherited | PASS | PASS | PASS | — |
| `virtual_memory_allocation_tests` | PASS inherited | PASS | FAIL | PASS | BQ-02 |
| `vr_tracker2_tests` | PASS inherited | PASS | PASS | PASS | — |

`kyty_emulator` and Qt `launcher` also compile/link/deploy/install in all three configurations. Emulator CLI-only CTest is not normal title playback. Launcher cheat fixture passes; game-view fixture times out. `kyty_tests` is an aggregate, not a 55th test executable.

## Every configured CTest case (79)

Evidence: build artifact `ctest-final-revision-release.xml`, `ctest-final-debug.xml`, `ctest-generous-ci-release.xml`. All use a 180-second per-case deadline; **0 NOT_RUN**.

| Case | Executable | Release | Debug | IPO Release | Issue |
|---|---|---|---|---|---|
| `archive_file` | `archive_file_tests` | PASS | PASS | PASS | — |
| `bit_array` | `bit_array_tests` | PASS | PASS | PASS | — |
| `buffer_cache_dirty_gc` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `buffer_cache_ranges` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `build_flags` | `build_flags_tests` | PASS | PASS | PASS | — |
| `ces` | `ces_tests` | PASS | PASS | PASS | — |
| `color_render_target_1d` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `command_scheduler_timeline` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `common` | `common_tests` | FAIL | FAIL | FAIL | BQ-02 |
| `compute_meta_clear_classification` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `controller_settings` | `controller_settings_tests` | PASS | PASS | PASS | — |
| `depth_bits` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `device_creation` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `emulator_present_mode_cli` | `kyty_emulator` | PASS | PASS | PASS | — |
| `emulator_present_mode_invalid` | `kyty_emulator` | PASS | PASS | PASS | — |
| `emulator_user_name_cli` | `kyty_emulator` | PASS | PASS | PASS | — |
| `emulator_user_name_too_long` | `kyty_emulator` | PASS | PASS | PASS | — |
| `event_queue_lifetime` | `event_queue_lifetime_tests` | PASS | PASS | PASS | — |
| `gpu_command_lane` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `gpu_tiler` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `graphics_draw_offsets` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `graphics_pipeline_rasterization` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `guest_red_zone_patcher` | `virtual_memory_allocation_tests` | PASS | PASS | PASS | — |
| `host_image_allocation` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `host_input` | `host_input_tests` | PASS | PASS | PASS | — |
| `http_uri_parse` | `http_uri_parse_tests` | PASS | PASS | PASS | — |
| `image_page_table` | `image_page_table_tests` | PASS | PASS | PASS | — |
| `image_transfer_layout` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `ime_dialog` | `ime_dialog_tests` | PASS | PASS | PASS | — |
| `jpeg_dec` | `jpeg_dec_tests` | PASS | PASS | PASS | — |
| `jpeg_enc` | `jpeg_enc_tests` | PASS | PASS | PASS | — |
| `kernel_file_system` | `kernel_file_system_tests` | FAIL | FAIL | FAIL | BQ-02 |
| `lru_cache` | `lru_cache_tests` | PASS | PASS | PASS | — |
| `memory_tracker` | `memory_tracker_tests` | PASS | PASS | PASS | — |
| `msaa_storage` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `occlusion_queries` | `occlusion_queries_tests` | PASS | PASS | PASS | — |
| `page_manager` | `page_manager_tests` | PASS | PASS | PASS | — |
| `playgo` | `playgo_tests` | PASS | PASS | PASS | — |
| `pm4_context_state` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `pm4_flip` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `png_enc` | `png_enc_tests` | PASS | PASS | PASS | — |
| `psml` | `psml_tests` | PASS | PASS | PASS | — |
| `pssr` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `resource_materialization` | `resource_materialization_tests` | PASS | PASS | PASS | — |
| `resource_tracking` | `resource_tracking_tests` | PASS | PASS | PASS | — |
| `rtc` | `rtc_tests` | PASS | PASS | PASS | — |
| `save_data_dialog` | `save_data_dialog_tests` | PASS | PASS | PASS | — |
| `save_data_memory` | `save_data_memory_tests` | PASS | PASS | PASS | — |
| `scalar_provenance` | `scalar_provenance_tests` | PASS | PASS | PASS | — |
| `shader_cfg` | `shader_cfg_tests` | FAIL | FAIL | FAIL | BQ-02 |
| `shader_recompiler_alignbyte` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_compute` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `shader_recompiler_float_min_max` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_integer16_ternary` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_mad_u16` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_mul_hi24` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_quadmask` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_relaxed_float` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_tessellation` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_recompiler_vop3_conversions` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `shader_vertex_metadata` | `shader_vertex_metadata_tests` | PASS | PASS | PASS | — |
| `srgb_texture` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `stream_buffer_ring` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `svtrace_probe_tests` | `svtrace_probe_tests` | PASS | PASS | PASS | — |
| `sync_on_address` | `sync_on_address_tests` | PASS | PASS | PASS | — |
| `texture_cache_depth_readback` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `texture_cache_htile_clear` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `texture_cache_image_overlap` | `shader_recompiler_compute_tests` | PASS | FAIL | PASS | BQ-02 |
| `texture_cache_image_views` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `texture_cache_layered_image` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `texture_cache_storage_sampled` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `trinity_mode` | `virtual_memory_allocation_tests` | PASS | PASS | PASS | — |
| `trophy_system` | `trophy_system_tests` | PASS | PASS | PASS | — |
| `user_service` | `user_service_tests` | FAIL | FAIL | FAIL | BQ-02 |
| `vdecsw` | `vdecsw_tests` | FAIL | FAIL | FAIL | BQ-02 |
| `video_out_flip_rate` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `video_out_hdr10_to_sdr` | `shader_recompiler_compute_tests` | PASS | PASS | PASS | — |
| `virtual_memory_allocation` | `virtual_memory_allocation_tests` | PASS | FAIL | PASS | BQ-02 |
| `vr_tracker2` | `vr_tracker2_tests` | PASS | PASS | PASS | — |

## Eight standalone manifests (both profiles)

Every declared library/binary/test below built and its default test commands succeeded at the parent revision. Zero-test commands are **not behavioral passes**; BVH ignored cases remain untested. Exact command IDs and per-profile summaries are in the consolidated JSON.

| Manifest | Declared targets | Debug/Release build | Tests per profile (P/F/I) | Coverage / issue |
|---|---|---|---|---|
| `crates/skylinevice-bvh-convert/Cargo.toml` | `bvh_convert`, `bvh-convert`, `bvh4_raster_join` | PASS inherited | 4/0/2 | Ignored cases — BQ-06 |
| `crates/overlay-fixture/Cargo.toml` | `skylinevice_overlay_fixture`, `skylinevice-overlay-fixture`, `controls_headless`, `stub_title_overlay` | PASS inherited | 9/0/0 | PASS bounded tests |
| `crates/ps5-wave-lowering/Cargo.toml` | `ps5-wave-lowering-probe` | PASS inherited | 0/0/0 | ZERO_TESTS — BQ-06 |
| `crates/sdk-fingerprints/Cargo.toml` | `sdk-fingerprints` | PASS inherited | 2/0/0 | PASS bounded tests |
| `crates/sdk-index/Cargo.toml` | `scarlett-sdk-index` | PASS inherited | 0/0/0 | ZERO_TESTS — BQ-06 |
| `crates/sv-elfmap/Cargo.toml` | `sv_elfmap`, `elfmap` | PASS inherited | 0/0/0 | ZERO_TESTS — BQ-06 |
| `crates/sv-awc/Cargo.toml` | `sv_awc`, `sv-awc-probe` | PASS inherited | 0/0/0 | ZERO_TESTS — BQ-06 |
| `tools/census/r43_j2/ripscan/Cargo.toml` | `ripscan` | PASS inherited | 0/0/0 | ZERO_TESTS — BQ-06 |

## Other configured surfaces / exact historical AV commands

| Surface | Status | Evidence / issue |
|---|---|---|
| Windows local native/IPO + Qt install | PASS inherited | Parent build report and complete configured-target build logs; not hosted CI |
| Windows hosted windows-2025 CI image | NOT_RUN | Local approximation only; BQ-04 |
| macOS macos-15 / Xcode26 / Qt6.10.3 / IPO / signing/package | BLOCKED_NOT_RUN | No runner/SDK; BQ-04 |
| Linux Ubuntu24.04 / LLVM23 / Qt6.10.3 / IPO / install/package | BLOCKED_NOT_RUN | Docker engine unavailable; appliance WSL is not Ubuntu runner; BQ-04 |
| Site npm ci --ignore-scripts | PASS inherited | community-site identical Git tree |
| Site npm run check | PASS inherited | Generated-data check |
| Site npm run build | PASS inherited | TypeScript/Vite; no test script |
| `display-producer` | FAIL inherited input/preflight gap | `py -3.12 -B tools/title-startup/tests/av/test_ps5_display_output.py`; BQ-05 |
| `legacy-av-adapter` | FAIL inherited input/preflight gap | `py -3.12 -B tools/title-startup/tests/av/test_ps5_audioout_adapter.py`; BQ-05 |
| `legacy-av-opus` | FAIL inherited input/preflight gap | `py -3.12 -B tools/title-startup/tests/av/test_ps5_ajm_opus_split.py`; BQ-05 |
| `menu-provider-preflight` | FAIL inherited input/preflight gap | `py -3.12 -B tools/title-startup/tests/av/test_ps5_menu_providers.py --no-gpu`; BQ-05 |
| New native boundary / migration / removal / vendor checks | PASS rerun | `source/{boundary,migration,removal,vendor}.log` |
| Actual title audio / acoustic / hardware / arbitrary supported-rate domain | NOT_RUN / PARTIAL / UNSUPPORTED as itemized | See S01..S20, AR-01..05; never inferred from build or queue success |
