# phase-job-2: boundary-coverage classification (read-only static map)

Chunk: 62 UNCOVERED edges, 38 distinct callees. Table: `phase-job-2.tsv`.
Counts: cpu-replay 25, existing-owner 7, new-owner 6, skip-logonce 0.

## Key findings

1. **25 of 38 callees need no cut.** They are game-core/CPU functions the census labelled "phase-job" only because they touch the renderer context. Every `[fs:0]-0x28` dereference in them is under `if (ctx)` (a `__readfsqword(0)-40` census shows only `+32 |= 0x10000000000` after a guard) or falls back to `RendererConfiguredOutputExtent`. The `sub_0` calls are profiler hooks gated by weak cells (`qword_A3E9CC0/CC8/CD0/D68`, `RetailPostCamera*WeakCell`, `ThirdFinishWeakCell`). [R] That the weak cells and `ctx` are null on our build is [I] from renderer-context.md ("no context exists"). Staged PE == stock converted PE inside all 25 (0 patched bytes). The converter already replaced `mov reg, fs:[0]` with `E9` shims (e.g. 036DD322, 0646C92B). Their title-visible stores are CPU globals or viewport/camera objects, so stock must keep running (AGENTS "let the game's code run"). Reclassify them in `boundary_coverage.py` as COVERED-BY-STOCK-GUARD instead of UNCOVERED.
   - **Group A, frame-constant / dirty-mask writers (11):** 02F67D50, 035A8B10, 035E2600, 03519030, 065597C0, 0395AD50, 06554720, 02611150, 0260EEA0, 02611960, 03954E50. They store `RetailFrameCameraBasisConstants`, `RetailFrameDirtyPhaseMasks` (C036A10..C036A38) and TLS-indexed bytes, and OR bit 40 into `ctx+32` and `[fs-1008]+32` when non-null. Stock reaches 03954E50 at startup (03954E50 <- 03950510 <- 06542BA0) and has passed it.
   - **Group B, viewport/camera object mirrors (12):** 036DD280, 036DD1C0, 0853E3E0, 0642FBE0, 064325E0, 064337A0, 02F98FD0, 0468DF30, 06720450, 0671D290, 06ABC670, 069966C0. They write the viewport object (`rdi+0x718..0x72F` rect/depth; `+0x200..+0x23F` derived vec4s) or the camera object. The ctx copy (`ctx+0x121E8`, `+74216/74232`, dirty bit 27 of `ctx+74672`) is skipped when ctx is null. **Consequence:** native readers (MainView `T0Op::ActivateViewport` and the camera publisher in `native_mainview/camera.rs`) must read the viewport/camera object, never ctx. Their renderer callees (`ActivateRetailCameraConstants`, `ActivateViewportCore`, `UpdatePreparedCamera`, `UpdateRendererForActiveCamera`, `ComputeDerivedCameraMatrices`) are separate edges for the camera chunk. The null-safety above covers only the inline mirror.
   - **Pure compute (2):** 06527AB0 (extent compare), 05E78140 (sqrt).
2. **Reached is mostly an indirect frontier.** Most callers are vtable/data-ref roots (`data ref 042BE63E` etc.) with no direct callers in the pseudo-C headers. I marked these [I] and give the closing fact per question below. Chains proven direct [R]:
   - 036DD280 <- 01959330 <- 01A1E520 FinishRetailRegularFrameAndRunCpuTail / 06F64750 RunRetailSchedulerFrameCallbackFirst (reached).
   - 05251F00 <- 031B6BA0 <- 0113C130 RenderRetailRegularCallback (reached).
   - 03954E50 <- 03950510 <- 06542BA0 (startup effects, reached).
   - 0406A280 <- 06F684C0 (scheduler callback record queued at 0627E027).
   - MainView rows: 2611960 (seq 28/71/101/119/133/191/197/231/307), 6456C60 (47/178), 820E130 (267/310), 6519E20 (46/52/233), 633B760 (268). These are in `native_mainview/passlist.rs`; rows without a registered pass are logged "unowned" and skipped (`job.rs:309`), so these bodies do not run today.
3. **Jobs outside JOB_TABLE.** Bodies 06454F20..06455BE0 (the 06455FF0 callers), 06344EB0/0634FFD0/06353EC0 and 063BFBD0 (RetailRenderPhaseDrawableJob) are vtable-stored phase jobs that are not among the 51 enqueue rows. The dispatcher returns `Route::Unowned` and skips them [I]. Their callees (06455FF0, 06345080, 06345A20, 06344070, 038B07D0, 02F67D50) are therefore not reached today, but become reached when a drawable-job owner appears.

## Worker tasks (disjoint files)

- **W1 – census reclassification (no runtime change).** Mark Groups A, B and the 2 pure-compute callees (25 callees) COVERED-BY-STOCK-GUARD; add a log-once on first ctx-null skip if wanted. File: `tools/census/boundary_coverage.py` (and census output).
- **W2 – MainView row replay (existing-owner/cpu-replay).** Pass modules for MV-07/08/09/10/14/16 call the null-safe stock functions 02611960, 2611150/260EEA0 (via 820E130 body) at their rows. The rows in `native_mainview/passlist.rs` carry the arguments. 06519E20 is a native S1 `declare` (op 131 on BF63DB8/BF63DC0, plus BF63D98/BF63DD0 when v3-64<=0x27, gated by BF5F4DC==1 && BF5F4DE&1). Files: `native_mainview/` pass module only.
- **W3 – state setter owner:** 0646C7E0 (handle-keyed render-state select) and 038B07D0 (default blend/depth preamble around 036CF190). Files: S3 bind/state owner in sv-frame plus one installer row. **Blocked on the open question for 036CF190** (below). Do 0646C7E0 first.
- **W4 – drawable draw-list job owner (S6-SCENE).** One owner registered in `JobRegistry` for the 063BFBD0 / 06344EB0 / 0634FFD0 / 06353EC0 family; it covers 06345080, 06345A20, 06344070 and 038B07D0, and uses job completion in place of 06455FF0. Files: new sv-prim or sv-frame job-owner module. No per-callee patches.
- **W5 – type 60 job owner (0645D930):** S6-SCENE row, a separate job from W4. Files: new job-owner module.
- **W6 – existing-owner follow-ups (touch installers, order-sensitive):**
  - 05251F00: `ui/attach_ps5_ui_composite.py`, `ui_context.py`. The 5 anchors at 5251F93, 52520A1, 5252171, 52521D5, 525227D are byte-checked by other installers, so an entry cut at 5251F00 (`55 48 89 e5 41`) must be installed after them or replace them.
  - 062EA5B0: `post/attach_ps5_row179_taa.py`.
  - 0406A280: `sched/attach_ps5_row180_subsurface_buffers.py`.
  - 063F4480: row180 rt/bvh installers (13 anchors).
  - 03180380 stays in `STOCK_JOBS`.
- 06455FF0: no work of its own. A job owner's completion replaces it. It does two title stores per job: `xmmword_AB1FA10[tid]=-1` and `[fs-2620]=0`.

## Open questions (each with the static fact that closes it)

1. Are the weak cells (`qword_A3E9CC0/CC8/CD0/D68`, `RetailPostCamera*WeakCell`, `ThirdFinishWeakCell`) zero at run time? Read their initializers and writers (grep stores in the ELF). If any is set non-zero, `sub_0` hooks run.
2. Is `[fs:0]-0x28` null in the title thread TLS after the converter shim? Read the TLS shim target (RVA 0FA2E13A region) and the ctx slot initialization. A dummy non-null ctx would defeat the null-safety of Groups A and B.
3. Do other game-core readers consume `RetailFrameDirtyPhaseMasks` / `RetailFrameCameraBasisConstants`? If only renderer code reads them (`FlushRenderPhaseFrameConstants`, CN-D), Group A could be `skip` once the native frame-constants owner exists. Check xrefs on C036A10..C036A38 and on RetailFrameCameraBasisConstants.
4. What does 036CF190 do (draw submit or PSO lookup)? It has only 036CECB0 and 038B07D0 as callers. Read the body (hash chain on `a2+16`, `a1+54`).
5. Are 06344EB0, 0634FFD0, 06353EC0, 063BFBD0 and the 06454F20-family run by the render job worker, and through which enqueue sites? Find the data refs / `BuildDrawList` stores to these VAs (rec+8 stores) to confirm Unowned dispatch.
6. 0646C7E0 semantics: what is table `BED2000` (80-byte entries, key a1) and `word_BED1F30`? Check the writers of BED2000 and the consumers of `ctx+0x1221E` (draw-state id).
7. 02611150, 0260EEA0 and 02611960: confirm that after the MV owner skips these rows nothing else reads their stores. Same check as question 3.

## Caveats

- Field-level title-store lists for Groups A and B are summarized, not enumerated. Row confidence is "medium" or lower where marked.
- No runtime check was made. The only patch-state evidence is the byte diff (staged vs `ps5-boot-current`) over each callee's own body. Anchors found there are data-read redirections, not ctx cuts.
- Callee-internal renderer edges (Activate*/Update*/Select*Targets/RecordResourceAccessBookkeeping etc.) are separate rows in other chunks. "Null-safe" here is claimed only for the inlined code of each listed callee.
