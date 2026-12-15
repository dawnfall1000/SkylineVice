# AH: in-game body of CompositeRetailOrderedUiHdrOutput 018E4F80 (implementation contract)

Static mapping, no code changes. Tags: [R] read in Hex-Rays `target/pseudoc/01/018E4F80.c` (and `018E4CB0`, `011EC030`, `0647FD90`, `0120ACB0`), existing docs or the integ worktree `G:/sv-wt/integ`; [I] inferred; [?] not established. Call-site VAs other than the ones already named in AB5/AB11/`startup_ui_composite.rs` were not re-derived (the decompile has no addresses); take them from `zword site` when wiring the recorder. Builds on AB5 (LUT bake, `RecordPostFxComposite`, mosaic), AB11 §6/§7, AD-post-wave1 (`012DE6D0` = postfx pass), AD5d.

## 0. Scope and the two routes

`018E4F80` has two callers: `DrawOrderedUiRecordBanks 018E4600` (`018E46CB`) and `RenderRetailOrderedUiOrMovie 031B6BA0` (`031B6D22`). Its first test is `g_retailActiveRenderCallbackRecord 0E6B7038` (two qwords at +0/+8) [R 115-116].

- **Non-empty (regular callback / menu route):** body skipped; falls to `LABEL_207` (stack guard). Nothing to do.
- **Empty (job 30 in game, live2t):** body runs. This contract covers only this arm.

The gate bits it consumes come from `MarkRetailOrderedUiRenderCallback 018E4CB0(&flags)`, which on an empty record reads the **update-thread** post bank `UiCompositePostBank 0CD4E270 + 73296*SHIDWORD(RetailUpdateThreadBufferIndex 0E6B6FE8)` (the body itself re-reads `+73296*SHIDWORD(qword_E6B6FE8)` into `_R12`, same index) [R]. If the same callback-record test fails, `Mark` returns 0 without touching flags.

## 1. Gate cells and arms taken in-game (SDR)

| # | Test (VA of cell) | In-game value | Arm taken |
|---|---|---|---|
| G0 | `0E6B7038` (`g_retailActiveRenderCallbackRecord`) both qwords | 0 | body runs |
| G1 | `RetailFrameSchedulerEnableByte` / `byte_AF08888` / `[DC90BE0+20]` (118-144) | CPU-only scheduler once-guard; falls to `LABEL_7` unless enable==1 && `AF08888`==1 && `[DC90BE0+20]`==0 | see §2; both ways reach `LABEL_7` (the third way, all true and `[+20]`!=0, skips the whole body with no GPU work; same test sits at the top of `018E4CB0`, which then returns 0) |
| G2 | `g_retailHdrOutputEnable 0E7BBBB4` ==1 **and** `RetailTransientRendererMode 0E384158` ==1 (156) | HDR off in SDR | else-arm: `v19 = &RendererOutputColorTargetArray[RendererSelectedOutputIndex]` (172). HDR+transient arm uses `g_retailSceneModeSelectedColorTarget 0BF1A5B0` (not in-game) |
| G3 | `RendererConfiguredSecondaryOutputEnable 0E7BBAAC` (`v17`) | 0 in SDR [?, confirm with the log-once in §8] | `v18 = v17 & v16 = 0` → `LABEL_20`: **v21 = 0**, secondary leg of every pass skipped (`v17 & 1` false at 457/653). If ever 1: v21 = `RendererAlternateOutputTargetArray[sel]`; if non-zero but !=1: `5B8==1 && (B3!=1 \|\| mode==1)` → `5C0 (0BF1A5C0)` else 0 |
| G4 | `g_orderedUiSourceCell5B8 0BF1A5B8`, `g_orderedUiSourceCell5C0 0BF1A5C0`, policy `g_orderedUiOutputPolicyB3 0E7BBBB3` | only reached under G3 != 0 | v21 / v25 (the secondary source). In-game SDR **not consumed**: `v21`=0, and `v25` (183-217, computed unconditionally in the `v16` arm) feeds `v130/v138` that are only used when `v17&1` |
| G5 | `Mark` result `v16` (flags `v155` at stack) | = `post-flags != 0 \|\| byte +404` | `v16==0` → §6 short path; `v16==1` → §4 chain |
| G6 | `RetailTransientRendererMode` in policy arm | only inside G3/G4 | n/a in SDR |

`v155` bit layout (decoded from `018E4CB0` and mirrored by `post_flag_names` in `startup_ui_composite.rs`), each bit set from the update-thread bank `B = UiCompositePostBank + 73296*idx`:

| bit | source | consumer in 018E4F80 |
|---|---|---|
| 0 (0x01) | any of effect strengths `B+1414/+1524/+1634/+1744/+1854` > 0 | §4 step A (blur pyramid; composite only when also type==2) |
| 1 (0x02) | `B+1A50` > 0 or `B+1BCC` byte | §4 step C (tonemap overlay + pass 29) |
| 2 (0x04) | `B+1D38/+1D3C` group | §4 step D (turbulent displace) |
| 3 (0x08) | `B+10C90` (dword) > 0 | §4 step E (range 15 callback + composite #2 + frame constants flush) |
| 4 (0x10) | `B+1F90` byte | §4 step B (mosaic) |
| 5 (0x20) | `B+2020` == 1 with `B+2054` > 0 | §4 step F (`RecordPostFxFullscreenDrawWithConstants`) |
| 6 | **not stored in `v155`**; `B+404` byte only OR-ed into the return value | no pass; `B+404==1` is the **capture request** consumed by the `BF0D65C` state machine (§5) |

Which bits are set in-game is runtime data of the title's own UI-post bank; the native owner must read the same bank bytes (CPU data, stock) and not hard-code any arm. Any bit combination with `v155 == 0 && B+404 == 0` returns `v16 == 0`.

## 2. Preamble (CPU, keep stock) [R 118-153]

1. `118-145`: three-way scheduler test with C++ once-guard `RetailFrameSchedulerOwnerOnceByte` (`__cxa_guard_acquire/release 8f66530/540`, ctor `sub_3E53970`) and the byte store `RetailFrameSchedulerEnableByte = 1` (twice, on both guard paths). **CPU-only once-byte stores: keep stock.** Not a GPU step. This is the same block that opens `Mark 018E4CB0` (duplicate once-guard).
2. `147-148`: `ThirdFinishWeakCell 0A3E9CC0` weak-ref (`sub_0`) thunk, no effect when null (decompiler placeholder for the TLS-context weak fix-up). Appears before every TLS-context access; **not a GPU operation**, keep stock (at 018E52A6 the existing hook `ordered_post_gate` owns the TLS context question, §7).
3. `149-150`: **`SwitchRetailLegacyCommandRange(ctx, 184)`** (`011F5120`; `startup_ui_composite.rs` `switch_ordered_range`, "`018E5027` starts B8"). Native: `ctx.select_range(184)` of the job-30 command owner (range 184 = 0xB8 group of the ordered-UI post; closed by 185 at §4 before the chain, and by `018E58EA` for B9 per `startup_ui_composite.rs`). Not a GPU op by itself; it splits the legacy command stream, and the native recorder must open a new recording span here if the engine's range model is mirrored (AB5 §0 pattern).
4. `151`: `v15 = SHIDWORD(qword_E6B6FE8)` (bank index; `_R12 = UiCompositePostBank + 73296*v15`).
5. `152-153`: `v155 = 0; v16 = Mark(&v155)` (CPU; native owner calls the stock function, no replacement).
6. `154-155`: `v17 = RendererConfiguredSecondaryOutputEnable; v18 = v17 & v16`.

## 3. Destination and source targets

| Name | Stock expression | In-game SDR value | Native owner |
|---|---|---|---|
| `v20` (destination, "selected output") | `*(&RendererOutputColorTargetArray[RendererSelectedOutputIndex])` (`0E7BBB58[0E7BB968]`, read at `018E5075..507C`) | **null natively** (no console-built output record) | the `frame_contract` **primary lease** (`output_select::post_frame(view, lease)`, `ColorArm::SelectedOutput`). Treat the lease's engine view record (AB11 §6 "adoption of the primary lease", the job-scoped target override of `startup_sf_default_target`) as `v20`. The stock null **must not be dereferenced**: every `v20` use below goes through the lease (record `+8` = image view, `+0x18/+0x1C` = range words, `+0x13` format byte) |
| `v21` (ordered-UI source) | G3/G4 above | **0** in SDR with secondary disabled; otherwise `5C0` = scene attachment 7 | `SCENE_ATTACHMENTS[7]` shared `RegularTarget` (`startup_job30_ui_scope.rs`, `job30_ui.rs` slot 7; AB11 `OrderedUiSource` arm, K2 offscreen colour in `startup_alternate_output.rs`). Only the secondary leg uses it |
| `v142` triple (`{cur, ...16 B}`, +`v144`) | `v142[0] = v20`; `v143[0] = qword_BF0E1D0 NestedDisplayFullSizeSlot` | cur = primary output, free = `BF0E1D0` working image | `PostFrame` working targets; AB5 §0: carry the tuple as per-frame state; `BF0E1D0` is the full-size nested display image (same one AB5 composites use). Also `v138`/`v130/v131` secondary pair = `{v25, BF0F0F0}` (unused in SDR) |
| "current" | `v144 ? v144 : v142[0]` | primary or `BF0E1D0` | ping-pong: every full pass reads current, writes the free image, then swaps the two triples (`v142 <-> v143`, `v144 = 0`) (445-456, 558-569). Final tail copies current into `v20` if different |

Consequence: the **ping-pong starts with the source being the primary output itself** (the scene + ordered-UI already drawn there) and the first pass writes `BF0E1D0`. The native image for `BF0E1D0` must therefore exist at primary extent/format (AB5 notes format `0x1A` for `BF0F208`; confirm `BF0E1D0` `+0x13` byte) and must be sampled while the primary is in a readable layout, then written back by the tail copy.

## 4. Steps in order (v16 == 1 arm), with native mapping

Common: every pass below is one native fullscreen draw into a colour target with no depth, bracketed by `RecordResourceAccessBookkeeping(ctx,0,res,range,131)` for the sampled source (read, code 131) and write 133 on the destination. Native recorders: `post/native_post/rec_postfx.rs` (`postfx_pass`, `technique_*`), `rec_blur.rs` (AD2), `rec_composite.rs`/AB5 composites. All writes to the primary lease are reported with `PostFrame::note_output_write(RegularPrimaryWrite)`.

### 4.0 Setup (CPU) [R 189-243]

- 189: `_R12 = bank`. 190: `if (v16)`.
- 192-205: zero 96 B at `v152` (`ymm` x3: the **96 B constants record for `012DE6D0 a2`**, built by `rec_postfx::postfx_constants`; stock only stores into it later), `memset(v145, 0, 1392)` (**1392 B record `a1` of `012DE6D0`**, semantic `4EE7C63F`), initialise `v142 = {v20, 0}`, `v143 = {BF0E1D0, 0}`, `v144 = 0`, secondary pair `v138/v130/v131 = {v25, ... BF0F0F0}`.
- 223-243: save ctx fields: `ctx+74284` byte (forced 0 if ==1), `v137 = ctx+74268` (u8), `v133 = ctx+74280` (u16), `v132 = ctx+0x1221E` (u16). **CPU stores to ctx: keep stock when the TLS context exists** (they are legacy-state cache + dirty bits `ctx+74672`, `+74674`); if `startup_ui_composite::context_absent` holds, shadow them in the native state (they are saved and restored symmetrically, so a shadow that restores identical values is equivalent).

### 4.A bit0 — blur pyramid (+ optional composite) [R 244-439]

Guard `(v33 & 1)`. `v34 = _R12 + 5136` (`B+0x1410`, the PrepareBlur level record).
1. **RecordPostFxComposite 06493D50** only when `*(int*)(B+65136) > 0` (`+0xFE70`) **and** one of the five effect slots `B+1414/+1524/+1634/+1744/+1854` has its mode dword (`B+5300/+5572/+5844/+6116/+6388`, stride 272 B) ==2 with the float strength > 0. [R; the `>2u` in the decompile is Hex-Rays' flattened `ja` after `vucomiss`]. Call (333): `RecordPostFxComposite(RetailRow179PostEffectsParent+4720, B+63344 (0xF770), rect=1, a4 = BF0E1D0 (decompiler shows only the low 32 bits; real arg is the pointer), a5 = qword_BF0F340, buf v159 (16 B zero), 0)`; returns `v48` (stock id of the produced blur-composite result). Around it: save `v40 = ctx+74268`, `v135 = ctx+74280`, `v134 = ctx+0x1221E`; **afterwards restore with dirty-bit stores** (338-410: `74268`←`v40` with `+74672` bit19 update, `74280`←`v135` + `+74674|=0x20`, blend constants `ctx+0x121C0` ← 1.0 broadcast (`InitialAuxiliaryClearOne`) with `+74672` bit26, `ctx+74256 = -1` + `+74674|=0x20`, `0x1221E`←`v134` + bit20, `ctx+74264 = 255` + bit25) — **CPU-only, keep stock**.
   - Native: AB5 §3 `RecordPostFxComposite` native recorder (448 B constants from the stock `+0xF770` record, `PS_Composite*`, 3-vertex draw into `BF0E1D0`... recorder decides target: argument `a4`).
   - If the five-slot test fails, `v43 = 0` and the composite is skipped (`LABEL_64`); the blur still runs.
2. **PrepareBlurFiltersPyramidLevels(B+5136, v159, v43, 0,0,0,0)** (418): CPU level prep + `v43` = composite result id. AD2 `rec_blur::prepare_levels`.
3. Copy 3 stock constant blocks into `v156` (`ymmword_BF0F350`, `BF0F380`, `qword_BF0F370/BF0F3A0`): CPU, stock.
4. **RecordBlurFiltersPyramid 062B3420(v142, v156, v159, &qword_B3D14D8, 4)** (437): `v142` = `{cur, ...}`, 4 pyramid levels, config table `B3D14D8`. Effect `BlurFilters`; AD2 `rec_blur` (W3: PS gaussian pyramid analysis variants, 272 B parameter block). Reads current (primary), writes pyramid levels; `v142`/`v143` roles unchanged until step B.
   - If AD2's blur refuses some config (AB5/AD-post-wave1: TelescopicSight configs 7/8/2/11 fail Wave64 lowering) the whole chain refuses by name; do not skip the pyramid silently because step 4.E/4.F sample its outputs.

### 4.B bit4 — mosaic [R 440-475]

If `(v155 & 0x10) == 0` → `LABEL_102: v131 = v130` (secondary pair unchanged). Else:
1. `RecordMosaicPass 062B0FD0(B+8080, *(cur+8), v143[0], ...)` at `018E5815` (AB5 §7; effect `Mosaic`, PS `PS_MosaicSimple/Smooth` ord 635/636, 16 B constants from `B+8080` record, technique index by target format byte `a3+19 == 26` → +2, `==28` → +1). Source = `*(cur+8)` (view), destination `v143[0]` (`BF0E1D0`). **Native: the AB5 §7 mosaic recorder**. Then **swap** triples (`v142 <-> v143`, 446-456).
2. If `v17 & 1`: second `RecordMosaicPass(B+8080, *(v130+8), v131)` at `018E587F` + secondary swap. **Not in-game SDR** (v17 = 0): keep out of the native path; log once if ever reached.

### 4.C `SwitchRetailLegacyCommandRange(185)` [R 476-478]

`ctx.select_range(185)` (CPU/range split, after the blur/mosaic block). Keep stock; `0120ACB0` etc. not involved.

### 4.D bit1 — tonemap overlay + pass 29 [R 480-570]

`(v155 & 2)`:
1. **RecordPostFxTonemapOverlay 062BB670(word_BF0D710, v151 (864 B local), B+6688, ...)**: CPU-only record fill (AB5 §1 seq 91; no draw). Keep stock (native owner calls the stock function, or the Rust port reading `g_retailStartupEasingCurveOwner[+24]`).
2. 482-539: stock float math that builds the **96 B `v152` constants record** from `B+7112..7132` (`+1BC0/+1BC4/+1BC8/+1BD0/+1BD4/+1BD8`, byte `+1BDC`/`+1BDB`), `g_retailHdrOutputEnable` (HDR flag in lanes, 0 in SDR), `InitialAuxiliaryClearOne` 1.0, `dword_9C79E64/9C7B784/9C7C28C/9C7AEA0/9C7C2A8/9C7E280`, `xmmword_9AB6460/9ABBD40`, `RendererViewportDefaultDepthLanes`, `rsi` (width/count float). **This is CPU, keep stock** (the result is the constants bytes `postfx_pass` consumes as `a2`; the recorder reads them from guest memory `v152`, never re-derives). `rec_postfx::postfx_constants` only fills the lanes `012DE6D0/0197AF70` store; the rest are these stack bytes.
3. 542-553: `RecordResourceAccessBookkeeping(ctx, 0, curRes, range, 131)` (read), with `ctx+74020 = 1` — natively the declared sampled access of the current image (frame-contract read access).
4. **`sub_12DE6D0 = postfx_pass`** (557): `(v145 1392 B, v152 96 B, dest = v143[0] = BF0E1D0, input = cur (view +8), relative pass 29, configuration)`. Effect `postfx`, technique `PostFx` (`6E413D11`), relative **29** (tonemap-overlay variant) [R AD-post-wave1]. Programs and bindings exactly as `rec_postfx::postfx_pass` (`012DE9B0` fixed state `[A91CCD4/6/8]`, input at semantic `E2184FED`, black at `D5B8A0FD`, constants `67716450`, record `4EE7C63F`, VS/PS by `StageId` from the mount, requires `[BF0E700]==2`, else a named `MissingPublication` refusal). Dimensions: destination extent = `BF0E1D0` extent = current extent (`1/w,1/h` stored at `a2+0x40` from `a4+0x38/0x3A` u16 pair).
5. Swap (558-569): `cur ← v143[0]`, free ← old cur.

### 4.E bit2 — turbulent displace [R 571-575]

`RecordTurbulentDisplacePass 062BA480`? No: this call is `RecordTurbulentDisplacePass(v142, B+7472, 0)` (573) (AB5 §4: `TurbulentDisplace` effect, 14+ blend-mode PS, `USER[2][0x50]` constants from the `B+7472` record via `062BABE0`, source = `*(v142+8)` read 131, target = `v142` selected colour, read-modify-write ping-pong via `v143`). Uses `startup_ui_composite::absent_frontier` site 22/23 (`062BA667`, `062BA944`, `062BAB9B`, `062BAD58`). Native: AB5 turbulent recorder; it manages its own swap (`v142` contents updated inside).

### 4.F bit3 — range-15 callback + composite #2 [R 576-596]

1. `sub_120ACB0(ctx, 15)`: invoke registered phase callback #15 (`byte_BF04DB0`, `qword_BF049B0` table, per-phase call `qword_9ED2AE0[15]()` with `ctx+74124` toggled 0→1). **CPU dispatcher, keep stock** (it may itself record; if the callback table entry is non-null the stock callee is not under this hook: treat as unknown, log once the registered callee).
2. **RecordPostFxComposite(RetailRow179PostEffectsParent+4720, B+66960 (0x10590), rect=0, a4 = cur (v144 ? v144 : v142[0]), a5 = BF0F340, 0, 0)** (584-591): AB5 §3 composite, second arm with rect argument 0 (full target path, `06493D50:333-340` unused branch).
3. **FlushRenderPhaseFrameConstants** (594): CPU/constants flush; keep stock.

### 4.G bit5 — fullscreen draw with constants [R 597-603]

**RecordPostFxFullscreenDrawWithConstants 062A8B60(qword_C31D4A8, cur, B+8224, ...)** (602): `startup_ui_composite::absent_frontier` site 24 (`062A8D21`, 32 B record published via `PublishTransientShaderConstantRecord`, reads ctx `+12210/+12218`). Effect from `qword_C31D4A8`; native `technique_fullscreen`-class recorder (`rec_postfx`, 32 B constants `fullscreen_constants(a3 = B+8224 record, 24 B)`). Target = current (in-place on `cur`).

### 4.H Tail: capture state machine + final copy [R 604-781]

1. `604-610`: `v106 = cur`, ctx load.
2. **Capture state machine** on `qword_BF0D65C` (state dword `+0`, phase dword `+4`), driven by `B+404` byte (`R12+1028`) = "request": if state==7 → phase=0 then continue; if phase==0 && `B+404==1` → phase=1, call `qword_BF0D668(B+404, ctx, *(byte_BF0D64C ? BF0D628 : BF0D688), cur)` (indirect, console-side capture callback), `dword_BF0D690 = RendererFrameEpoch`; if phase==1 and epoch delta >= 2 → phase=2; if `BF0D65C == 0x200000004` → phase=0. [R 611-613, 751-781]. **CPU state machine, keep stock**. The indirect call `BF0D668` is an unresolved console/engine capture hook: **named refusal** when a non-default request arrives (`B+404==1` and phase 0) until it is mapped; log once with `B+404` and the `BF0D668` target. The in-game default (no capture request) never reaches it.
3. **`sub_647FD90(ctx)`** (618): screenshot/readback ("growbuffer:%p" string) gated by `qword_BF0D698 && qword_BF0D6A8` (both null unless a capture client exists) and state `xmmword_BF0D6B0`. Same treatment: stock, log once, refuse by name if the gate fires.
4. **Final copy to the destination** (624-651): `if (cur != v20)` → declare read 131 on `cur` (+`ctx+74020=1`), then `sub_12DE6D0(v145, v152, dest = v20, input = cur view, relative 25)` = **`postfx_pass` relative 25 = plain copy variant** (AD-post-wave1: relative 25/26/29/32 seen). Native: `rec_postfx::postfx_pass(.. relative 25)` with `destination = primary lease`, input = `BF0E1D0` (or primary if the chain left `cur == v20`, i.e. no pass → no copy: GPU no-op). **`note_output_write` is reported here** (the only write into the selected output besides passes whose `cur` happens to be the primary).
5. Secondary copy (653-670): if `(v17 & 1) && v107 != v21` → `postfx_pass(.., dest = v21, input = v107 (BF0F0F0 or mosaic result), relative 25)`. **Not in-game SDR** (v21 = 0 / v17 = 0).
6. State restore (671-748): ctx `74268` ← `v137` (+bit19), `74280` ← `v133` (+`74674|=0x20`), blend constants `ctx+0x121C0` ← 1.0 (+bit26), `ctx+74256 = -1` (+`74674|=0x20`), `0x1221E` ← `v132` (+bit20), `ctx+74264 = 255` (+bit25). **CPU-only: keep stock** (same as 4.A restore).
7. **`sub_11EC030(ctx)`** (748): re-select the bound render target to the **selected output** (same expression as `v20`: G2 arms) with depth `g_retailSceneOptionalDisplayDepth` / `TemporalReconstructionInputReference08` (by extent/scaling checks), setting `ctx+74284 = 1`, `ctx+74674 |= 0x40`, `ctx+74020 = 1`. Natively: the job-scoped bound-target cell (`startup_ui_composite::effective_bound_target`, `job_scope_bind`) is reset to the primary lease (colour) + selected depth record, so the following ordered-bank draws land on the primary. **Not a GPU op**; it is the one place where `v20 == null` must be replaced by the lease (stock would `SelectRenderPhaseColorTargets(ctx, 0, ...)` because `v10 == 0`; with `v10==0` stock deliberately selects *no* colour target; native must bind the lease instead).

## 5. Short path (`v16 == 0`) [R 783-823]

`v20 == 0` (natively: lease absent → skip) → `LABEL_30: sub_647FD90(ctx)`; else capture state machine (`qword_BF0D65C`, `B+404`, `BF0D668`) with `v20` as the target (800), then `sub_647FD90`. In-game with `v20` null stock takes `LABEL_30` directly; native with a lease must not invent a capture; keep the same semantics: no GPU work here except the (gated) capture. Return.

## 6. GPU operation summary (callee, effect/technique/pass, constants)

| # | Callee VA | Effect / technique / pass | Programs | Constants (bytes, source) | Dimensions | Native owner |
|---|---|---|---|---|---|---|
| 1 | `06493D50 RecordPostFxComposite` (rect=1) | `postfx` / `PS_Composite*` (AB5 §3) | VS ord 1814; PS ord 1889-1900 by layer bits | 448 B, `B+0xF770` record via `PublishTransientShaderConstantRecord` | target `BF0E1D0` extent | AB5 composite recorder |
| 2 | `062B3420 RecordBlurFiltersPyramid` (+ `PrepareBlurFiltersPyramidLevels`) | `BlurFilters`, 4 levels, config `B3D14D8` | PS pyramid analysis | 272 B param block from `v156` / stock blocks `BF0F350/380/370/3A0` | pyramid mips of current | AD2 `rec_blur` |
| 3 | `062B0FD0 RecordMosaicPass` (`018E5815`) | `Mosaic` PS_MosaicSimple/Smooth | ord 635/636 | 16 B from `B+8080` | current → `BF0E1D0` | AB5 §7 |
| 4 | `012DE6D0` pass 29 | `postfx`/`PostFx` rel 29 | `rec_postfx::postfx_pass` | 96 B `v152` (stack, stock float math) + 1392 B `v145` | current → `BF0E1D0` | `rec_postfx::postfx_pass` |
| 5 | `062BA480 RecordTurbulentDisplacePass` | `TurbulentDisplace` | blend-mode PS 6712-6725 | `USER[2][0x50]` from `062BABE0` / `B+7472` | in place via ping-pong | AB5 §4 |
| 6 | `06493D50` (rect=0) | `postfx` composite | as 1 | 448 B from `B+0x10590` | current | AB5 composite recorder |
| 7 | `062A8B60 RecordPostFxFullscreenDrawWithConstants` | effect of `C31D4A8` | [?] resolve `C31D4A8` | 32 B (`062A8D21`) from `B+8224` | current | `rec_postfx` fullscreen class |
| 8 | `012DE6D0` pass 25 | `postfx`/`PostFx` rel 25 | `postfx_pass` | 96 B + 1392 B | current → primary lease | `postfx_pass` |

AB5's LUT bake `06492830` and `RecordPostFxCompositeCompute 06495C20` are **not called** from this function [R]. The LUT images consumed by composites 1 and 6 (`PS_Composite`) are the ones baked earlier in the frame (post chain/job 30 step 6: AB5 §2); this function only samples them through composite slots, so the post chain must have run first in the frame.

## 7. Existing hooks around it

`startup_ui_composite.rs`: `ordered_post_gate 018E52A6` (TLS pointer + the caller's `Mark` flags) currently calls `refuse_ordered_post` when the post flags are non-zero ("Stock faults at 018E52A6"); this is the exact frontier this contract removes. `switch_ordered_range` already handles 184 (`018E5027` start, `018E58EA` end). The native owner must replace `refuse_ordered_post` with the §4 chain: **replace the GPU callees, keep the CPU stores stock** (the stock continuation otherwise dereferences the absent console context, so a refusal per remaining unmapped item stays only for: `BF0D668` capture request, `sub_647FD90` armed gate, `sub_120ACB0(15)` non-null callee, `C31D4A8` effect unresolved, secondary leg `v17 & 1`).

## 8. Native owner publication and checklist

- Publish through `PostFrame::note_output_write(RegularPrimaryWrite)` on the primary lease at: the tail copy (4.H.4) and any pass whose destination is the primary lease (none in SDR except the tail copy; after pass 29 the chain is in `BF0E1D0`). Do not publish `BF0E1D0` as output. Retire `BF0E1D0` via the frame timeline; layouts: primary `COLOR_ATTACHMENT` → `SHADER_READ_ONLY` before pass 1 sampling and back to attachment before the tail copy (access tracker, no private barriers; AB5 §9).
- Log once (per AD5-d): `0E7BBBB4`, `RetailTransientRendererMode`, `0E7BBAAC`, `5B8`, `B3`, `5C0`, `v155`, `B+404`, `[BF0D65C]`, `BF0E700` phase. Confirms G2/G3 assumptions (HDR off, secondary off).
- Preserve stock: scheduler once-byte stores (118-145), `RetailFrameSchedulerEnableByte`, ctx dirty-bit save/restore, tonemap-overlay record, `v152` float math, `PrepareBlurFiltersPyramidLevels` CPU part, `FlushRenderPhaseFrameConstants`, capture state machine.
- Verify: focused normal boot, in-game, with at least one gate bit set; check the output image after the tail copy (display result) and the log `fn 018E4F80: passes {A..H} cur→dest`.

## 9. Open items

1. `C31D4A8` effect identity (4.G) and `B+8224` record layout.
2. `BF0E1D0` native image format/extent and whether it equals the primary's; if not, the tail copy needs a resolve (rel 25 handles scale, but constants `1/w,1/h` come from the input record `+0x38/0x3A`).
3. Live values of G3 (secondary) and of `v155` per frame; decide which of 4.A-4.H need first (likely 4.A blur and 4.D/4.G depending on the title's UI post bank).
4. `sub_120ACB0(15)` registered callee and `BF0D668` capture hook identity.
5. Decompiler artifacts at 333 (`v35` is truncated) and 583 (`v103`): arguments are pointers, verify with `zword site` at the call sites before wiring.
