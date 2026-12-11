# S8-alternate-output — native owner of `FinishRetailAlternateOutputRenderCallback 05308C40`

Read-only static spec. No code, build or boot touched. Tags **[R]** = read from pseudo-C (`target/pseudoc/05/05308C40.c`, `01/0113C130.c`), ELF disassembly (`objdump -d -M intel`, stock bytes in `cuts.tsv`), installers/Rust at the integration worktree `D:/SkylineVice-wt/integ` (branch `integ/r267`, HEAD `b45cb058`); **[I]** = inference. All addresses are ELF VAs (PE RVA = VA + 0x10000). Companion: `cuts.tsv`.
Design frame: `docs/design/renderer-context.md` (context `[fs:0]-0x28` belongs to the renderer; cut where game core calls renderer; no caller-identity or state-shape guards; title-visible CPU stores replayed in stock order).

## 0. Summary

- [R] 05308C40 is a **UI-only output frame**: begin, per-frame constants, post-admission compute, decoration lists, camera, state presets, bind+clear the output target, draw the *post-HDR ordered-UI records* (priority >= 10000 — the second half of `DrawOrderedUiRecordBanks 018E4600`, inlined), optional HDR composite/ACES, then tail-jump `FinishRetailRegularFrameAndRunCpuTail 01A1E520`. It draws **no world scene** and takes **no regular admission** (`AFAEDF0` is never CAS'd; 0113C130 does `0->4` at `0113C8E6`/`0113C916` and releases at its LABEL_202).
- [R] First ctx fault at **05308D8F** is block K (state presets), the first ctx dereference after the entry-cut-served calls. Everything before it is served by entry cuts.
- [R] Blocks with a native owner reusable as-is: constants (r420), post-admission (c25), decoration, ped-skin flush, range switch (entry cut), camera helper. Blocks with an owner that **refuses** here because it requires the title admission word `==4` or regular-only frame state: frame mode, attachments, terminal primary write, finish-mode, finish-and-present. Blocks with **no native owner**: state presets, `sub_11EE4D0`, optional IM blit slot, HDR blend `05309677`, HDR->primary `05309686`, HDR/secondary second-target block. Cut table: `cuts.tsv` (K0..K9).
- [R] The frame end is reached **identically** (same `01A1E599` thunk), but the native recording begun at `05308C5F` is only presented if the alternate path produces the frame state the regular path produces (admission-equivalent, `frame.mode==0xBB`, UI state with primary write, restored camera, primary lease + regular pass). Today it would stop at the finish-mode thunk (`84c0 75 02 0f 0b`).

## 1. When / why 05308C40 is the frame callback

Scheduler record = `{fn, 0, 0, thunk}` at `0E6B7018` (queued) / `0E6B6FF8` (current) / `AFAD608` (saved active); thunk `DispatchRetailRegularCallbackRecord 0113C110` does `jmp rax` for any `fn != 0113C130` (0113C11F) [R]. Applying a record calls manager `[E6B6F98]` vtable+0x40 and the change listener `sub_393D830`.

| ref | where | condition [R] |
|---|---|---|
| `0393D840` | `sub_393D830` (registered at `05308162`, `[AFAD5B0]`) | **not a registration**: `a9 == 05308C40` (old fn) / `a13 == 05308C40` (new fn). On *entering* alt: sets bit `0x200` in `[world obj +4176]+196`, `[AFB1B08+1276] = 6.0f` (0x40C00000) if `[AFB1B08+1]&2==0`; on *leaving*: clears them. Game-core bookkeeping, stock. |
| `0411735B` | `sub_41170F0` (callers `04117050 TryAdmitRetailRegularRendererCallback @041170A8`, `06706099`, `06713696`, `06AA5241`, data `037D4653`) | lifecycle teardown with `g_retailRegularRendererLifecycleMode (AFAD5F0)` in {3,4}; queues alt record, swaps via manager+0x40 if the current record differs, `ApplyRetailQueuedRenderCallbackRecord(0)`, later releases regular owners (admission CAS 0->5) and sets lifecycle mode **0**. |
| `04117591` | same function | lifecycle mode **5** (after toggling `RenderPhaseList` bytes `+1875/+1876`). Mode 1 instead restores `AFAD608` (the regular record saved by `HandoffToRetailRegularRenderer 05307AC0`). |
| `06AAC405` | `sub_6AAC210` (vtable method, data ref `069F9E71`) | lifecycle mode `!= 0` -> queue **regular** record (`06AAC3xx` branch, byte `BF0E1CC[E6B6FE8]` set); mode `== 0` -> queue **alt** iff `byte_AFAD5DC` (set to 1 during `RetireRetailStartupRendererOwners 04498930`) **or** `(!A && !B && !byte_C353121 && sub_79A400())`, where A/B = component-table entries `0x1C46AD2` / `0xBAAB6434` of `[E76F518]` whose `vfunc+56()->byte[+34]==2`; otherwise clears the record. |

Why it is selected in the observed boot [I]: lifecycle mode is 0 (no regular-renderer lifecycle active) and the `sub_6AAC210` gate holds. The static data cannot say which of `AFAD5DC` / `sub_79A400` is true in world, nor why mode 5 (where `0113C130` itself runs the world scene through `RenderFrameWithTemporalReconstruction(-1)`, v44==5 at 0113C130:831) is not active. **Do not guard on it** — add log-once probes (AGENTS.md) at `05308C40` entry and the three queue sites: `AFAD5F0`, `AFAD5DC`, `C353121`, `sub_79A400()` result, `E76F518` component bytes, `E7BBBB4`, `E384158`, `E7BBAAC`.

Consequence [R]: when this callback is current, the world scene is **not** produced by the callback; only UI, output clear, optional HDR transform and frame end. (World passes come from scheduler jobs, S5.)

## 2. Block structure (ELF VA; class: GC = GAME-CORE, R = RENDERER)

`[fs:0]-0x28` reads = "ctx#n". 21 converter TLS shims `mov reg,fs:[0]` (9 bytes `64 48 8b 04 25 00 00 00 00`, rcx variant at 053093FD) are listed in `cuts.tsv` (kind `shim`); **no cut touches a shim byte** (every window starts after a shim or lies fully inside a skipped arm).

| blk | range | what it does | class | ctx reads | title-visible CPU stores / non-ctx TLS |
|---|---|---|---|---|---|
| A | 5308C40..5C5F | prologue, stack-guard load | GC | | |
| B | 5C5F `call 0318C870 RunInitialFrameSetup`, `test al`, `je 5308EA2` | frame begin (S5 FD-BEGIN) | R (MIXED) | | begin stores are the native begin's; lifecycle globals stay stock (S5) |
| C | 5C6C `call 01140C00 BindRegularFrameRotatingConstants` | rotating frame constants | R | | title globals `RetailFrameDirtyPhaseMasks` (S3) |
| D | 5C71 `call 000B55E0 RunRetailRegularPostAdmissionOwner` | vehicle 2-layer compute (S5 FD-C25) | R | | `[0C62B9EC]/[0C62B9ED]` cleared, CPU block `0C59FE48`->root `0C59FE30` (S5) |
| E | 5C76..5CB1 | decoration lists: `mgr=[BF71BD0]`, gate `(E7BBBB3!=1 \|\| E384158==1)`, `cmpxchg [mgr+0x694] 0->1`, `call 02BB3BA0`, `[mgr+0x694]=0` | GC shell + R callee | | **`[mgr+0x694]` CAS 0->1 (5308C99), store 0 (5CAA)** stock |
| F | 5CB1..5CC0 `if [B9ADED8] call 00267740` | ped-skin workspace flush | R | | |
| G | 5CC0..5CCF, 5CE9..5CF8 ... | `ThirdFinishWeakCell` (`A3E9CC0`) / `A3E9CC8` weak hooks, `call 0` | dead (cell==0; enforced by `finish_and_present` ensure) | | |
| H | 5CCF..5CE9 | `ctx#1`; `SwitchRetailLegacyCommandRange(ctx, 0xBB)` | R | 5CDD | |
| I | 5CE9..5D65 | camera pick: `idx = byte[fs-0x3F8] + (qword[fs-0x20]!=0) + byte[fs-0x144]`, `cam=RendererStartupContextArray[idx]` (`E3D0370`) | GC (TLS reads) | | |
| J | 5D65 `call 00136AE0 ActivateCameraForRendererWorker(cam,1)` | camera activation | R (stock CPU helper; its `0196D630` is an entry cut) | | |
| K | 5D6A..5E5D | ctx#2: `+0x1221C=[E7691C2]` (raster preset 1), `+0x1221E=[E6B6664]` (depth less), `+0x12228=[E7693F0]` (colour mask all) + dirty bits `+0x123B0` b19/b20, `+0x123B2\|=0x20`; weak arms 5DC3..5E2F | R | 5D88 (**fault 5D8F**), 5DDB, 5E38 | ctx only |
| L | 5E5D..5EFA | `r12b=[E7BBBB4]` (HDR); depth `rbx`: mode1 -> `g_retailSceneOptionalDisplayDepth`/`TemporalReconstructionInputReference08` by extent compare; else admission==4 && owner -> `xchg [depthOwner+0x20],[E555D6C]+3`; else 0 | GC | | **`xchg [AFAEE10+0x20]` (5EF3), only if `AFAEDF0==4`** |
| M | 5EFA..5F2E | colour: HDR&&mode1&&(`r12b`\|`[fs-0x418]`) -> `g_retailSceneModeSelectedColorTarget`, else `RendererOutputColorTargetArray[RendererSelectedOutputIndex]` -> `r15` | GC | (`fs-0x418` TLS) | |
| N | 5F69 (live arm)..5309092 | ctx#3: `SelectRenderPhaseColorTargets(ctx, r15!=0, &r15, 1)`, `SelectRenderPhaseDepthTarget(ctx, rbx,1,0)`, `+0x1222C=1`, `+0x123B2\|=0x40`, `+0x12124=1`, clear colour = unpack_rgba8(`[AFAD5D8]`)/255, `call 022EDB90 ClearRetailBoundRenderTargets(ctx,0xFF,&rgba,0,0,0)`. Weak twin arm 5F38.. dead. Depth-format tweak stubs 5309481/94A9/94D1/94F9 (`+0x1222A`). | R | 5F7A/(5F49), 5309042 | ctx only |
| O | 5309092..530927D | executes iff `r12b` (HDR) or `[E7BBAAC]==1`: ctx#4/#5, 2nd target = `RendererAlternateOutputTargetArray[idx]` or `g_orderedUiSourceCell5C0` (if `5B8==1 && (E7BBBB3!=1\|\|E384158==1)`), `PrepareSelectedRenderTargets(ctx,255,0,0)` @53091AE, 2nd clear @5309278 | R | 53090BC, 5309122, 530922D | ctx only |
| P | 530927D..53092AE | `[fs-0x12B0]=0`, `cmpxchg [E76B1F8]`, `scePthreadYield` import | GC | | `[fs-0x12B0]`, `E76B1F8[0]` stock |
| Q | 53092AE `call 011EE4D0(0, 8)` | end-of-pass: `C353120=0; A96CC44=1`, `FinishRenderPhaseComputePass 011FF620`, `260E610(1)`, raster preset 2 / ClearDisabledDepthStencil / stencil mask 255 / colour mask `A96CC46`, constants, deferred records `sub_6E38DB0` over `C342EE0+32008*UpdateIdx` (80 B, count `+32000`), re-assert preset 1 / depth less, optional IM blit slot restore, `260E610(0)` | R | ctx inside | **`byte_C353120=0`, `byte_A96CC44=1`** |
| R | 53092B3..5309373 | `RetailFrameSchedulerEnableByte==1` (`AF08870`): once-guard `AFA9500` + `sub_3E53970` (frame-scheduler owner ctor, CPU), `AF08870=1`; `AF08888==1`: ordered-UI bank walk: `bank=AFAA0E4`, records `AFAA0C0[bank]`, count `AFAA0D8[bank]`, stride 0x30 (`vt+0x18 != ReturnRetailOrderedRecordBaseStride` -> `[vt-0x18]`), draw iff `[+0x10]==1 && [+0x11]==0 && int[+8]>=10000` via **`call [vt+0x30]`** | GC loop; R callee = record draw virtual | | `AF08870=1` (53092D5, 53092F0) stock |
| S | 5309373..53093D5 | `E76B1F8[[fs-0x12B0]]=0` (5309388), `[fs-0x12B0]=-1`, weak, **ctx#6** `if +0x1222C==1: =0` | GC + R | 53093BE | TLS/E76B1F8 stock |
| T | 53093D5; HDR arm 53095CC..53096FF, 5309712 | iff `[E7BBBB4]==1` && `[E384158]==1` && (`r12b` \| `[fs-0x418]!=0`): colour `rbx` (`g_retailSceneModeSelectedColorTarget` or `RendererOutputColorTargetArray[..]`); if `r12b && !secondary`: `02F5F0C0(rdi = (5B8==1 && (B3!=1\|\|mode==1)) ? [5C0] : 0, rsi=rbx)` **@5309677 BlendSeparateUiIntoHdrScene**; always `64FDA40(0, rbx, 1)` **@5309686 TransformCompositedHdrSceneToPrimary** | R | (`fs-0x418` TLS) | |
| U | 53093E2..5309453 | `sem=[0BF1B132 g_retailImBlitOptionalTextureSemantic]` (u16); if nonzero: `ctx#7`, `ctx[+0x40+8*(sem>>2)] = [RetailImOptionalContextImage]+0x28`, `ctx+0x20 \|= 1<<(sem&3)`, `call 0092E0D0 ReplaceLegacyTextureSlotRefAndRelease(ctx, sem>>2, 0)`, `ctx[+0x6200+2*(sem>>2)]=0` | R | 5309414 | ctx only |
| V | 5309453..5309475 | stack-guard check, epilogue, **`jmp 01A1E520`** | GC | | |

Notes [R]: (1) ctx reads in total: 5CDD, 5D88, 5DDB(weak), 5E38(weak), 5F49(weak), 5F7A, 5309042, 53090BC, 5309122, 530922D, 53093BE, 5309414 (+ weak twins). (2) Block K..N cover exactly what the regular callback does through its **native cuts 0113CB41 (`skylinevice_record_regular_attachments`) and 0113CCD9**; block Q is the one regular-side-less piece.

## 3. Block ↔ 0113C130 and native owners

| blk | 0113C130 counterpart | native owner today (installer file:line @integ) | status |
|---|---|---|---|
| B begin | `0113C923` (`RunInitialFrameSetup`) | `abi/attach_ps5_arena.py:1588,1604,1631` (inner-helper redirect: admitted regular return address `0113C928` -> `skylinevice_begin_regular_frame`; **every other caller** incl. `05308C64` -> `skylinevice_begin_startup_frame`); Rust `startup_output.rs` `skylinevice_begin_startup_frame` (later frames -> `begin_owned_frame_with(.., true, false)`, commit b45cb058) | **native, non-admitted** [R]. Frame carries no admission marker. |
| C | `0113C99C` | entry cut `sched/attach_ps5_rotating_constants_cut.py` (export `skylinevice_bind_regular_frame_rotating_constants`, abi/attach_ps5_arena.py:687,4393) | served [R] (both callers) |
| D | `0113C930` | entry cut `sched/attach_ps5_c25_frame.py` (`skylinevice_c25_frame`; doc names caller `05308C71`) | served [R] |
| E | `0113C964` | entry cut `post/attach_ps5_regular_decoration.py` (`skylinevice_decoration_scene_lists`, `post/startup_decoration_scene_lists.rs`; doc names caller `05308CA5`). `ProcessRetailDecorationSceneLists` is the renderer; the `[mgr+0x694]` CAS stays stock | served [R] |
| F | `0113C987` | entry `sched/attach_ps5_skin_flush.py` (`skylinevice_flush_skin_workspace_uploads`, null-ctx arm; symbols `FlushPedSkinWorkspaceInAlternateCallback 05308CBB`) | served [R] |
| H | `0113C9EA` (`SetRetailRegularFrameModeBeforeTargetSelection`) | regular: thunk -> `skylinevice_set_regular_frame_mode` (`abi/attach_ps5_arena.py:2351`, `startup_output.rs:5630`), requires `regular_frame_admitted`, sets `frame.mode=Some(0xBB)`. Alt site `05308CE4` reaches only the **generic entry cut** `sched/attach_ps5_renderer_context_cuts.py` -> `switch_retail_legacy_command_range` = no-op outside a native job (`native_renderer_context.rs:133`) | **gap**: `frame.mode` stays `None` -> later `set_regular_finish_mode` ensure fails [R] -> cut K0 |
| I, J | `0113D1EA/D1EE`, `0113CCD9..CCEE` | `00136AE0` is a stock CPU helper (unpatched at D1EE); `0196D630`/`011E0630` entry cuts (`renderer_context_cuts.py`); alias camera arm `frame/attach_ps5_regular_alias_camera.py` is regular-only | served for J [R]; the **Restored camera step** is published by the terminal export (below) |
| K presets | none as such; the regular route's states live in the native pass (`record_regular_pass`, `color_mask: 0xff`, `depth_selectors`) | none | **no native owner** (ctx-only; native state = raster id `[E7691C2]`, depth id `[E6B6664]`, colour-mask id `[E7693F0]`) -> K1 |
| N bind+clear | `0113CBCD..CCD4` (`SelectRenderPhaseColorTargets/DepthTarget/PrepareSelectedRenderTargets/ClearRetailBoundRenderTargets`) | cut `0113CB41` -> `skylinevice_record_regular_attachments(image,color,depth)` (`abi/attach_ps5_arena.py:2361`, `startup_output.rs:5657`; selected-primary arm `record_primary_regular_attachments` `startup_output.rs:5875`). Requires `regular_frame_admitted`, `frame.mode==0xBB`, `RendererHdrOutputEnable==0`, secondary 0, **clear tuple == (0,0,0,1)** (alt clears `unpack([AFAD5D8])`; stock default `0xFF000000`=(0,0,0,1) via `0626AD10`/`0113C130:371`) | **gap**: admission word, clear colour must be a parameter -> K2 |
| N colour value | `064AA3C0(0)` fallback = `E7BBB58[E7BB968]` is **null natively**; native primary token `regular_primary_token()` | `abi/startup_arena_regular_composition.rs:27`, `sched/attach_ps5_regular_mode1.py` | [R] for regular; [I] the same null applies to `RendererOutputColorTargetArray[idx]` read at 5308F2E -> native owner must treat `r15==0` as "native primary lease" |
| O | `0113CF1E..` secondary/HDR route (`0113D73x..DB06`, `BindRetailRegularCallbackTargets 053084E0`) | none: `0113D9D4`/`0113DA4D` are **UD2 stamps** (`abi/attach_ps5_arena.py:4746-4747`) | no native owner; named refusal |
| P, R-guard, V | `0113C61C/C6D4` frame-scheduler guard | stock CPU | GC |
| Q | none (`sub_11EE4D0` has no `0113C130` caller; callers `011EDF61 RenderPhaseType7`, `02DA680E.. RecordRetailOrderedUiCompositePass_Phase30Job`, `053092AE`). S3 lists it "dead behind an entry". No installer/crate names it | **no native owner** -> K5 |
| R loop | `RenderRetailOrderedUiOrMovie 031B6BA0` -> `DrawOrderedUiRecordBanks 018E4600` second pass (identical test `+0x10==1,+0x11==0,int[+8]>=10000`, `vt+0x30`) | record draw bodies use the S6-UI / ordered-UI native owners (`ui/startup_ui_composite.rs`, `startup_ui_draw::ui_rectangles`); they need native UI scope state (`frame.regular_ui`) that regular creates at `0113CF44`/`0113D10C..D122` (`skylinevice_record_regular_ui_prepass`, `_prepare_regular_ui_output`, `_restore_regular_ui_attachments`, `abi/attach_ps5_arena.py:2391,2404,2419`) | **gap**: no UI-state creation on this route -> K2 must create it |
| S flag | `0113D122` restore | `skylinevice_restore_regular_ui_attachments` (requires admission, weak cells 0) | K7 |
| T HDR | `0113D9C5..DA4D` | none (stamped) ; `skylinevice_thread_render_state OP_COMPOSITE` **refuses** HDR composite (`ui/startup_ui_composite.rs:524-569`); `ui/startup_composition.rs` models `alternate_path=0E7BBBB4==1` but only for the `D213` call | **no native owner** -> K8a/K8b named refusals |
| terminal write | `0113D1FC` (`skylinevice_record_regular_direct_primary`, `sched/attach_ps5_regular_mode1.py`) and `0113D213` (`skylinevice_compose_regular_ui`, `abi/attach_ps5_arena.py:2431`) | requires admission, `RendererHdr==0`, secondary 0, TLS-0x28==0, camera idx identity; publishes `CameraStep::Restored` (`startup_arena_regular_composition.rs:116-227`) | **gap**: admission -> K7 reuses `regular_output(image, None, tls)` |
| U | none in 0113C130 | none | no owner -> K9 |
| frame end | `0113D221`, `0113D797` (calls) | see §4 | |
| `sub_3E53970` | `0113C61C`, `0113C6D4` | CPU once-ctor of `RetailFrameSchedulerOwner`; stock | GC |
| `sub_64FDA40` | `0113DA4D` | none | HDR->primary (ACES, pass 26 per `docs/design/rsf-integration-design.md:105`) |
| `02F5F0C0` | `0113D213` (SDR arm, native), `0113D9D4` (stamped) | here `05309677` = **HDR arm** (`E7BBBB4==1` branch of 02F5F0C0, pass 28 `CS_BLIT_UI_SDR_TO_BACKBUFFER`) | no owner |

## 4. Frame end

[R] `05309475 jmp 01A1E520` after the full epilogue (the regular path `call`s it at `0113D221/0113D797`, then releases admission and the `E76B1F8` byte; alt did the `E76B1F8` release earlier in block S, and never held admission). `01A1E520`: `1203FF0`, `SelectAndActivateIndexedCamera 01959330`, weak, `011F5120(ctx,0xC0)` @`01A1E551`, scheduler once-guard, cleanup root (`RunSchedulerFrameCleanupTarget` x2 if `[root+0x5C]&1`), `FinishRetailFrameEnd 01A1D7F0` @`01A1E599`, `ProcessRetailDeferredStreamingReleases(0,192)`.
The regular **frame-end/present owner** is the thunk pair in `abi/attach_ps5_arena.py:2445-2460`: `01A1E551` -> `skylinevice_set_regular_finish_mode` (`ui/startup_regular_ui.rs:214`), `01A1E599` -> `skylinevice_finish_and_present_regular_frame` (`abi/startup_regular_finish_facade.rs:33`); the thunks are keyed on the **site**, so the alternate caller reaches the same native submit/present [R]. Clones for other callers: `frame/attach_ps5_third_finish.py` (`06F705E0`), first-frame variant.
Preconditions both exports enforce [R]; status for the alt path:
1. `regular_frame_admitted(image)` = `AFAEDF0 == 4` (`sv-core/startup_title_memory.rs:47`) — **false** (alt never takes it).
2. `frame.mode == Some(0xBB)` (finish-mode) — not set (gap H).
3. `frame.regular_ui` present with `primary_write.is_some()` and `restored` — nothing creates it.
4. `frame.camera.step == Restored` — only published by the terminal export.
5. `frame.primary` lease + `frame.regular_pass` — created only by `record_regular_attachments`.
6. `ThirdFinishWeakCell==0`, `RendererInitialFrameSetupObject==0`, `FrameSlotFreeListHead==-1`, secondary 0, stamp ring native, pacing (`RegularPacing::read`) — shared; pacing is [I]: alt never calls `UpdateRetailCpuFramePacing` (0113C130 does, :636).
Required change (spec, not code): replace the title-word check by a per-frame native marker set by the begin (`Regular` vs `NonAdmitted`), leaving `AFAEDF0` stock. Title-visible admission state must **not** be written by the alt path (stock never does).
Result today [R]: finish-mode thunk -> `ud2` after K0 is added; before K0 the range-cut no-ops and the first refusal is the same thunk. The native recording from `05308C5F` is therefore **never submitted** until 1-5 are produced.

## 5. Cut plan (see `cuts.tsv`)

K0 `05308CE4` call -> frame-mode export without admission. K1 `05308D82` -> presets. K2 `05308F72` -> bind+clear+UI-state creation (args `r15`,`rbx`,`r12b`, clear `[AFAD5D8]`). K3 `053090BC` named refusal (HDR/secondary second target). K5 `053092AE` -> end-of-pass (`11EE4D0(0,8)`). K7 `053093BE..53093D5` -> UI restore + terminal direct primary write. K8a/b `05309677`, `05309686` named refusals. K9 `053093F1..5309453` -> optional IM blit slot. No cut: B,C,D,E,F (entry cuts), I,J,L,M,P,R,V (GC), tail jump. Native actions per row are the same exports as regular where they exist (relaxed to the per-frame marker), plus 4 small new owners (K1, K5, K9, K3/K8 refusals).

Title-visible stores in cut spans and their handling: **none inside K0..K2, K7, K9 spans** (ctx only); K5 span's callee writes `C353120=0`, `A96CC44=1` -> the K5 owner must replay them in stock order (first, before `FinishRenderPhaseComputePass` equivalent); block L's `xchg [AFAEE10+0x20]` stays stock (outside every span).

## 6. Open questions [I]

1. Which gate in `sub_6AAC210` / `041170F0` selected alt in the boot (probes above); is lifecycle mode ever 5 on our build.
2. Does alt run in SDR single-output only (`E7BBBB4==0`, `E7BBAAC==0`)? `ui/startup_ui_composite.rs` header says both flags are 0 on the retained path; if HDR is ever on, K3/K8 need real owners (blend pass 28 + ACES pass 26).
3. `RendererOutputColorTargetArray[idx]` (`E7BBB58`) null natively -> r15==0 means primary; confirm with one trace of `r15`/`rbx` at K2.
4. `frame.roots/frame.constants` presence for non-admitted later frames (needed by K0's reused checks); `sample_zero_pixels==0xF` and pending scissor for K2 clear coverage.
5. Whether `record_regular_ui_prepass`-style UI state (frame.regular_ui) is required by the record draws for `>=10000` records, or can be created lazily at K2; which records are `>=10000` in world (fade/system overlays) — log once.
6. `g_retailImBlitOptionalTextureSemantic` (`0BF1B132`, u16): value in world, `RetailImOptionalContextImage+0x28` native view identity (K9).
7. Pacing for non-regular frames (`UpdateRetailCpuFramePacing` skipped).
8. Whether `sub_6E38DB0` deferred records (`C342EE0` bank) are non-empty in world (Bink/script quads, cf. `ui/startup_bink_ui_frame.rs:663`).
