# AB6: implementation contract PO-20, PO-27 ("menu postfx") and PO-26, PO-28 (tail)

Static mapping, no code edits, no boot. Tags: [R] read in a cited source this session, [I] inferred, [?] not established.
Sources: `S5/passlist_post_03837D00.tsv` (seq/callee/gates), `post/native_post/{table.rs,chain.rs,output_select.rs,compute.rs}` and `post/native_post/diagnosis/{README,exposure-join,output-routing}.md` + `output_initialization_evidence/` (worktree `G:/sv-wt/integ`), pseudo-C `target/pseudoc/**`, `ui/startup_bink_ui_frame.rs`, `ui/startup_bink_draw.rs`, `U3-job30-contract.md`, `S-ingame-frame-end.md`. Companion to U3 (W6 = PO-20/27, W7 = PO-26/28 + Bink).
All VAs are original ELF VAs, all `03837D00` (RenderFrameWithTemporalReconstruction) call sites.

## 0. Corrections to the inherited labels (read first)

The names "menu postfx" (PO-20/PO-27) are misleading. The diagnosis tree in the worktree supersedes `post.tsv`/`table.rs` wording:

| Inherited claim | Finding [R] |
|---|---|
| PO-20 seq113 `0384B53D` is a menu compute gated `gBF0E700==2` | It is **DepthUpscale** (`postfx` technique hash `6E413D11`, relative 18, **CS935**, 8x8x1, dispatch `ceil(backingW/8) x ceil(backingH/8) x 1`). `BF0E700==2` gates only semantic dictionary setup (`012DE4A0`), not the dispatch. It runs only on the **unequal-extent arm** (`0384B0A2`, render `D6FABB0/B4` != display `D6FF360/364`). The equal arm is the depth copy at `0384AFE4` (end of PO-19 span, separate prerequisite t_40b5380a, not CS935). A depth operation, not a colour pass. |
| PO-27 seq196 `03857016` is a menu `postfx` 1x1x1 compute | It is **avgLuminanceCompute** (`AvgLuminanceTechnique` hash `B71584AA`, relative 15/16/17 = CS48/49/50, 1x1x1). Writes the 16 B exposure/lux bank (`alias+48[1-j]`), not presentation colour. Same site as `exposure_record.rs:223`. |
| `BuildMenuPostfxConstantsAndBindings 0197AF70` only builds constants | Misnamed. `012DE6D0 -> 012DE850 -> 0197AF70 -> 0197B3A0` issues a real 3-vertex `RendererDrawAuto(count 3, first 3)` with `postfx` relative 25/26/29/32. |
| PO-26 = radar + model + Bink only | seq192-193 (`sub_65272F0`, `sub_12DE6D0` at `038563E1`) are the **final normalization into the stable selected output** (scene result -> `E7BBB58[E7BB968]`). That is the main-view colour writer, independent of radar/Bink. |
| PO-28 = tail, `Skip` safe | PO-28 contains late blur/compute that mutate the scene tuple, and PO-26 contains the selected-output normalization. Both must be `RefuseOutput` (not `Skip`) once PO-25 has a recorder (U3 obs. b, confirmed by output-routing.md). |

## 1. Shared inputs (all four passes)

- Frame record: `output_select.rs` already exists in the worktree (job-30 step 4 selector, `FrameRecord`, constants `E7BBAAC/E7BBB58/E7BB968/BF1A5B0/E7BBBB4/E384158`). Selected output = `E7BBB58[E7BB968]` (native: primary lease for `(output generation, frame.output_slot)`), except the HDR/transient/TLS-418 override `BF1A5B0` and the secondary arm `E7BBB68[idx]`. Companion `E7BBB60[idx]`. [R]
- Staging/scene tuples (output-routing.md): scene tuple `(A..G)` at outer RSP+2E0 seeded `(BF1A3A0,BF1A3A8,0,BF0F148,BF0F150,0,0)`; staging tuple RSP+280 seeded `(CD4E250,0,0,selected,0,0,0)`; resize arm replaces B/D/E with `BF1A620/CD26080/BF0F210`. Stable selected view is saved at RSP+100 and never replaced by later tuple swaps. Working target `BF0E1D0` (key 12124323, formats 18/1A) is not the selected output.
- Native program source: `ComputeProgram::prepare/record` (`compute.rs`) for compute; graphics via `sv-shader` effect registry through `EffectReadiness`/`link_graphics_pass`; the raster helper for 3-vertex draws should be the same one `startup_composition`/`temporal_blit.rs` (`062EA5B0`) uses [I].
- Mounted FXDB identities (init member `E980000` for `im`/`postfx_footage`, base member `40000` for the rest) are the 1.0 reference; recorders must verify hash/stage join against the live mount [R diagnosis README].
- CPU constants and capability queries stay stock CPU (see "Let the game's code run"). A recorder is needed only where a GPU operation exists.

## 2. PO-20 (seq113-122, range 165, policy today RefuseOutput)

Order is the passlist order. Gates are title cells; none are sampled in-game (post.md: only loading sampled), so "active in-game" = [?] unless stated.

| seq | VA | callee | gate | operation / program | inputs -> outputs | notes |
|---|---|---|---|---|---|---|
| 113 | `0384B53D` | `RecordScheduledItemComputeDispatch` | unequal render/display extent arm (`0384B0A2`); `gBF0E700==0x2` listed but does not gate the dispatch | `postfx`, hash `6E413D11`, relative 18, CS935, 8x8x1; consts `W,H,0,0`, bounds `x<W,y<H` | sampled depth USER2+0 = scene DEPTH plane (`BF1A428` backing, native `SCENE_ATTACHMENTS[5]` D32S8, `0384AE80`) -> storage image USER2+20 = `BF0F138` writable plane over `BF0F130` display-suffix depth (D32, `0384B323`); consts USER2[40]+0 | **Active in-game only if render != display extent (scaling/DLSS-like). [?] at 1.0 default.** Native D32 has no storage usage: needs a typed R32F intermediate + full-depth publication (`output_initialization_evidence`), never a D32 storage view. Emitted image is read+write (preservation read); output counts initialized only after a real full-coverage writer. |
| 114 | `0384B677..B6E2` x2 | `sub_82129A0` | none | `SelectRenderPhaseColorTargets/DepthTarget` x2 | selects working target R12 (`0384B640/6AB`) | scope bind only; CPU state |
| 115 | `0384B722` | `sub_8167A30` | `gD42AE18==0`, `gCD25CD8==0`, `gCD26168==0` | [?] role not recovered | [?] | decompile before wiring; stock CPU may run it |
| 116 | `0384B7B6` | `RecordPostFxTechniqueFullscreenDraw` = `0646CA00` | none | `EntityMask`, `PostFxMask` hash `4337BFFE`, relative 0, VS3/PS406 (constructor `029A0F70:218..225`, `BED1F04` lookup `1127727102`) | in1/in2 = `BF6DF20/BF6DF30` backings; **dest = arg4** (selected colour); PS406 samples USER2+0/+20, consts USER2[40]+0 | not a `postfx` recipe. Dest is a working or selected target depending on staging tuple. |
| 117 | `0384BAF6` | `Row180InternAltImBind` | `gBED1F82..85==0`, `gBED1F86==1` | CPU im bind + command-context rollover | state only | stock CPU |
| 118 | `0384BC42` | `RecordPostFxTechniqueRectangleB` = `06463960` | none | `init im`, `blit_draw` hash `AFFD2FC6`, relative 0, VS4/PS10; 24 B vertex stream, 96 B consts | source = arg1 (semantic `212469A4`), **dest = arg2** | direction opposite to 119 |
| 119 | `0384BF4F` | `RecordPostFxTechniqueRectangle` = `064A9C80` | `gBED1F80..84==0` | same program | **source = arg2, dest = arg1** | |
| 120 | `0384C07B` | `RendererCopyRegion` (`0026A900`) | `g_retailHdrOutputEnable==1` | 4-byte buffer transfer into `BF0BFB0` (descriptor index of the selected image; count 1, stride 4, flags 108h, **not** 264 B) | not an image copy | native: semantic image publication replacing the descriptor index; never a colour write, no heap-index shim |
| 121 | `0384C101` | `RecordPostFxTechniqueRectangle` `064A9C80` | none | as 119 | working/staging target | |
| 122 | `0384C21F` | `RecordPostFxTechniqueFullscreenDraw` `0646CA00` | `gA3E9C98==0` | as 116 | dest arg4 = selected colour | `0384C289..C377` then selects `selected` and seeds the staging tuple |

PO-20 outputs: a depth image (113), working/staging colour (114-121), selected colour only when the staging tuple resolves to it (116/122). Policy: keep `RefuseOutput` until 113 (when its arm is taken), 116, 118/119/121, 122 have recorders; 115/117/120 are CPU or publication-only.

## 3. PO-27 (seq194-197, range 174, RefuseOutput)

Preceded (outside PO-26..28 rows) by the inline mode-select copies (`TEMPORAL_POINTS`: `03856B0F/B38/B67`, `038570C2` -> out-of-line blocks `038581AB..03858267`) which are CPU `B3D212C` stores handled by `temporal.rs`.

| seq | VA | callee | gate | operation | inputs -> outputs |
|---|---|---|---|---|---|
| 194 | `0385674F` | `BuildMenuPostfxConstantsAndBindings 0197AF70` (via `012DE6D0 -> 012DE850`) | none (branch on `0385643F`) | `postfx` base, hash `6E413D11`, **relative 26** (PS1914, menu / scaled-source route): `0385643F` condition `C042D18/CD74850 != D6FF360/364` binds `BF0F0F0` at `0385669E`; constants 96 B + 1392 B (`0197B05B/B103` transient publishes, only when `BF0E700==2`); 3 verts first 3 | source registry semantic `E2184FED` (black fallback `D5B8A0FD`) -> dest = full-width wrapper arg3 = **`BF0F0F0`** or saved selected primary, depending on branch |
| 195 | `0385681B`, `038568E4` | `sub_12DE6D0` x2 | `per-view settings+11D64==1` for the second | `postfx` **relative 25** (PS1913 linear copy; config `B3D1518`) | staging `G?:A` backing -> `BF0F0F0` (`038568B8..68E4`). Not the reverse of 194 |
| 196 | `03857016` | `RecordScheduledItemComputeDispatch` | `gE3BDD41==0`, `gB3D2128==0`, `B3D2130 in {2,5,6}` | `avgLuminanceCompute`, hash `B71584AA`, relative 15 (mode 6) / 16 (modes >=2 except 6) / 17 (mode 5, CS50, not emulated: native mode5->6); all 1x1x1; consts USER2[80]+0 | read root `[BF03728+38+8*j]` (semantic `E7EB5E33`, USER2+0; CS49/50 only), sampled luminance `40D6CB7B` USER2+10, (CS50: `37847962` USER2+30, image `D43E2341` USER2+60); write alias `+48+8*(1-j)` via `268B3496` USER2+50. j = `BF03ABC` XORed at `0626AB94`. Writer must have a WAR dependency after earlier temporal common readers (`0091E330`, CS2640/2646). Existing owners: `exposure_owner.rs`, `exposure_record.rs` (site constant `0x03857016` already present), `temporal.rs` |
| 197 | `03857754` | `RecordPostFxFootage` = `062BBE30` | `gE3BDD41==0`, `gB3D2128==0`, `B3D2130==5`, `A3E9CD0==0`, `E7BBAAC==1` (secondary enabled) | init `postfx_footage` blend/displacement (29 techniques x 5 relative recipes; selector from layer fields); optional secondary clear at `03857473` | footage owner (`g_retailPostFxFootageOwner`) -> `E7BBB68[idx]` secondary output (separate from primary) |

Active in-game: 196 yes whenever its temporal-mode/gates are met (mode 6 policy => relative 15) [I]; 197 only with a secondary output (not the single-window Windows presenter) [I]; 194/195 are the **resize/scaling/HDR menu route**: active only when render extent != display extent or the per-view setting is 1 [?]. Blocking frontier B-FOOTAGE: selected footage raster stages fail current lowering (only one inventoried stage succeeds); 197 is a refusal until closed. CPU stores `BF0DE51` (`038575B3`) and `0C036A00/20/30/38` (`03858A6F+`) stay stock.

## 4. PO-26 (seq181-193, range 174, policy today Skip -> must be RefuseOutput for 192/193)

| seq | VA | callee | gate | operation | Native owner / output |
|---|---|---|---|---|---|
| 181 | `038539D9` | `EvaluateRetailCameraAgainstTlsActiveCamera` | `gA3E9C98==0`, `gA3E9CC8==0` | CPU camera check + `SelectRenderPhaseColorTargets x2/Depth x1/PrepareSelectedRenderTargets` | scope attach to selected output [?] |
| 182 | `03853BBB` | `ActivateCameraForRendererWorker` | `gA3E9CC8==0` | CPU camera | stock |
| 183 | `038549B8` | `DrawDrawableModelLod` = `00322D80` | `g_retailHdrOutputEnable==1` | game-core drawable list submit (dispatches `0031CB40`); overlay model draw | **game-core model draw: keep it as the model-draw owner (native_geometry); do not reimplement here.** Output = current bound colour (selected / HDR override). Hooks via existing native geometry path [I] |
| 184 | `03854A21` | `SelectRotatingRootChildByLiveSerial` | none | CPU | stock |
| 185 | `03855316` | `ApplyRetailRectanglePassAndDrawState` = `00074A50` | `gA3E9C98==0`, `gA3E9CC8==0` | **radar** effect `D519BF8` rectangle draw (effect_cells `radar`), memcpy/memset + transient constants publish | radar pass, graphics recorder via effect registry; target = selected output colour [I]. Radar is a gameplay HUD element: **active in-game** (gates false == normal) [I] |
| 186-187 | `03855508`, `038555B7` | `ActivateViewportCameraConstants`, `ActivateCameraForRendererWorker` | none | CPU camera + rollover | stock |
| 188-190 | `03855613`, `0385563D`, `0385566A` | `RecordPostFxFullscreenDraw` (`062A8550`), `...WithConstants` (`062A8B60`), `DrawPostFxImRectangle` (`062A90F0`) | none | fullscreen / IM rectangle overlay draws | graphics recorders; programs [?] (resolve via `ResolveRetailTechniquePassAndRecipe` at runtime) |
| 191 | `0385598A` | `DrawRetailBinkMovieToSelectedTarget` = `02D20AC0` | in body: `a1+1308`, `a1+1301`, `a1+1402/1403` or `a1+1320 in {37,44}`; `a1+8` object state byte 452 ==11 etc. | **offscreen Bink plane pass** into the selected target: `FinishRenderPhaseComputePass`, `SelectRenderPhaseColorTargets(ctx, a2!=0, &a2,1)`, depth 0, sets ctx bits, builds rectangle via `RetailRectangleDrawVertexCount/InstanceCount/FirstVertex[v]`, then `ApplyRetailRectanglePassAndDrawState` and the stock extract `089E0AB0` | **Existing owner: `ui/startup_bink_draw.rs`** (`skylinevice_bink_prepare_draw`, lane `Offscreen` keyed on `RetailBinkOffscreenExtractCall+5`; rage_bink passes `bink_opaque/bink_alpha/bink_hdr_opaque/bink_hdr_alpha`, 24 B vertex stride, bindings TEXTURE 1..4/LUT 6/VIDEO 7/TRANSFORM 8/PROJECTION 9; frames in `startup_bink_frames`). `startup_bink_ui_frame.rs` is the **UI-video-layer** owner for `081A8A40` (`bink_script_im`), not this path. Active in-game only during an in-world movie (TV, cutscene overlay) [?]; stock CPU (extraction) runs, so only ensure the selected target + viewport of the job-30 selector is what `prepare_draw` binds |
| 192 | `03855EA6` | `sub_65272F0` | `gC061984, gC05FDAC, gC062224, gC062990, gC0630A0 ==0` | start of final normalization [?] role not recovered (70-line function) | CPU/bookkeeping [?] |
| 193 | `038563E1` | `sub_12DE6D0` | `g_retailHdrOutputEnable==0` | **final normalization: scene result -> stable selected output** (see below) | the main-view colour writer |

Normalization branch table (output-routing.md, ELF `03855EAB..03856948`, destination always RSP+100 = selected) [R]:

1. saved RSP+A0 (resize flag AND temporal mode==1) != 0: staging `G?:A` backing -> selected, `postfx` relative 26 (config `B3D16E0`), helper `012DE6D0` (`0385617D/61EF -> 03856253 -> 038563E1`).
2. RSP+A0==0, owner-adjusted dims >= `CD4E260/64`, `G?:A == RSP+100`: identity, no write.
3. same compare, `G?:A != RSP+100`: `postfx` relative 25 linear copy (config `B3D1540+16*rel`); source format 18 / dest 1C with HDR byte `E7BBBB4==0` -> relative 32 PS1920 dither; draw at `03856078 -> 0385681B`.
4. owner dims smaller and active owner non-null: native TAA2 vslot8 resolve (source registry -> default sampled view `062EA5A1`; relative 5 or 9 if owner+99==1, HDR==0, src format 18, dst 1C) -> selected. `temporal_blit.rs` / `062EA5B0`.
5. smaller dims, owner null: no writer; parent must treat selected as not produced by this arm (report, don't fabricate).
6. then `0385643F` menu/scale (`BF0F0F0`) = PO-27 seq194; `038568B8..68E4` = PO-27 seq195.

Gates for the in-game path: arm 3 and arm 4 are the regular cases; which one fires depends on `RSP+A0`, extents and `E7BBBB4` [?, not sampled in-game].

## 5. PO-28 (seq198-214, range 174, Skip today -> RefuseOutput)

| seq | VA | callee | gate | operation | owner / output |
|---|---|---|---|---|---|
| 198 | `038579F8` | `BuildRetailRegularContextConstantPayloads` | none | CPU constants + `SelectRenderPhaseColor/DepthTargets` | stock CPU; scope attach |
| 199 | `03857A62` | `SetRetailImDrawModeAndInputs` | `E7BBBB4==0` | CPU im state | stock |
| 200-202 | `03857BF8`, `03857C82`, `03857C8F` | `ReserveRetailTransientVertexStream`, `DrawRetailRectangleAndReleaseTransientVertices`, `sub_11ED530` | none | IM rectangle draw (vertex stream reserve + rectangle) | graphics recorder via `im` registry; program/dest [?] (not recovered; likely HDR/SDR conversion rect when HDR==0) |
| 203 | `03857CD3` | `sub_6527290` | none | [?] | decompile |
| 204 | `03857EA5` | `BuildHdrPaperWhiteConstants` = `062BB920` | one-time guard `B3D2B50` | CPU constant build only (49 lines) | stock CPU, no GPU recorder |
| 205-210 | `0385810D..038584C7` | `QueryTemporalReconstructionCapabilityFlags` x12 | `E0E7650`, `B3D212C` | CPU capability flags | stock (modelled by `temporal.rs`) |
| 211 | `03858619..03858711` x2 | `RendererCopyRegion` | `E384158==1`, `gA3E9DB8==0` | two copies, HDR/transient only | native copy recorder: selected scene colour <-> `BF1A5B0` scene-mode target [I] |
| 212 | `03858C7F` | `RecordBlurFiltersPass` raw0 | `A3E9CD0==0` | blur `BlurFilters` config table (`blur-configs.tsv`), recipe 0 | **receives scene tuple RSP+2E0** (not staging); shared blur recorder (W3) |
| 213 | `03858E4E` | `RecordScheduledItemComputeDispatch` | none (inside 212-214 path) | compute item with `BindClassedDictionaryTextureBacking` x1 [?] | `ComputeProgram`; effect/recipe not recovered |
| 214 | `03859A27` | `RecordBlurFiltersPass` | `gBED1F84..85==0`, `gBED1F86==1`, `E384158==1`, `gA3E9DB8==0` | late raw0 blur | scene tuple again; CPU guard/pthread noise in body is stock |

PO-28 is the last GPU producer before `02F5F0C0` per S-ingame-frame-end; active in-game for 212/214 only under the gates above (HDR-transient arm [I]). In an SDR single-window world frame, 199-203 (HDR==0) and 198 are the likely executed rows; 211/214 need `E384158==1`.

## 6. Order and dependencies

Chain order (unchanged): PO-19 -> PO-20 -> PO-21..24 -> PO-25 -> PO-26 (radar/model/Bink, then normalization 192/193) -> PO-27 (194/195 menu scale, 196 exposure, 197 footage) -> PO-28 -> `02F5F0C0` ordered-UI composite -> Scaleform -> `02F5F0C0` tail (U3). Note PO-27 195/196 order relative to normalization: normalization (`03855EAB..`) precedes `0385643F` (194).

Recorder split (disjoint new files `post/native_post/rec_*.rs`, one `register_recorder` each):

1. `rec_po20.rs`: 113 (CS935 + typed R32F intermediate), 116/122 (EntityMask), 118/119/121 (im blit_draw). Depends on W0, PO-19 depth copy.
2. `rec_po26_norm.rs`: seq193 normalization arms 1/3/4 + `0197B3A0` draw helper; shared with PO-27 194/195 (same `012DE6D0` helper, relative 25/26/32). One helper, three callers.
3. `rec_po27_exposure.rs`: seq196, reusing `exposure_record.rs`/`exposure_owner.rs`; needs B-TEMPORAL-SCALAR-SOURCES for the constants [R U3].
4. Radar (185), fullscreen/IM draws (188-190): graphics recorder; programs via ResolveRetailTechniquePassAndRecipe runtime join [?].
5. Bink 191: no new recorder; wire job-30 target selection into the existing `ui/startup_bink_draw.rs` offscreen lane.
6. Drawable model 183: left to game-core/native_geometry; recorder only gates/orders it.
7. PO-28: capability queries and constants CPU (stock); IM rectangle, copies, two blur calls via the W3 blur recorder with the **scene tuple**.

## 7. Open items [?]

1. Runtime values of `RSP+A0`, render/display extents, `E7BBBB4`, `E384158`, `B3D2130` in world frames decide which of 113/194/195/arm 3/arm 4/197/211/214 execute. Need one sampling boot (log-once at the gate sites), not code guards.
2. Roles of `sub_8167A30`, `sub_65272F0`, `sub_6527290`, `sub_11ED530`, and the seq213 compute (effect, recipe).
3. B-FOOTAGE (footage raster lowering) blocks 197 and `postfx_footage` layers.
4. Which targets of PO-20/28 equal the selected output vs working targets: still requires a per-pass `SelectRenderPhaseColorTargets` argument trace (U3 Q1), output-routing.md gives the tuple model.
5. Radar/Bink pass/technique ordinals not re-derived here; take them from the S5 scan and the Hex-Rays bodies of `00074A50` / `02D20AC0`.
