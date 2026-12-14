# B4: classifier initialization 0643AC90 (CS121 raster / CS122 ray) — binding contract

Static map only; no code changed. Sources: `target/zword/ps5-retail/0643AC90.c` (lines 135-300), `02996430` (owner constructor: semantic ids), `02F2DB00` (aux record creator), `0092F9B0`, `0092F7E0`, `0092A480`, `00927560` (CPU binders), `0298FF80` (CPU constants writer), lowered reflection `docs/engine/native-lighting-implementation/lower-report.tsv` and `crates/.../native_lighting/contracts/semantic-routes.tsv` (hash -> USER offset), native owners on `integ/live1` (`cascade_live.rs::classifier`, `cascade_record.rs`, `light_live.rs`).
Tags: **[ELF]** read from pseudo-C/bytes, **[TSV]** from lowered tables, **[INF]** inference with the probe that settles it, **[OPEN]** not located.
Format follows B3: path | semantic | engine resource | CPU binder | producer this frame | native owner and wiring.

## 1. What 0643AC90 binds (init arm, `owner+0x108 == 1`) [ELF]

`rdi` = `CascadeShadowClassifierOwner` (`0BE846A8`). The u16 words in `rdi` are class-resolved semantic ids written by the constructor `02996430` (`LookupClassedFxdbSemanticId(hash, class)`). `slot = id >> 2`. Storage slots are `ctx+0x39c0+8*slot` (dirty bit `0x10 << (id & 3)`), texture/buffer slots `ctx+0x40+8*slot` (dirty bit `1 << (id&3)`), constant-address slots `ctx+0x5540+8*slot`.

| Step | VA | Effect |
|---|---|---|
| a | `0643AC90+0x0` | `v1 = ceil(WorldBatchScissorScreenWidth/16)`, `v2 = ceil(RetailRegularTailExpectedSecondDepthExtent/16)`. Dispatch `(v1, v2, 1)` (matches `classifier_groups`). |
| b | `:135-143` | `aux = CascadeShadowAuxResourceRecordRoot (0C167830)`. Aux binds run only if `aux+0x248 != 0 && aux+8 != 0`. Else nothing is bound here and the slots keep whatever earlier binders left. |
| c | `:143-162` | If `aux+0x270 != 0`: image record `*(aux+0x270)+8` (id check `v30[9]-1 < RendererResourceRegistryCapacity`) goes into `RecordResourceAccessBookkeeping(ctx, 1, rec, handle, 0x85)`, i.e. a declared storage-write access of that image. |
| d | `:163-172` | Pick `v25`: default `aux + 0x258 + 8*g` (`g = g_e6b6fec`, parity 0/1). Only when `aux+8 >= 5` (ray, `CS122`) AND `aux+0xf == 1` AND `aux+0x10 & 1` AND (`aux+0x11 != 1` or `CascadeShadowAuxStateRecordRoot+0x184 == 1`) use `aux+0x2a8` instead. |
| e | `:173-222` | Writes five slots: `owner+0x7c <- *v25`; `owner+0x68 <- *(aux+0x2e0)`; `owner+0x7e <- *(aux+0x270)`; `owner+0x80 <- *(aux+0x290)`; `owner+0x82 <- *(aux+0x2b8+8*g)`. Each only if its owner word is nonzero. |
| f | `:224-225` | `sub_298FF80(owner)` (CPU: writes the owner constants block, see 4.3) then `sub_64398F0()`. |
| g | `:226-232` | If `owner+0xA2 != 0`: `PublishTransientShaderConstantRecord(ctx, id, owner+0xB8, 0x50)`; `ReplaceLegacyConstantSlotRefAndRelease`. |
| h | `:233-240` | If `owner+0x70 != 0`: `ctx+0x39c0[slot] <- owner+0x40` (counters raw view). |
| i | `:243-291` | Pass `idx = bextr(effect.C68[owner+0x86*4], 0x90f) + (aux+8>=5 && aux+0x248!=0)`; record `effect.C70 + 24*idx` -> `ctx+0x12198`; program `effect.C60[rec.u8[5]]`; dispatch `(v1,v2,1)`. The `+1` selects CS122 over CS121. |

Everything not written in b-h (all of USER0 and the class-3 rows other than 482BFEAF) was bound earlier in the frame by the binders named in section 3.

## 2. Descriptor -> semantic map [TSV + ELF]

Semantic ids are the constructor lookups of `02996430` where the classifier owns the word; otherwise the frame binders' globals (named in 3).

| Descriptor | Path | Hash (class) | Owner word / global | Kind |
|---|---|---|---|---|
| CS121 0:0 / CS122 0:0 | `USER[2][0x80]` / `[0xe0]` | `482BFEAF` (3) | `owner+0xA2` | constants 0x50 B |
| 0:1 (both) | `USER[0]+0x630` | `D539CE53` (1) | `owner+0x6E` -> `owner+0x18` | indirect args (owned) |
| 0:2 (both) | `USER[2]+0x10` | `DBF63774` (1) | `owner+0x70` -> `owner+0x40` | counters (owned) |
| 0:3 (both) | `USER[2]+0x20` | `C60DA90E` (1) | `owner+0x72` -> `owner+0x58` | intermediate (owned) |
| CS121 0:4, CS122 0:5 | `USER[0]+0x660` | `D21DC24E` (1) | `owner+0x78` | storage 2D (BE85BF0) |
| CS121 0:5, CS122 0:7 | `USER[0]+0x340` | `4CE94B63` (0) | `g_frameDepthWrapperSemantic` `0C0369D0` | sampled 2D |
| CS121 0:6, CS122 0:8 | `USER[0][0x6c8]` | `3BA9CBF7` (3) | `aux+0x33C` | constants (aux+0x370) |
| CS121 0:7 | `USER[2]+0x30` | `58CD9863` (1) | `owner+0x7C` | storage 2D (aux slot) |
| CS122 0:4 | `USER[2]+0x70` | `58CD9863` (1) | `owner+0x7C` | storage 2D (aux slot) |
| CS121 0:8 / CS122 0:9 | `USER[2]+0x0` | `314B8C17` (0) | A286 `word_C036A9E` | projection row 0x120 B |
| both | `USER[0]+0xa0` | `6E8725E4` (0) | `RetailEarlyImSemanticSecondId` (A146, id 0x248) | rotating 0x800 B child |
| CS121 0:10, CS122 0:13 | `USER[0]+0x440` | `C3B7B49C` (0) | `owner+0x92` | sampled 2D |
| CS121 0:11, CS122 0:14 | `USER[0]+0x420` | `0F0A6594` (0) | `word_BF68FE2` | sampled 2D |
| CS121 0:12 / CS122 0:15 | `USER[2][0x70]` / `[0xd0]` | `A6D779F9` (3) | `0C036B24` cell | frame row 0x290 B |
| CS121 0:13 / CS122 0:16 | `USER[2][0x78]` / `[0xd8]` | `07487391` (3) | camera P | 0x1E0 B |
| both | `USER[0]+0x110` | `668CBC76` (0) | `word_C0369DA` | storage buffer (scene tail buffer) |
| both | `USER[0]+0x620` | `7BBDA276` (1) | `owner+0x6A` -> `owner+0x28` | list (owned) |
| CS121 0:16 | `USER[2]+0x50` | `0022633C` (1) | `owner+0x68` | storage 2D (aux+0x2e0) |
| CS122 0:19 | `USER[2]+0xb0` | `0022633C` (1) | `owner+0x68` | storage 2D (aux+0x2e0) |
| CS122 0:6 | `USER[2]+0x90` | `F1B1F44E` (1) | `owner+0x82` | storage 2D (aux+0x2b8+8g) |
| CS122 0:10 | `USER[2]+0x50` | `B6B5539D` (1) | `owner+0x7E` | storage 2D (aux+0x270) |
| CS122 0:11 | `USER[2]+0x30` | `8B205622` (1) | `owner+0x80` | storage 2D (aux+0x290) |

Note: `USER[2]+0x50` and `+0x30` carry different semantics in CS121 and CS122. Resolve by hash per stage, not by offset. The group layout is the one in `lower-report.tsv`.

## 3. Binding contract per listed refusal

### 3.1 Sampled `USER[0]+0x340` = `4CE94B63`, frame reconstruction depth
- Engine resource: `TemporalReconstructionInputReference08` `+8` record, field `[5]` (the view record at `+0x28`). This is the BF1A428-class reconstruction depth sampled view. [ELF `00927560:17-40`]
- CPU binder: `BindRetailFrameTexturePairAndRecord 00927560`, called from `BindRetailSceneFrameTexturesAndAuxiliary 0092A480`; writes `ctx+0x40+8*(0C0369D0>>2)` and clears `ctx+0x6200` pending word. Same helper binds `0C0369D4` (half-resolution depth).
- Producer this frame: scene depth reconstruction (main-view depth passes before MV-06/08). It is read-only here.
- Native owner: scene registry attachment 5 (`sv-frame/src/startup_scene_registry.rs`, depth keyed `[0BF1A5C8]/[0BF1A428]`; producer `042385FF`, `startup_output.rs:5877`); the same source is already declared for CS280 as "Float DEPTH-only input176+08 / BF1A428 source-selected owner view" (`sv-shader/src/temporal.rs:680`).
- Wiring: resolve `*(TemporalReconstructionInputReference08+8)+0x28` with `startup_reader_chokes::resolve_binding(image, record)` -> `NativeBinding::Image{role depth}`. Bind as a sampled image on the descriptor from the lowered reflection. Declare read-only depth access with the lease. Do not substitute the `0BF1A430` storage companion.

### 3.2 Sampled `USER[0]+0x420` = `0F0A6594` and `USER[0]+0x440` = `C3B7B49C`, water inputs
- `0F0A6594`: CPU binder `BindWaterSurfaceTextureAndState 0092F7E0:77-94`. Value `*(*sel + 0x28)` where `sel = qword_BF69210 ? (BF69210+8) : RetailDefaultBlackOpaque2dSlot`, and `RetailDefaultBlackOpaqueUint2dSlot` when the water arg is null. Callers re-run it at 0092F9B0 (`0093004C`, `009306E3`). Slot id is `word_BF68FE2` (set at `0650C910:1465`).
- `C3B7B49C` (`owner+0x92`): `0092F9B0:292-304` and again in the `g_bed0a60` arm: image `*(*(water_on ? g_bf63db8+8 : 0E769EF0)+0x28)`, `water_on = MainViewWaterModeByte & MainViewWaterEnableFlags`. `0BF63DB8` is the water D32 scene target created by `0386D77C`; `0E769EF0` is the default black 2D slot.
- Producer this frame: water depth/mask passes earlier in the frame when water is on, else the static default texture (no producer).
- Native owner: `sv-prim/src/startup_prim_keyedtarget/water_depth.rs` (BF63DB8 target); defaults `sv-prim/src/startup_default_cells.rs:337` (`BlackOpaque2d` slot `0E769EF0`). BF69210 child: [OPEN], not in `crates` by cell name.
- Wiring: read the same selector cells and resolve the picked record through `resolve_binding`. The default branch is a legitimate native default texture, not a missing producer, so do not refuse it. Refuse only if the selected water target has no native image.

### 3.3 Storage `USER[0]+0x660` = `D21DC24E`
- Engine resource: `CascadeShadowCompositeColorCompanionView`, the BE85BF0 view over BE85BE8's backing (creator `02F2DB00:1180-1213`; `shadow.md:130`). It is the primary shadow-resolve target.
- CPU binder: `0092F9B0` second arm (`g_bed0a60 != 0`): `ctx+0x39c0[owner+0x78>>2] <- CascadeShadowCompositeColorCompanionView`. Same arm binds `owner+0x7A` (`99822A87`) to `RetailPackedSceneColorWritableCompanion`.
- Producer: none before. CS121/122 is the first writer this frame (clear); CS123.. and the reveal (CS137..154) write later. Last prior reader: previous frame's sampled BE8 (`00931B10`, `0C0369F4`; weathering `0633B210:214-222`).
- Native owner: `ImageInput` for `primary` in `PreparedReveal::prepare` (`cascade_record.rs`), backed by the keyed target registry (`sv-prim/src/startup_prim_keyedtarget.rs`, transient transition `post/startup_transient_transition.rs`).
- Wiring: resolve once per frame and hand the same `ImageInput` to the initialization pass and to reveal, so the clear->reveal chain shares one access history. Storage access, `GENERAL` layout, format from the adopted view.

### 3.4 Buffer `USER[0][0x6c8]` = `3BA9CBF7`, shadow constants row
- Engine resource: the inline count-stride buffer at `aux+0x370` (15 x 16 B, `InitializeRetailCountStrideBufferBacking(aux+880, 15, 16, ...)` at `02F2DB00:875`). Its address is published as a class-3 constants row.
- CPU binder: `0092F9B0:411-420`: `ctx+0x5540[(*(u16*)(aux+0x33C))>>2] <- aux+0x370`. The id was resolved by `02996430`-family init at `0299DE70:145` (class 3 hash `3BA9CBF7` -> `a1+828`).
- Producer this frame: [OPEN]. No writer to `aux+0x370` found in `0643AC90`, `064398F0`, `0298FF80` or `02F2DB00` beyond init. Probe: log-once watch on `aux+0x370..0x460` between `0644AFF0` start and the CS121 dispatch.
- Native owner: none by name. The reusable mechanism is the CPU-row ring in `light_live.rs` (`ring.ring.write(bytes, len).buffer_slice()`) or `startup_ctx_inline_buffer::bind_cpu`.
- Wiring: read the 0xF0 bytes at the guest address `aux+0x370` at record time, upload through the frame ring, bind as StorageBuffer. One `observe_once` log with the first 16 bytes so the content producer can be identified.

### 3.5 Buffer `USER[0]+0xa0` = `6E8725E4` (A146) and `USER[0]+0x110` = `668CBC76`
- `6E8725E4`: first rotating 0x800-byte structured child, id 0x248 (`RetailEarlyImSemanticSecondId`; `06549C04` `LoadRetailFirstRootAtLaterBind` chooses by child serial mod 2). Native: `native_geometry::depth_lists::acquire_first_root`, already used by `light_live.rs` (`(0, [], 0x40) => root`). Producer: model/depth pass of the same frame. Wiring: reuse the lease from `acquire_first_root`; bind StorageBuffer at the reflected binding.
- `668CBC76` (`word_C0369DA`): `sub_92A090(*(g_retailSceneTailBuffer + 0x28))` called at `0092A504` from `0092A480`; writes `ctx+0x40` slot. `g_retailSceneTailBuffer` = cell `0BF1A460`, created by `CreateRetailSceneTailBuffer 04238A8A`, published `04238AAA`. Producer: contents written by the SR/RT bin passes (`0632F110`, `F02-mainview-sr.md`) when enabled; otherwise allocation-time contents. Native: `decl.rs:80` has it as `native: None`; `sv-frame/src/startup_scene_retire.rs` only handles retirement. Wiring: `resolve_binding(image, *(0BF1A460)+0x28)` should resolve if `04238A8A` went through the keyed buffer factory; if it is `Probe::Stock` the owner is missing. [INF] Probe: one call to `resolve_binding` logged with its `Probe` variant.

### 3.6 Storage images from the aux record (`USER2+0x30/0x50`; CS122 also `+0x70/0x90/0xb0`)
These are outputs of the clear; no earlier producer is needed. The refusal "no producer" is wrong for them. They need a native image binding for each guest view record.

| Path (CS121 / CS122) | Semantic | Owner word | Guest record | Backing / creator [ELF `02F2DB00`] |
|---|---|---|---|---|
| `USER2+0x30` / `+0x70` | `58CD9863` | `owner+0x7C` | `*(aux+0x258+8g)` or `*(aux+0x2a8)` (rule 1.d) | `+0x258/+0x260`: views of backings `+0x248/+0x250` (full scaled dims, format word `0xFF3901`, view at `:546,594`); `+0x2a8`: view of backing `+0x2b0` (dims `>> aux[0x20]`, `:668`, only when `aux+13 & 1`) |
| `USER2+0x50` / `+0xb0` | `0022633C` | `owner+0x68` | `*(aux+0x2e0)` | view of backing `+0x2d8` (`:840`) |
| - / `+0x50` | `B6B5539D` | `owner+0x7E` | `*(aux+0x270)` | view of backing `+0x268` (reduced dims, `:687`); also the `0x85` access bookkeeping (1.c) |
| - / `+0x30` | `8B205622` | `owner+0x80` | `*(aux+0x290)` | view of backing `+0x288` (reduced dims, `:741`) |
| - / `+0x90` | `F1B1F44E` | `owner+0x82` | `*(aux+0x2b8+8g)` | view of backing `+0x2c8` / `+0x2d0` (`:574,623`, only when `aux+13 & 1`) |

- Native owner: texfamily keyed views from `sv-prim/src/startup_prim_texfamily.rs` (cascade alias rows, `02F2E1EF..02F2F230`, `CASCADE_ALIASES` in its tests) resolved with `startup_reader_chokes::resolve_binding`. Existing precedent: `cascade_targets.rs::acquire` resolves `0BE85BD0/BD8/BE0` wrappers through `resolve_attachment`.
- Wiring: after the `aux+0x248 != 0 && aux+8 != 0` gate and the 1.d selection, read the u64 at each address, resolve through `resolve_binding`, and build the storage-image bindings. Format and extent come from the `NativeBinding::Image`, never from the shader name. Write access with the layout transition to `GENERAL`; previous reader is last frame's composite (`0644C9C0`). A null record at an owner word that is nonzero is a named refusal (resource missing), not a silent skip. If the aux gate fails, stock binds nothing here: refuse with the same reason, because the CS121 shader still reads those descriptors.

### 3.7 Class-3 rows `USER2[0x70]/[0x78]/[0x80]` (CS122 `[0xd0]/[0xd8]/[0xe0]`)
| Hash | Contents | CPU binder | Native owner / wiring |
|---|---|---|---|
| `A6D779F9` | frame address row, 0x290 B, `0C036B24` cell, rows at `0C035430 + 0x290*laneslot` (5 rows) | `0654A1A1 PublishLane5FrameAddressRow` (ctx+0x5540 table), cached at `0654E1BF` | `prim/native_geometry/mesh_frame_row.rs` `F_ROWS = (0C036B24, 0C035430, 0x290)`; `LaneSlot::read` for the row index. Bind as a ring-written StorageBuffer. The cascade cache `0BE87798` (`02F2FDCB`) is a separate cell and is not what this binder uses. |
| `07487391` | camera projection P, 0x1E0 B | `0196ACC9` / `01BC416D` (native id 0x0045) | `native_mainview::camera::CameraSnapshot` + `view::transform_and_projection(&camera)` -> `p` (`P_BYTES = 0x1E0`), as in `light_live.rs:700-735` (`cam = ring.ring.write(&p, ...)`). |
| `482BFEAF` | 0x50-byte classifier constants at `owner+0xB8..0x108` | `0643AC90:226-232` itself (`PublishTransientShaderConstantRecord(..., owner+0xB8, 0x50)`) | See 4.3. Bytes are produced by `sub_298FF80` writing `owner+0xB8` (flags word `+0xB8`, tile count `+0xBC`, tile w/h `+0xC0/+0xC4`, scene dword `+0xE4`, `+0x100`, quad count `+0x104`). |

### 3.8 Buffer `USER[2]+0x0` = `314B8C17`
- A286 projection row, 0x120 B stride, source `0C036140`, selector cell `word_C036A9E`; row chosen by thread and frame selector (`CombineProjectionParameterRowIndex 00136D15`); prefix written by `00136D27/00136E67/00136E6E`; size/reciprocals `00137AEB`.
- Native owner: `native_geometry::depth_lists::projection_row(m, tls)` (`light_live.rs:704`, binds as `(2, [], 0x30) => projection`); table `mesh_frame_row.rs` `A_ROWS (0C036A9E, 0C036140, 0x120)`; `depth_frame_rows.rs:60`.
- Wiring: ring-write the row, bind as StorageBuffer at `USER[2]+0x0`. Note the lowered path is `USER[2]+0x0` here but `USER[2]+0x30` in the light proxy shaders; resolve by hash.

## 4. Native owner and exact wiring

### 4.1 Current state
`cascade_live.rs:509 classifier()` always `bail!`s after reading `owner+0x108/+0x86/+0x122` and the aux root. `ClassifierOwner` (`cascade_record.rs:284`) already owns `USER0+0x630 -> 0x18`, `USER0+0x620 -> 0x28`, `USER2+0x10 -> 0x40`, `USER2+0x20 -> 0x58` (`classifier_bindings`, `:2036`). `PreparedInitialization::prepare` checks only those four with `require_owned_binding`.

### 4.2 Wiring to add (in `classifier()`, before `prepare`)
1. Kernel: `ray = aux+8 >= 5 && aux+0x248 != 0` -> CS122 else CS121 (already read). Selector `owner+0x86`.
2. Resolve in this order and collect all failures before returning (AGENTS.md "collect independent failures"): 3.1 depth, 3.2 two water images, 3.3 composite companion, 3.5 `6E8725E4` root and tail buffer, 3.6 aux images (rule 1.d picks `+0x258[g]` vs `+0x2a8`), 3.4 `aux+0x370` row, 3.7 three class-3 rows, 3.8 projection row.
3. Build `PreparedCompute` bindings by hash: join each reflected descriptor `ResourcePath` to the semantic through `slots::engine_semantic_id(image, class, hash)` (as `linked_paths` does for CS131). Do not hard-code offsets from section 2; they differ between CS121 and CS122.
4. Add typed `ImageInput`/buffer inputs to `PreparedInitialization::prepare` (it currently accepts only the owner). Declare uses: depth/water/tail-buffer read, aux images + `D21DC24E` write, constants read. Dependencies: aux images and BE85BF0 as written by this pass (publish through `WrittenDependency` for CS123/124 and reveal).
5. Dispatch `(ceil(sW/16), ceil(sH/16), 1)`; `sW = WorldBatchScissorScreenWidth`, `sH = RetailRegularTailExpectedSecondDepthExtent` (already `classifier_groups`).
6. Keep the stock tail of 0643AC90: `sub_298FF80`/`sub_64398F0` are CPU code with no console context in their paths seen here [INF]; let them run (see 4.3).

### 4.3 Constants `482BFEAF` is produced by stock `sub_298FF80`
`shadow_quads.rs` only covers the plane arithmetic and policy (`select_policy`, `build_quads`); it does not write `owner+0xB8..0x108`. `0298FF80` writes `+0xB8 (flags from owner bytes +265..+289, aux, TLS state)`, `+0xBC`, `+0xC0`, `+0xC4`, `+0xE4`, `+0x100`, `+0x104`. Wiring: after the stock call, read the `0x50` bytes from `owner+0xB8` and upload through the frame ring as the `482BFEAF` binding. Do not replace the stock call without porting these stores; [OPEN] whether the native quad path already calls it. Probe: compare `owner+0xB8` bytes before/after `0298FF80` in a boot log.

## 5. Open items for the integrator
1. `aux+0x370` content writer (3.4) not found.
2. Native owner for `0BF1A460` tail buffer (3.5) and `BF69210` water child (3.2).
3. Binder of `owner+0x72` (`C60DA90E`) not found in `0643AC90`/`0092F9B0`; the owned `owner+0x58` view is correct by `classifier_bindings`.
4. Aux-gate-false behavior (1.b): stock leaves earlier slot values. Confirm which slot values the live boot holds.
5. Whether the CS121 `SALU s_cmp_lg_u64` (`lower-report.tsv`) tests a pointer-descriptor from the `[0x70]/[0x78]` class-3 rows. If yes, null rows change the shader branch; keep the rows non-null.
