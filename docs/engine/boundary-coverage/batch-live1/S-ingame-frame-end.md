# S: in-game frame end and presentation contract (static map)

Read-only static map for boot `live1l` (log `target/ps5-kyty-live1l.log.err`, native tree `G:/sv-wt/integ`, branch `integ/live1` head `42d334e2c`). No code was changed and no boot was run. ELF VAs, PE RVA = VA + 0x10000. Tags: **[R]** read from Hex-Rays (`target/pseudoc`), ELF disassembly, the log or Rust source. **[I]** inference. **OPEN** needs a runtime probe.

## 0. Conclusions

1. **The third path is not the regular wrapper path, and it was never meant to carry regular UI state.** `06F705E0` (job type 64, last job of a world frame) contains no scene, post or UI drawing. Its tail is a verbatim copy of the regular wrapper tail (`01A1E520`). The in-game scene, post chain, Scaleform/HUD and final composite are recorded earlier in the same frame by jobs 1, 11, 13, 14, 15, 30 and 16. UI and the post chain are in **job type 30** (`02DA4F60` thunk -> `02DA4F70`), not in a regular callback [R]. The refusal `missing regular UI state` is the expected result of cloning the regular finish owners onto this path.
2. **`0xBB` and `0xC0` are legacy command-range ids, not a separate "mode" concept.** `0xBB` = 187 is the range the regular callback switches to at `0113C9EA` (`011F5120(ctx,187)`), `0xC0` = 192 is the range of job 64 (`06F70AF5`: `011F5120(ctx,192)`). The native mode word mirrors the last `SwitchRetailLegacyCommandRange` argument. In a world frame the frame-graph job scope already owns range selection (log: `SwitchRetailLegacyCommandRange outside a native render job ... no-op`). There is no `0xBB` step and no regular UI prepass in a world frame [R].
3. **The PO-01..PO-28 silence has three independent causes** (section 4): the only caller that reaches `03837D00` in a world frame is job 30, which the dispatcher skipped because the queued function VA is a 6-byte thunk that is not in the job table; the post owner claims only the regular callback caller (`0113D6E6`); and `SKYLINEVICE_NATIVE_POST` was unset, so the thunk returns "stock" before evaluating anything.
4. **Unowned job skip list has a common cause for 3 of the 6.** Records for types 30, 11, 13 carry the thunk VA (`02DA4F60`, `03256CA0`, `02E51B00`, each a `jmp +0x10`), while `JOB_TABLE` is keyed by body VA (`02DA4F70`, `03256CB0`, `02E51B10`) (`job_table.rs:84`, `find(|row| row.job_fn == job_fn)`). Type 1 works only because the dispatcher is registered by queue entry `0369E580`. Types 14/15/16 are queued with the body VA and resolve (they are still "unowned" because no native body exists).

## 1. Stock sequence of an in-game frame

### 1.1 Producers (update thread, one world frame)

| step | VA | what | evidence |
|---|---|---|---|
| a | `0627DFA0` SchedulerRegistryLoop | sets queue state 2; enqueues **job 62** `06F684C0` (flags `0x3E00000000`) and **job 32** `011F50E0` SwitchRangeAndResetRetailCameraBindings (`0x2000000000`); then for each active phase object (`+1875==1`, `+1873==0`, vslot `0x68` IsActive) calls vslot `0x78` PreBuild, `0x80`, `0x70` BuildDrawList (= job enqueue, "vslot 14") | [R] pseudoc |
| b | phase vslot 14 enqueuers | type 1 `01912260` (->`0369E580`->`0369E590`), 11/13/14 `01917080`, 15 `01911FC0`, 16 `01911D20`, **30 `01916C90`** (record `{dep=v5, fn=02DA4F60, arg=phase, flags=0x1E00000000}`; `v5` = camera block +0x20 of an earlier view or 0) | [R] job_table.tsv, `01916C90.c` |
| c | `064FE420` PublishRetailSchedulerCallbackThird | rotates geometry class replicas, drains `C354748` credit, enqueues **job 64** `06F705E0` (flags `0x4000000000`, last), then if `byte E3BDD40 == 1` calls `ApplyRetailQueuedRenderCallbackRecord(1)` | [R] `064FE420.c` |

### 1.2 Consumer order (render-job worker `08BD10E0`, ring FIFO)

Observed execution order after the main view in `live1l` (log lines 12953-12961) [R]: **1 (0369E590) -> 11 -> 13 -> 14 -> 15 -> 30 -> 16 -> 64**. Type 62 ran first (line 12311), jobs 17..82, 21/48/27/42/40/46/47 in between (log-once skip lines, so only their first appearance is ordered). GPU order is the command-range index, not job order (S5 spec section 1.1).

| order | job | function (job body) | ranges | produces |
|---|---|---|---|---|
| first | 62 | `06F684C0` RunHairKeyBankTransferCallback | 0 | world frame begin: `RunInitialFrameSetup` at `06F684EA` (native: `skylinevice_begin_startup_frame`, non-admitted begin, `startup_output.rs:5103`) |
| ... | 1 | `0369E590` MainViewRenderPhase_ExecuteJob | 62-83 | shadows consumed, deferred lighting, weathering, water, RT: the scene HDR colour/depth (published scene attachments `[0BF1A5C0]` etc.) |
| | 11 / 13 / 14 | `03256CB0`, `02E51B10`, `0120B340` | 88-111 / 112 / 112,122,124,126 | first-person weapon family, drawn into the scene targets before post |
| | 15 | `011F5B30` RunRetailSecondaryTemporalReconstruction | 135 | secondary view: `03837D00(view = *(phase+8))` at `011F5D78`, then it is a separate view (not the main post) |
| | **30** | `02DA4F70` RecordRetailOrderedUiCompositePass_Phase30Job | 137..174 (inside `03837D00`), 178, 183 | **post chain PO-01..28 -> output colour target; ordered UI / Scaleform; final composite** (1.3) |
| | 16 | `011F5720` DispatchRetailSecondaryFrameCompanionWork | 191 | companion compute for the secondary output; only when `RendererConfiguredSecondaryOutputEnable==1` and `byte BF0E1CE[..]==1` |
| last | 64 | `06F705E0` | 192 | frame end: copy, camera, range 192, cleanup, `FinishRetailFrameEnd` -> flip |

### 1.3 What job 30 does (`02DA4F70`, 2501 lines) [R]

1. Entry: label write `CbReleaseMem` (frame-progress marker), `BeginRenderPhaseJob(a1,30,1)`.
2. `if (*(a1+5588) & 1)`: `BindRenderPhaseDefaultState(a1+3744)`, `CDC68D0[...] = TemporalReconstructionInputReference08`, and `if (*(a1+5588) & 2)` -> **`RenderFrameWithTemporalReconstruction(*(u32*)(a1+8))` at `02DA50E4`** (return address `02DA50E9`). Bits are written by `0163C060` (phase 30 vslot 18): bit0 = `[AFAB5B0]` scheduler-thread flag, bit1 = bit0 & (`[BEFFF98]+1875 ^ 1`), bit2 = `dword C05D4EC` countdown (one-shot), bit3 = `sub_143690`, bit5 = `sub_1636DE0` (`0163C060.c:315-357`).
3. `SwitchRetailLegacyCommandRange(ctx,178)`, `BindRenderPhaseDefaultState`, push state stack.
4. Output selection: colour = `RendererAlternateOutputTargetArray[sel]` if `RendererConfiguredSecondaryOutputEnable==1`; else `g_orderedUiSourceCell5C0` if `g_orderedUiSourceCell5B8==1` (and not `g_orderedUiOutputPolicyB3==1 && RetailTransientRendererMode!=1`); else `g_retailSceneModeSelectedColorTarget` (HDR && mode 1 && `fs:-0x418`) or **`RendererOutputColorTargetArray[RendererSelectedOutputIndex]` (`E7BBB58[E7BB968]`)**. Depth = `TemporalReconstructionInputReference08` or `g_retailSceneOptionalDisplayDepth`. `SelectRenderPhaseColor/DepthTargets`, `PrepareSelectedRenderTargets`.
5. `BuildRetailRegularContextConstantPayloads`, then (bit2) `PrepareSelectedRenderTargets(ctx,15,0,0)` = the in-game analogue of the regular callback's "mode 15 UI prepass" (gated by the one-shot bit 2, not every frame).
6. Range 183: if `UiCompositePostBank` has work: `RecordPostFxLutBake` x2, `RecordPostFxCompositeCompute`, `sub_12DE6D0` x2.
7. `MarkRetailOrderedUiRenderCallback(0)` true -> `CompositeRetailSelectedColorIntoOutput(v387,0)` (`02F5F0C0`, source = ordered-UI colour `v509`) in the three arms at `02DA797B`/`02DA7xxx`.
8. **UI / Scaleform**: `sub_5251F00(0)`, `DrawRetailQrCode 0647F440`, `DrawOrderedUiRecordBanks(0) 018E4600` (per-record vcall draws Scaleform movies through `00513D50 ProcessRetailUiOrderedPrimitiveRing` -> `01A1FFA0` HAL), `sub_5251F00(1)`.
9. `SubmitAndRolloverRendererCommandSpanAlt`, `PopRendererStateStack`, `if (v387 && !secondary) 02F5F0C0(v387,0)`, `ActivateCameraForRendererWorker(0,1)`, `EndRenderPhaseJob`.

The final scene colour therefore reaches the output target through (a) the PO chain writes (PO-28 is the last, `post.md` section 1.3: "post output is the selected output colour target"), then (b) the ordered-UI composite `02F5F0C0` when an ordered-UI source exists, then (c) Scaleform draws straight on that target. With no ordered-UI source (`v509 == 0`) the UI draws on the selected output colour target itself.

### 1.4 Presentation

`06F70B41` -> `01A1D7F0` FinishRetailFrameEnd (TSC samples, frame-interval filter at `owner+0x1C`, depth/stencil preset stores, optional GPU timestamp label, pacing smoothers `E3F1F64/68/6C`) -> tail jump `01A1DD47` -> `08521F70` FinalizeRetailPrimaryOutputFrame: `ApplyRendererBackingOperation(output colour target +8, 0xFFFFFFFFFFFF, 150)`, sort/process deferred operations, **`sceAgcDcbSetFlip` (mode 8 secondary / 9 primary)**, pacing timestamp release, `SubmitRendererCommandSpan`, flip-rate change, `RetireFrameStampRing`, render-config promotion [R, S5 spec 3.5]. Presented image = `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`, the console display buffer of title slot `RendererSelectedOutputIndex`. Natively that cell is null; the native identity is the swapchain image of the primary lease for `(output generation, title slot = frame.output_slot)` and the token `regular_primary_token()` (`startup_arena_regular_composition.rs:27`).

## 2. `06F705E0` body (`RunRetailSchedulerFrameCallbackThird`, `06F705E0..06F70EDD`) [R]

Order of effects, with the native owner of each:

| VA | stock effect | native owner |
|---|---|---|
| `06F705E0..` | `InterlockedIncrement(E4EA5A0)`; weak hook `cmp [A3E9CC0]` (null) | stock |
| `06F706CD`, `06F7070x` | Row189 template owner: epoch/serial stores, `WaitRendererStampOrContextArm`, `LockRetailDynamicRingSlotForCpu 0133CA50` + `memcpy(E774B70 + 14336*..., 14336)` | `attach_ps5_third_head.py` |
| `06F70870` | nested template: `RecordResourceAccessBookkeeping` x2 (153/152), `RendererCopyRegion 0026A900` (size-equal case), second lock + `memcpy(E77BBA0 + 2048*.., 2048)` | `0026A900` null-context copy (`b0f61189`) |
| `06F70A..` | `RetailFrameSchedulerOwnerOnceByte` init; toggle `dword E77CDB8 ^= 1` by scheduler-thread slot; mode-two scalar block (`D42BCA0`, `D42B058`, `D42BF20`/`D42BF10` camera float tuple) | stock |
| `06F70AC8` | `sub_1203FF0()` | stock (`RendererCopyRegion`-free; row skipped in MV-01) |
| `06F70ACD` | `SelectAndActivateIndexedCamera 01959330` | `skylinevice_activate_post_primary_camera` (log: `camera op ... without native primary: op 2/3`, stock selection) |
| **`06F70AF5`** | **`SwitchRetailLegacyCommandRange(ctx, 192)`** | `skylinevice_set_regular_finish_mode` (this is the refusing site) |
| `06F70B0x` | `RetailFrameSchedulerOwnerOnceByte`/`EnableByte = 1` | stock |
| `06F70B22/2E` | `RunSchedulerFrameCleanupTarget 01A1E5E0` x2 when `RetailFrameSchedulerCleanupRoot+0x5C & 1` (HAL vslot 13 EndFrame: `AdvanceRetailScaleformManagerPool`, `RetireRetailScaleformMeshCacheBatches`) | `skylinevice_guard_agcdirect_cleanup` |
| **`06F70B41`** | **`FinishRetailFrameEnd(RendererStartupOwner)`** | `skylinevice_finish_and_present_regular_frame` |
| tail | `ProcessRetailDeferredStreamingReleases 002EDA50(0)` | stock |

What this means for modes/state:

- There is **no `0xBB` step** and no UI drawing in this body. `frame.mode == Some(0xbb)` is set only by `skylinevice_set_regular_frame_mode` (`startup_output.rs:5758`) at the regular callback's `011F5120(ctx,187)` cut `0113C9EA` (requires title admission word 4, `frame.mode.is_none()`, `frame.primary.is_none()`). `regular_pass`/`primary` are created by `skylinevice_record_regular_attachments` (`0113CB41`, or alternate-output K2 `05308F72`). `regular_ui` (with `primary_write`, `restored`) is created by `BeginRegularUiPrepassState` bridge `0113CF44` (regular, `startup_regular_ui.rs:236`) or `RegularUiState::alternate_output` (`startup_alternate_output.rs:208`). Camera `CameraStep::Restored` comes from the regular tail camera bridges. None of these callers is part of a world frame whose scene is produced by jobs [R from callers; log has no `regular frame begin` / `alternate output bound` line after line 12300].
- The world frame is begun by job 62 (`06F684EA`, non-admitted begin, `later == true` branch, `begin_owned_frame_with(..., regular=true, admitted=false)`), which is why `frame.commands.active()` exists at `06F70AF5` (epoch 1326, slot 0, generation 441 in the log) while `regular_ui` does not.
- The sibling "first frame" path (`06F64750`, `startup_output.rs:6679` `skylinevice_set_first_frame_mode`) is the precedent for a finish without regular UI: it requires `mode.is_none()`, a recorded primary, restored camera, and sets `mode = Some(0xc0)`.
- **Why finishing without the regular UI prepass is legitimate**: the regular UI prepass (mode-15 rect-list, pass `0x26`, white semantic `0x0465`) is a `0113C130` tail feature for its own `RenderRegularUiOverlayTraversal`. In a world frame the same duty is job 30's bit-2 `PrepareSelectedRenderTargets(ctx,15,0,0)` plus `DrawOrderedUiRecordBanks(0)`, recorded earlier in range 178/183.
- **OPEN (probe)**: whether the render worker also invokes the active callback record (regular `0113C130` or alternate `05308C40`) in a world frame. S8 spec section 1 reads as if `05308C40` is current in the world and draws UI only; if so it would be a second `FinishRetailFrameEnd` caller per frame. In `live1l` neither callback logged anything before the stop, and exactly one finish was attempted. Add log-once probes at `0113C130`, `05308C40` entry and at `InvokeActiveRetailStartupCallback 08BD137F` with `AFAD5F0`, `AFAD5DC`, `E3BDD40` before designing a frame-end that assumes one finisher.

## 3. What the two native hooks must do on this path

Stock facts the native owners must preserve: `06F70AF5` is `011F5120(rdi = fs:[0]-0x28 legacy context, esi = 0xC0)`. The thunk (`attach_ps5_third_finish.py::emit_mode`) already routes to native only when `rdi == 0` (no stock renderer context), else replays stock.

### 3.1 `skylinevice_set_regular_finish_mode` at `06F70AF5` (third copy)

Do **not** reuse the regular owner. The third copy needs a world-frame range switch:

- Require only: `mode == 0xC0`; the worker context has an owner and `first_frame` with an active recording whose key equals the key recorded by the job-62 begin of this world frame; no finish already issued for that key (`mode != Some(0xc0)`); the dispatcher is inside the stock-run job 64 (the existing `SwitchRetailLegacyCommandRange outside a native render job ... no-op` rule already covers range bookkeeping).
- Effect: record range 192 as the last range of the frame (JobScope range 192) and set `frame.mode = Some(0xc0)`. Do **not** require: `frame.mode == 0xbb`, `regular_ui`, `primary_write`, `restored`, `CameraStep::Restored`, title admission word, `output_frame_admitted` (the non-admitted begin never takes it).
- Source of truth for admission: `startup_frame_admission` marker set by the non-admitted begin (`begin_attempt` at `begin_owned_frame_with`) and cleared by `finished()`.

### 3.2 `skylinevice_finish_and_present_regular_frame` at `06F70B41` (third copy)

Required states (all must be checked, named refusal otherwise, nothing guarded in stock CPU code):

1. Same frame key as 3.1; `frame.mode == Some(0xc0)`; timing owner argument == `RendererStartupOwner` and equals `frame.timing_owner` (thunk passes `rsi = stock RDI`, `rdx = clock stub`).
2. **All jobs of this frame completed** (type 64 is last in ring FIFO, so jobs 1, 11, 13, 14, 15, 30, 16 have finished recording; the native dispatcher must also have drained Subrender fan-out) (S5 3.5 step 1).
3. A primary lease for `(output generation, frame.output_slot)` exists (`frame.primary`). In a world frame nobody acquires it today (`acquire_primary` has only the regular-attachment and first-frame callers, `startup_output.rs:5913/6067/6222`). It must be acquired at the first write to the selected output target or at job 62's begin.
4. A terminal write onto that lease: a `RegularPrimaryWrite` equivalent produced by the last native pass that wrote the selected output target (PO-28 chain output, `02F5F0C0` composite, or a Scaleform draw): `Direct` when the output colour token resolved to the primary (`regular_primary_token()`), `Sampled { scene colour }` when job 30 composited an offscreen colour (`g_orderedUiSourceCell5C0` or `g_retailSceneModeSelectedColorTarget`) into it. Layout `COLOR_ATTACHMENT_OPTIMAL`, access `COLOR_ATTACHMENT_WRITE` (`FinishTarget::validate`). `FinishTarget` also requires `frame.regular_pass` with `pass.frame == frame` (`startup_regular_finish.rs:79-120`); for a world frame this must be replaced by a "world pass" record (frame key + `color_is_primary`), or `regular_pass` must be synthesized at the primary acquisition.
5. Single-output arm checks that already hold in the regular owner: `RendererConfiguredSecondaryOutputEnable == 0`, `RendererFrameRecordingReadyByte == 0`, `RendererFrameInstrumentationEnable == 0`, stamp ring native (`stamp_ring_is_native`), `ThirdFinishWeakCell == 0`, `RendererInitialFrameSetupObject == 0`, publication fields zero. Pacing = `RegularPacing`.
6. Order of effects: no-pair frame timing (`finish_no_pair_timing`), `finish_written_primary`: validate -> `frame.submit_selected_primary` (timeline ticket, queue submit, present) -> `RegularPresentReceipt` -> flip rate -> `advance_presented_frame` -> `frame_end_deferred` duties (config promotion, release ring, stamp ring) -> `RegularPresentTail::complete`.
7. **What to present: the swapchain image of the primary lease of title slot `frame.output_slot`**, i.e. the native image behind `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`. The scene/HDR colour is not presented directly: it reaches this image only through the PO chain (writes to the selected output target) or `02F5F0C0`. If no pass wrote the lease in this frame the present would show the preclear (black). A present of an unwritten primary must be a logged, named condition (`no terminal write: PO chain unowned`), not a success report.

Consequence for this boot [I]: even with 3.1/3.2 fixed, the image would be black/cleared until job 30 (post chain + UI composite) has a native owner, because no PO recorder exists (`register_recorder` in `post/native_post/chain.rs:46` has no non-test caller; `RECORDERS` all `None`; PO-16/20/25/27 are `RefuseOutput`). The finish owner can be validated with a presented preclear frame, but not as "visible 3D output".

## 4. Why PO-01..PO-28 emitted nothing

The registry line `native MainView owner for 0369E590 registered ... pass groups registered: [... PO-01 .. PO-28]` only registers ids. Nothing in the main-view job consumes `registry.post_passes()` (only `native_mainview/tests.rs`). The post chain runs only from `skylinevice_native_post_frame` (`post/native_post/entry.rs:78`) called from the `03837D00` entry thunk (`attach_ps5_native_post.py`). Three gates, in the order they apply:

1. **No caller reached `03837D00` at all.** In a world frame the main-view post runs from job 30 (`02DA50E4`, ret `02DA50E9`) [R]. Job 30's record carries `fn = 02DA4F60` (thunk); the dispatcher skipped it (`unowned render job skipped: type 30 fn 02DA4F60 ... (not in the S5 job table)`, log 12958), so the stock body was not run either, hence the entry thunk never fired, so even `observe` mode would have been silent. The same dispatcher gap hides types 11 and 13 (log 12953/12954). Fix class: normalize a job record whose `fn` is a `jmp rel8/rel32` thunk to its body VA before the `JOB_TABLE` lookup (type 30: `02DA4F60 -> 02DA4F70`; 11: `03256CA0 -> 03256CB0`; 13: `02E51B00 -> 02E51B10`), or add the thunk VAs as aliases. This only makes the job reach the existing "no native owner: skip, record completed" or "stock-run" arm; it does not by itself record anything.
2. **The owner claims only the regular callback.** `claims(view, caller) = view == -1 && caller == 0x0113D6E6` (`entry.rs:51`). Job 30 calls with `view = *(u32*)(phase+8)` (OPEN: its value, probably not -1) from `02DA50E9` (`CALLER_UI_COMPOSITE` is defined but not claimed: "replay stock until their owners exist"). In a world frame the 0113C130 caller does not run. The comment in `entry.rs` states this as v1 scope.
3. **Mode switch.** `SKYLINEVICE_NATIVE_POST` unset -> `MODE_STOCK` -> `skylinevice_native_post_frame` returns 0 immediately; no `SkylineVice native post:` arm line exists in the log.

Even when claimed, the chain has no recorders (above) and the first `RefuseOutput` pass refuses in preflight (`chain.rs:214-237`); temporal selection also needs the unsampled gates `B3D2128/E3BDD41/B3D2130/B3D212C/E0E7650` (`post.md` Q4).

Gates that decide *which* PO passes would run once reached: the per-pass `PoGate` in `table.rs`; the job-30 prelude gates `*(phase+5588)&1` and `&2` (`02DA5019/02DA5033`); `RenderFrameWithTemporalReconstruction` runs in job 30 before the range-178 switch, so its ranges 137-174 precede 178/183.

## 5. Open items and the probes that close them

| # | open | probe (log-once, no guard) |
|---|---|---|
| 1 | value of `*(job30.phase+8)` (view id) and `*(phase+5588)` bits at job 30 | at the dispatcher on job 30 and at `02DA50E4` |
| 2 | does the active callback record (0113C130 / 05308C40) run in a world frame (second finisher?) | entry of both + `08BD137F`; dump `AFAD5F0`, `AFAD5DC`, `E3BDD40`, `E6B6FF8` |
| 3 | `g_orderedUiSourceCell5B8/5C0`, `g_orderedUiOutputPolicyB3`, `RetailTransientRendererMode`, `g_retailHdrOutputEnable`, `fs:-0x418` at job 30 step 4 (decides primary vs offscreen composite arm) | job 30 entry |
| 4 | whether `E7BBB58[E7BB968]` is null in world (expected null natively; token `regular_primary_token()`) | already by S8 spec; confirm at `02DA...` select |
| 5 | `UiCompositePostBank` occupancy (range 183 work) in gameplay | job 30 step 6 |

## 6. Suggested implementation order (for the orchestrator)

1. Dispatcher: thunk-VA aliasing for types 30, 11, 13 (3 lines of table data). Boot: confirm job 30 reaches the dispatcher's "stock render job" or skip arm and the new probes fire.
2. Third-copy finish owners per section 3 (separate exports or a world-frame arm keyed on the return address of the thunk), plus primary acquisition for world frames. Verify: presented frame with a recorded primary preclear, exactly one flip per world frame.
3. Native owner of job 30: claim `03837D00` from `02DA50E9` (`CALLER_UI_COMPOSITE`) with the job-30 view id, first PO recorders (PO-28/PO-25/PO-27 write the output), then the ordered-UI/Scaleform part (`018E4600`, existing `ui/startup_sf_*` HAL draw), then verify visible output.

Files read (no changes): `target/pseudoc/{06/06F705E0,06/064FE420,06/0627DFA0,01/01A1E520,01/01A1D7F0,01/01A1E5E0,01/0113C130,01/011F5B30,01/011F5720,01/01916C90,01/0163C060,02/02DA4F70,08/08BD10E0,08/08BD4040}.c`, `docs/engine/native-renderer-spec/S5/{spec.md,job_table.tsv}`, `S8-alternate-output/spec.md`, `docs/engine/native-firstframe-lightpost-contracts/post.md`, `docs/engine/boundary-coverage/{stall-frame-end.md,live-anykyty/specs/F16-ui-scaleform.md}`, and in `G:/sv-wt/integ`: `abi/startup_regular_finish_facade.rs`, `sv-frame/src/startup_regular_finish.rs`, `ui/startup_regular_ui.rs`, `startup_output.rs`, `post/native_post/{entry,chain,table}.rs`, `sched/native_mainview/registry.rs`, `sv-frame/src/frame_graph/{job_table,jobs}.rs`, `tools/title-startup/installers/frame/attach_ps5_third_finish.py`.
