# K — MV-15 (range 81) context block: implementation contract

Static map of `MainViewRenderPhase_ExecuteJob` 0369E590 (job fn 0369E580), range 81, VA 036B7B3C..036B9090, plus the
"diverted" arm at 036BAC12. Evidence: ELF disassembly (`target/wk-spec-S5/mv_dis.txt`, bytes checked with `retail.py site`),
Hex-Rays/Zword pseudo-C of the callees (`target/pseudoc/{00,01,06}/…`), `passlist_mainview_0369E590.tsv`, native sources in
`G:/sv-wt/integ`. [R] = read from instructions/pseudo-C, [I] = inference. Hex-Rays `0369E590.c` itself is a stub (graph too large);
everything below is from the disassembly.

## 0. Diagnosis in one paragraph

The live stop (`…036BAC12 arm not mapped`) is a modelling error, not just a missing arm. **036BAC12 is not an alternative to
the context block. It is a prelude that runs in front of it.** It has one entry (`jne 036BAC12` at 036B7B66) and its only exits
are `jmp 036B7B6C` (036BB601) and `je 036B7B6C` (036BB5B7/036BB5CA), which is the `cmp [0BDAF814],0` gate of the im-record block.
The prelude is the **LOD "distant horizon lights" GPU-driven draw**: a DistantObjects compute cull followed by a `DrawIndirect`.
`ContextBlock::Diverted` therefore must not skip the block: the plan is `[Prelude if gate] ++ (Off | On{records})`. Separately,
the S5 pass list files the prelude's calls (seq 276–283) under MV-16 at their VA position (after seq 275), but stock runs them
**between seq 251 and seq 252**. The order must be corrected, because these draws blend into the main color target before
the im boxes.

Control flow (all [R]):

```
036B7B3C  cmp [0BF0BFC0],1 ; je 036B7B6C                 ; BF0BFC0==1  -> no prelude
036B7B45  (cmp [0A3E9CC0],0 ; call 0 : inert instrumentation shim, null in stock)
036B7B54  ecx=[0B423420] ; test ; je 036B7B6C             ; no light records -> no prelude
036B7B5F  cmp [0B423424],0 ; jne 036BAC12                 ; index capacity !=0 -> PRELUDE
036B7B6C  cmp [0BDAF814],0 ; je 036B9071                  ; block gate (im records)
036B9071  ... FlushRenderPhaseFrameConstants(ctx) 036B9090 (common join)
```

Runtime samples r350a (`S6b/gates_runtime_r350a.json`) had `BF0BFC0 = BDAF814 = B423424 = 0` in all sampled frames, so neither arm had
run before live1i. In live1i the prelude gate is true (B423420 and B423424 nonzero, BF0BFC0 != 1). `BDAF814` is not recorded there.

## 1. Gate cells and their producers

| Cell | Meaning | Producer / owner |
|---|---|---|
| `dword 0BF0BFC0` | `==1` disables the LOD-light prelude. Same global gates the F09 sky-scatter arm (`g_a912c54`) and the bind publisher `0092CA40`. Written at 064D68E1. | engine CPU, runs stock |
| `dword 0B423420` | number of 32-byte light records for this frame | `sub_626FA40` (0626FA40..062716FB, the LOD-lights CPU update; data-ref callback 042DC7EB). Final store at pseudo-C line 1771, zeroed at 1455 |
| `dword 0B423424` | capacity, in u32 entries, of the visible-light index list. Accumulated at pseudo-C 1713/1733, zeroed at 1456 | same |
| `qword 0B423438` | the light records (`32*B423420` bytes), copied from the growable vector at `0B423428` (cap/count/ptr) into `ReserveAlignedBytesFromCurrentGeometryClass(…,4,1,1)` memory | same |
| `qword 0B423498` | 16-byte indirect-args buffer, initialised to `{4,0,0,0}` (dword 9C7A330 = 4). The cull raises the instance count in word 1. | same |
| `qword 0B4234A0` | visible-light index list (`4*B423424` bytes, geometry-class memory), written by the cull | same |
| `0B423440` (0x54 B) and `0B423460..0B423484` | cull constants (camera vectors, floats at B423474/7C/80/84) | same |
| `u16 0B4234E0/E2/E4/E6/E8` | five engine semantic/slot ids: `7a194e72`, `70470473`, `6592029d` (class 0) and `c7a20374`, `4083c57a` (class 1). They name the bind slots for the 5 resources below. | written by the native publisher `startup_lod_lights_configs.rs:468-474` (`skylinevice_prepare_distant_horizon_recipes`). Image address `0B4334E0 + 2*i` is the PE-shifted form of ELF VA 0B4234E0. |
| `qword 0B4234D0 / 0B4234D8` | two retained CPU graphics recipes (draw pass `0x75eaa6fe`, color fmt 0x0a, depth fmt 0x14, topology 4). `D8` carries `HORIZON_RASTER`, `D0` carries `RETAIL_RASTER_DEFAULTS[0]`. | same file, lines 439-461 |
| `byte 0A9123B7` | horizon **draw** selector (hash `0x75eaa6fe`, retail value 5) | same file, lines 420-433 |
| `byte 0A9123B8` | horizon **cull** selector (hash `0xe5724681`, retail value 6) | same |
| `qword 0CD29000` | `RetailDistantObjectsLegacyEffect` (effect "DistantObjects", ordinal 121, 12 passes) | effect registry; inputs in `startup_distant_objects.rs`, `startup_lod_lights_effect.rs` |
| `dword 0BDAF814` | visible im-record count | engine `01982240` (vtable A1BAB80 slot +0x90) via 01982539/019826E7. Zeroed by 06F66B38. Capacity at 0BDAF810, array 0BDAF818, free-slot ids at 0BDAF800 |
| `qword 0BDAF818` | im records, 0x60 B each | `01982240`: frustum tests the live items of pool 0BDAF7F8 (0x50 B items) against the camera at DCCA190 |
| `qword 0BDAF828` / `byte 0BDAF830` | `im` effect object and technique selector (`0x5c` = pass 93, VS30/PS14, technique `8E1ECA88`) | `02F36CB9` stores the effect; `startup_row180_unlit_warmup.rs:166-184` publishes the selector and cell |
| `byte 0BDAF820`, `word 0BDAF822`, `word 0BDAF824` | three packed fixed-function state ids pushed into ctx `+0x1221C`, `+0x1221E`, `+0x12228` (each with a dirty bit in `+0x123B0/2`) before the loop | [I] color / depth-stencil / raster ids of the unlit `im` draw; confirm against `RasterPreset/DepthOnlyState/StartupColorState` used in `startup_row180_unlit_warmup.rs` |
| `qword 0BF00F28/30/38/40` | four unit meshes (`Row180GeometrySlot0`, `WitnessR51S11ProbesG100`, `Slot2`, `Slot3`) | `startup_output/startup_row180_geometry.rs`: vertex/index counts F28 256/1440, F30 24/36 (box), F38 32/180, F40 130/768; vertex stride 24, index stride 2 |

## 2. Prelude (036BAC12 .. 036BB601): LOD horizon lights, gated by `BF0BFC0 != 1 && B423420 != 0 && B423424 != 0`

Seq 276–283 of the S5 pass list belong here. Linear order of the executed path (the compiler hot/cold-split the code, so VAs jump):

| # | VA | Callee | Resource and state |
|---|---|---|---|
| P1 | 036BAC3D | `BindRetailCpuStructuredBuffer(ctx, slot=u16[B4234E0], data=[B423438], bytes=B423420<<5, stride 0x20)` | t-buffer: the light records. Producer `sub_626FA40`. Native source: CPU copy in guest memory, so upload to a Vulkan storage buffer. |
| P2 | 036BAC6D | `UploadAndBindTransientBufferViewDcb(ctx, slot=u16[B4234E2]>>2, data=B423440, size=0x54, …)`, then `ReplaceLegacyTextureSlotRefAndRelease` | 0x54-byte cull constants as a transient constant/uniform buffer view. |
| P3 | 036BAC8B..036BAD82 | inline | Raw V# writes into the legacy slot table for `[B4234E6]` ← `B423498` (num_records 1, stride 16, dst_sel `0x5204`) and `[B4234E8]` ← `B4234A0` (num_records `B423424`, stride 4, dst_sel `0x5204`). Both are **RW** (class 1) bindings: the indirect-args buffer and the visible-index list. |
| P4 | 036BAD86..036BAEB0, cold 036BAEB0..036BAF92 | inline pass select, `sub_6439800` (036BAF8D) | Effect `[CD29000]`, technique word at `effect+0xC68`, pass index `bextr(…, 0x90F)` of selector **`[0A9123B8]` (cull, selector 6)**, pass pointer stored at `ctx+0x12198`. `sub_6439800(ctx, w[pass+0x38], w[pass+0x3a], b[+0x12], 0, 0, 1)` installs the compute pass resources (dirty-compared at 036BAEB0..036BAF5A). |
| P5 | 036BB0D5 / 036BB0F2 | `WriteComputeScalarArguments(ctx, {B423420, frameScalar}, 2, 0)` | scalar args for the cull. `frameScalar` is `eax` from 036BACB1: `([[D65C1D0]+0x760]+0x150 or [BF04578]) - [E3BED90]` [I: frame/time base]. |
| P6 | 036BB129 | `RecordScheduledItemComputeDispatch(ctx, groups=ceil(B423420 * 0.015625) (dword 9C7D530, vroundss 0xA), 1, 1)` | **Compute dispatch** with one thread per light record (64 per group). It writes the instance count into `B423498` and the visible indices into `B4234A0`. It uses the DistantObjects horizon cull pass. |
| P7 | 036BB19C, 036BB1CE | `sub_27E91A0` ×2 (only if `B423498 != 0`, and `B4234A0 != 0 && B423424 != 0`) | Post-dispatch access transition/barrier of the two RW buffers [I] (rows 280/281 carry exactly those gates). Also `RecordResourceAccessBookkeeping` (23F890) bookkeeping. |
| P8 | 036BB355 | `BindRetailCpuStructuredBuffer(ctx, slot=u16[B4234E4], data=[B4234A0], bytes=B423424<<2, stride 4)` | The visible-index list, now read-only (class 0 `6592029d`). The same memory as the P3 UAV. |
| P9 | 036BB37D | `BindRenderConfigurationToContext(effect+0xC68, effect+0xC70, ctx, recipe=[0B4234D8], selector=[0A9123B7], 0)` | **Draw pass** selector 5 with the horizon recipe (color fmt 0x0a, depth fmt 0x14, `HORIZON_RASTER`, topology 4, depth `RETAIL_DEPTH_ONLY_DEFAULTS[3]`, color key `[[1,2,2,1,2,2,1,15]]`). Sets ctx primitive byte `+0x1222D = 5`, clears `+0x121D0` (no vertex layout, so no vertex buffer) and `+0x123C0 = 0`. |
| P10 | 036BB481 | `DcbIfDrawIndirectCount_Candidate(ctx, argsBuf=[B423498])` → `SetBaseIndirectArgs` + `DrawIndirect` (002C73E0) | `DrawIndirect` of 4 vertices × culled instance count (`{4, n, 0, 0}`), one billboard per visible light, indexed by `B4234A0`. Followed by the usual rollover check. |
| P11 | 036BB5AD..036BB601 | unbind | Releases slot `[B4234E2]` (the transient constants) with `ReplaceLegacyTextureSlotRefAndRelease(ctx, slot, 0)`, then `jmp 036B7B6C`. |

Cold side paths of the prelude, all returning into it: 036BB00B/036BB011 and 036BB6C8 (effect or pass identity changed → full
state-dirty OR `0x2022/0x4044/0x8088`), 036BB001/036BB60D/036BB6BA (`SelectRenderPhaseColorTargets` 011EBD40, reselect of the phase color
targets on a rollover), 036BF151/036BF180 (command-context rollover).

**Targets.** The prelude selects no new target. It draws into whatever MV-15 had bound on entry (main-view color, depth read-only).
The color target is the same one the im boxes use, selected before range 81 by the earlier `ActivateViewportCameraConstants`
(036B7A49, seq 250) and the viewport set-up. The prelude must therefore sit directly before the im block (seq 252) and after seq 251.
**Native owner to reuse:**

| Need | Existing owner |
|---|---|
| horizon recipes, selector/semantic publication, DistantObjects effect inputs | `crates/skylinevice-arena-host/src/post/startup_lod_lights_configs.rs`, `startup_lod_lights_effect.rs`, `startup_distant_objects.rs` |
| a DistantObjects compute with the same effect, as a template for pipeline/S3 binding work | `crates/skylinevice-arena-host/src/prim/native_geometry/range67.rs` (MV-05 `063CFF00`; pipeline and S3 bindings are not native yet there either) |
| cull dispatch and the draw-indirect row skeleton | pass-list rows 276–283 in `crates/skylinevice-arena-host/src/sched/native_mainview/passlist.rs:339-346`, currently placed in MV-16 |
| CPU producer | `sub_626FA40` runs stock. Native reads the cells above, as the lighting snapshot already does for `B423420` (`native_lighting/title.rs:147`) |

New code needed: a Vulkan compute pipeline for the horizon cull pass (DistantObjects selector 6), an indirect draw with the
selector-5 graphics pipeline (no vertex input, 4 vertices, instance index from the visible list), and the two buffers (`B423498` 16 B
with initial `{4,0,0,0}` and `B4234A0` 4·B423424 B) as per-frame transient storage with a compute→indirect/vertex-read barrier.

## 3. On arm: im records (036B7B6C .. 036B8D8B)

Gate `[0BDAF814] != 0` (036B7B6C). Native: `select.rs:146-170`, `passes.rs:451-480`.

Block entry (once): ActivateViewportCameraConstants/BindRetailCpuStructuredBuffer are seq 250/251 (before the gate). Then:

1. 036B7B79..036B7D22: push three fixed-function ids into ctx (`[0BDAF820]`→`+0x1221C` (dirty bit 19 of `+0x123B0`), `[0BDAF822]`→`+0x1221E` (bit 20), `[0BDAF824]`→`+0x12228` (`+0x123B2 |= 0x20`)), saving the old values at `rsp+0x38/0x50/0x40`; sets `ctx+0x12124 = 1`.
2. 036B7D29 `PrepareDeferredLightingContextWork(ctx, timerSlotRec[E7BB960+8*[E7BBBBC]+0x288], [ctx+0x125EC])` = block-level GPU timer begin (`SetCx(GpuTimerBeginRegisterList E3BF148)` on nest 0, `EventWrite(57)`). Log-only natively (`NativeStep::GpuTimerBegin`).
3. 036B7D2E: reload `count = [BDAF814]` (zero → straight to 036B8D8B); end pointer `r13 = [BDAF818] + count*0x60`; `rbx = [BDAF818]`; `xmm = 1/32 float` constants.

Per record (`rbx`, stride 0x60; loop 036B7D81 … `add rbx,0x60 ; cmp rbx,r13 ; jne 036B7D81` at 036B89C0):

| Step | VA | Action | Resources / state |
|---|---|---|---|
| R1 | 036B7DB3 | `PrepareDeferredLightingContextWork(ctx, timerSlotRec, [rbx+0x50])` | per-record GPU query begin keyed by the record's query slot (record +0x50); `EventWrite(57)` at slot record `+0` [I: z-pass/occlusion sample pair, consistent with `startup_unlit_boxes.rs` header]. |
| R2 | 036B7DE5 | `ResolveRetailTechniquePassAndRecipe(effect=[0BDAF828], ctx, selector=byte[0BDAF830], 0)` (011DE090) | `im` effect, selector `0x5c`, pass 93 (VS30/PS14). Installs the pass owner/recipe at ctx `+0x121D8/+0x125D8`. Pass table and configurations: `startup_row180_unlit_warmup.rs`. |
| R3 | 036B7DEA..036B7E0C | switch on `dword [rbx+0x54]` through the jump table at 09D2F714 | `0→036B7E0E`, `1→036B8681`, `2→036B8498`, `3→036B85A5`, `>3 → 036B87A5` (no draw, query write only). |
| R4a (shape 0, box) | 036B7E0E..036B83D9 | inline matrix build into the camera object `[fs:-0x20]` (clip rows at `+0x510..+0x540`, `+0x240..`, `+0x340..`), inline constant publish, then set prim `+0x1222D = [BF00F30+8]`, layout `+0x121D0 = [E3D1ED0] (Row180UnlitWarmupLayout)`, vertex stream `+0x122B0 = BF00F30+0x10` with `w[+0x1C]&0xFFF`, index object `+0x124C8 = BF00F30+0x50`, then **`RendererDrawIndexed(ctx, w[BF00F30+0xA], 0, 0)`** (036B83D9, row 253). Afterwards prim byte returns to 4. | mesh `BF00F30`: 24 verts, 36 indices (unit box). Matrix = rows `basis_i*extent_i` (record `+0x40/+0x44/+0x48`) × view-projection (ctx `+0x5C0..+0x5F0`), row 3 = centre (`+0x30`). `UnlitBoxRecord::box_clip_rows` implements this exactly. |
| R4b (shapes 1,2,3) | 036B8681 / 036B8498 / 036B85A5 | build the same 4×3 world matrix in `rsp+0x380..0x3B0` (rows `basis_i*extent_i`, translation row copied from `+0x30`), call `sub_11DE310(camera [fs:-0x20], &matrix)` (036B8670, 036B8564, 036B874C: out-of-line copy of R4a's matrix/constant publish; `ctx+0x715 = 0` on exit), then **`SubmitDeferredLightingFullscreenHelper(mesh, ctx)`** (01987310): same field stores as R4a (`+0x1222D`, `+0x121D0`, `+0x122B0`, `+0x124C8`, `+0x123C0=1`) then `RendererDrawIndexed(ctx, w[mesh+0xA], 0,0)`, rollover check, prim back to 4. | shape 1 → `[BF00F38]` (32 v / 180 i, call 036B8771); shape 2 → `[BF00F40]` (130 v / 768 i, call 036B858D); shape 3 → `[BF00F28]` (256 v / 1440 i, call 036B8771). Note: **the helper is not a fullscreen pass**; it draws a small indexed mesh with the same `im` pass-93 pipeline. The two helper call sites listed in the spec (036B858D, 036B8771) cover shapes 2 and {1,3}. |
| R5 | 036B877F..036B8A14, 036B8A5F | `if byte[cameraObj+0x715]==0 → ActivateViewportCameraConstants(cameraObj, …)` (row 258) | restores the camera constants after `sub_11DE310` overwrote them (row 259 `sub_3664810` and row 260 `UpdateCameraConstantBinding` 036B8CD9 are the cold variants of the constant publish). |
| R6 | 036B890E..036B89B9 | end of query: if `ctx+0xC == 1`: mark the slot record (`+0x38`, `[+0x40][qslot]=1`, `ctx+0x12124=1`), then by `slotrec+0x3A`: 1 → `DcbEventWrite(57, slot+8)` (and `SetCx` when the nest counter at `ctx+0x490E8` reaches 0); 2 → `CbReleaseMem(…)` (`8F68F40`) | the GPU timer/query end for record `[rbx+0x50]`. Its result is read by the next frame's visibility logic (`BDAF800` free-slot array). |
| R7 | 036B89C0..036B89C7 | `rbx += 0x60 ; if != r13 → R1` | |

Block exit 036B8D8B..036B9071: block-level timer end (same R6 sequence for `[ctx+0x125EC]`), restore the saved `+0x12228` word (036B9055), then
`FlushRenderPhaseFrameConstants(ctx)` (036B9090, common to all arms).

**Render targets and state for the im draws.** Color and depth are the main-view targets already bound at entry (the loop never calls
`SelectRenderPhase*Targets`). Depth state and blend come from the three ids `0BDAF820/822/824` and the pass-93 recipe; layout is
`Row180UnlitWarmupLayout` (stride 24 vertex, u16 indices); primitive from the mesh object.

**Native owners to reuse (in order of how much they already do):**

1. `crates/sv-frame/src/startup_unlit_boxes.rs`: `UnlitBoxRecord::decode_all(bytes, [0BDAF814])`, `ProxyShape` (the table above), `box_clip_rows`, `record_frame`. **It has no implementer of `UnlitBoxRecorder` anywhere in the workspace** (grep: only the definition), and `record_frame` rejects shapes 1–3. Shapes 1–3 differ from the box only by mesh slot (the matrix is the same as the box matrix, because `sub_11DE310` re-derives the same clip rows). Extend the trait to `record_mesh(mesh_slot, rec, clip_rows)` with `Shape1=BF00F38`, `Shape2=BF00F40`, `Shape3=BF00F28`, instead of bailing.
2. `crates/skylinevice-arena-host/src/sched/startup_row180_unlit_warmup.rs`: mounted `im` pass table (selector `0x5c`, pass 93 graphics configurations, publishes `BDAF828/830`).
3. `crates/skylinevice-arena-host/src/sched/startup_output/startup_row180_geometry.rs`: the four Vulkan mesh buffers behind `BF00F28/30/38/40` (`OwnedBuffer`, vertex stride 24, index stride 2, `index_count`).
4. `crates/skylinevice-arena-host/src/post/native_lighting/passes.rs:430-482` (`DeferredLightingContextBlock`) and `select.rs:146-170` (`ContextBlock`): where the new steps hang. `legacy_raster.rs` and `record.rs` show how native lighting steps record graphics draws; `sched/native_mainview/passlist.rs:313-326` (rows 250–263) is where the order is fixed.
5. The GPU query pair (R1/R6) has no native counterpart. `EmitRetailInstancedIndexedDraw` and `native_geometry/draw_ops.rs` do not touch this block (they serve range 78). Native: a Vulkan occlusion query (or `samplesPassed` equivalent) around each record's draw, result published to the title's slot array via the existing query-slot bridge. If none exists, publish "visible" conservatively and log once (the title consumes the slot result, so wrong values change `BDAF814` next frame, not this frame's pixels).

## 4. Required changes to the native plan (handoff to the implementer)

1. `select.rs::ContextBlock` → replace `Diverted` by an independent `horizon_prelude: bool` (`BF0BFC0 != 1 && B423420 != 0 && B423424 != 0`, in that order, as at 036B7B3C..036B7B66) plus the existing `Off | On{records}`. Never skip the im block because the prelude is on.
2. `passes.rs::DeferredLightingContextBlock::plan` → emit `[horizon prelude steps P1–P11]` then the `Off/On` steps. Until P1–P11 exist natively, the prelude step must say `skip("horizon lights", …)` and the im block must still run (or be refused on its own merits). Today the whole block is refused for a different block's reason.
3. `passlist.rs` rows 276–283 and the 036BB5AD unbind (and 036BAC3D/6D/…): re-home from `MV-16` / VA order to MV-15, between seq 251 and seq 252, gated by the three-cell condition. Rows 280/281 keep their `B423498 != 0` / `B4234A0 && B423424` gates; rows 276/277/278/279/282/283 currently carry no gate and would be wrongly unconditional.
4. Add the `BDAF814` count read as `On{records}` (already done) and decode records with `UnlitBoxRecord::decode_all` (bounded by `[0BDAF810]` capacity). Refuse a shape word `> 3` as the engine does: no draw, query write only (036B7DF1 `ja 036B87A5`).
5. Verify in the next boot, in this order: (a) which arm live1i takes (log `BF0BFC0`, `B423420`, `B423424`, `BDAF814`); (b) horizon cull completes and `B423498.instanceCount` is nonzero after P6 (readback of 16 B); (c) horizon draw is submitted and completes in recorded order before row 252; (d) im records: record count, shape histogram, per-record draw submitted and completed, query slot published.

## 5. Open items (not resolved statically)

- Exact bit meanings of `0BDAF820/822/824` (color / depth / raster ids is an inference).
- Whether the cull's output instance count is word 1 of `B423498` (consistent with `{4,0,0,0}` init and the `DrawIndirect` call, but the cull shader of DistantObjects selector 6 has not been read here).
- `frameScalar` source at 036BACB1 (`[[D65C1D0]+0x760]+0x150` or `[BF04578]`, minus `[E3BED90]`).
- Blend factor decoding of `color_key [[1,2,2,1,2,2,1,15]]` for the horizon draw.
- `EventWrite(57)` semantic (query kind) and `GpuTimerBeginRegisterList` (E3BF148) contents.
- `sub_27E91A0` (P7) identity is inferred from its gates only.
