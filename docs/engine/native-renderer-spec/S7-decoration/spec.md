# S7-decoration: ProcessRetailDecorationSceneLists `02BB3BA0` as one native pass (ped/owner decoration textures)

Read-only static spec. **[R]** = read from code (pseudo-C `target/pseudoc/02/02BB3BA0.c` and callees, IDA queries via `qpool`), **[I]** = inferred. ELF VA (PE RVA = +0x10000). Format follows `S4/spec.md` + `entries.tsv` (here: `S7-decoration/entries.tsv`, columns `id,stage,site_va,callee_or_field,kind,native_op,inputs,outputs,stock_or_replaced,cpu_writes,evidence,confidence`).
Premise (AGENTS.md, `docs/design/renderer-context.md`): the title renderer bodies do not run, no console ctx; the function is replaced **whole** at the game-core boundary by one native pass; every `ctx` access below is the TLS renderer context `[fs:0]-0x28` of the stock body and becomes `JobCtx::current()` (S5). Aligned with S1 (declare RA1, no ctx mirror), S2 (TGT/CAM/PASS/STATE), S3 (BN/CN), S4 (DW/DS/CP/CL/MP), S5 (jobs).

What the function is [I, from the draw geometry below]: it renders the **owner decoration layers** (five RGBA8 chains per owner: tattoo/dirt/blood style layers of a ped/owner) in texture/UV space into five shared 2048² x 12-mip colour chains of the `RetailDecorationBlendManager` (`0BF71BD0`, 0x6A0 bytes), builds mips, BC-compresses the mips into the owner's persistent decoration texture set (`sub_64A02C0` set, five BC layers) and finally exports shared chains to per-owner chains (copy loop at the end).

---
## 0. Decisions

1. **One native pass `DecoPass::run(manager)`**, called (a) by the three callers (section 4) through a thunk at `02BB3BA0` (8-byte prologue) with the caller-side lock kept as is, or (b) once the callers are native, directly. The signature is `(manager: *const u8)` (rdi). All CPU reads/writes of section 3 happen in the same sequence points as stock.
2. **Stock game-core is kept**: `sub_691C50` admission/stream check (pure CPU, no ctx, no AGC; section 1.4), `sub_84E0AB0` per-drawable index draw wrapper (becomes S4 DW-2 + the technique bind, see 2.3), `DrawDrawableModelLod 00322D80` (S4 model path MP-1/MD, ported driver), all list/refcount/owner objects.
3. **No ctx mirror.** `ctx+0x122xx` state bytes/words written here (raster/depth-stencil/blend ids, RT flags, dirty bits) map to S2 STATE lane state; `ctx+0x12124/74020` declare-dirty byte, `+74129/+74125..` frame-progress marker, `CbReleaseMem` label, `SwitchRetailLegacyCommandRange`, `Rollover*/WaitRendererWorkerSemaphoreOnce` (14x) and the pending-release/constant-slot refcount juggling (`Replace*SlotRefAndRelease`, `RendererLegacyStorageBaseInput` refcount arithmetic) are **console-only (dead)**; the engine meaning of each is carried by the contracts below.
4. **Compression writes the native BC image through a buffer->image copy** (section 5), not into `record+24/+32/+40/+48` block-image pyramids; the pyramids (`manager+1136/+1256`, `+1376/+1456`) stay unused natively (they are transient scratch of the console path).
5. Order of the stages inside one entry is **strict** (clear -> groups (copy A->B, draw) -> aux compute/blur -> mips -> compress); entries are processed in list order k=0..4 then entry order; there is no cross-entry batching in stock and the native pass keeps one recorded section per entry (barriers S1 RA1) because the shared chains A/B and the shared transient block images are reused by every entry.

---
## 1. Scene-list data model

### 1.1 Manager `RetailDecorationBlendManager` (global `0BF71BD0`, object 0x6A0 = 1696 bytes, freed by `sub_649D6E0` with `RetailTlsAllocatorFree(m,1696)`; created by `RunRetailDecorationStartupWorker 0649D7A0`; resources by `sub_649AA30`) [R]
| off | field | evidence |
|---|---|---|
| +0 / +4 / +8 | cap / count / ptr of 344-byte **owner-key records** (`+296` owner object, `+316` refcount, `+12/+16` constant-block count/ptr) | `0652D330:3704-3800`, `01BD2ED0:392-424` |
| +16 | mutex (`sub_1050` lock, `sub_1000` unlock, `FrameEndDeferredMutexUnlock`) guarding +0 list | same |
| +48+16k, k=0..4 | **five scene lists**: `u32 cap@+0, u32 count@+4, ptr@+8` of 272-byte **entries** (section 1.2) | `02BB3BA0:615-619` (`v20=48..112`, `do..while(v20!=128)`) |
| +128/+132/+136, lock +144 | list of 48-byte **owner pair records** (`+0 u32=0, +4 u8 done, +8 u32 refcount, +16/+24 obj+ctrl block, +32/+40 obj+ctrl`), written by `0652D330:3574-3700` (key `(scene+104, scene+120)`) | R |
| +176 cap, **+180 count, +184 ptr** | 48-byte records of the same shape; **the list walked in the export loop** (stage X, 1.3) | `02BB3BA0:3015-3018` [R]; relation to +128 list [I: second instance] |
| +192/+196/+200 | cap/count/ptr of 16-byte `{key, shared_ptr ctrl}` registry, filled by `sub_39BBC50` (called from `sub_64A1490:847`) | R |
| +232..+264 step 8 | **A_L** (L=0..4): view-set objects (144 B: `+8` backing resource, `+16` refcount u16, `+40` per-subresource SRV array, `+72` per-subresource UAV array, `+136` per-subresource RTV array, `+116 u16` array size, `+118` type) of 2048x2048x12-mip colour images; format byte `manager+208+L` (engine fmt 0x1C/0x1D RGBA8 / sRGB per brief), key `CreateKeyedSampledColorTexture(1,2,..)` | `sub_649AA30` (q-dec.txt) + destructor `sub_6499CA0` |
| +272..+304 | **B_L**: second identical set (the "previous result / ping" image) | R |
| +312..+344 | 5 depth RTs, `+312+8*mip`, sizes 2048>>mip, **mips 0..4 only** (128..2048) | `sub_649AA30` loop `v24!=120` (5 iterations), `CreateKeyedRenderTargetAndView(131073,..)` |
| +352..+384 | SRV of the 5 depth RTs (`CreateSampledTextureView`) | R |
| +392+8*m, m=0..15 | render-configuration objects (BindRenderConfigurationToContext arg) | `02BB3BA0:2524` [R]; creation site [I] |
| +776+6*m | 6-byte fixed-state records `{u16 blend_id@0, u16 depth_stencil_id@2, u8 raster_id@4}` indexed by `mask>>1` (16 used) | `02BB3BA0:2374-2393` [R] |
| +1064+6*i, i=0..5 | six fixed-state records (same layout) used by the silhouette pre-pass | `:1539-1555` [R] |
| +1120 | BlurFilters configuration passed as `a8` of `RecordBlurFiltersPass` (`v596`) | `:1965` [R] |
| +1136+24*k, +1256+24*k (k=0..4), +1376+16k/+1456+16k | transient "block pyramid" triples + view arrays (BC compress scratch) | `sub_649AA30` [R] |
| +1536+4*row+2*(x!=0) (u16) | per-row layer size caps; row = scene `+1618`, shifted by scene `+1619` (= manager `+1676`, quality shift) | `034379F0:50`, `64A1490:217` [R] |
| +1606 / +1608 / +1610 / +1614 (u16) | legacy slot ids: constants record / structured buffer (sub-records) / texture slot (depth-or-dummy SRV) / UAV slot (aux compute output) | `:953-979, 1461-1474, 1802-1811` [R] |
| +1616 | effect object (decoration_blend, effect id 37 [brief]); `+3176/+3184` = its render-config table | `:1812-1860, 2520` [R] |
| +1624 / +1625 / +1628 (u8) | technique index for render-config path / aux-compute technique index / **variation slot** copied to `ctx+75218` for the whole entry | `:2525, 1813, 980-984` [R] |
| +1672 (u32 = 11) / +1676 (u8) / +1680 (u32 = 4) | max log2 entry size (=2048) / quality shift / ? | `sub_649AA30:75, 74, 76` |
| **+1684 (u8)** | **lock byte**: callers `lock cmpxchg 0->1` before, store 0 after | callers (section 4) |

### 1.2 Entry (272 bytes), list k at `manager+48+16k`; layout [R unless marked]
`+0..+15` ?; **`+16..+159` 144-byte constants block** (the constants record published by `PublishTransientShaderConstantRecord(ctx, manager[1606], entry+16, 144)`; CN-A); inside it the CPU writes: `+16 u32` = sub-record count (also `304*count` buffer size, `:970`), `+48+16*L u32` = descriptor index of B_L's mip image (written before each group draw, `:2304`), `+128 u32` current target idx, `+132 u32` main target idx, `+136 u32` group start, `+140 u32` group end (`:1481, 1482, 2171, 2172, 2657, 2658`); other words are produced by the (unlocated) entry builder and are uploaded verbatim.
`+164 u32` sub-record count, `+168 ptr` array of **304-byte sub-records** (`+80 u32 flags: 0x2 => depth-silhouette pre-pass + sampled depth; 0x40 => excluded from fullscreen merge`, `+84 s32 target index 0..5`; rest = shader data uploaded as structured buffer slot `manager[1608]`, stride 304, size `304*(entry+16)`) `:747-775, 967-973`.
`+176 ptr` owner/scene object (`+16 -> object whose +16 array holds effect pointers; +24 u16 count`; `+80 -> ptr to first model record` (`**v276`), `+54 u16` drawable count) `:737-741, 1569-1577`; `+204 u32` index into that effect array (`v634 = effects[+204]`, the owner's effect used for pre-pass and model-less groups).
`+188 u32` **layer mask** bits 0..4 (A_L/B_L active); `+192 u32` **target size** px (power of two, 128..2048); `+200 s32` main target index; `+208 u32` retire epoch; `+216 u8` done; `+217 u8` list/slot byte passed to `sub_691C50`; `+224 ptr` **decoration texture set** `S` (type-checked, section 5); `+232 ptr` state object (`+8 == 2` => cancelled); `+244 u32` count, `+248 ptr` array of 16-byte items (`+0 -> item object`; item `+150..+158` u16 per-layer requested sizes, `+8` layer flags, `+164/+168` 320-byte texture slots); `+260 u32` count, `+264 ptr` array of per-sub-record **model records** (8 bytes each, null = no model).

### 1.3 Second consumer list (export records, `manager+176`)
48-byte records: `+0 u32` epoch of retirement, `+4 u8` done, `+16 ptr` object P (`vtbl+48(layer)` returns the **source** layer image of the pair), `+32 ptr` object Q (`vtbl+48(layer)` = destination layer image), `+40 ptr` control block (`+8 s32 >= 3` gate). `:3015-3152`.

### 1.4 Who fills / locks [R unless marked]
* **Admission/stream check** `sub_691C50(item, &budget5xu16, +217)` (`00691C50`, 944 lines): walks the item's 320-byte texture slots (`+164/+168`), for each layer with nonzero budget resolves the texture handle (`_R11[v+1]`) through the streaming handle tables (`E377BF8/E379C10/E376C00`, binary searches), waits on pooled semaphores (`sceKernelWaitSema`), returns 0 if a handle is missing. **No ctx, no AGC import**; stays stock; returns false => entry retired (`+216=1`).
* Per-layer budget `{u16 x5}` is computed inline at `:615-700` from item `+150..+158`, masked by `entry+188` bits, clamped `min(v,128)`; same rule in `sub_6499980` (`>> shift`, `<128 => 128`, `>= cap => cap`, running max over items).
* Scene object (type of `sub_64A1020` init: small-vector lists at `+288+528*k`, `+1616` valid mask, `+1617=2`, `+1618` row, `+1619` shift) is built by `sub_64A1490`/`034379F0` (callers `sub_5C31D60`, `sub_5C39520`, `sub_5C1F160`, `sub_5C1E990`, `sub_35B2E40`, `sub_1132D30`) - sizes/budgets/sorting by `(+104,+108)` keys and the owner registry `qword_D796280` (224-byte records). **The function that stores the 272-byte entries into `manager+48+16k` was not found** (open item O1).
* **Lock**: manager `+1684` (callers). Lists +0/+128 are guarded by mutex `+16/+144`, but `02BB3BA0` takes neither (reads `+48..+127` and `+176` lock-free): the producers run in an earlier phase of the frame (scheduler order) [I].

---
## 2. Per-entry pipeline (loop `:613-2999`: `v20=48; v20+=16; v20!=128`, entries `+=272`)

Entry gate order [R `:621-724`]: skip if `+216`; **retire** (`+216=1, +208=RendererFrameEpoch`) if `+224==0` or `(+232 && +232->+8==2)` or any item fails `sub_691C50` (`:634-704`) or `+192 > (u16)(1 << manager[1672])`. First processed entry of the frame calls `sub_120ACB0(ctx,56,v20)` once (rotating frame constant rows/root bindings; CN-D `FD-RANGE`; native = frame constants bind, no CPU write except `ctx+74124` toggling) `:725-729`.

Derived per entry [R `:730-870`]: `size=+192`, `mip0 = 11 - tzcnt(size)` (0..4), per-mip views `A_L.rtv = (*(A_L+136))[mip0*s]`, `B_L.rtv`, `s = (type==3 ? 1 : u16 +60)`; depth `D = manager[+312+8*mip0]`; flags `need[idx]`, `sample[idx]`, `nomerge[idx]` from sub-records (`:747-775`); `secondary = any sub-record idx != entry+200`; effect `E = effects[+204]`; variation slot `75218 := manager[1628]`, `75217 := 0` (saved/restored at `:1767-1768`/2418).

### Stage P - prologue (`02BB3F73..02BB44C8`)
1. `RA1 declare` of A_L mip0 (kind 142 = 0x8E colour RT write) for layers in mask (`02BB42BA..440B`).
2. CN-A: publish `entry+16 (144 B)` into constants slot `manager[1606]` (`02BB4444`), CN-G: bind `entry+168` as structured buffer (`304*count`, stride 304, slot `manager[1608]`) (`02BB44B6`).
3. Camera (`CAM`): viewport `{0,0,size,size,0,1}`; first camera object from (scale `1/size`-style matrix, row constants `dword_9C7B9A8/9C7A510/9C7B0AC`...) `ComputeDerivedCameraMatrices` + `UpdateRendererForActiveCamera`; second camera with `m00=m11=2.0 (0x40000000)`, translation `-1`-style (`dword_9C7BE20` sign mask, `9C7BC04/9C7B784`) rebuilt and activated: `ActivateViewportCameraConstants` (only if `!(v737>>8)`), `ActivateRetailCameraConstants(&cam,&vp,0)`, `v594 = ActivateCameraForRendererWorker(&cam,1)` (prev camera kept in `v594`) `:1341-1441`. **Net: NDC = 2*uv-1 style full-target ortho; geometry in UV space** [I]; constants of the two matrices `9C7...` are open (O4).

### Stage K - silhouette pre-pass (only if any `need[idx]`, `:1442-1731`, VA `02BB4EB8..`)
* Targets (TGT): colour = none (`SelectRenderPhaseColorTargets(ctx,0,0,1)`), depth = `D` (`SelectRenderPhaseDepthTarget(ctx, D, 1, 0)`, `ctx+74282 := D.fmt`), `ctx+74284=1`, `PrepareSelectedRenderTargets(ctx,0,0,1)` (S2 TGT: first use = clear policy of prepare, [I: clear-to-0 of depth/stencil on first prepare]).
* Texture slot `manager[1610]` := `RetailImOptionalContextImage+40` (dummy SRV).
* For idx in 0..5 with `need[idx]`: `entry+128=entry+132=idx`; publish constants (CN-A) ; fixed state := `manager+1064+6*idx` (`depth_stencil_id@2, raster@4, blend@0`), `ctx+74264 := 255` (stencil ref/mask [I]); owner shader check (`owner+80` chain non-null, `+24 count`, `**+54 drawable count`); technique selection: `t = E.techtab[75218].u8` else if `75217==1` slot `75216`; if `E+3176[t] >= 0x1000000` then variation byte `75219 := 8` and TLS `-2632 := E`; `ApplyEffectTechniqueBindingsToContext(E, ctx, variant=0)` (S4 `002EBB00`, PASS) + `sub_84E0AB0(drawable)` = **indexed draw of the owner drawable's whole index range** (`RendererDrawIndexed(ctx, drawable->+16->+8 (index count), 0, 0)` or `DispatchMeshletGroupDrawByTier 002FBA00` when `sub_84E1320==2`; `sub_84E0CC0` may consume the draw; sets `ctx+74285=4` primitive id) (`02BB529F`). Restores overrides (`ctx+75224` recipe-override block: re-applies saved raster/ds/blend/ref, then `75224:=0`, `75219:=0`, TLS `-2632:=0`).
* After loop: `ctx+74284=0`; `RA1 declare D` (131 = 0x83 sampled read).
  Output: depth/stencil mip0 of `D` holds one coverage/silhouette layer **per target idx** (state `i` = stencil state `manager+1064+6i`; the per-idx value encodes which index the pixels belong to [I]).

### Stage G - groups (`02BB574D..`, `:1747-2999`)
Targets: colour = **A_0..A_4 at mip0** (`SelectRenderPhaseColorTargets(ctx,5,&v742,1)`: `v742..v746` are contiguous stack slots filled from `A_0..A_4` at `:794-858`, so all five are always attached; the layer mask only gates the declares (`:870-950`) and the colour mask `PrepareSelectedRenderTargets(ctx, entry+188, 0, 0)`; unwritten layers are protected by the blend-state write masks of `manager+776+6*(mask>>1)` [I]), depth = none (`SelectRenderPhaseDepthTarget(ctx,0,1,0)`), `ctx+74284=1`. Sub-record 0 starts group 0.

Grouping [R `:2130-2147, 2436-2439`]: iterate `i=1..count`; for sub-record i with `idx_i = sub[i].+84`, `model_i = models[i]` (null if `+260==0`): `elig_i = (idx_i == entry+200 && !sample[idx_i] && !nomerge[idx_i]) ? (models[i]==0) : 0`. The group extends while `elig_i == elig_group && idx_i == idx_group && model_i == 0 && model_group == 0` (initial `model_group = models[0]`, `elig_group = (idx_0==main && !sample[idx_0]) ? !nomerge[idx_0] : 0`). A boundary ends group `[g0, i)` and starts a new one at `i` with `model_group = model_i`.
Per group (`:2150-2420, 2441-2994`):
1. `entry+136 = g0; entry+140 = i` (CPU writes into the constants block).
2. **If `g0 != 0`** (not first group): for L in mask: `RA1`(B_L mip0 kind 153 (dst), A_L mip0 kind 152 (src)); **`copy_region(dst = B_L mip0, src = A_L mip0)`** (`02BB5B71`, CP-1, whole mip `-1/-1` box, both 5 layers in a loop, `v640` dst region `{kind0, obj=B_L res, sub=mip0}`, `v652` src), then `entry+48+16*L := descriptor_index(B_L mip0 SRV) = (SRV.+24 - ConsoleDescriptorHeapBase) >> 5` (native: the **S3 bindless index of the native SRV**, not a console heap address; a native bindless table index must be written in this word because the same record is uploaded to the shader), `RA1 129` on B_L; then `ctx+74284=1, +74674|=0x40`. Re-publish constants (CN-A) so the shader reads the updated B indices.
3. Draw, three cases (by the group's leading `model_group`/`elig_group`):
   * **(a) model_group != 0**: publish constants; fixed state := `manager+776+6*(mask>>1)` (blend/ds/raster ids); variation slot `75218 := 2`, `75217 := 0`; **`DrawDrawableModelLod(models[g0], &vp, &vp, 0xFF01, 0, 0, 0)`** (`02BB5E4B`, S4 model path; `65281 = 0xFF01` passed as the `a4/a5` pair; the two struct args both point to the viewport record `{0,0,size,size,0,1,..}`), restore `75217/75218`.
   * **(b) elig_group (no model, main idx, no depth sampling)**: publish constants; fixed state `+776+6*(mask>>1)`; `BindRenderConfigurationToContext(effect=manager[1616], tables=+3176/+3184, ctx, cfg=manager+392+8*(mask>>1), technique=manager[1624], variant=mask>>1)` (`02BB605A`, S2 PASS); two `ctx+74416/74696` 280-byte state blocks copied (`:2535-2557`, dirty `|=0x20`) [I: viewport/scissor reset of the draw]; **`draw_auto(3 vertices, first 0)`** (`02BB6125`, S4 DW-1: fullscreen triangle with `decoration_blend` effect id 37, selectors by variant).
   * **(c) otherwise** (flagged/other idx, no model): `entry+128 := idx_group, entry+132 := entry+200`; publish constants; bind texture slot `manager[1610]` := (`sample[idx_group]` ? `manager[+352+8*mip0]` (depth SRV of D) : `RetailImOptionalContextImage+40`); optional 48-byte constants (`word_BF6DD30`) iff the owner effect (`+3224` table, 11-byte entries) has parameter hash `0x645DEB4C` with `(h&3)==0` and a non-`-1` slot - payload = viewport record `{0,0,size,size,0.0,1.0}` 48 B [R `:2738-2814`]; fixed state `+776+6*(mask>>1)`; if the owner chain is valid (`:2840-2855` and `idx_group's techniques < 255` condition `variant < E.+3176[t].byte3`): `ApplyEffectTechniqueBindingsToContext(E, ctx, variant = mask>>1)` + `sub_84E0AB0(owner drawable)` = indexed draw of the owner drawable (`02BB6741/67A1`).
   After each case: `ctx+75224` override restore, `+74208/+74320` bits (`:2645-2653`) - console dirty bits only.
4. After the last group: `ctx+74284 = 0`, TLS `-4808 := v593`, `75217 := 0`, `75218 := saved`.

### Stage B - aux compute / blur (only if `secondary`, `:1769-1966`, `02BB71F7`, `02BB73E4`)
1. texture slot `manager[1610] := manager[+352+8*mip0]` (D's depth SRV) if different; `RA1 133` on `A_0`'s UAV view; UAV slot `manager[1614] := A_0.UAV(mip0)` [(`*(A_0+72))[mip0*s*...]`, `:1786-1811`].
2. Pipeline := compute program of effect `manager[1616]`, technique `manager[1625]` (recipe `effect+398[row]`, `row = (effect+397[1625]>>15)&0x1FF`, program `effect+396[recipe.+5]`) `:1812-1861`.
3. **`dispatch(size>>3, size>>3, 1)`** (`RecordScheduledItemComputeDispatch`, S4 DS-1) - 8x8 groups over `A_0` mip0 UAV reading the **depth SRV** (output layer 0 only). [I: coverage/mask dilation or silhouette resolve into layer 0.]
4. Blur: `RecordBlurFiltersPass(owner=RetailBlurFiltersOwner `0CD4E258`, mode 0, views {A_0 RTV mip0, A_0 SRV mip0, B_0 RTV mip0, B_0 SRV mip0}, params, cfg=manager+1120)`: params all zero except `u32[+0x10]=5`, `f32[+0xBC]=1.0`, `f32[+0x104]=0.01 (0x3C23D70A)` (`:1918-1965`; field roles open O5). Then `ActivateCameraForRendererWorker(v594,1)` (camera restore).

### Stage M - mips (loop L=0..4 with mask bit, `:1969-2058`, `02BB747C`, `02BB76B5`)
For each layer in mask: **generate mips of A_L from level `mip0`** down: if `(w>>mip0 < 16 || h>>mip0 < 16 || !(g_imEffect && resource.+14 sign && type in {1,2}))` library arm `GenerateMipsLibraryArm(A_L, mip0)` wrapped in a state push/pop (`dword_BF18A50` stack 80-byte records, console only) else `GenerateMipsComputeArm(A_L[, ?])` (`01987BE0`). Since `mip0<=4` and size>=128, the `<16` terms never fire; the choice is only the g_imEffect/flag/type test (console path choice). Native: S4 CL-3 `startup_mipgen` from level `mip0`. Both arms produce a box chain [I: equivalence of the two filters unverified, O6]. Arg 2 of `GenerateMipsComputeArm` is not visible in pseudo-C (rsi): asm check needed (O6).

### Stage Z - compression (same loop, `02BB7517..02BB7577`) - section 5.
### Stage R - retire (`:2121-2123`): `entry+216 = 1; entry+208 = RendererFrameEpoch`.

### Stage X - export copies (after all lists, `:3015-3152`, `02BB7A3A..02BB7C0B`)
For each 48-byte record R (`+4 == 0`), `Q = R+40` control block with `+8 >= 3`: for layer L in 0..4: if `P.vtbl+48(L)` and `Q.vtbl+48(L)` (both non-null; src = P, dst = Q): `RA1(dst, whole, 153)`, `RA1(src, whole, 152)`; for `m` in `0..dst.mips`: **`copy_region(dst = Q_L mip m, src = P_L mip (src.mips - dst.mips + m))`** (`02BB7B4E`, whole mip, all slices; i.e. dst receives the **smallest `dst.mips` mips** of src), then `RA1 129` on both. Finally `R+4 = 1; R+0 = RendererFrameEpoch`. [src/dst identity of P/Q is inferred: P = manager shared chain wrapper, Q = per-owner chain; O7].
Epilogue: if any entry was processed (`v605`): `FlushRenderPhaseFrameConstants(ctx)` (`02BB78F2`, CN-D) before `SwitchRetailLegacyCommandRange(ctx,2)` (`02BB791B`), TLS `-2620 := saved`; `ctx+74129 -= 1` (frame-progress marker).

---
## 3. CPU-visible writes (game core can observe) [R]
| write | where | notes |
|---|---|---|
| `entry+216=1`, `entry+208=RendererFrameEpoch` | `:630-631, 705-708, 721-722, 2121-2123` | retire (any of four reasons); native must run all four |
| `entry+128/132/136/140` | `:1481-1482, 2171-2172, 2657-2658` | constants block words, also uploaded |
| `entry+48+16*L` (u32 x5) | `:2304` | native bindless SRV index of B_L mip0 (see 2/G.2) |
| `export record +4=1, +0=RendererFrameEpoch` | `:3146-3147` | |
| `manager+1684 = 0` | callers after return | lock |
| TLS `fs:-2620` (set 1, restored), `fs:-4808` (set 0 at entry of prologue, restored `:1766`), `fs:-2372/-2371/-2632` (technique scratch, `-2632` reset to 0) | `:575-578, 999, 1608-1716, 3012` | restored on all paths: no net effect |
| `ctx+75217/75218/75219/75224` and `ctx+74264..74284, 74668..74675` | state / dirty | **not game-visible**: S2 STATE lane state, restore variation slot `75218 := saved` (`:2419, 1768`) |
| `ctx+74129 -= 1` / `ctx+74125+marker := byte_E3F5378` / `CbReleaseMem(..., label RendererFrameRecordingBankLabels[...], 4218235747)` | `:543-573, 3014` | debug frame-progress marker (`RetailFrameProgressMarkerMagic == -76731549`) and a GPU **label write**: no game reader of this particular label found (O8: bank wait owner S1) |
No write to `record+*` of the decoration set `S` by this function (the BC image/pyramids are written by GPU work only; the compress job returns `record+24/+32` which `02BB3BA0` ignores).

---
## 4. Callers
| caller | site | before | after return |
|---|---|---|---|
| `RenderRetailRegularCallback 0113C130` | `0113C964` | `m = RetailDecorationBlendManager`; if `m && (g_orderedUiOutputPolicyB3 != 1 || RetailTransientRendererMode == 1) && !cmpxchg8(m+1684, 0->1)`; `rdi=m` | store `m+1684 = 0` (the **Unlock** site); rax ignored (garbage = stack-guard slot, `:3154`); then `RegularPixelArm...` which re-selects its own targets/camera: the pass leaves ctx with the **last selected targets (colour 5 or restored), camera = `v594`-restored, fixed states of the last group** - callers do not depend on them [I] |
| `RenderPhaseType36_PreBuildDrawListJob 02BB3B70` | `02BB3B8F` | `BeginRenderPhaseJob(a1,36,1)`; `rdi = manager` loaded at `02BB3B83`; **no lock, no gate**; `EndRenderPhaseJob()` | returns EndRenderPhaseJob's value; pseudo-C shows no argument (`02BB3B83 mov rdi, cs:RetailDecorationBlendManager`) - race with the other two callers is excluded only by job ordering (O9) |
| `FinishRetailAlternateOutputRenderCallback 05308C40` | `05308CA5` | same lock/gate as Regular, after `RunInitialFrameSetup/BindRegularFrameRotatingConstants/RunRetailRegularPostAdmissionOwner` | unlock `m+1684=0`, then `sub_267740` (if `byte_B9ADED8`), `SwitchRetailLegacyCommandRange(ctx,187)`, camera `ActivateCameraForRendererWorker(RendererStartupContextArray[..],1)`, `StartupRasterPreset1StateId`... so the pass must restore **camera identity** (done at `02BB73F9`) but nothing else |
Native: keep the three call shapes; the gate and the `+1684` byte are title CPU.

---
## 5. Compression output contract (stage Z) [R unless marked]
Per entry, per layer `L` in `entry+188`, `S = entry+224` (must satisfy `(**S->vtbl[0])()` chain reaches `unk_A91AE20` = decoration texture set class, `:2060-2071`; else no compression and no declare):
* Record `R_L = S + 24 + 96*L` (from `sub_64A02C0` + `sub_8D4E930`): `+0 u16 w, +2 u16 h` (`S+524+2L`), `+7 u8 BC fmt` (`kind0: 71/72 BC1`, `1: 77/78 BC3`, `2: 83 BC5`, `3: 98/99 BC7`, sRGB bit from source fmt 29), `+10 u8 mips = tzcnt(w)+1`, `+16 u32 kind`, **`+24 qword BC texture backing`** (`CreateRetailTextureBacking` over the per-owner storage block `S+512 + off_L`, block size `S+520`, offsets = running sum of `CalculateRetailSurfaceSpanAndAlignment` of the BC layers, layer formats `S+534..538`), `+32/+40/+48` shared transient block-image pyramid (set `manager+1136` for kind 0, `+1256` for kinds 1-3; `+24*(11-tzcnt(w))`), `+56 ptr/+64 count` per-mip UAV views of the pyramid, `+72/+76/+80` per-mip SRV array of the BC image (`CreateSampledTextureView`), `+88 u8` direct flag (**0** for `sub_64A02C0`: copy mode), `+89` fast-BC1 flag. **(So brief's "record+48" is the set-relative offset of record 0's `+24`: `S+24+24 = S+48`. The native destination is the BC image of `R_L+24`; `+32/+40/+48` are scratch.)**
* Loop (`:2084-2105`): `for j in 0 .. R_L.+10-1`: `RunTextureCompressionMipComputeJob(R_L, srcSRV = A_L.srv[(mip0+j)*s], a3 = j, a4 = 0)`.
  * Guard `[R asm]`: `src_mip_extent(a2 view) >= (R.w>>j, R.h>>j)` (else return 0, nothing recorded).
  * Input = **A_L mip `mip0+j`** (extent `size>>j`), format RGBA8 (`+8/+0x3F`).
  * Compute (kernel chosen by `R+16` kind: `RetailTextureCompressionBc1ComputeStage + kind` or `FastBc1` when `kind==0 && R+89`): constants `qword_E7992F8` 16 B (`slot RetailTextureCompressionSemantic8ABA771B`; `dword_E799300 := 1.0 if src fmt in {72..,29}-class else 0` [I: alpha/ sRGB flag]), SRV slot `95B0F957 := A_L mip`, UAV slot `B39DD399` (kind 0) / `66F802AF` (kinds 1-3) := `R+56[j]`; **dispatch `(max(1,(w_j+31)>>5), max(1,(h_j+31)>>5), 1)`** with `w_j = R.w>>j` (one thread per 4x4 block, 8x8 threads/group [I]).
  * Output block image: `R+32` (mip `j`) if `w_j >= 3`, `R+40` (mip 0) if `w_j == 2`, `R+48` (mip 0) if `w_j == 1`; texel = one BC block (`uint2` for BC1, `uint4` for BC3/5/7).
  * **Copy** (`RendererCopyRegion(dst={R+24, sub=j}, src={block image, sub=(w_j>=3 ? j : 0)})`, whole region): block texel -> BC image mip `j`. RA1: block image 152 (src), BC image 153 (dst); before: A_L view 133.
* **Native**: for each `(R_L, j)`: dispatch BC kernel reading A_L mip `mip0+j` writing a **storage buffer** `blocks[j]` of `ceil(w_j/4)*ceil(h_j/4)` blocks (8 B BC1/BC4, 16 B BC3/5/7; row = `ceil(w_j/4)`), then `vkCmdCopyBufferToImage2` into the **native BC image keyed by `(S, L)`** (r377/decotex), `imageSubresource{mip=j, layer 0}`, `bufferRowLength = max(1,ceil(w_j/4))*4`, extent `max(1,w_j) x max(1,h_j)`; barrier compute->transfer->shader-read. Format/size/mips from the record fields above (do not read `+32..+64`). Mip `j` of the BC image = source mip `mip0+j` (1:1), so the BC image holds the entry's 'size' as mip 0 and the mip count equals `R.+10`.
* Because `S` persists per owner and the entry retires after one use (+216), repeat entries for a different size class re-compress into the same BC image; `R.w` (set `+524+2L`) must be `== size` or `>= size` [the compress guard fails otherwise].

---
## 6. Open items (exact addresses)
| id | item | how to close |
|---|---|---|
| O1 | **producer of the 272-byte entries** in `manager+48+16k` (not found; not `64A1490/64A1020/6499980/039BBC50/0652D330/034379F0/01BD2ED0/0149AF40`) | IDA: stores to `[reg+0x34]`/`[reg+0x38]`-indexed lists through a register copy of `RetailDecorationBlendManager` (e.g. `BuildOwnerSamplerIdRecords` callees, `sub_5C39520` args); ELF `x:` of `RendererFrameEpoch` stores at `+0xD0` with `+0xD8=0` |
| O2 | `entry+16..+159` word semantics beyond the CPU-written ones | shader reflection of `decoration_blend` id 37 and owner effects: `sv-shader reflect` bind_map for the camera/const record role |
| O3 | exact clear policy of `PrepareSelectedRenderTargets(ctx,0,0,1)` (stage K) and `(ctx, mask, 0,0)` (stage G): are mips cleared? | S2 TGT open; decode `01989580` predicates (`02BB4F41`, `02BB578B`) |
| O4 | constants `dword_9C7B9A8, 9C7A510, 9C7B0AC, 9C7B784, 9C7BC04, 9C7BE20`, `xmmword_9AB5800/9AAAF20/9AB6460/9AB2320` (camera matrices) | read the data at `02BB4A..-02BB4EB8` constants in ELF |
| O5 | `RecordBlurFiltersPass` param roles (`+0x10=5`, `+0xBC=1.0`, `+0x104=0.01`) and which of A_0/B_0 is dst; call `02BB73E4` | S5 PO-24 contract + `062A1300` asm `rsi/rdx`; verify who copies the blur result into A_0 |
| O6 | `GenerateMipsComputeArm` 2nd arg and equivalence with library arm (`02BB747C`, `02BB76B5`) | asm of `02BB7470..747C` (rsi) and `01987BE0` |
| O7 | identity of object P/Q in the export list (`manager+176`), producer, and the `+128` vs `+176` lists | x: `0652D330` callers `063A87B0/06532E60/06535AD0`; whose `vtbl+48` it is |
| O8 | `CbReleaseMem` label `RendererFrameRecordingBankLabels[18*reset+bank*?]` readers | S1 sync owner |
| O9 | Type36 job runs unlocked; ordering vs the two locked callers | S5 job_table row 36 + scheduler |
| O10 | size classes < 128 / non-power-of-two cannot occur (budget clamp `>=128`, `1<<tz`); depth RT only for `mip0<=4`; assert natively | native check |
| O11 | per-idx silhouette encoding in D (what depth/stencil value state `i` writes) and the depth SRV sampling in stage G(c)/B | owner effect `E` technique 0/variant 0 reflection + state table `manager+1064` ids |
