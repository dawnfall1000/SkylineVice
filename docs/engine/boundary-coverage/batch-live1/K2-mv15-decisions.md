# Brief K1/K2: MV-15 (range 81) native implementation, director decisions on contract K

Contract: `K-mv15-context-block.md` (same folder). Two workers, disjoint files.

## Decisions on the open items

- **BDAF820/822/824**: read them exactly as stock does and pass them through to the same fields stock feeds (state/raster selection per the contract); do not interpret beyond what the code at 036B7D81.. does. Log the values once.
- **Cull output word**: no CPU knowledge needed: the native cull compute writes `B423498` on the GPU and the draw consumes it with an indirect draw on the GPU (never read back on the frame path). Barrier COMPUTE_SHADER write -> DRAW_INDIRECT read. The `{4,0,0,0}` initial args are uploaded before the cull exactly as stock initializes them.
- **frameScalar (036BACB1)**: implement both sources with the stock branch condition; log the selected source once.
- **Blend key `[1,2,2,1,2,2,1,15]`**: decode with the existing blend-state decoder used for other engine `color_key` recipes (grep `color_key` in `crates/`); if none covers it, refuse that draw by name.
- **EventWrite(57) / GpuTimerBeginRegisterList (E3BF148)**: GPU timing queries; record nothing natively (as the existing `NativeStep::GpuTimerBegin`); the query slot publication the engine reads back, if any, is written with the stock "not available" value. Log once.
- **sub_27E91A0 (P7)**: if the contract cannot name its effect, call path or resources, it stays a named refusal of that step only; all other prelude steps still record.

## K1 (Senior): prelude + plan + pass list (`post/native_lighting/{select.rs,passes.rs}`, `sched/native_mainview/passlist.rs`, a new `post/native_lighting/horizon_lights.rs`)

Contract section 4 items 1-3 and section 2 P1-P11: the independent `horizon_prelude` gate; the LOD horizon-lights cull (DistantObjects `[CD29000]`, selector `[A9123B8]`, groups `ceil(B423420/64)`) and indirect draw (selector `[A9123B7]`, recipe `[B4234D8]`, `DcbIfDrawIndirectCount_Candidate` semantics on `B423498` -> `vkCmdDrawIndirect` from the GPU-written args, or `vkCmdDrawIndirectCount` if the contract shows a count buffer), reusing `startup_lod_lights_configs.rs` slot ids/recipes and the native lowering/route infrastructure used by other compute+graphics passes; re-home rows 276-283 and the 036BB5AD unbind to MV-15 between seq 251 and 252 with the three-cell gate.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/K1-horizon -b w/K1-horizon integ/live1`.

## K2 (Senior): im records (`crates/sv-frame/src/startup_unlit_boxes.rs`, a new native recorder under `post/native_lighting/`)

Contract section 3 and section 4 item 4: implement `UnlitBoxRecorder` for the live renderer; per record in stock order: query begin (nothing natively), `ResolveRetailTechniquePassAndRecipe(im effect [0BDAF828], selector 0x5C)` = pass 93 pipeline (reuse `startup_row180_unlit_warmup.rs` configs), the shape switch (09D2F714: 0 box BF00F30 inline, 1 BF00F38, 2 BF00F40, 3 BF00F28 via `sub_11DE310` + `SubmitDeferredLightingFullscreenHelper` small indexed meshes; meshes from `startup_row180_geometry.rs`), the draw, the camera-constant restore, query end. Shapes > 3: no draw (stock `ja 036B87A5`). Records bounded by `[0BDAF810]` capacity. K1 calls the recorder from the plan's On step; agree on the entry signature in the hand-off (`fn record_im_records(ctx, records) -> Result<...>`).

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/K2-imrecords -b w/K2-imrecords integ/live1`.

Rules for both: `docs/engine/boundary-coverage/WORKER-COMMON.md`; Vulkan per `.Vulkan-Encyclopedia`; read the real `cargo check --release -p skylinevice-arena-host --tests` (and `-p sv-frame --tests` for K2) exit code before reporting.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- native_lighting passlist` and `cargo test --release -p sv-frame --lib -- startup_unlit_boxes`, plus focused tests per item.
