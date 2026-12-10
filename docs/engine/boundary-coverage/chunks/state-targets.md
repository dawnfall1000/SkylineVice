# Chunk state-targets: findings (read-only static map)

Input: `target/census/chunks/state-targets.tsv` (90 UNCOVERED edges, 21 callees). Output table: `state-targets.tsv` (one row per callee, 12 columns per BRIEF). Evidence tags: [R] read, [I] inferred. PE = `target/stage/retail.exe`, base = `target/ps5-boot-current/retail.exe`.

## Method notes (how "reached" and "covered" were decided)

- Per caller function, patched byte groups in the staged PE were diffed against the converted stock PE; each patch `jmp` thunk was followed (capstone, scratch `siteskip.py`) to its rejoin address. A call site that lies between a patch and its rejoin is **skipped** (covered by that native thunk). This is how the regular callback sites were classified: thunk `0113CB41 -> 0113CCD9` (skylinevice_record_regular_attachments) skips 0113CBCD/CBDE/CC88; `0113CF1E -> 0113CF44` skips CF37; `0113CF44 -> 0113D10C` skips CFD5; `0113D122 -> 0113D175` skips D170.
- Reachability roots per BRIEF: stock jobs 011F5060/03180380, callbacks 0113C130 / 05308C40 / 05309A50 / 06F64750 / 06F684C0, game-core per-frame code. Render-job bodies are skipped natively (jobs.rs `STOCK_JOBS` has 2 rows, `REFUSED_JOBS` empty). Callers whose ascent ends in `data ref` only (vtable/function-pointer dispatch) were classified by what the data-ref site is (S4 spec model path, RELA slot comments in pseudo-C headers).
- Return values: Hex-Rays register reuse is not trusted; `retuse.py` (capstone on the ELF, next 4 instructions after each call) shows no site reads rax after 011EBD40, 011EB9D0, 011DA9C0, 0648E6C0, 053084E0, 022ED9F0; 01988680's `al` is tested (always 1).
- Existing entry-cut precedent used for all cut specs: `attach_ps5_renderer_context_cuts.py` (thunk `lea <image>`, `jmp [iat export]`, byte-checked entry, install after installers that byte-check the prologue).

## Result table (callee -> action)

| callee | edges | covered_inside | reached today | native_action |
|---|---|---|---|---|
| 00136AE0 ActivateCameraForRendererWorker | 17 | yes (stock null gates) | yes (regular cb, startup cb, UI capture); job-body callers no | cpu-replay |
| 002E8490 sub_2E8490 | 1 | no | no (job-body model path) | new-owner S4 MD-1 |
| 003324B0 sub_3324B0 | 2 | no | no | new-owner S4 MD-3 |
| 011DA9C0 PopRendererStateStack | 2 | no | 1 of 2 (traversal, fade active) | existing-owner thread_render_state OP_POP (promote to lane state + entry cut) |
| 011E6BB0 BindRenderPhaseDefaultState | 2 | no (null-gated) | no (job bodies) | existing-owner native_mainview (add missing title stores) |
| 011EB9D0 SelectRenderPhaseDepthTarget | 17 | no | 12 reached uncovered (traversal 2, startup 4, hair 6); 3 skipped by regular-cb thunks; 2 job-body | new-owner S2 TGT lane state + entry cut |
| 011EBD40 SelectRenderPhaseColorTargets | 18 | no | 12 reached uncovered; 1 regular-cb skipped; 3 terrain skipped by native terrain/warmup retarget; 2 job-body | new-owner (same) |
| 011EC970 SetRetailImDrawModeAndInputs | 2 | no | 1 (startup cb 05309FA8); 0113CFD5 skipped | new-owner S2 STATE IM begin |
| 011ED530 sub_11ED530 | 1 | no | yes (startup cb 0530A0E0) | new-owner S2 STATE IM end + cpu-replay of 6 stores |
| 01988680 SetupInitialFrameTargets | 1 | yes (entry thunk 019886AF + 4 UD2 refusals) | yes, every frame | existing-owner begin_regular/startup_frame |
| 022ED9F0 BindRetailRenderTargetBacking | 3 | no (HAL ctx slot null) | conditional (nested/typed entries) | existing-owner startup_ui_restore + named refusal |
| 02601860 sub_2601860 | 4 | no | no (model drivers) | new-owner S3 CN publish + S4 scope-begin |
| 040094A0 sub_40094A0 | 2 | no (TLS shim at entry) | no | new-owner S3 CN-D scope-end (call-site/lift only) |
| 053084E0 BindRetailRegularCallbackTargets | 5 | no | only HDR/secondary route (not SDR) | new-owner S8 K2 / named refusal |
| 0633A020 sub_633A020 | 1 | no | no (job bodies) | skip-logonce |
| 0638A060 sub_638A060 | 1 | no | no | new-owner S6-PARTICLE |
| 0648E6C0 PushRendererStateStack | 3 | no | 2 of 3 (traversal); 018E44C6 weak arm dead | existing-owner thread_render_state OP_PEEK_PUSH |
| 084E2CB0 sub_84E2CB0 | 3 | no | no | new-owner S4 MD lift |
| 085277B0 BuildTargetBindingRecords | 2 | no | no (compute wrapper vtable slots) | new-owner S4 DS wrapper vtable |
| 08D55630 sub_8D55630 | 1 | no | conditional (menu lifecycle state 4) | new-owner menu ImEffect pass or named refusal |
| 08ED15A0 SetRetailUiBlendMode | 2 | yes (ctx arm gated) | yes (Scaleform) | cpu-replay |

Counts per native_action: **existing-owner 5**, **cpu-replay 2**, **skip-logonce 1**, **new-owner 13**, total 21 callees / 90 edges.

Edge status (90): reached and still uncovered, **29 definite** = depth 12 + colour 12 + 011EC970 1 + 011ED530 1 + 011DA9C0 1 + 0648E6C0 2, plus **3 conditional** (022ED9F0 nested pop arms 2, 08D55630 menu state 4: 1). The other 58 edges are covered (null-tolerant callee, skipped by a native thunk/native terrain retarget, dominated by an existing refusal) or unreachable because the caller is a skipped job body / model driver.

## Key findings

1. **Four callees carry the whole in-world gap: 011EBD40, 011EB9D0, 0648E6C0, 011DA9C0 (+ the IM pair 011EC970/011ED530).** Uncovered and reached callers are exactly three code bodies, all stock-run callbacks with no cut at these calls:
   - `RenderRegularUiOverlayTraversal 0113EB20` (fade overlay; stock call at 0113D11D; also called from `sub_53085E0` 05308ADC). Gate: `qword_DC90BE0 && [..+20]` false, `qword_E7688D8`, fade alpha != 0, `BYTE1(g_fadeBlendId)==1`. Sequence (direct arm): `if ctx[+74284]: Push; sub_5308BB0; ColorTargets(ctx,1,&v,1); DepthTarget(ctx,0,1,0); ctx[+74284]=1; +74674|=0x40; +74020=1; sub_52523A0 (fade draw); Pop`. This is the same sequence the UI-composite installer already lowers for the sibling fade `05251F00` (`fade_flag`, `fade_bind_a/b` -> OP_BIND with `bind_fade` args, `fade_restore` -> OP_POP). 0113EB20 has zero patched bytes.
   - `RenderRetailStartupCallback 05309A50` (no patched bytes at all): 4 colour + 4 depth selects (05309C9E/CAF, D1B/D2C, DD7/DE8, E34/E45), `011EC970(&params, 1, tex)` at 05309FA8, `011ED530(&params)` at 0530A0E0, CAM at 05309B4A. The callback also calls renderer entries owned by other chunks (`1989580`, `22EDB90`, `23F890`, `11DE090`, `0FC310`, `11ED3A0`), so a stock replay of the callback body is not possible until they are all cut; call this one "FD-START".
   - `RunHairKeyBankTransferCallback 06F684C0`: 6 colour + 6 depth selects (pairs 06F6A529/A53A, A7E0/A7F1, AA96/AAA7, AEF0/AF01, B2B6/B2C7, B693/B6A4), `rdi=[fs:0]-0x28` loaded then `call 011EBD40` with ctx=0. The callback already has 17 patch groups (renderer calls retargeted with rejoin), the selects are not among them.
2. **No title-visible stores in Select*Targets**; all stores are ctx fields. So the TGT pair can be served by one native lane-state owner with no CPU replay. Push/Pop write the title global stack `BF18A50+648*cid` (count `+640`); that array is only read by Push/Pop and by their inlined copies in other functions (10+ files by `rg`), so a native lane stack is sufficient only if every inlined copy is also in a skipped/replaced function (gate Q2).
3. **The existing owner is UI-only and thread-local**: `ThreadRenderState` in `ui/startup_ui_composite.rs` (`push/pop/bind`, reset per frame generation, thread-affine). The S2 spec wants this in `sv-frame/src/renderer_context.rs` (lane-keyed, generation-tagged). Promoting it and serving 011EBD40/011EB9D0/0648E6C0/011DA9C0 as four entry cuts covers every caller, including future job-body-turned-native ones, without per-site arms (primitive-level replacement per AGENTS.md). All four entries are stock bytes without a converter TLS shim (0648E6C0 is a leaf starting `8b 87 10 21 01 00`).
4. **Camera helpers need no new code**: 00136AE0 and 011E6BB0 are null-tolerant by their own gates (documented as "stock CPU helper"). Only gap: native MainView `default_state` does not reproduce `RetailFrameDirtyPhaseMasks |= 0x800` per thread slot and per-context camera generation cells (job.rs L189 log-once).
5. **SetupInitialFrameTargets is covered**; its UD2 refusals only trigger on first-use aux/secondary target prep (`StartupAuxiliaryClearSelectionMode` bit set in mask 0x3FA1E, or `RendererConfiguredSecondaryOutputEnable==1`).
6. **Model-path callees (002E8490, 003324B0, 02601860, 040094A0, 084E2CB0, 0638A060, 085277B0) are not reached today** because every route to them is a model/scene draw record dispatched from render-job bodies (MainView 0369E590 etc.) that the native dispatcher skips. They are covered only by the S4 MD lifts. Note the pair 02601860 (scope begin) / 040094A0 (scope end) maintains six TLS cells that game code reads: `[fs-3444]` mode, `[fs-3428]` depth, `[fs-3424]`, `[fs-3440]`, `[fs-232]`, `[fs-4886/-4884/-4880/-4878]` (copies of ctx state ids) - the MD lift must write these with native state ids, not ctx reads.
7. **040094A0 has a converter TLS shim in its first 9 bytes** (`e9 7f578c0b 90 90 90` in both PEs). Do not entry-cut it.
8. **08D55630 is reached every frame the menu-lifecycle state is 4** (`dword_E7BB5B0==4`, `dword_E7BB610!=3`, captured texture pair set): `RunInitialFrameSetup@0318CABB -> sub_8D57C70 -> sub_8D555D0 -> sub_8D55630`. The other call site (0318C9F3) is inside the skipped window 0318C8B5->0318CA72. Needs either a native pass or a named UD2; a silent skip would leave `[E7BB5E0]` inconsistent.
9. **053084E0**: the five uncovered sites are only on the secondary/HDR route (S8 row O). It is also the stock-replay target of the UI OP_BIND arm, so do not entry-cut it; refuse by name at the five call sites (or implement S8 K2).

## Implementable worker tasks (disjoint files)

All tasks are patches + tests; the orchestrator builds/boots once.

- **W1 - TGT/STATE lane state and four entry cuts** (covers 011EBD40, 011EB9D0, 0648E6C0, 011DA9C0 = 40 edges of the chunk, 27 of them reached-uncovered).
  Files: `crates/sv-frame/src/renderer_context.rs` (add selected colour/depth views, push/pop stack, generation-tagged), `crates/skylinevice-arena-host/src/sched/native_renderer_targets.rs` (new; four `extern "sysv64"` exports with the entry contracts in the TSV `cut` column), `tools/title-startup/installers/sched/attach_ps5_target_state_cuts.py` (new; byte-checked entry jumps; hook next to `install_renderer_context_cuts` at `abi/attach_ps5_arena.py:4391`; install after `attach_ps5_ui_composite.py`), `crates/skylinevice-arena-host/src/ui/startup_ui_composite.rs` (replace `ThreadRenderState` storage by the shared lane state; keep the call-site arms and their precedence).
  Tests: nested push/pop, sparse colour slots, depth-only, trailing-null trim, `flag3` viewport-reset predicate, two-lane isolation (spec S2 line 62).
- **W2 - IM draw begin/end** (011EC970, 011ED530; startup-cb sites 05309FA8/0530A0E0).
  Files: `crates/skylinevice-arena-host/src/sched/native_im_draw.rs` (new), `crates/sv-frame/src/startup_callback_render.rs`, `tools/title-startup/installers/sched/attach_ps5_im_draw_cuts.py` (new). Depends on S2 PASS `resolve_technique` (011DE090 owner, another chunk) and S3 CN-A publish; implement modes 1 and 15, refuse other modes by name. cpu-replay of `[a1+0x50..0x5C]` (modes 3-5) and the six stores of 011ED530.
- **W3 - FD-START startup callback cut set** (05309A50). Depends on W1 + W2 + the other chunks' entries (1989580, 22EDB90, 23F890, 11DE090, 0FC310, 11ED3A0). Sequencing task only; no files of its own beyond W1/W2 unless the callback is cut whole (then `startup_callback_render.rs`).
- **W4 - regular HDR/secondary named refusal** (053084E0 five sites): add 5 UD2 stamps beside `abi/attach_ps5_arena.py:4746-4747` (named `regular HDR/secondary route`), only touches that file; independent of W1.
- **W5 - MainView default_state title stores** (011E6BB0 gap): `crates/skylinevice-arena-host/src/sched/native_mainview/job.rs` only (cpu-replay `RetailFrameDirtyPhaseMasks |= 0x800` per thread slot; test via `RetailFrameDirtyPhaseMasks` golden).
- **W6 - UI group restore nested bind** (022ED9F0 sites 00511981/0051178D): `ui/startup_ui_restore.rs` only; add named refusal or native arm for entry type 5 / depth>0.
- **W7 - menu ImEffect pass or refusal** (08D55630): `sched/native_menu_imeffect.rs` + installer (new) - decide after Q4.
- Deferred to S4/S6 lifts (not this batch): 002E8490, 003324B0, 02601860, 040094A0, 084E2CB0 (S4 MD-1/3/4), 0638A060 (S6 particle), 085277B0 (compute wrapper vtable slots).

W1 and W2 touch disjoint files except `startup_ui_composite.rs` (W1 only) and `attach_ps5_arena.py` hook lines (W1 hook at ~4391, W4 stamps at ~4746, W2 hook: add a separate line; assign `attach_ps5_arena.py` edits to the integrator).

## Open questions (each with the static fact that closes it)

- **Q1 (002E8490 return use)**: does `002EA2F2` read rax? Closed by `retuse.py 002E8490` after the call (not run; model path unreached today, low priority).
- **Q2 (Push/Pop global stack)**: are all readers of `BF18A50` either Push/Pop or inlined copies inside replaced/skipped functions? Close by listing the `rg BF18A50` hits (0113C130, 011D89B0, 011D9810, 011DB0C0, 011EB7F0, 011EB8D0, 011EC600, 0120B340, 0120FF40, ...) against job-body status; the 0113C130 copy must lie inside a native skip (check which thunk covers it).
- **Q3 (UpdateModelGeometryContextState)**: not in this chunk's list; 084E2CB0's lowering needs its own contract (read `UpdateModelGeometryContextState` pseudo-C for TLS/title stores).
- **Q4 (menu lifecycle state)**: is `dword_E7BB5B0 == 4` on the PS5 main-menu path? Close with writers of E7BB5B0 (`rg E7BB5B0` pseudo-C, `UpdateMenuLifecycleFrameTextures`) and the S5 spec lifecycle text (state 4 = menu with captured frame).
- **Q5 (hair callback in-world)**: is 06F684C0 queued in the current boots? Close by `ApplyRetailQueuedRenderCallbackRecord 08BD4040` record producers for 06F684C0 (data ref list) and one log-once witness; without it the 12 hair edges are "reached by BRIEF rule" only.
- **Q6 (022ED9F0 nested)**: can the main-menu path pop a Scaleform RT entry with stack depth>0 or type 5 (00510D00 L296/L745)? Close by tracing `00510D00` callers (`00512B40`, HAL vslots) for entry flags; until then keep the named refusal.
- **Q7 (weak cells)**: confirm in the PE data that `A3E9CC0, A3E9CC8, ThirdFinishWeakCell, RetailFrameConstantsWeakCell, RetailPostCameraFirstWeakCell` are zero (they gate every `call 0`); the CAM and BindRenderPhaseDefaultState "covered" verdicts rely on it.
- **Q8 (fade arms on traversal)**: which of 0113EBCA/EBFC is the direct arm? Close by the branch on `qword_A3E9CC0` in `0113EB20` disassembly (first `cmp [A3E9CC0],0 ; jne`); W1 serves both anyway via the entry cut.

## Files

- Output: `target/census/out/state-targets.tsv` (21 rows), `target/census/out/state-targets.md`.
- Scratch helpers (not part of the tree): `C:/Users/n1ght/AppData/Local/hermes/cache/scratch/{dpe.py,siteskip.py,retuse.py,mk_state_targets.py}`.
- No code, build, test or boot was run; no IDA database touched.
