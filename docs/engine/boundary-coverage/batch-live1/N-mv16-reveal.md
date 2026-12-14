# N: MV-16 (range 82) shadow reveal, its classifier, and the CPU payloads: static contract

Static map only; no code changed. Tags: **[ELF]** read from bytes/pseudo-C, **[LIVE]** from `target/ps5-kyty-live1j.log.err`, **[NAT]** read from `G:/sv-wt/integ` (`6c087667a`), **[INF]** inference, **[OPEN]** not located.
Sources: `target/pseudoc/06/{0643D350,0643B3A0,0643BEE0,0643AA30,064398F0,0644C9C0}.c`, `02/{0298FF80,02996430}.c`, `00/00227890.c`, capstone disassembly of `036A5190`, `036A7B9B`, `036ABB10..036ABC5F`, `036BA930..036BAFAD` (cold section of `0369E590`), `docs/.../batch-live1/{B4,B6}`, `crates/.../native_lighting/contracts/{shadow.md,reveal-native-index.md,reveal-storage.tsv,selected-reflection.tsv,semantic-routes.tsv}`, `cascade_record.rs`, `cascade_live.rs`, `shadow_quads.rs`, `passes.rs`, `select.rs`.
Format follows B3/B4.

## 0. Findings that change the brief

1. **The "[0BF1A4A0]" in the stop message is not the indirect-argument source.** It is the sampled scene tail texture A4A0 (80x45, fmt 0x3E, scene id 22, created natively, `startup_output.rs:2148`), declared by `decl.rs::REVEAL` and bound at owner word `+0x98` (`F807710A`). The 18 indirect dispatches read the classifier's own 800-byte argument buffer at owner `+0x10`, byte offsets `32*i` [ELF `0643D350:162`]. Natively that is `ClassifierOwner::field(0x10)` of the owner allocated by `cascade_live::classifier()` (arguments buffer, NOT a title address).
2. **Range 82 is not "the reveal"; it is a 3-way arm** (section 1). Only the `bank flag bit 2 set` branch calls `0643D350`. The other branch (`036BA9B9` inline, then `06439800`) is the directional finalizer (`PreparedDirectional`).
3. **The classifier (CS123..CS130) is recorded in range 70, not range 82**, at rows 89 (CS123, `036A51D5`) and 99 (CS124..CS130, `036A7BC9`). Range 82 only *consumes* it. Nothing after the MV-08 clear currently records them natively, so reveal can never be fed.
4. **`064398F0` writes a third CPU payload**: a 560-byte (0x230) constants record published to constant slot `word_BE85DC4` (class-3 hash `37F2F968`, owner word `+0x9E`, `02F2F9A0:448`). CS123 (`USER[2]+0x148`) and all 18 reveal stages (`USER[4]+0x58/+0x88`) read it. It has no native producer (no crate mentions `064398F0`/`37F2F968` outside the contract tables). It also mutates camera state (section 5.4).
5. Live frame geometry [LIVE]: extent 2560x1440, CS121 (raster) selected, so tiles `160x90 = 14400`, CS123/CS124 groups `(20,15,1)`, CS125/CS128 `(15,1,1)`, CS127/CS130 `(1,1,1)`.

## 1. The range-82 arm (`0369E590`, 036ABB35..036BAFAD) [ELF]

`0369E590` is `MainViewRenderPhase_ExecuteJob`. Bank `B = CascadeShadowSceneState (0BE85980) + 0x3360*(g_CascadeCameraBankParity ^ 1)`; `owner = [0BE846A8]` (`CascadeShadowClassifierOwner`); `aux = [0C167830]`.

| VA | Effect |
|---|---|
| `036ABB35` | `sub_227890(owner, ctx)`: **access declarations only, no GPU work.** `RecordResourceAccessBookkeeping` mode 133 (storage write) on `owner+0x28` (list), `BE85BF0` (`CascadeShadowCompositeColorCompanionView`), `RetailPackedSceneColorWritableCompanion`; mode 131 on `ymmword_BE85BA8+0x10` view and mode 129 on `TemporalReconstructionInputReference08`; mode 134 (indirect read) on `owner+0x18`. |
| `036ABB9F..036ABBB5` | `test byte [B+0x61B0], 1`: **bit 0 clear -> jump to `036ABC96` (skip everything).** Bit 0 = cascade shadow enabled this frame. |
| `036ABBD3..036ABBEB` | `BindRetailRotatingFrameConstantRows(ctx,7)`, `sub_11F3950(aux)` (phase begin). |
| `036ABBF0..036ABC03` | `owner != null && owner[0x108] == 1` else `036ABC5A: call 0644C9C0` (stock composite, MV-09 arm; this is why `passes.rs` reports MV-09 `off`). |
| `036ABC05..036ABC55` | Debug-marker bookkeeping only (`r13+0x12191`, hook `sub_0` slots). `036BA937..036BA99B` emits `sceAgcCbReleaseMem` marker `0x5dc53c37`; no render state. |
| `036BA9A4..036BA9B3` | `test byte [B+0x61B0], 4`. **Set -> `036BABB5` = reveal arm.** Clear -> inline directional arm. |
| `036BA9B9..036BAB4E` | (bit 2 clear) Directional arm: `BE85BF0` storage bind to semantic word `aux+0x334`, sampled slot `aux+0x318` <- `*(aux+0x248+8g)` view (or `RetailDefaultBlack`), pass `record = aux.effect(aux+0x240).C70 + 24*(bextr(C68[aux+0x308]*4,0x90F) + 4 + (aux+8>=5 && aux+0x248))`, then `06439800` (`036BAF8D`). Not covered here (`PreparedDirectional`). |
| `036BABB5..036BABDB` | (bit 2 set) `call DispatchShadowRevealTiles(owner, ctx)` with `rdi=[0BE846A8]`, `rsi=*(fs:-0x28)`. Then `jmp 036BAF96`: marker pop, fall to `036ABC5F`: `sub_11F3BF0(aux)` (phase end), `FlushRenderPhaseFrameConstants (01202760)`. |

`select.rs::ShadowResolve::{Composite, AsyncReveal, AsyncOther}` already encodes this: `AsyncReveal <=> owner+0x108==1 && bank flag bit 2` (verify the bit-2 read in `select.rs`).

## 2. Per-frame stock order in async mode (`owner+0x108 == 1`)

| Range | Site | Callee | GPU work |
|---|---|---|---|
| 70 | `036A518B` | `0644AFF0` RunCascadeShadowTileClassification | CS131..136 (native) and, via `0643AC90`, CS121/CS122 clear (native, B6) |
| 70 | `036A51C6` | `0643AA30` | none: CPU aux-state (section 6) |
| 70 | `036A51D5` | `0643B3A0` | **CS123** (+`0298FF80`, `064398F0` CPU) |
| 70 | `036A6A22` | `064398F0` | none (constants republish) |
| 70 | `036A7BC9` | `0643BEE0` (only if `owner+0x108==1`, `036A7BA2`) | **CS124, CS125/126, CS127, CS128/129, CS130** |
| 70 | `036A7BCE` | `064398F0` (unconditional) | none |
| 70/.. | `036A9E14`, `036A9FB3` | `064398F0` | none (constants republish, other ranges) |
| 82 | `036ABB35` | `00227890` | access declarations |
| 82 | `036BABDB` | `0643D350` | **CS137..CS154** (18 indirect) |

`0644C9C0` (legacy composite, MV-09 arm, not taken when `owner+0x108==1`) calls the same chain (`643AA30/643B3A0/643BEE0/227890`) at `0644E66A..0644E6A9` and `0644EB21..0644EB56`, then `DispatchShadowRevealTiles` at `0644EB72`, under `owner[264]==1` (pseudo-C 1713-1750: the byte is read as `+264` = `+0x108`) and the aux gate false. Not live in this boot.

## 3. Owner layout (`CascadeShadowClassifierOwner`, ctor `02996430`) [ELF]

`a1` = `0BE846A8`. Qwords: `+0x00` classify effect (`cascadeshadows_classify`), `+0x08` rendering effect (`cascadeshadows_rendering`, the `a2` argument), `+0x10` 800-B args buffer (25 slots x 32 B), `+0x18` raw alias, `+0x20` list (`ceil(tiles/64)*256` x u32), `+0x28` raw alias, `+0x30` sampled alias, `+0x38` 25x8 counters, `+0x40` raw alias, `+0x48` sampled alias, `+0x50` `ceil(tiles/1024)*100` intermediate, `+0x58` raw, `+0x60` sampled, `+0xB0` typed buffer triple (CS130 target). Selectors (byte): `+0x84` tile-classify technique base, `+0x85` rendering technique base, `+0x86..0x89` clear / simple-clear / etc. Native equivalents: `ClassifierOwner::field(offset)` (`cascade_record.rs:360`) for `0x10..0x60`; `+0xB0` has no native owner [OPEN].

Semantic words (u16 at owner+offset; `LookupClassedFxdbSemanticId(hash,class)`; slot = id>>2; storage slots `ctx+0x39C0+8*slot` dirty `0x10<<(id&3)`, sampled/typed slots `ctx+0x40+8*slot` dirty `1<<(id&3)`, constants via `PublishTransientShaderConstantRecord`):

| Word | Hash (class) | Meaning / binder in the functions below |
|---|---|---|
| +0x68 | 0022633C (1) | aux+0x2E0 storage image (CS121/122) |
| +0x6A | 7BBDA276 (1) | classification list = owner+0x28 (`0092F9B0:340-359`) |
| +0x6E | D539CE53 (1) | arguments = owner+0x18 |
| +0x70 | DBF63774 (1) | counters raw = owner+0x40 (bound in 0643B3A0, each 0643BEE0 dispatch) |
| +0x72 | C60DA90E (1) | intermediate raw = owner+0x58 (0643BEE0 dispatches 2-4) |
| +0x74 | 11654DA0 (1) | directional-visible target, `*(owner[+0xB0]+8*k+88)` (0643BEE0 CS130 only) |
| +0x78 | D21DC24E (1) | BE85BF0 composite companion (`0092F9B0` arm) |
| +0x7A | 99822A87 (1) | `RetailPackedSceneColorWritableCompanion` |
| +0x7C..+0x82 | 58CD9863, B6B5539D, 8B205622, F1B1F44E (1) | aux storage images (clear) |
| +0x8C | 164D0223 (0) | `g_retailSceneSecondTileTarget` view (+0x28) |
| +0x94 | D9865C25 (0) | BF00008 view `+8` if (`byte BF032F6&1` and `xmmword_E676600` and `qword_C2FD0A0` masks) else `RetailDefaultTransparentBlack2dSlot` |
| +0x96 | 84DC94B9 (0) | `TemporalReconstructionInputReference28` view |
| +0x98 | F807710A (0) | **A4A0** view (`*(*(0BF1A4A0+8)+0x28)`) |
| +0x9A | CCDE6F6C (0) | A4C0 view (only if `owner[270] && A4C0`) |
| +0x9C | 7FE58838 (1) | `g_retailSceneTailTextureA4D0Companion` storage (0643BEE0, same condition as +0x9A) |
| +0x9E | 37F2F968 (3) | 560-B block, slot `word_BE85DC4` (published by `064398F0`) |
| +0xA0 | 00AF7035 (3) | reveal per-variant 4-byte constant (`i + 32*quadCount`) |
| +0xA2 | 482BFEAF (3) | 0x50-byte classifier constants = owner+0xB8..0x107 |
| +0xA4 | 277A0A74 (0) | CPU plane payload (`BE7EF20`), 64 B per quad, stride 16 |
| +0xA8 | E34DD70E (0) | `BF0E628` record view (+0x28) or `RetailDefaultBlackOpaque2dSlot` (0643BEE0) |
| +0xAA | 5D608F34 (0) | counters sampled alias = owner+0x48 (reveal) |
| +0xAC / +0xAE | 7DB0A16B / 8360B569 (0) | CS123 light typed buffers (section 4.1) |

## 4. Classifier kernels (all in `cascadeshadows_classify`, 24-byte pass records)

Common to all of `0643B3A0` / `0643BEE0` [ELF]:
`B = (effect.C68[owner[0x84]] >> 15) & 0x1FF`; record `effect.C70 + 24*(B+k)`; `*(ctx+0x12198)=record`; program `effect.C60[record[5]]`; set `ctx+0x10`, `*(ctx+74020)=1`, `RecordScheduledItemComputeDispatch(ctx,x,y,z)`, then command-context rollover check. `tx=(sW+15)>>4`, `ty=(sH+15)>>4`, `sW=WorldBatchScissorScreenWidth (0D6FABB0)`, `sH=RetailRegularTailExpectedSecondDepthExtent (0D6FABB4)` (`classifier_groups`/`tile_count` already match). `ray = aux[+0x248 slot 584 != 0 && aux+8 >= 5]` (CS122 / RT variants); `63D3C80` runs before CS123 and CS124 only when `ray` [OPEN: RT-only CPU/GPU binder, not analyzed; live is raster].

Access bookkeeping each of `0643B3A0`/`0643BEE0` issues before the dispatch (declared accesses native must mirror as `InputUse`/`WrittenDependency`): `owner+0x28` write(133), `owner+0x40` write(133), `scene tail A4C0` read(131) + `A4D0Companion` write(133) when `owner[270] && A4C0`, `SceneState[3288*(p^1)+6260]` view read(131), transparent-black/BF00008 view read(131), `aux+0x270` write(133) (0643B3A0), `BF0E628` view read(131) (0643BEE0), plus `owner+0x58`, `owner+0x30`, `owner+0x18` (134 indirect-read in the last step). 131 = sampled read, 133 = storage write, 134 = indirect/arg read, 129 = depth read.

| CS | Technique rec | Site | Groups | Local | Role |
|---|---|---|---|---|---|
| 123 `CS_ShadowTileClassify` | B+0 | `0643B3A0:~`dispatch `RecordScheduledItemComputeDispatch((tx+7)>>3, (ty+5)/6, 1)` | `(ceil(tx/8), ceil(ty/6), 1)` = (20,15,1) [LIVE] | 8x6x1 | per-tile light/plane classify; writes list `owner+0x28` and counters |
| 124 `CS_ShadowTileBalanceRTCost` | B+1 | `0643BEE0` dispatch 1, same dims | same | 8x6x1 | RT cost balance; reads light records `738C9838` (`USER[2]+0xB0`), `ClassifierN1` path (`prepare_balance`); mandatory even in raster |
| 125 / 126 `CalcRaster/RTClassificationListCounts` | B+2+ray | dispatch 2, `(((tx*ty)+1023)>>10,1,1)` | `(15,1,1)` | 1024x1x1 | reduce: list (sampled `owner+0x30`) -> intermediate `owner+0x58` |
| 127 `CopyShadowTileCounts` | B+4 | dispatch 3, `(1,1,1)` | | 25x1x1 | copies reduced counts to counters `owner+0x40`/args `owner+0x18`; **writes X of args slots `32*class`** (class 0..24); Y/Z from the CS121 clear |
| 128 / 129 `WriteRaster/RTClassificationResults` | B+5+ray | dispatch 4, `(((tx*ty)+1023)>>10,1,1)` | `(15,1,1)` | 1024x1x1 | writes final list `owner+0x28` using counters/intermediate |
| 130 `SetDirectionalVisibleBuffer` | B+7 | dispatch 5, `(1,1,1)`, only if `owner[0x124]==1` (`292`) | | 1x1x1 | writes the typed buffer from `*(owner[+0xB0] + 8*k + 88)`, `k = (epoch-rotated counter at +80) % (2*((flags@+84&8)==0)+1)`; also does an `InterlockedCompareExchange` rotation (`+80`) |

`(tx*ty+1023)>>10` = `layout.tile_count.div_ceil(1024)` (`classifier_groups`). CS123/124 `div_ceil(8)/div_ceil(6)` match `(tx+7)>>3` and `(ty+5)/6` (`0x2AAAAAAB` multiply).

Native sequence required by `PreparedClassification::prepare`: `classification_sequence({ray_counts, directional_visible})` = `ClassifyTiles, BalanceCost, Reduce{Raster|Ray}, CopyCounts, Write{Raster|Ray}List, [SetDirectionalVisible]`. This is **exactly the stock order** above. **[NAT]** `PreparedClassification::prepare/record` and `PreparedCompute::prepare_balance` exist but have **no live caller**; `cascade_live.rs` only calls `PreparedInitialization` (CS121/122) and publishes `FrameCascade.initialized: Option<ArgumentsInitialized>`.

### 4.1 CS123 inputs (all CPU-built, in `0643B3A0`) [ELF]

1. `0298FF80(owner)` then `064398F0()` (sections 5.1, 5.3).
2. Light OBB arrays. Source list `ymmword_BE770E0` is indexed by `idx = RetailUpdateThreadBufferIndex.hi`: `count = u32 @ [BE770E0 + 16*idx + 4]`, `ptr = u64 @ [BE770E0 + 16*idx + 8]`; `n = min(count, 700)` effective (`v169 = min(2*count, 1400)`). Records are 80 bytes at `ptr+64+80*k`; per light the code reads `+0x00..0x1F` (two float4) and three float3 rows at `+0x20/+0x2C/+0x38/+0x44`(inferred as OBB axes, [INF]), the camera origin from the game camera at **TLS -0x20, +0x400** (`CameraProjectionOriginHalfwordShuffle`, scale `(32,32,0,0)`), view matrix from `SceneState[bank*3288 ^ ...+0x5E10/0x5E20/0x5E30]` (`bank = parity ^ (fs:-240 & 6 != 0)`), and writes **24 bytes per light** (two float3 texels) to `v176` plus **one u16 mask `1 << byte[record+0x0C]`** to `v175[k]`. `v176` is pre-zeroed (12 B x `v169`), `v175` is **not** zeroed (only `n` of `2n` u16 written; the upload covers `2n` u16, tail is uninitialized stack, keep as zero natively and log once).
3. Uploads (`UploadAndBindTransientBufferViewDcb`, then slot replace): owner word `+0xAC` <- `v176`, size `12*v169`, stride 0, format **6** (R32G32B32 typed buffer); word `+0xAE` <- `v175`, size `2*v169`, stride 0, format **42** (R16_UINT typed buffer). `owner+0x100 = v169`.
4. Constants block `owner+0xB8..0x107` (with `+0x100 = v169`, `+0x104` = quad count) via `PublishTransientShaderConstantRecord(ctx, word+0xA2, owner+0xB8, 0x50)`.
5. Sampled/typed binds (only when the word is nonzero and the slot value changed): `+0x98` A4A0 view, `+0x8C` SecondTileTarget view, `+0x94` BF00008-or-TransparentBlack view, `+0x96` `TemporalReconstructionInputReference28` view, `+0x9A` A4C0 view (if `owner[270] && A4C0`); storage slot `+0x70` <- `owner+0x40`; typed `+0xA4` <- planes (`UploadAndBindTransientBufferViewDcb(ctx, id, &BE7EF20, quadCount<<6, 16, 0)`).
6. Pass `B+0`, `ctx+0x12198`, dispatch as in the table.

Native checks already present: `PreparedClassification::prepare` requires CS123 `USER[2]+0x10` planes to be the same `Arc<QuadUpload>` that reveal reads, and constants `+0x4C..0x50 == quads.count` (the block's `+0x104`).

### 4.2 CS124..CS130 CPU binds (`0643BEE0`) [ELF]

- Entry: republish constants (`+0xA2`, `owner+0xB8`, 0x50) and again before dispatch 4 (`v231 = owner+0xB8`).
- Before dispatch 1: access list above; slots `+0xA8` <- `*(BF0E628+8)->+0x28` (else default black opaque), `+0x70` <- `owner+0x40`, `+0x98/+0x8C` as 4.1, `+0x9A`/`+0x9C` (A4C0 / A4D0Companion) if `owner[270]&&A4C0`.
- Between dispatches: `+0x72 <- owner+0x58`, `+0x70 <- owner+0x40`, access write 133 on `owner+0x58`/`owner+0x30`, 134 on `owner+0x18`.
- CS130 step (`owner[0x124]==1`): `owner+0xB0` rotation, `+0x74 <- *(owner[+0xB0]+8*k+88)`, program `B+7`, `(1,1,1)`.
- Written outputs: counters `owner+0x38`, intermediate `owner+0x50`, list `owner+0x20`, arguments `owner+0x10` (X only) and, for CS130, `*(owner[+0xB0]...)`. These make `ArgumentsProduced` (`cascade_record.rs:2375`).

## 5. CPU payloads

### 5.1 `0298FF80(owner)`: writes (this is `shadow_quads::classifier_constants`, `read_classifier_constants`) [ELF, NAT]

Inputs: `sW=0D6FABB0`, `sH=0D6FABB4`, `D6FFD88`/`C57ECE8`/`D79FF40` handle-liveness (`handle_live`), `CascadeShadowAuxResourceRecordRoot`, `CascadeShadowSceneState` bank `p^1` (`3288*(p^1)+6224/6252/6312`, `+0x5E30` vec, `+0xE4` selects `[((flags&0x20)>>5)+1161]`), `xmmword_BE8776C`, `dword_9C7E2AC`, `InitialAuxiliaryClearOne`, `sincosf`, scene rows `SceneState[33624*(p^1)+9604 ..]`, `CascadeShadowAuxStateRecordRoot+397`, `sub_6438510`, `qword_BE779F8/BE77800`, `g_retailSceneTailTextureA4C0`, `xmmword_BF0E628`, owner flag bytes `+265..+289`.
Stores into the owner (and globals):

| Dest | Value |
|---|---|
| `owner+0xB8` (u32) | flags: `v48 | (b267&v41) | ((v45|v35)+2*(b267&b268&v41)) | b272<<7 | v49 | b273<<9 | b274<<10 | b277<<11 | v32<<19 | v34 | b275<<12 | v47 | b276<<18 | b286<<15 | v46 | b287<<29 | b288<<17 | b289<<13 | b278<<24 | b279<<25 | b280<<26 | b281<<27 | b282<<28`; `v41`=handle-live bool, `v48=16*b271 | 32*(ray||(v33&4)==0) | ray<<6`, `v45=8*(A4C0!=0)` if `b270`, `v35` scene-flag 4/0, `v46=((b284&1)==0)<<16` if `b283`, `v47=(b285&v39&1)<<14`, `v49=((b266&1)==0)<<8` if `b265`, `v34=sub_6438510().w<<22` if `ray && aux_state+397==1`. |
| `+0xBC` | `tx*ty` (tile count) |
| `+0xC0` / `+0xC4` | `tx` / `ty` |
| `+0xE4` | `SceneState[((SceneState[3288*(p^1)+6252] & 0x20)>>5) + 1161]` |
| `+0xF8` (float) | `(float)(+0xE4)` if `qword BF0E628 != 0` else 0.0f |
| `+0x100` | 0 (CS123 later sets `2n`) |
| `+0x104` | `CascadeShadowRevealPayloadQuadCount` (= `BE846A0`) |
| `BE7EF20` (22400 B) | copy of the first `v30` 16-byte records produced by `029905F0` over the rows `SceneState[33624*(p^1)+9604 + 16*r]`, `r < SceneState[33624*(p^1)+15204]`; `v30 = clamp(v73,.., 1400)` where `v73` = records appended (4 per quad) |
| `BE846A0` (u32) | `v30/4` (quad count, <= 350) |

Bytes of the block not listed (`+0xC8..+0xE3`, `+0xE8..+0xF7`, `+0xFC`, `+0x108..`) are not written here (the 0x50 B published block is `+0xB8..+0x107`). **[NAT]** `shadow_quads.rs` already ports: `select_policy`/`camera_origin`/`build_quads`/`bytes` (plane builder, `029905F0`), `classifier_constants` (the block), `quad_count`, `handle_live`, `f8_scale`, `aux_state_word` (`sub_6438510`). `QuadUpload::prepare` uploads `[0, 64*count)`; `reveal_scalars(ring, quad_count)` builds the 18 per-variant words. Remaining gap: nobody calls `QuadUpload::prepare` and `reveal_scalars` live.

### 5.2 Reveal per-variant constant (0643D350:101-107)

`word +0xA0` (class 3 `00AF7035`): 4-byte record published per iteration `i` (0..17): `u32 = i + 32*CascadeShadowRevealPayloadQuadCount` -> `PublishTransientShaderConstantRecord(ctx, id, &v, 4)`. Native: `reveal_scalars(ring, quad_count)`.

### 5.3 `064398F0()`: 560-byte block (`word_BE85DC4` = hash `37F2F968`, owner `+0x9E`) [ELF]

Published by `PublishTransientShaderConstantRecord(*(fs:-0x28), word_BE85DC4, &buf, 560)` at the end; skipped if the word is 0. Destination `D` (stack `rbp-0x260`, 0x230 B, zeroed first):

| D+ | Size | Source (decompile expression) |
|---|---|---|
| 0x00 | 0x40 | copy of `R12[0..0x40]`, `R12 = SceneState + 4*(3288*(p^1)+3028)` |
| 0x40 | 0x10 | `R12[+0x80]` |
| 0x50 | 0x10 | `vshufps 0x41` of `{(0 < R12[0x3228]) ? (BE87740&0x80 ? 1.0 : 1.0) & 1.0 : 0, ...}` and `{1.0-D79AF38, BE87678, ...}`; low lane is the `AB0` mask, transcribe from the asm (unresolved by pseudo-C) |
| 0x60 | 0x10 | `{A10, A08, A90.lo(2)}` |
| 0x70 | 0x10 | `{xmm5(vfmsub: v5*2EE.. - [rcx+1D04h]), A0C, ...}` with `rcx = (aux&&aux+8>0) ? &BE859A0+12 : &BE859D0+8` |
| 0x78 | 0x10 | `insertps` chain `{AA0, A60, A00lane, 1.0}` |
| 0x88/0x8C | 4+4 | `A00` / `9D4` (`BE87728/BE8772C`) |
| 0x90 | 0x10 | `A80` (reciprocal vector from `E773DF0..E773E00`, `g_frameClassifyZBound0/1`) |
| 0xA0 | 8 | 0 |
| 0xA8..0xBC | 6x4 | `{BE8773C?xmm6:0, sqrt, BE876FC, A04*BE87708, 1-BE87720, A14}` |
| 0xC0..0xCC | 0x10 | `{A30 xyz..., 1/9D4}` |
| 0xD0..0xDC | 0x10 | normalized (`rsqrtss` refine) mixed vector + `A00/9F0` ratio |
| 0xE0..0xEC | 0x10 | `{n.xy, n.z, BE87768}` (second normalized vector) |
| 0xF0, 0xF8 | 8, 4 | 0 |
| 0xFC | 4 | `dword_BE87740` |
| 0x100/0x104/0x108 | 4 each | `(15 - BE87730 + R12[0x3230])`, `R12[0x3230]`, `1.0 - BE876F8` |
| 0x118 | 4 | `aux.mode_bits + 4*aux[+23]` (`v238`: 0 | `1+2*(aux+8>=5)` when light manager `g_laserLightManager_candidate` conditions hold) |
| 0x11C | 4 | `float [qword_BED0A60 + 0x128]` |
| 0x120 | 4 | `R12[3129]` (cascade count `v242`) |
| 0x124 | 4 | `(R12[3224] >> 8) & 1` |
| 0x128 | 4 | `byte [BED0A60+265]` |
| 0x130 | `v242*64` | `memcpy(&D+0x130, R12+3081*4, v242<<6)`; **buffer holds 4 entries before D+0x230, count > 4 would overflow** (stock quirk; native must clamp/refuse `v242>4`) |

[INF] The D+0x50..0x128 expressions are listed from the store sites only; **a bit-exact port must transcribe the asm of `064398F0` (the vector expressions are 400 lines of `vfmadd`/`rsqrtss`/`rcpps`; `rcpps/rsqrtss` need the existing x86 estimate emulation used by `shadow_quads.rs`)**. Do not re-derive semantics; keep an asm-level golden test against stock bytes.

Side effects of `064398F0` (stock CPU, not payload): sets camera `+0x6CC` byte (`rbx+1740 = 1`), `fs:-2624 = 1`; when `camera+1812 != 1` rebuilds the camera viewport block (`rbx+0x80..0xBC`, `+0x2C0`, `+0x2E0..0x2FC`) and calls `ComputeDerivedCameraMatrices(rbx)`, `UpdateRendererForActiveCamera(rbx)`; else `ActivateViewportCore(rbx)`; then `memcpy(1840)` + `ActivateRetailCameraConstants`. The native renderer must either run the stock function for these side effects at each of its rows (`036A6A22`, `036A7BCE`, `036A9E14`, `036A9FB3`, and inside `0643B3A0`) or prove they are irrelevant; capture the **block as of the last execution before `036BABDB`**.

### 5.4 Conclusion for the payloads

- `BE846A0` and `BE7EF20`: native-complete in `shadow_quads.rs`; need only the live caller (build rows from `SceneState` via the typed `TitleRead`, camera at TLS -0x20, upload with `QuadUpload::prepare`).
- `owner+0xB8` block: native-complete (`classifier_constants`); CS123 and CS124 each need their own ring publication with `+0x100 = 2n` (CS121/122 used `+0x100 = 0`).
- 560-B block: **missing**. New `shadow_cascade_constants.rs` (name suggestion) with golden bytes; consumers CS123 (`USER[2]+0x148`) and CS137..154 (`USER[4]+0x58`/`+0x88`).
- CS123 light arrays (`+0xAC/+0xAE`): **missing** (4.1 step 2).

## 6. `0643AA30` (range 70, row 88) [ELF]

CPU only. If `owner[0x124]==1`: rotates the typed-buffer shell state at `*(owner+0xB0)` (+80 counter, epoch CAS, writes `2*frameSerial+1` at `+64+4k`, waits via `WaitRendererStampOrContextArm` when `+84&8`, `LockRetailDynamicRingSlotForCpu`) then computes `CascadeShadowAuxStateRecordRoot+384 = v24` and `+396 = (aux_state+449) & v23` (v24 = 1 or 4, v23 compare of a 4-float against a threshold). **It decides ray vs raster aux state used by `owner[0x124]` consumers**; it is stock CPU, let it run (no GPU).

## 7. Reveal: `0643D350 DispatchShadowRevealTiles(owner, ctx)` [ELF]

Per call (no per-frame gating inside; always 18 dispatches):

1. Texture binds (only when word nonzero and value changed): `+0x98 <- *(*(0BF1A4A0+8)+0x28)`; `+0xAA <- owner+0x48` (counters sampled alias, hash `5D608F34`); **typed buffer** `+0xA4 <- UploadAndBindTransientBufferViewDcb(ctx, id, BE7EF20, quadCount<<6, 16, 0)` (hash `277A0A74`, CS146..154 only load it, shadow.md).
2. Loop `i = 0..17`: label `"Compute Shadow Reveal: %s Tiles"` with `name = dword_9E1C0F0 + dword_9E1C0F0[i]` (18 relative name offsets); publish constant `(i + 32*quadCount)` to word `+0xA0`; program: `effect = *(owner+8)`, `rec = effect.C70 + 24*i + 24*((effect.C68[owner[0x85]] >> 15) & 0x1FF)`; `program = effect.C60[rec[5]]`; if the program changed, recompute dirty mask `0x700002F0FF`/`0x20000|...` (stock state diff); `DcbDispatchIndirectWithStateFlush(ctx, owner+0x10, 32*i)`; rollover check (`WaitRendererWorkerSemaphoreOnce`, `RolloverRendererCommandContext`).
3. Indirect read: 12 bytes at `32*i` (X from CS127 class `i`, Y=Z=1 from the CS121/122 clear). Last read ends `0x22C`.

Kernels (`cascadeshadows_rendering`, selector `owner[0x85]` = technique `ShadowRenderTiled`, hash `0x0EB47BA1`, variation `i` -> CS`137+i`) [reveal-storage.tsv]:

| i | CS | Name | Local | List RW (store PCs) | CPU planes (PPPC) |
|---|---|---|---|---|---|
| 0 | 137 | TiledCascades | 16x16 | 0x4014 | no |
| 1 | 138 | TiledMisc | 16x16 | | no |
| 2 | 139 | TiledCascadesCB | 8x16 | 0x8D30 | no |
| 3 | 140 | TiledMiscCB | 8x16 | | no |
| 4 | 141 | TiledCascadesAlpha | 16x16 | 0x4DBC | no |
| 5 | 142 | TiledCascadesAlphaCB | 8x16 | 0xA9D8 | no |
| 6 | 143 | TiledMiscAlpha | 16x16 | | no |
| 7 | 144 | TiledMiscHair | 16x16 | | no |
| 8 | 145 | TiledMiscHairAlpha | 16x16 | 0x48A4 | no |
| 9..17 | 146..154 | same families with `PPPC` | 16x16 or 8x16 (11,12,14) | 9,11,13,14,17 | **yes** (`USER[4]+0x30`, 64*q+{0,16,32,48}) |

Shader bindings by semantic [shadow.md, reveal-storage.tsv]: `USER[2]+0x660 D21DC24E` (owner+0x78) <- BE85BF0 storage; `USER[2]+0x640 99822A87` (+0x7A) <- packed-scene companion storage; `USER[2]+0x620 7BBDA276` (+0x6A, owner+0x28) list (RW for the listed variants, 0x4000 OR); `USER[4]+0x10 5D608F34` counters; `USER[4]+0x50 F807710A` A4A0; `USER[4]+0x20/+0x30 277A0A74` planes (PPPC); `USER[4]+0x40/+0x70 00AF7035` variant constant; `USER[4]+0x58/+0x88 37F2F968` 560-B block; `USER[4]+0x48/+0x78 A6D779F9` frame row 0x290 B; `USER[4]+0x50/+0x80 07487391` projection P (0x1E0 B); `USER[4]+0x30/+0x40 314B8C17` A286 row; class-0 scene images from the table in section 3; `common+0x218` (`BC56297B`) = the C042D08 sampled primary (reveal-native-index.md, 162 pinned edits, direct binding).

### Outputs and consumers

| Output | Stock object | Consumer |
|---|---|---|
| `D21DC24E` primary shadow resolve | `BE85BF0` view of `BE85BE8` backing (`02F2DB00:1180-1213`, native `ImageInput` for `primary` in `PreparedReveal::prepare`) | `0092F9B0` / `00931B10:247-248` (sampled BE8 via `0C0369F4`), weathering `0633B210:214-222`, later frame lighting reads of `0C0369F4` |
| `99822A87` packed-scene companion | `RetailPackedSceneColorWritableCompanion` | packed scene color readers in the post chain; not the UI overlay |
| `7BBDA276` list | `owner+0x28` | itself (RW bit `0x4000`), later reads in the same frame |

Never claim range-71 writes feed range 70 in the same frame (shadow.md).

## 8. Mapping to native owners and the missing wiring

| Need | Native owner | State |
|---|---|---|
| Owner with args/list/counters/intermediate | `ClassifierOwner::allocate` (`cascade_live.rs:1521`), `field(0x10..0x60)` | exists; one per frame inside `classifier()`; must be reachable from range 70 rows 89/99 and range 82 (hold it in `FrameCascade`, not only inside `ArgumentsInitialized`; `ArgumentsInitialized::owner()` is `pub(crate)`) |
| Clear receipt | `PreparedInitialization::record -> ArgumentsInitialized` (`written(): [InitializedImage]`) | live in MV-08 (B6) |
| CS123..130 | `PreparedCompute::{prepare, prepare_balance}`, `PreparedClassification::{prepare,record}` -> `ArgumentsProduced` | **no caller** |
| CPU payload planes | `shadow_quads::{build_quads,bytes}`, `QuadUpload::prepare`, `reveal_scalars` | no caller |
| 0x50 constants | `shadow_quads::classifier_constants` | used for CS121/122 only |
| 560-B block | none | **missing** |
| CS123 light arrays | none | **missing** |
| Reveal 18-way | `PreparedReveal::{prepare,join_classification,record}`, `reveal_adapter` (source-pinned edits), `ShadowResult` | no caller; also needs the `SCENE_TARGETS[13]` acquisition (reveal-native-index.md) and the index-source/lifetime seam |
| Range 82 pass | `passes.rs::ShadowRevealTiles` | returns `skip("reveal ... not native")` for `AsyncReveal`; this is the stop in live1j |

Required wiring order (single worker per issue; no stock CPU guarded):

1. **Record CS123 at row 89 (`036A51D5`) and CS124..130 at row 99 (`036A7BC9`)**, in MV-08, after the `initialized` receipt. `PreparedClassification` records the whole sequence in one call; if split, add a prefix variant (CS123 only) that keeps the same `ArgumentsProduced` generation. Risk [OPEN]: rows 90-98 (`sub_21CC00`, `DcbDispatchIndirectWithStateFlush 036A5F03`, `RendererCopyRegion`, `RecordScheduledItemComputeDispatch x4`, `sub_63D4560 x2`) may write CS123 inputs (A4A0/second-tile target); to be safe record CS123 at row 89 and the rest at row 99.
2. **Capture the stock CPU values at the stock call**, not at reveal: planes/quad count at `0643B3A0` (row 89; `BE846A0/BE7EF20` persist until the next `0298FF80`), constants per kernel, the 560-B block as of the last `064398F0` before `036BABDB` (section 5.3), the light arrays at row 89.
3. **Range 82**: replace `skip("reveal")` by a native step for `ShadowResolve::AsyncReveal`: prerequisites in the `FRAME` slot (`initialized` and `produced`), the same `Arc<QuadUpload>`, sampled primary from `SCENE_TARGETS[13]`, outputs `BE85BF0` (the same `ImageInput` as the clear, shared access history) and the packed-scene companion, 18 indirect dispatches reading the native `ClassifierOwner.arguments` at `32*i`, `reveal_scalars` words `i + 32*quadCount`, then publish `ShadowResult` as the content revisions of BE8/BF0 and the packed companion. Declare the stock accesses of `00227890` (they are all native-resource declarations; no GPU work).
4. If the arm is `AsyncReveal` but any prerequisite fails, collect every missing slot (owner, quads, 560-B block, light arrays, scene13, packed companion, BF0) and log once; do not submit a partial reveal (AGENTS.md).
5. `AsyncOther` (bank flag bit 2 clear) is the `036BA9B9` arm: separate worker (`PreparedDirectional`, `06439800`); not in this contract.

Barriers (shadow.md plus the ELF accesses above): clear writes -> CS123 read/write of list/counters; CS123..CS130 writes -> `INDIRECT_COMMAND_READ` of `[32*i, 32*i+12)` by reveal; CS128/129 list writes -> reveal list reads; planes upload (`TRANSFER`/host write) -> PPPC scalar-buffer reads; BF0/BE8 and packed-scene companion storage writes -> next sampled/storage/attachment consumers; CS280 depth writes -> sampled primary reads.

## 9. Open items

1. `F937ECB3` (class 1, CS123 `USER[2]+0xF0` storage image) is not an owner word and no literal for it was found in `target/pseudoc`; locate its binder (probably another effect's global).
2. `63D3C80` (ray-only pre-dispatch hook in `0643B3A0`/`0643BEE0`) and the `owner+0xB0` typed buffer triple (`CreateRetailTypedBufferTripleShell`, CS130 / `owner[0x124]`) have no native owner. Live frame is raster, so CS130 and `63D3C80` may be unreachable; confirm `owner[0x124]` and `aux+8` in a boot log line (log once) before building them.
3. Whether the stock `064398F0` side effects (section 5.3) are already replayed by the native MV-08 rows 95/100 or are being skipped; this decides whether the 560-B block can be built natively from a captured camera or must be read from the stock publication.
4. Light OBB record field names in `0643B3A0` (4.1 step 2) are inferred from the arithmetic; verify against a boot dump of one `ymmword_BE770E0` record before porting.
5. The live `aux+0x370` count row (`b0 b3 3d 0a 09 00 00 00 0f 00 00 00 10 00 04 01`) shows the first writer of that row exists on the CPU; reveal needs no change, but confirm it before CS123 (it binds `USER[0]+0x6C8`).
