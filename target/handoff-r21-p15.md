# r21-p15 handoff (16 unmapped producer sites)

Branch restructure/r21-p15 (worktree D:/SkylineVice-wt/r21-p15). No test/boot/GPU run (user order); only offline Python byte check ran.

## Finding
The 16 sites are all call sites (or one function body, 0411B0F0) whose callee is an already-named primitive; "unmapped" = worklist could not group them. Attribution, sink and base coverage for each: `target/census/p15-census-rows.tsv` (rows joinable by producer_va). Summary:
- Stale (already native/guarded on base): 019886BF, 01A1B334, 038BC83D, 06F65253, 0113D221 (composite), 01A1E581 (classifier), 08522162/08522217 (inside legacy flip owner 08521F70, INT41-guarded, unreachable natively), 01A21276 (callee 0008DF30 lowered by reader_draws), 01A1B475 (ui_texture MAP arm; converter/mip/compressed arms stay stock).
- CPU-only harmless: 01A1E524 (01203FF0), 0411B0F0 (not a call; latency predicate).
- **Still uncovered menu-UI primitives (not built; admission deliberately closed by earlier packages, see handoff-ui-batches-2 / ui-restore-4):** 0051563F->02FE2440 PackRetailUiMeshBatchIntoCache; 01A2043B->01A238B0 ApplyRetailUiMaterialSelection; 01A204F2->01A22D20 PrepareRetailUiTextureBinding. attach_ps5_ui_batches is windows-only and attach_ps5_sf_publish is a tap that always replays stock. Native Rust halves exist (startup_ui_mesh/material/draw) but require closing the cache publication + post-draw continuation first; needs boot evidence. This is the next cut.
- **Built:** 06F70B41 (+ its four sibling windows) - third copy of the regular frame-finish tail in scheduler callback 06F705E0 (registered at 064FE708; first sampled 182.5 s, world-load start, not the menu). New `tools/title-startup/installers/frame/attach_ps5_third_finish.py`: 5 byte-checked thunks (weak-hook guard 06F70AD2, mode 06F70AF5, cleanup classifiers 06F70B22/2E, finish 06F70B41) cloned from the 01A1E5xx siblings, reusing the existing exports (no new export; arena DLL export list unchanged). Same globals/callees verified against the ELF. Owners refuse (INT41) without regular admission, so the arm is a focused stop instead of the stock legacy-timer UD2 at 01A1DA0F; whether admission ever holds for this callback is unproven.

## Owner API
No new export. Reuses skylinevice_guard_agcdirect_wrapper/_cleanup, skylinevice_set_regular_finish_mode, skylinevice_finish_and_present_regular_frame. Lock audit: no new owner, no new locks.

## Integration lines (shared file attach_ps5_arena.py, NOT edited here)
- import (near line 178): `from installers.frame.attach_ps5_third_finish import install_third_finish`
- call right after `install_prim_agcdirect(...)` (~line 4642): `install_third_finish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)`

## Tests (parent to run; I ran only #1, pure Python)
1. `py -3.12 -I tools/title-startup/tests/frame/test_ps5_third_finish.py D:/SkylineVice/_decomp/ps5-retail/eboot.elf` -> printed `ok: 5 windows match ELF; ...; 1914 thunk bytes` (ran, passed).
2. After integration: staged-PE byte check of the five windows (PE RVA = ELF+0x10000) with the existing arena installer test/staging step; then existing frame tests `tests/frame/test_ps5_frame_completion.py` and arena-lib `cargo test -p skylinevice-arena-host` per your usual command (not run by me).
No Rust changed, so no cargo build was needed.

## IDA queue
`target/ida-queue-r21-p15.json` (8 names; canonical DB untouched).

## Other packages
- p8/p9: 08522162->08521C10 (pacing timestamp) and 08522217->000B44E0 are only reachable inside legacy 08521F70; native finish must cover timestamp/submit semantic (p9).
- p16: 06F705E0 and 08BD10E0@08BD23BE row dispatch should appear in menu-path-tree (callback registered at 064FE708).

## Next cut
Close the UI cache publication (02FE2440 miss path ticket) and post-draw continuation, then replace 02FE2440 / 01A238B0 / 01A22D20 as one UI-batch owner behind the sf_publish taps (needs a focused boot).
