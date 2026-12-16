# AB3: implementation contract, shared blur recorder (W3): PO-10, 18, 22(blur), 23(blur), 24, 25(blur), 28(blur)

Static mapping, no code edits, no boot. Tags: [R] read this session in the cited source, [I] inferred, [?] not established.
Sources: `U3-job30-contract.md` §3/4/6; `AB6-po20-27-26-28-contract.md` (PO-28 rows); worktree `G:/sv-wt/integ/crates/skylinevice-arena-host/src/post/native_post/` (`chain.rs`, `frame_contract.rs`, `table.rs`, `temporal_blit.rs`, `diagnosis/blur.md`, `diagnosis/output-routing.md`, `diagnosis/interface.md`, `diagnosis/data/{blur-configs,stage-contracts,semantic-routes,lower-report}.tsv`, `diagnosis/data/elf/outer.asm`), `post/startup_blur_effect.rs`, `post/startup_local_exposure_images.rs`; Hex-Rays `target/pseudoc/06/{062A0980,062A0E40,062A0F50,062A1300,062B3070,062B5900}.c`, `03/03FCFED0.c`, `03/038691A0.c`; Zword `062B3420`; shader inventory `target/shader-cache/r380/in/manifest.tsv` + `reflect_probe`; literals read straight from `_decomp/ps5-retail/eboot.elf`.
All addresses are original-ELF VAs. All `03xxxxxx` call sites are in `RenderFrameWithTemporalReconstruction 03837D00`. The per-call stack layouts (`RSP+..`) are the stock frame; they matter because the native chain **replaces the whole 03837D00 body** (entry status 1), so the stock CPU stores that built every parameter block never run. The native recorder must rebuild every byte.

## 0. Headline findings (read first)

1. **One shared producer family, not five.** Every blur call in these POs reaches `RecordBlurFiltersPass 062A1300` (raw technique 0..4), `RecordBlurFiltersCopy 062A0E40`, `RecordBlurFiltersHdrCopy 062A0F50`, or (via the pyramid wrapper `RecordBlurFiltersPyramid 062B3420`) the first three. All of them end in `DrawBlurFiltersQuad 062A0980`: one 3-vertex `RendererDrawAuto(3, first 0)` of effect **BlurFilters** (VS ordinal 3, PS ordinals 25..72), one colour target, no depth. There is **no compute path and no dispatch** in this family [R].
2. **`RecordBlurFiltersSeparablePass 062B5900` (PO-24, 4 calls) is not BlurFilters.** It draws with effect **TelescopicSight** (`g_TelescopicSightEffect 0D749108`, receiver table `0D748E10`), still a 3-vertex fullscreen draw. PO-23's four `TelescopicSight` `RendererDrawAuto` and these four calls share the sight owner [R].
3. **PO-28 blur calls (212, 214) probably draw nothing.** Both pass an all-zero 160 B bank and a parameter block whose kernel/strength/prepass fields read zero from the surrounding code [I, see §6.7]. They still need the recorder only for the case where the first-boot probe shows non-zero parameters. Do not wire them first.
4. **Four of the 49 BlurFilters stages (PS26, 27, 30, 31 = configs 7, 8, 2, 11) fail Wave64 lowering today** (`B-BLUR-WAVE`), and PO-24's radial loop (`gD749218` times) selects config 11 (PS31, `RadialWithVignette`) because its params block sets byte `+0x40 = 1` [R `0385260F..`]. PO-24 therefore cannot complete until the shader transformer delta lands. PO-18 and PO-22 need only PS52/PS53 (lowering pass) [R].
5. **The existing shared-recorder skeleton does not fit blur.** `register_recorder` is one recorder per PO and bails on a duplicate; PO-22/23/25/28 and PO-24 rows 164-165 mix blur with draws/compute owned by W5/W7/W8. §9 specifies a small `chain.rs` extension (per-row site recorders) and the typed API those workers call.
6. **Frame inputs are sparse in the native frame today.** `PostState.scene/staging` are empty (`PostTuple::default()`); the blur banks, the private pair, the local-exposure pair and the working target have no native owner mapping in the post code. §7 gives the engine-cell to native-owner join and marks what is missing.

## 1. Call graph and signatures [R]

```
RecordBlurFiltersPyramid 062B3420 (tuple rdi, bank rsi, layers rdx, cfgRoot rcx, mode r8d)
  mode 1|2 : skip unless ordered strength > 0. Private if byte +2 == 1 for layer 0, != 0 for 1..4.
             Seed on entry to private, resolve before the next active direct layer or at end.
             RecordBlurFiltersPass(raw i) uses the selected tuple. See §6.6 for mode 2.
  other    : per layer i=0..4, if layer.strength > 0 (ordered compare, NaN is false): layer[2]=0;
             RecordBlurFiltersPass(owner, raw=i, tuple, depth=0, bank, &layer[i], cfgRoot, &local 64B accum)
RecordBlurFiltersPass 062A1300 (owner rdi=RetailBlurFiltersOwner CD4E258, raw esi, tuple rdx, depth ecx, bank r8,
                                params r9 (272 B), stack: cfgRoot, accum*)
RecordBlurFiltersCopy 062A0E40 (owner, ctx, srcTuple, dstTuple, cfgRoot)   -> DrawBlurFiltersQuad(config 48)
RecordBlurFiltersHdrCopy 062A0F50 (owner, ctx, srcTuple, dstTuple, cfgRoot, +40 B stack record)
                                                                           -> config 49, or 50 when stackbyte[+4]==1
DrawBlurFiltersQuad 062A0980 (owner, ctx, dstWrapper, depthWrapper|0, config, cfgRoot, family, depthFlag)
PrepareBlurFiltersPyramidLevels 062B3070 (layersSrc, layersDst, a3,a4,a5,a6,a7): CPU only, no GPU
```
`DrawBlurFiltersQuad` body [R]: `SelectRenderPhaseColorTargets(ctx, 1, &dst, viewport=1)` (count 0 when dst null), `SelectRenderPhaseDepthTarget(ctx, depth,1,0)`, `BindRenderConfigurationToContext(effect tables +3176/+3184, ctx, table[family][config][depthFlag] with alternate selected when `dst.format byte(+19)` != config's format byte(+31), config selector byte at `owner+12+8*config`)`, `RendererDrawAuto(ctx, 3, 0)`, then stock rollover bookkeeping. Copy uses family 1, HdrCopy family 0, depthFlag 0 for both.
State set by `RecordBlurFiltersPass` before the draw: raster `StartupRasterPreset2StateId`, blend word `owner+8`, depth-stencil `ClearDisabledDepthStencilStateId` (no depth test/write). HdrCopy sets blend `StartupBlendPreset2StateId`. Copy sets none (keeps caller state). The native pipeline is keyed by (stage pair, destination colour format, these fixed-function ids): resolve them from the mounted `EffectReadiness` configuration (as `temporal_blit.rs` does with `link_graphics_pass`), never a hardcoded fullscreen pipeline [blur.md].

## 2. Effect, programs and reflection [R]

Effect `BlurFilters`, key `1BCC250F`, 49 technique rows (configs 1..50, config 4 absent), one pass each (`relative 0`). Family 1 (pixel) ordinals 25..72, vertex ordinal 3 for every row: `VS_Passthrough_36bd806c_Wrapped`, key `f15d9b9502a7bc2a`, reflection: no descriptors, push `1d`, in 2 / out 2. Owner/semantic table (constructor `03944BD0`, native mirror `startup_blur_effect.rs SEMANTICS`): `CA9160AC`->owner+0x1A6 source, `0E3738BB`->+0x1A8 mask, `B91F838F`->+0x1AA entity/depth, `ACE3726D`->+0x1AC mask-pyramid, `869956DA`->+0x1AE storage image, `EA2C7FD4`->+0x1A4 easing (1-D), `97539DDB`->+0x1B0 temporal ref, `0C22B4DD`->+0x1B2 constants 160 B, `39C1323B`->+0x1B4 constants (level record), `B211E8EB`->+0x1B6 and `E201C5A3`->+0x1B8 tap-weight / tap-index buffers. Sampler: one static sampler `[146,16773120,105906176,0]` (word 2 `83886080` on the mask/vignette/depth-aware variants as a second sampler; Sharpen uses `83886080` as its only sampler), `USER[65535][0xffffffff]`.

The programs that these calls can select (config -> technique hash -> PS ordinal -> program key -> reflection). `USER` offsets are the `USER[0]+` byte offsets from `stage-contracts.tsv`/`semantic-routes.tsv`; image slots are 32 B, buffers 16 B.

| config | technique | PS ord | key | lower | reflection (descriptor: origin) |
|---|---|---|---|---|---|
| 1 | Directional | 25 | `f372089c1d21130c` | pass | SB `[0x20]`+0 consts 0C22B4DD at +0x20; Tex2D +0x0 (CA9160AC) |
| 2 / 7 / 8 / 11 | Radial / DirectionalWithVignette / DirectionalWithMask / RadialWithVignette | 30 / 26 / 27 / 31 | `e1124f14ff663fd6` / `55d30e461c231395` / `734c34ed9656097d` / `e2b5ad9b24b2edf6` | **FAIL** `wave prepare: unsupported v_cmpx_le_i32 / v_cmpx_gt_f32 / v_cmp_neq_f32 / v_cmpx_gt_f32` | not reflected (no SPIR-V) |
| 3, 46 | Circular, CircularWithMask | 68 | `c97b1f37241a14d0` | pass | SB +0x20 consts; Tex2D +0x0 |
| 47 | Sharpen | 69 | `e4bf64e69afbca28` | pass | as 3, sampler word `83886080` |
| 5 | PassthroughCopy | 32 | `d44182436305e9e9` | pass | Tex2D +0x0 only |
| 6 | PassthroughCopyWithTonemapping | 33 | `42911c70ea6cce45` | pass | SB `[0x20]`; Tex2D |
| 9 / 10 | DirectionalAberrativePrePass / RadialAberrativePrePass | 28 / 29 | `aeca163b23fde295` / `a3468264b668d23f` | pass | SB `[0x20]`; Tex2D |
| 12 / 13 / 14 | Gaussian{Aberrative PrePass, ..WithVignette, ..WithMask} | 34 / 36 / 35 | `38ee0393257c598d` / `d0c6279f70121a76` / `6716f9c5026a7bc7` | pass | SB `[0x20]`/`[0x40]`/`[0x60]`; Tex2D (+1-D vignette ramp, mask +0x40) |
| 15 / 16 / 17 / 18 | PyramidAnalysis{, WithMaskPyramid, WithEntityMaskPyramid, WithTonemapping} | 37 / 38 / 39 / 40 | `62241cbf767e349e` / `8d4e3f1641c46457` / `986ca14af47114d6` / `6ee14a761aacef7d` | pass | SB `[0xa8]` (0C22B4DD at +0xA0, 39C1323B at +0xA8); Tex2D source +0x60; 38/39 add storage image +0x80 (869956DA) and mask Tex2D +0x0/+0x20/+0x40 |
| 19..24 | PyramidSynthesis{, Vignette, Mask, MaskPyramid, EntityMask, EntityMaskPyramid} | 41..46 | `f59977fc32feb091`, `9fc9306a2f02f1ce`, `cfe29f719a609330`, `081e87d7e7ff6386`, `934f26e7a2020f36`, `a00e7892c689ef8a` | pass | SB (39C1323B +0x20 / consts) + Tex2D source +0x0; mask variants add mask Tex2D |
| 25..29 | PyramidFast{Analysis, Synthesis, ..Vignette, ..Mask, ..EntityMask} | 47..51 | `3b1fb491485d8070`, `87acc57f068e18df`, `d6c6e66cb1c4cbfc`, `58fa9ff8b42e5a29`, `cd46298ab1e2d1f4` | pass | SB `[0x20]`..; Tex2D |
| **30 / 31** | **GaussianSeparable{Horizontal, Vertical}** | **52 / 53** | **`4b5fc4b6d27b741c` / `9d86c6fe989509db`** | pass | **SB `[0x30]` consts 0C22B4DD at +0x30; SB +0x0 (B211E8EB tap weights); Tex2D +0x10 (CA9160AC); static sampler** |
| 32..37 | GaussianSeparable{H,V}{WithVignette, WithMask, WithEntityMask} | 54..57, 60, 61 | `7c8de8b75e2e6d6c`, `6987c55955c1de3c`, `a60775e9f5fdc178`, `336db6b7697ac3da`, `9f4f023aa9ebfd51`, `7134f0e2e27e5fe8` | pass | SB `[0x60]`/`[0xa0]` consts, SB +0x0 + SB +0x10 (B211E8EB, E201C5A3), Tex2D mask +0x20 etc. |
| 38, 39 | GaussianSeparable{H,V}RGBA | 64 / 65 | `7ccb99347e5995a9` / `79f6406babbb85c2` | pass | as 30/31 |
| 40, 41 | GaussianDepthAware{H,V} | 66 / 67 | `c75680383ee983a3` / `3046672b7cb19b00` | pass | SB `[0x60]`; Tex2D +0x20, +0x40; SBs +0x0/+0x10 |
| 42..45 | GaussianSeparableDepthAware{H,V}With{Mask, EntityMask} | 58, 59, 62, 63 | `07d5ecfd3d4073d5`, `6053ab20f6d6dd57`, `0413d5fc8490f1b3`, `ad23c44fdde16fd7` | pass | SB `[0xa0]`; mask/depth Tex2Ds; SBs +0x0/+0x10 |
| 48 | DownsampleCopy | 70 | `8f06179501195789` | pass | Tex2D +0x0 only (no constants) |
| 49 | UpsampleCopy | 71 | `048d185024856a88` | pass | SB `[0x40]` (EA2C7FD4 ramp +0x0, consts +0x40); Tex2D +0x20 |
| 50 | UpsampleCopyVignette | 72 | `05fbf2fc1b366865` | pass | as 49 + 1-D ramp +0x0 |

The full 49-row mapping config -> constructor hash -> catalogue selector -> stages is `diagnosis/data/blur-configs.tsv` (authority; copy it, do not retype). The 1.0 numeric ordinals above are evidence; the live join must be hash/stage against the mounted catalogue (`interface.md`). Lowering receipts for the PS that are not in the table above: `lower-report.tsv` (58 BlurFilters rows).

**TelescopicSight** (PO-24 separable x4) is a separate effect: PS ordinals 6005..6017 (`Overlay_*`, `BlackOverlay_*`, `Downsample 6013 key 377f36b5b201ff18`, `Upsample 6014 f7becec1550a5fb4`, `Copy 6015 54de2c073a0fd8d8`, `CopyWithMask 6016 79ff233b676fafbb`, `LensDistortion 6017`). `062B5900` picks `receiver[v40 + 101]` with `v40 = (mask!=0) + 4*a6 + 2` when `a4==1`, else `(mask!=0) + 4*(a6!=0)`, i.e. configs 0..7 [R]. Which of 6013..6016 each config index is [?]: take it from the sight owner's constructor (`InitTelescopicSightEffect 025277A0`) in the S6b scan, not from names.

## 3. Parameter block P (272 B = 0x110) and the other records [R unless tagged]

Written by stock CPU at every call site; the native recorder builds the same bytes (typed `BlurParams`, §9). Field offsets that `062A1300` actually reads (bulk pseudo-C + `blur.md` + `blur.asm`):

| off | size | role |
|---|---|---|
| +0x00 | u8 (low bit read) | bit0: strength scaled by wrapper mip (`mip*strength*0.000463..`, literals `09C7DE58=0.000462963`, `09C7DED0=0.000925926`) |
| +0x02 | u8 | `first` pyramid level (and layer "accumulate" flag the pyramid wrapper clears) |
| +0x04 | f32 | strength |
| +0x10 | u32 | **kernel** for raw 0. For raw 1/2 the same bytes are a 16 B f32 vector (direction/centre, e.g. PO-24) [I] |
| +0x14 | u32 | upper flags: bit0 hasMaskPyramid, bit8 writeBack |
| +0x20 | u32 | read (`v268`) |
| +0x40 | u8 | `v` (raw byte, used in arithmetic): vignette/aspect selector. Config pick `30+2v` etc. |
| +0x7C | u32 | easing-curve index (fallback easing global resolved at `062A3722`) |
| +0x80 | u8 | `pre` (prepass) bit0 |
| +0x90 | f32x4 | read |
| +0xA4 | u32 | entityKind (2,3,4,5; 0 none) |
| +0xA8 / +0xB0 | ptr | mask view / entity-depth view (resolved by `PrepareBlurFiltersPyramidLevels`) |
| +0xB8 | u8 | converted to float (`+0x6C` lane of the 160 B constant record) |
| +0xBC | f32 | read |
| +0xC0..0xDF | | read as qwords |
| +0xE0..0xE3 | | `E2` raw copy/tonemap selector (config `5+E2` for the writeBack copy), `E3` read |
| +0xE4..0x103 | 32 B | read |
| +0x104 | f32 | read |

`PrepareBlurFiltersPyramidLevels(srcLayers, dstLayers, a3,a4,a5,a6,a7)` [R]: for each of 5 layers memcpy 0x110, then by `entityKind` (+0xA4): 2 -> `+0xA8 = a3`; 3 -> `a4`; 4 -> `+0xA8 = a5`, `+0xB0 = a6`; 5 -> `a7`; any other kind -> `+0xA8 = 0`; **if the resolved view is null and kind != 0, strength (+4) is zeroed.**

**Default block `D0`** built inline at PO-18 and PO-22 (offsets not listed are not stored: stack garbage in stock; the pass reads none of them):
`+0x00 u16=0; +0x02 u8=0; +0x04 f32=1.0; +0x10 u32=KERNEL; +0x14..0x1F=0; +0x20..0x40=0 (incl. v=0); +0x50..0x81=0 (incl. easing=0); +0x84 u32=0; +0x90 f32x4=(1,0,0,1) [ELF 09AC30D0]; +0xA0 u8=0; +0xA4..0xB8=0 (kind 0, mask/entity null); +0xBC f32=1.0; +0xC0 f32x4=(1,1,1,1) [broadcast of 09C7A2DC]; +0xD0..0xDF=0; +0xE0 u32=0; +0xE4 f32x8=(100,3.8,0.6,0.5,100,2.4,1,1) [ELF 09C8EF00]; +0x104 f32=0.01 (0x3c23d70a)`. KERNEL = 1 at PO-18, 7 at PO-22, 7 at PO-23 (PO-23's block differs in +0x00/+0x02/+0x04/+0xA8/+0xC0/+0xD0/+0xE0, §6.4).

**Cap tables** (u32, ELF `09C921A0` kernel 1..8): `[29,29,29,29,29,0,97,97]`; (ELF `09DCA888` raw 1..4): `[97,97,97,0]`. The tap count is `min(trunc(adjustedStrength*cap) | 1, cap)`; kernel 1,2,3,4,5 cap 29, kernel 7,8 cap 97, kernel 6 cap 0 (pyramid).

**160 B constant record** (`0C22B4DD`, bound at owner+0x1B2; published by `PublishTransientShaderConstantRecord(.., 160)`; source `062A1DAF..1E70` base `RBP-0x120`): initialised stores only; never copy stack padding. Recovered fields [R `062A175D..1DAF` and `blur.asm`]: `+0x00 f32x2 = (1/w, 1/h)` of the source level (`registry u16 width,height at backing+0x38` shifted by `mip=(wrapper byte +18 >> 1)&0xF`, each clamped >= the word at `09D1B6AE`); the rest (tap count, strength-adjusted scalar, `sincosf` of params angle at `+0x70`, the `xmm2..` vector fields from `+0x90`, `+0xC0..`) must be transcribed store by store from `blur.asm 062A1347..1E70` with a unit test over D0 (it contains the exact `sinf/cosf` call at `062A19FF`); the camera-derived depth transform (`062A1CF0..1DAF`) reads the scheduler camera row (`+58` if TLS flags&26==0 else `+5C`, row stride `0x730`, perspective byte `+0x714`; near/far `+0x6D0/+0x6D4`, data `+0x6F0` or vector `+0x550`) and is written only when entityKind selects depth. HdrCopy's own 160 B record (published at `a1+434`): `+0..8 = (1/w,1/h)` of the src level, camera-jitter/depth rows from the same camera row, and for config 50 (vignette, `stackbyte[+4]==1`) the 40 B caller record at `RSP+0xD40/0xD60` copied in plus `f32 [stack+0x30] * 09C7E294 (0.0174533 rad)` [R `062A0F50`].

**64 B accumulation record** (`RBP-0xB8`, stack arg 8): CPU-local to the pyramid/PO; exact additive/max updates at `062A1B11..1CEC`, `062A1E70..1EF0`; PO-24's loop passes `RSP+0xD00` as one shared record across iterations. Native keeps it as plain Rust state in the PO call; it is not a GPU object.

**64 B analysis level record** (`39C1323B`, owner+0x1B4): inverse source extent, level, maxLevel 5, endLevel, fractional extent/strength scalar, params `+0xE4..+0x107` fields; built per level at `062A3170..3268` (analysis) and updated in its first 24 B at `062A3580..3628` (synthesis). Zero-loop rule: synthesis runs iff analysis ran at least once; never upload the record when the loop count is zero (`blur.md`).

## 4. Raw dispatch and config selection (recap; authority `blur.md`) [R]

`RecordBlurFiltersPass` raw index (RSI) -> `v=P.u8(+0x40)`, `mask=P.ptr(+0xA8)`, `entityKind=P.u32(+0xA4)`, `kernel=P.u32(+0x10)`, `pre=P.u8(+0x80)&1`:

| raw | draws (each followed by tuple publication `P(S)=(D,E,F,A,B,C,0)` unless noted) |
|---|---|
| 1 directional | pre: config 9, P, rebind; final config 8 if mask, else 7 if v&1, else 1 |
| 2 radial | pre: config 10, P, rebind; final config `2+9*v` (v raw byte), P |
| 3 circular | config 46 if mask else 3; one draw, P |
| 4 sharpen | config 47; one draw, P |
| 0 general | pre: config 14 if mask else `12 OR v`, P; then: kernel in {1,3,4,5,7}: separable (`mask`: H 34/V 35, entityKind 4: 36/37; else `30+2v`/`31+2v`; kernel 5 with `(v&1)==0`: 38/39 RGBA, configFamily 1); kernel 3 = H only, kernel 4 = V only, no P; kernels 1,5,7 = H, P, rebind, V, P. Kernel 2,8: depth-aware (40/41, with mask 42/43, entityKind 4: 44/45), configFamily 1 then 2, depth flag false. Other kernels (0, 6): pyramid with bank (needs non-null bank and ten non-null qwords T[0..4],U[0..4]) |

Pyramid analysis/synthesis: `end = ceil(scalar)` with `scalar = x*16` for `x<=1/16` else `log2f(x)+5` (x = clamped strength in [0,1], so `end<=5`); analysis config `15` (kernel!=0) / `25` (kernel==0), `18` when `P+0xE2` bit0 and first level, mask pyramid `16`/`17`; synthesis `19/20` (kernel!=0), `26/27` (kernel==0), mask `21+hasMaskPyramid`, entity mask `23+hasMaskPyramid`, kernel==0 mask `28/29`; last synthesis iteration uses depthFlag true; `writeBack` (`P+0x14` bit8) adds config `5+P.u8(+0xE2)` before analysis and one P after synthesis. **Frontier B-BLUR-MASK:** the mask-pyramid synthesis reads ACE3726D without a prior in-call binding when first=0,end=1; the lowered PS44 samples it unconditionally, so a valid leased image must be traced or the lowering fixed. Not reached by any call below until PO-10/PO-21/PO-25 layers carry entityKind 4/5 with a mask pyramid.

## 5. Every call site (VA, args, recorded draws)

Notation: tuple = 7 qwords `(A,B,C,D,E,F,G)`; `cfg` = the render-configuration root cell passed as `a7` (a pointer to a cell holding the table pointer; native replaces it with (stage pair, dest format, fixed state ids)); `RSP+x` = stock frame slot (names the tuple instance). Wrapper source for a draw is `G ?: A`, sampled view `sample(G) ?: C ?: sample(A)`, destination `D` [output-routing.md].

| PO / seq | VA | callee | raw / mode | tuple | bank | params / layers | cfg | gate | draws |
|---|---|---|---|---|---|---|---|---|---|
| 10 / 54 | `0384072A` | `PrepareBlurFiltersPyramidLevels` | - | - | - | src = per-view record `r13+0x420` (5 x 0x110), dst `RSP+0x14C8`; a3=0, a4=0, a5=`r12`, a6=`[RSP+0xE8]`, a7=0 | - | arm A (`[0A3E9CC0]!=0` only adds a trace call) | CPU only |
| 10 / 55 | `0384074A` | `RecordBlurFiltersPyramid` | mode 0 | scene `RSP+0x2E0` | NULL | layers `RSP+0x14C8` | `B3D14E8` | exactly one of {54,55} / {56,57} runs (`03840754 jmp 038407BC`) | per layer i=0..4 with `strength>0`: raw i; bank NULL means the general pyramid branch never draws |
| 10 / 56, 57 | `03840797`, `038407B7` | same, mirrored arm | | | | | | `[0A3E9CC0]==0` arm; identical args | |
| 18 / 101 | `03849056`, `03849077` | `RecordBlurFiltersPass` x2 | raw 0, depth 0 | local `RSP+0xD00`: `(A=[B3CF8E8], 0,0, D=[B3CF8F0], 0,0,0)` | NULL | `D0` with kernel 1, `RSP+0x14C0` | `B3CF988` | always | per call: H config 30 -> D, P, V config 31 -> D, P. Two calls: 4 draws, 4 P (net identity), result in the A cell |
| 21 / 130, 131 (cross-ref, W2) | `0384CFB6`, `0384D044` | Prepare / Pyramid | mode 1 | staging `RSP+0x280` | `RSP+0xD90`: T=`BF0F220[0..4]`, U=`BF0F250[0..4]`, M=`BF0F280[0..4]`, M5..9=`BF0F2B0[0..4]` (160 B) | src `r13+0x970`; a3=`r15`, a4=0, a5=`[RSP+0x48]`, a6=`[RSP+0xE8]`, a7=`[BF0E1D0]+8` if a layer has kind 5 & strength>0 else 0 | `B3D14D8` | `[r13+0x1E72]==1` and some layer kind 5 gate for a7; always the call | pyramid mode 1 |
| 22 / 142 | `0384EAB6`, `0384EAD7`, `0384EAF8` | `RecordBlurFiltersPass` x3 | raw 0, depth 0 | local `RSP+0xD90`: `(A=[BF0F228], 0,0, D=[BF0F2D8], 0,0,0)`; (cells = keyed targets `0BF0F228`/`0BF0F2D8`) | NULL | `D0` with kernel 7, `RSP+0x14C0`, accum 0 | `B3D14D8` | always | per call H 30 / V 31 with P each: 6 draws, 6 P (net identity) |
| 23 / 156 | `038514DE` | `RecordBlurFiltersPass` (loop) | raw 0, depth 0 | local `RSP+0x248` | NULL | sight block `RSP+0x14C0`, §6.4 | `B3D14D8` | loop count `[0D74921C]`; skipped when 0 (`je 038514F3`) | per iteration H 30/V 31 (or mask 34/35 when `+0xA8` resolves non-null) with P |
| 24 / 160 | `038526CB` | `RecordBlurFiltersCopy` | config 48 | src `RSP+0x280` (staging), dst `RSP+0x940` | - | - | `B3D14D8` | always | 1 draw (DownsampleCopy PS70) into dst `D` wrapper, no P |
| 24 / 161 | `0385272A` | `RecordBlurFiltersPass` (loop) | raw 2 radial, depth 0 | `RSP+0x940` | NULL | block `RSP+0x14C0` (§6.5), accum `RSP+0xD00` | `0D7491B8` (`0D7491E8` when `[E7BBBB4]!=0`) | `r14 < [0D749218]` loop; skipped when 0 | per iteration: final config `2+9*v` with `v=P+0x40=1`: **config 11 (PS31, blocked)**; no pre; one P |
| 24 / 162 | `038527A0` | `RecordBlurFiltersHdrCopy` | config 49 (50 if stack byte `+4`==1) | src `RSP+0x980`, dst `RSP+0x2C0` | - | 40 B record from `RSP+0xD40/0xD60` | `B3D14D8` | after the loop (`cmp [0D749218]` only guards the loop) | 1 draw |
| 24 / 163 | `03852807`, `0385283F`, `03852877`, `038528A7` | `RecordBlurFiltersSeparablePass` x4 | TelescopicSight effect | uses `rdi=[rbx+0x18]` tuple slot | - | `(a2,a3,a4,a5,a6)` from sight record `r13+0x11030..0x1107C` | sight receiver | always | 1 draw each (see §2 sight note), no P here |
| 24 / 164, 165 | `0385298F`, `038529C1` | `RecordPostFxFullscreenDraw`, `DrawPostFxImRectangle` | | | | | | | **not blur** (draw owner, W8/graphics) |
| 25 / 169 | `03852F11` | `PrepareBlurFiltersPyramidLevels` | - | - | - | src `r13+0xEC0`; a3=`r14`, a4=`[BF0E1D0]+8` if any layer kind 3 & strength>0 else 0, a5=a6=0, a7=`rax` | - | gate: `[RSP+0x60]!=0` | CPU only |
| 25 / 170 | `03852F7F` | `RecordBlurFiltersPyramid` | **mode 2** | staging `RSP+0x280` | `RSP+0xD90`: T=`BF0F2E0[0..4]`, U=`BF0F310[0..4]`, mask half zero | five prepared layers from 169 | `B3D14D8` | ordered strength > 0 | per-layer staging or private half-size pair |
| 25 / 171 | `03853104` | `RecordBlurFiltersPass` | raw 0, depth 0 | local `RSP+0xD00`: `(A=[RSP+0x50], 0,0, D=[BF1A628], 0,0,0)` | `RSP+0xD90` as 170 | 272 B memcpy from `r13_view+0x11C40` into `RSP+0x14C0`, then `+4 *= G25` | `lea[0B3D14D8]` | `G25 > 0` where `G25=[BF0D460]` (see below) | general pyramid or separable per kernel in the copied block |
| 28 / 212 | `03858C7F` | `RecordBlurFiltersPass` | raw 0, depth 0 | scene `RSP+0x2E0` | all-zero 160 B at `RSP+0xD90` | `RSP+0x14C0`, §6.7 | `BED2150` | `[A3E9CD0]==0` | [I] none |
| 28 / 214 | `03859A27` | `RecordBlurFiltersPass` | raw 0, depth 0 | scene `RSP+0x2E0` | zero 160 B | `RSP+0x14C0` | `BED2140` | `gBED1F84..85==0`, `gBED1F86==1`, `E384158==1`, `gA3E9DB8==0` | [I] none |

Non-post callers of the same family (same API, other owners): `018E5770` (`CompositeRetailOrderedUiHdrOutput`, Prepare), `02BB73E4` (`ProcessRetailDecorationSceneLists`, raw pass), `062BC845/062BC8C5` (`RecordPostFxFootageBlurred`, Prepare + Pyramid; PO-27 seq 197 B-FOOTAGE), `08168631`, `0816AAE8` (`sub_8167A30`, PO-20 seq 115).

**G25 (PO-25 fade)** [R `03852F84..03853014`]: `BF0D454/458/45C` hold three frame-counter samples updated against `[E76F238]`; when the counter advanced, `BF0D460` is recomputed as: `s = (float)([E76F238]-[BF0D458]) * 0.00333333 (ELF 09C7DBFC)`; `t = (s < 0.15 (09C7BC48)) ? 0.15 : min(1.0, s)`; `BF0D460 = 1.0 - t`; if the counter did not advance it reloads `BF0D460` unchanged (`03853014`). The role of `BF0D454/45C` (shifted history) is not needed beyond that shift [I]. The raw0 call at 171 is skipped when `BF0D460 <= 0`. These cells are CPU state the native chain must own (a `BlurFade` field in `PostState`), because stock no longer runs.

## 6. Per-PO contract

### 6.1 PO-10 (rows 54-57, range 143)
One `PrepareBlurFiltersPyramidLevels` + one `RecordBlurFiltersPyramid(mode 0, bank NULL)` on the **scene tuple** `(BF1A3A0, BF1A3A8, 0, BF0F148, BF0F150, 0, 0)`. Layers are `view_row+0x420` where `view_row = CD4E270 + [E6B6FEC]*0x11E50` (saved as `r13`/`[RSP+0x18]`; three adjacent banks of 5 layers: `+0x420` PO-10, `+0x970` PO-21, `+0xEC0` PO-25, then `+0x11C40` single block [R]). The 5 layers are **per-view post settings written by stock gameplay/camera code earlier in the frame**; the native chain must read them from the same engine record (the field offsets above), not reconstruct them. Entity kinds: a3=a4=a7=0 so kinds 2/3/5 zero their strength; kind 4 gets `a5=r12`, `a6=[RSP+0xE8]` (both [?] sources: engine views saved earlier in the frame). Per layer with `strength>0`: raw index = layer index; layers drawn in order 0..4; no bank so raw 0 only draws via prepass/separable/depth-aware kernels. This PO is dormant when all five strengths are <= 0 (the normal case) [I]; the recorder is needed for correctness the first time a cutscene/camera effect sets one. **Native owner of the strengths = [?] the per-view record is a CPU struct; confirm via `observe` log of the five strengths.**

### 6.2 PO-18 (rows 101-106, ranges 157/163)
Row 101 = two raw-0 calls on the local-exposure luminance pair. Rows 102-106 (`BuildRetailRegularContextConstantPayloads`, `SelectPostFxHdrOutputParameters`, `RecordPostFxTonemapOverlay` x2, `PreparePostFxFrameConstants`, final `RendererDrawAuto`) are not blur: W3 records row 101 only; the rest stay under their own owners via the site mechanism (§9). Extent: the pair is created by `CreateRetailLocalExposureLuminanceTargets 038691A0` with key 0 (persistent), size `((w + (w>>31 & 7)) >> 3, same for h)` of the input extent (1/8 size), engine format byte `0x3D` (desc `0x00FF3D01`), two views `B3CF8E8`/`B3CF8F0` of the pair; native owner `post/startup_local_exposure_images.rs` (`luminance: [Option<Arc<DefaultTexture>>; 2]`) [R header, mapping luminance[0]=A, luminance[1]=D is [I]]. The PS are 52/53 (pass). 4 draws, ping-pong A->D->A twice; both targets must be sampled and attachment-capable (format `0x3D`): check usage before wiring [?].

### 6.3 PO-22 (rows 139-152): blur rows 142 only
Three consecutive raw-0 kernel-7 calls at `0384EAB6/EAD7/EAF8`, same `D0` block, tuple `RSP+0xD90 = (A=[BF0F228], D=[BF0F2D8])` [R `0384DA20..DA54`: loads `r14=[BF0F208]`, `rax=[BF0F228]`, `rcx=[BF0F2D8]`]. `[BF0F228]` and `[BF0F2D8]` are the keyed pair created next to the blur bank in `03FCFED0` (`BF0F2D8` key 11272363, extent (v277,v278), fmt `(2*HDR)|0x18`, `+8=255` auto layout) [R]. The BlurredEdges draws (139-141, 143, 150) belong to W8 (effect `BlurredEdges`, not BlurFilters); rows 144-149 are IM rectangle draws. Order matters: 139-141 -> 142 (blur) -> 143 -> IM rectangles -> 150.

### 6.4 PO-23 (rows 153-159): blur row 156 only
`038514DE` runs `[0D74921C]` times. Block built at `0384FCCB..038514A8` (all 3 fields below are the stores that differ from `D0`): `+0x00 u16=1` (scale by mip), `+0x02 u8=al` (first), `+0x04 f32=ecx` and `+0xBC f32=ecx` (same float), `+0x10 u32=7`, `+0xE0 u32=0x101` (`E0=1, E1=1, E2=0`), `+0xE4 f32x8` as `D0`, `+0x104 f32=0.01`, `+0xA8 ptr=` result of the hash-table probe at `03851402..03851448` (engine object found by key in a title hash table, then `+8` backing: the mask view; null when the lookup misses), `+0xC0 f32x4=(1.0, x1.y, ..)` and `+0xD0 f32x4` (sight geometry: `[RSP+0xD90]` pair + constants `09C7B784 (0.5)`). Tuple `RSP+0x248` is the sight scene tuple initialised by the telescopic code earlier in PO-23 (rows 153, 155); `r15` = cfg cell `B3D14D8`. Gate polarity: loop executes when `[0D74921C] != 0`. The sight geometry floats are CPU values produced by the sight code (`0384FC00..`); W8 owns that CPU model and hands W3 a complete `BlurParams`.

### 6.5 PO-24 (rows 160-165)
Sequence: Copy (config 48) staging -> `RSP+0x940`; loop `[0D749218]` times raw 2 on `RSP+0x940` with block `RSP+0x14C0` [stores `0385259C..038526AD`]: `+0x00 u16=1`, `+0x02 u8=1`, `+0x04 f32=eax` (strength), `+0x10 f32x4 = (0.5,0.5,0.5,0.5) + [RSP+0x140]` pair, `+0x40 u8=1` (**v=1: config 11**), `+0x50 f32x4` copy, `+0x60 f32x2 = [0D749230]` (8 B literal in `.data`, runtime), `+0x68 u32=2`, `+0x80 u8=0` (pre=0), `+0x84..` rcp vector at `+0x60/0x70`, `+0x9C..`, `+0xBC f32=eax`, `+0xE0 u32=0`, `+0x104 f32=0.01`, `+0xE4 f32x8 = ymm0` (literal). Then HdrCopy (config 49, or 50 with the 40 B vignette record), then the four `062B5900` sight draws with the sight radii/strengths from `r13+0x11030..0x1107C` (blur width `vbroadcastss [r13+0x11078/0x11048/0x11058/0x11068] * [RSP+0x20]` as a pair, `ecx=[+0x1107C/0x1104C/0x1105C/0x1106C]` = quality, `rsi`=source view `[r13+0x11070/0x11040/0x11050/0x11060]`, `rdx=[r13+0x11030]` shared mask view, `r9d`=0/1/1/0 = `a6`). Dimensions: all dest wrappers are half/quarter-size sight targets created by the sight owner (not in the blur banks). `062B5900` sets colour target `rdi=[rbx+0x18]` then publishes a 16 B record (`WORD1(TelescopicSightStockSemantics)` slot: `a5`, `1/w`, `1/h` from backing `+0x38` u16 pair) and draws 3 vertices. PO-24 depends on W8 (sight owner) for targets.

### 6.6 PO-25 (rows 166-180): blur rows 169-171 only

**Row 170 implementation.** `po25.rs` passes the five prepared records intact to `blur_mode_two::record`. The caller supplies staging S at `rsp+280`. An all-inactive set returns `NoWork`. A zero, negative or NaN strength at layer offset `+4` skips the layer and leaves any pending private result alone.

1. `062B35CA` compares the first layer's byte `+2` with **one**. A value of two selects direct processing there. Layers 1–4 test for **nonzero** at `062B3644/3685/36C6/3707`. An active zero selector resolves a pending private interval before its direct raw pass.
2. The recorder acquires the keyed half-size pair `B3D1240/B3D1248` only if a seed is needed. It checks both transient images at pass 173 and carries their sampled aliases with the attachments. Layer 0 seeds at `062B3627` with config 48, sampling the current S source into private A. This copy binds only `CA9160AC`, with no taps or 160 B uniform.
3. Layer 0 calls `rec_blur::raw_pass` at `062B3912` with zero depth wrapper. Gaussian configs 30/31 in family 2 use taps, source and constants. The depth flag is accepted for these draws only with an explicitly absent depth wrapper and present taps. Raw publications swap the chosen tuple. Only direct swaps count toward S parity.
4. `rec_blur::general_accumulation` uses adjusted strength before clamping, scaled by 19 for kernels 1–5, 65 for 7/8 and 228 otherwise. The vignette low bit directs the contribution to the vignette sum except for kernels 2/8. The HDR scalar comes from accumulator `+0xC`. The layer strength remains at layer `+4`. Config 49 writes inverse source dimensions, the camera depth transform at `+0x60` and both sums at `+0x98/+0x9C`. A pending final resolve at `062B3542` writes the current private source to `cur(S)` without rotating S.

**Limits.** This describes recorder code. Config 50 still needs the vignette ramp `EA2C7FD4`. Raw 1–4 lack a constants implementation, and the general pyramid still requires level views and the `39C1323B` record. Missing inputs propagate an error. Verify actual recording, submission, completion and the downstream staging read in a normal boot.

**Surrounding calls.**
Rows 167/168 (composite, turbulent) precede, 172-180 (LUT bake, composite compute, tonemap overlay, mosaic, ...) follow; those are W5. The blur part is: Prepare, Pyramid(mode 2, bank first 10 qwords from `BF0F2E0/BF0F310` = keyed targets key `0xAD00AD`, 5 levels, extent `(w,h)>>(i+1)`, fmt `(2*HDR)|0x18`, mask half zero), then the raw-0 pyramid on a local tuple `(A=[RSP+0x50], D=[BF1A628])` with the per-view block copied from `view_row+0x11C40` and `strength *= G25`. With non-null bank, kernels 0/6 take the general pyramid; separable kernels still take the separable branch. This call writes `D` = the post colour working target (not the selected primary): `[BF1A628]` [?] role (the scene-mode second colour) and `[RSP+0x50]` [?] saved colour; trace with `SelectRenderPhaseColorTargets` args before assuming it reaches `E7BBB58[E7BB968]` (U3 Q1).

### 6.7 PO-28 (rows 198-214): blur rows 212, 214
`03858C7F`: owner, raw 0, scene tuple `RSP+0x2E0`, depth 0, bank = 160 zero bytes (`03858C35..77`), params `RSP+0x14C0`, cfg `BED2150`. `03859A27`: same registers, cfg `BED2140`, bank at `RSP+0xD90` again (not re-zeroed there; the preceding store `03859070..` zeroes it on that arm only). The block `RSP+0x14C0` is not written by any store between the previous use (the avgLuminance constants block at `0385875E..038587D8`, which sets only `+0x00..0x3F=0`, `+0x78=09ABEEE0`, `+0x80=1.0f`, `+0xA0=0`, `+0xD0..=0`, `+0x48/+0x4C` from `r13+0x214/0x224`) and the calls: it is **stale stack**, with `+0x00` (flags), `+0x04` (strength), `+0x10` (kernel) = 0 on that path. Strength 0 + kernel 0 + no `pre` + zero bank means no draw (`062A25C0`: kernel 0 enters the pyramid branch which needs the bank). [I] Nothing to record; `blur.md` B-BLUR-ZERO explicitly forbids copying unknown stack. **Action: do not implement draws for 212/214. Add a log-once probe in `observe` mode at the entry of `062A1300` (r9 block, bank r8 pointer, raw esi) to prove it; if non-zero, treat as a new input, not stock memory.**

## 7. Targets: engine cells -> native owners

| engine cell | role | native owner today | gap |
|---|---|---|---|
| `[BF1A3A0]`/`[BF1A3A8]` | scene tuple A/B (scene colour + writable view of the same backing) | `sv_frame::startup_scene_registry::SCENE_COLOR` -> `PublishedSceneColor::{color(), companion()}`; native producer `startup_output.rs` ~2028-2100 [R V-range81] | needs `TargetRef` (lease + facts) minted from it; `PostState.scene` currently empty |
| `[BF0F148]`/`[BF0F150]` | scene tuple D/E (second RGBA16F, key 10748047, render extent) | keyed target (`startup_prim_keyedtarget`, `keyed_image_info/sampled_wrapper`) | no post-side lookup written [?] |
| `BF0F220`/`BF0F250` | blur bank T/U (key 11272363, fmt `(2*HDR)|0x18`, level i = render extent `>>(i+1)`, 5 levels, companions = views of the same backings) | keyed targets | unmapped |
| `BF0F280`/`BF0F2B0` | mask M[0..4]/M[5..9] aliases (key 11272363, fmt `0x36`) | keyed targets | unmapped; mask half deliberately zero on the PO-25/28 banks |
| `BF0F2E0`/`BF0F310` | second colour bank (key `0xAD00AD`), PO-25 | keyed targets | unmapped |
| `B3D1240`/`B3D1248` | private pair for pyramid mode 1/2 (key 11403435, `(w/2,h/2)`, fmt `(2*HDR)\|0x18`) | keyed targets | mode 2 uses `blur_mode_two::private_pair` at pass 173 |
| `BF0F228`/`BF0F2D8` | PO-22 pair (key 11272363, extent from `03FCFED0` v277/v278) | keyed targets | unmapped |
| `B3CF8E8`/`B3CF8F0` | PO-18 pair (key 0, 1/8 size, fmt `0x3D`) | `startup_local_exposure_images.rs` luminance[0], luminance[1] [I] | export a `TargetRef` for each |
| `BF0E1D0` | working target (key 12124323, fmt 0x18/0x1A), blur source for entityKind 3/5 | `startup_output`/working-target owner (`03868D10`) | unmapped |
| `[RSP+0x280]` staging seed `(CD4E250, 0, 0, selected, 0,0,0)` | PO-21/24/25 staging | selected = primary lease for `(output generation, frame.output_slot)` (`PostState.selected_primary`) | `CD4E250` ([R] `g_retailSceneTailPrimaryColorTarget`) mapping missing |
| sight targets (`BF1A628`?, `0D7491B8` bank) | PO-23/24 | sight owner (W8) | W8 |

The W3 deliverable for this table is a resolver `BlurTargets::resolve(cell) -> Result<TargetRef>` (§9) built on the owners above. Where a cell has no native owner the recorder must refuse by name (`MissingPublication: blur <cell>`), never allocate a stand-in. Creator success is not initialised pixels (interface.md): PO-18's pair and the pyramid levels are written before being read inside the same event graph; PO-22's pair `A` is read first, so it must be initialised by the prior PO (PO-21 composite output) in the tracker.

## 8. Dimensions, state and barriers

- **Draw:** one `vkCmdDraw(3, 1, 0, 0)` per blur draw (or the existing native raster helper's equivalent) with dynamic rendering on the destination wrapper only (one colour attachment, mip/layer from the destination wrapper's view range; no depth). Viewport/scissor = the destination wrapper's extent at that mip (`SelectRenderPhaseColorTargets(.., viewport=1)`); level extents are the keyed creation sizes above (`render >> (i+1)`, halving per level; PO-18 1/8 size).
- **Constants.** Config 48 samples only its source. Raw draws that consume `0C22B4DD` receive a 160 B record via the frame ring. Analysis passes also need the 64 B record (`39C1323B`). Separable passes bind the reflected read-only buffers from the tap-weight and tap-index bank (`B211E8EB`/`E201C5A3`, owner +0x1B6/+0x1B8, created by `CreateRetailBlurFiltersSourceBuffers 039457DD`). Configs 30/31 use `B211E8EB`. HdrCopy and sight draws publish their own records. Retain every published constant, descriptor and image lease through native completion. Do not rewind slots already recorded after a later failure.
- **Access per draw:** source (`CA9160AC`) `SampledRead` at fragment stage; optional mask (`0E3738BB`, `ACE3726D`), entity (`B91F838F`), temporal ref (`97539DDB`), easing (`EA2C7FD4`), tap buffers `StorageRead`/uniform; destination `AttachmentStore` (blend off for these configs? blend word is `owner+8`: keep `LOAD` for the destination unless the resolved configuration proves full overwrite, because a P'd pair reuses the previous contents). The 3-vertex triangle covers the whole target, so a draw initialises the destination only when it is not blended and the scissor equals the extent.
- **Dependencies (existing tracker, no post-private one):** (1) producer of source (PO-17/PO-21 composite etc.) -> `SampledRead` in this draw; (2) draw N destination write -> draw N+1 source read (ping-pong, every `P`); (3) draw N source read -> draw N+2 destination write on the same image (WAR; the pair is reused A->D->A); (4) analysis write `T[l]` -> next level sampled read, `M[l+5]` write -> `M[l]` read; synthesis last write -> consumers outside blur (PO-18 result -> PO-17 `LocalExposure`/PO-19; PO-25 result -> PO-25 composite). Layouts: colour attachment <-> shader-read-only per draw; never `UNDEFINED` for a LOAD or a preservation read. These are the `ResourceAccess` entries pushed in each `EventReceipt` (`frame_contract.rs`), role `SampledRead` / `AttachmentStore` / `AttachmentLoad` / `StorageRead`.
- **Failure rule** (blur.md): a failed native draw cannot publish its output tuple; preflight a branch's stage/resources before committing its event sequence, or return a named partial result; completed earlier draws and their retained leases stand.

## 9. Recorder API (chain.rs + new `rec_blur.rs`)

Constraint [R `chain.rs`]: `register_recorder(id, Arc<dyn PostRecorder>)` is one per PO (`bail!("post pass {id} already has a native recorder")`), `PostRecorder::record(ctx, &mut PostFrame, first, last)` gets the whole span. Blur rows sit inside spans owned by W5 (PO-25, 28 via W7), W8 (PO-22, 23), W10/W5 (PO-18 rows 102-106), W8 (PO-24 rows 164-165). Required small `chain.rs` extension (W3 owns it, ~40 lines, plus a test):

```rust
/// One row-level native operation inside a PO span. First registrant per (po, seq) wins; a duplicate bails.
pub(crate) trait SiteRecorder: Send + Sync {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<()>;
}
pub(crate) fn register_site(po: &str, seqs: &[u16], rec: Arc<dyn SiteRecorder>) -> Result<()>; // bails if the PO has a whole-PO recorder or the seq is taken
// record_segment: no whole-PO recorder => iterate seq in first..=last:
//   registered site -> run it inside the PO child scope (same `po_domain`);
//   unregistered row -> same policy as today per row, but only rows that are NOT in a registered site;
//   `Missing::RefuseOutput` still refuses the whole PO if any row of it is unowned.
```
`register_recorder` and `register_site` are mutually exclusive per PO id. A PO owner that prefers one recorder (W5 for PO-25, W7 for PO-28) calls the blur ops directly from its own `record` at the right rows and never registers a site.

New file `post/native_post/rec_blur.rs` (W3), module `mod rec_blur;` in `mod.rs`:

```rust
pub(crate) enum BlurRaw { General = 0, Directional = 1, Radial = 2, Circular = 3, Sharpen = 4 }

/// 272-byte parameter block, little endian, with typed readers/writers for the fields in section 3.
/// `BlurParams::default_d0(kernel)` is the PO-18/22/23 inline block. Bytes never written stay zero (the stock pass reads none of them).
pub(crate) struct BlurParams([u8; 0x110]);

/// Seven independently optional tuple fields (reuses frame_contract::PostTuple); `P` swap and the saved-selected rule live in PostTuple.
pub(crate) type BlurTuple = PostTuple;

pub(crate) struct BlurBank { pub t: [Option<TargetRef>; 5], pub u: [Option<TargetRef>; 5], pub m: [Option<TargetRef>; 10] } // 20 qwords

pub(crate) enum CfgRoot { /* names the stock cell only for logging; the pipeline is chosen by (stage pair, dest format, fixed state) */
    B3CF988, B3D14D8, B3D14E8, SightBank(bool /*hdr*/), BED2140, BED2150 }

pub(crate) struct BlurAccum([u8; 0x40]);          // plain CPU state shared by the passes of one PO

pub(crate) struct RawCall<'a> {
    pub raw: BlurRaw, pub tuple: &'a mut BlurTuple, pub depth: Option<&'a TargetRef>,
    pub bank: Option<&'a BlurBank>, pub params: &'a BlurParams, pub cfg: CfgRoot, pub accum: Option<&'a mut BlurAccum>,
}
pub(crate) struct PyramidCall<'a> {
    pub tuple: &'a mut BlurTuple, pub bank: Option<&'a BlurBank>, pub layers: &'a mut [BlurParams; 5],
    pub cfg: CfgRoot, pub mode: PyramidMode /* Layers | LocalCopy1 | LocalCopy2 */, pub private: Option<&'a (TargetRef, TargetRef)>, // B3D1240/1248
}
pub(crate) struct CopyCall<'a> { pub src: &'a BlurTuple, pub dst: &'a BlurTuple, pub cfg: CfgRoot, pub hdr: Option<HdrCopyExtra> /* 40 B vignette record when config 50 */ }
pub(crate) struct SightPass<'a> { pub dst: &'a TargetRef, pub src: Option<&'a TargetRef>, pub mask: Option<&'a TargetRef>, pub width_pair: [f32; 2], pub quality: u32, pub a6: bool, pub depth_variant: bool }

pub(crate) enum BlurOutcome { Drew { draws: u16, published: u16 /* P count */ }, NoWork /* stock predicate false */, }

pub(crate) struct BlurOps { /* owns: EffectReadiness via startup_blur_effect::blur_recipe_inputs(), pipeline cache keyed (stage key, format), ring handle */ }
impl BlurOps {
    pub fn prepare_levels(src: &[BlurParams; 5], a: PrepareArgs) -> [BlurParams; 5];       // CPU 062B3070, includes strength zeroing
    pub fn raw_pass(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, c: RawCall<'_>) -> Result<BlurOutcome>;      // 062A1300
    pub fn pyramid(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, c: PyramidCall<'_>) -> Result<BlurOutcome>;   // 062B3420
    pub fn copy(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, c: CopyCall<'_>) -> Result<BlurOutcome>;         // 062A0E40 / HdrCopy 062A0F50
    pub fn sight_separable(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, c: SightPass<'_>) -> Result<BlurOutcome>; // 062B5900 (TelescopicSight effect, W3 + W8)
    pub fn record_site(&self, site: BlurSite, ctx: &mut JobCtx<'_>, frame: &mut PostFrame) -> Result<()>;           // the fixed per-row sequences of section 5
}
pub(crate) fn blur_ops() -> &'static BlurOps;   // OnceLock, like chain::recorders()

pub(crate) enum BlurSite { Po10Pyramid /*54-57*/, Po18Seq101, Po21Pyramid /*130-131*/, Po22Seq142, Po23Seq156, Po24Seq160, Po24Seq161, Po24Seq162, Po24Seq163, Po25Pyramid /*169-171*/, Po28Seq212, Po28Seq214 }
impl BlurSite { pub fn seqs(self) -> &'static [u16]; pub fn po(self) -> &'static str; }
/// `SiteRecorder` adapter + `register_blur_sites()` (W3 registers PO-10 whole, and the sites it owns; W5/W7/W8 call `record_site` themselves).
```
Each `record_site` first reads its inputs through the frame (`frame.state.scene/staging/working`, `BlurTargets::resolve`), builds the `BlurParams` (D0 or the layer/view-record copy), runs the §4 sequence, and mutates the supplied tuple with `P(S)` only after the corresponding draw was recorded. Missing leases or a failed `link_graphics_pass` produce `MissingPublication: ...` / `SelectedShaderUnavailable: <config>` errors naming the stage, not silent success. `PostFrame` additions (W0-owned file, W3 requests): `state.blur_fade: f32` (`BF0D460`), `state.blur_targets: BlurTargets` (resolver cache), `state.view_row: Option<ViewRowSnapshot>` (the guest per-view record bytes `+0x420..+0x1410`, `+0x11C40..+0x11D50` captured once per call; this is the single place the recorder reads stock CPU state, via the same `TemporalTitle`-style read-only title interface `temporal.rs` already uses).

Wiring order for first visible result: blur is **not on the critical path** until PO-16/25 draw (U3 §6): PO-10, 22, 23, 24 are dormant/non-default; PO-18 is active whenever PO-17 runs (local exposure). Do **PO-18 first** (PS52/53 pass, simplest D0 block, 4 draws, native pair exists), then the API + PO-25 raw-0 (needs the bank resolver), then PO-10/22, then sight/PO-24 after B-BLUR-WAVE and W8.

## 10. Verification (director boots once per batch; workers do not boot)

- Unit (cargo, no GPU): `BlurParams::default_d0` bytes against §3 (offsets and the 09AC30D0/09C8EF00 literals); `prepare_levels` truth table (kinds 2/3/4/5 x null/non-null); raw dispatch table (§4) against `blur.md` for every (raw, v, mask, kernel, entityKind) combination producing the config list and P count; PO-18 sequence = `[30,P,31,P]x2`; PO-22 = `[30,P,31,P]x3`; tuple `P` on `PostTuple::swap_triplets` keeps G cleared; G25 formula; cap tables; chain.rs `register_site`/`register_recorder` exclusivity and per-row policy tests.
- Readiness (no GPU): all PS keys in §2 join the mounted catalogue by hash/stage; `link_graphics_pass` succeeds for ordinals 25, 28, 29, 32-37, 40-72 (not 26/27/30/31 until the transformer delta); log-once the missing set together (collect failures).
- Boot (`observe`, then `1`): (a) at the entry of `062A1300` log raw, tuple pointers, bank pointer and the 272 B block hash once per distinct site (this decides PO-10/23/28 reachability); (b) per recorded blur draw: site VA, config, PS ordinal, destination image/extent, constants hash; completion on the timeline; (c) PO-18: the luminance pair content changes (read back one texel region) and PO-17's `LocalExposure` consumes the A cell; (d) PO-25: the `BF1A628`/`RSP+0x50` pair result is the source of the next PO-25 composite row. Verify the consumer (composite input, then `02F5F0C0` sample), not recording alone.

## 11. Open items [?]

1. Sources of `r12` and `[RSP+0xE8]` in PO-10/21 (kind-4 mask/entity views), and what `[RSP+0x50]`/`[BF1A628]` are at PO-25 171.
2. Native owner and usage flags of `B3CF8E8/B3CF8F0` (confirm luminance[0]/[1] mapping), and of all keyed blur-bank cells (§7 gaps).
3. Role of `RecordBlurFiltersHdrCopy`'s 40 B vignette record (`RSP+0xD40/0xD60`) at PO-24 and which sight state fills it.
4. `TelescopicSightSweepReceiver` config index -> PS 6013..6016 mapping and the sight target owner (W8).
5. Stale-block proof for PO-28 (probe, §6.7); whether any world frame reaches PO-10 layers `strength>0` (probe).
6. B-BLUR-WAVE (PS26/27/30/31) and B-BLUR-MASK are parent shader-delta blockers; PO-24 loop hits config 11 immediately.
7. `RecordBlurFiltersPass` blend word at `owner+8` and `StartupRasterPreset2StateId` map to concrete Vulkan fixed state: read them from the mounted configuration, not from this document.
