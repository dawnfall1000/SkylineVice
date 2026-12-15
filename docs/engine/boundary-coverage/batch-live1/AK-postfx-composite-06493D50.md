# AK: `RecordPostFxComposite` 06493D50 (static map for a bit-exact native port)

Static mapping, no code changes. Tags: **[R]** read in the ELF disassembly (capstone over `_decomp/ps5-retail/eboot.elf`, text file offset = VA + 0x4000) or Hex-Rays `target/pseudoc/06/06493D50.c` / `064959B0.c` / `064939E0.c` / `029A17C0.c`, **[I]** inferred, **[?]** not established. All VAs are ELF VAs. Rows are keyed by VA of the instruction. `rec` = the 448-byte constants record (stack, `rbp-0x1F0`; `rec+k` = `rbp-0x1F0+k`).

## 0. Correction to AB5 §3 (read this first)

[R] **06493D50 does not draw the `postfx` `PS_Composite*` family. It draws the `postfx_footage` effect** (`PS_PostFXFootage_<Blend>_<TexSet>`, VS `VS_Passthrough_*`/`VS_WithViewProjection_*`). Evidence:

- Owner `a1` = `RetailRow179PostEffectsParent(0C31D4A0)+4720`, built by `03E8D5D0 -> InitializeStockRetailPostFxFootageOwner 029A17C0`. `029A1855` does `a1[0] = RequireRetailRegisteredShaderEffect("postfx_footage")`.
- 06493D50 reads `eff = *a1` (06494FF6) and calls `BindRenderConfigurationToContext(eff+0xC68, eff+0xC70, ctx, cfg, technique, pass)` at 0649509A. No other effect is ever touched.
- The 29 technique hashes `k_PostFxFootageTechniqueHashes 09E1CA00` are resolved against `eff+0x3200 / +0x3320` by 029A17C0 and stored as selector bytes `owner+8..+0x26`. The 29 names are: Normal, Dissolve, Darken, Multiply, ColorBurn, LinearBurn, DarkerColor, Lighten, Screen, ColorDodge, LinearDodge, LighterColor, Overlay, SoftLight, HardLight, VividLight, LinearLight, PinLight, HardMix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity, `FootagePostFxBinkQuadDirect`, `FootagePostFxDisplace` (index = selector order; names from `diagnosis/data/semantic-routes.tsv`, `postfx_footage`, selector column).
- Each technique has 5 relative passes (ordinals e.g. Normal 423..427): 0 `TexSingleRGBA`, 1 `TexArrayRGBA`, 2 `TexSetYUVA`, 3 `TexSetYYYA`, 4 `TexSetICtCpA` (`manifest.tsv` program names).
- The three `RecordPostFxCompositeLayers 064939E0` callers and `RecordPostFxFootage*` (062BC0B2/18A/7A1/9F2) all reach the same function with the same owner. "Composite" is the name of the layer stack, not of the shader family.

Consequences: (a) the 25 `PS_Composite` reflected resources (AB5 §3, `3d77ffa58da2d33d`) do **not** map to this function: no slot, constant or technique selector here refers to them. Whoever draws `PS_Composite{,NMB,Noise,DM,...}` is a different, still unidentified caller. (b) `reflect_probe` cannot reflect the `PS_PostFXFootage_*` stages (`0x328: descriptor provenance: 4 dwords [Ld(140,0..2), Other] do not come from one source`, tested on keys `6c16c3fe8bf6af31`, `59e011a874e8e287`), so item (1) below is keyed by the FXDB semantic ids from `semantic-routes.tsv` (columns `semantic`, `ResourcePath`) instead of reflected bindings.

## 1. Resource bindings

### 1.1 Binding mechanism [R]

The owner holds twelve u16 slot handles, each from `LookupClassedFxdbSemanticId(hash, class)` (029A1D5C..029A1E0C; class 3 for the constants, 0 for textures). Each bind is the same legacy pattern: `h = obj+0x28`; if `slot != 0` and `ctx[(slot>>2)*8 + 0x40] != h` then store `h`, `ctx[0x20] |= 1<<(slot&3)`, `ReplaceLegacyTextureSlotRefAndRelease(ctx, slot>>2, 0)` (92E0D0), `ctx.u16[(slot>>2)*2 + 0x6200] = 0`. A null object gives handle 0. Constants: `PublishTransientShaderConstantRecord(ctx, slot, rec, 448)` (90520) -> `ReplaceLegacyConstantSlotRefAndRelease(ctx, slot>>2, h)` (9308D0) -> `ctx.u16[(slot>>2)*2 + 0x7080] = 0` (06494B78..06494B8B). Skipped when `slot == 0`.

### 1.2 Slot / semantic table

| owner+ | semantic hash | init VA | bound by 06493D50 | source cell / object (stock) | bind VAs | tag |
|---|---|---|---|---|---|---|
| +0x28 | 9321D753 (class 3, constants) | 029A1D5C | per layer, 448 B record | `rec` (§2) | publish 06494B78, replace 06494B86 | R |
| +0x2A | 26A488CB footage tex (single) | 029A1D6C | yes | (a) no layer image: bank-frame image `v442` (§3.3) ; (b) layer image with `q<2`: `layer+0x90` | (a) 06494C40/06494D69..06494E30; (b) 06494DF6..06494E30 | R |
| +0x2C | C4E24509 | 029A1D7C | **never** | (only `BinkQuadDirect` rel 4 reads it) | - | R |
| +0x2E | 364E0248 footage tex (array) | 029A1D8C | yes | layer image with `q>=2`: `layer+0x90` | 06494D60..06494E30 | R |
| +0x30 | 9301FB89 plane | 029A1D9C | via `sub_64959B0` | `a3[1]`: always null, handle 0 | 06494C0E / 06494C68 -> 064959B0 | R |
| +0x32 | 40EAE527 plane | 029A1DAC | same | `a3[2]`: null, handle 0 | same | R |
| +0x34 | 36954568 plane | 029A1DBC | same | `a3[3]`: null, handle 0 | same | R |
| +0x36 | 5EFE5C38 | 029A1DCC | same | `a3[5]` null -> `RetailImOptionalContextImage 0E769EE8` (+0x28) | same | R |
| +0x38 | C185FC5F | 029A1DDC | same | `a3[4]` null -> `RetailImOptionalContextImage` | same | R |
| +0x3A | A61A98FC source/backdrop | 029A1DEC | yes, every layer | argument `a5` (r8): `handle = [[a5+8]+0x28]` | 06494E56..06494EA9 | R |
| +0x3C | 0E3738BB aux/mask | 029A1DFC | yes | `layer+0xD5 != 0 ? a7 (stack arg [rbp+0x10]) : RetailImOptionalContextImage` | 06494EC8..06494F35 | R |
| +0x3E | 6AC62E04 LUT | 029A1E0C | yes | `layer+0xA0 ? layer+0xA0 : RetailImOptionalContextImage`; also written to ImOptional by 064959B0 first (§1.3) | 06494C6D..06494CD9 | R |
| +0x40 | (none) | never stored by 029A17C0 | tested at 06494F4C, then `je` skips when 0 | would be `v440` (the `D6FF3F0` chain below) or `RetailDefaultWhite3dSlot 0E53FCD0` | 06494F4C..06494FD7 | R (other writers of owner+0x40 not searched [?]) |
| +0x44/+0x46 | depth-stencil ids | 029A1E52/E69 | no | owner only | - | R |
| +0x48,+0x4C,+0x50,+0x54,+0x58 | interned ids from `sub_394CFA0` | 029A1E9F, 1EB6, 1EDD, 1F00, 1F17 | read into `rec` | §2 | - | R |

`v440` [R] (06493DE1..06493E1F): `D6FF3F0 != 0 && [+0x99E1]==1 && [+0x99E2]==1 && [+0x9EB0]==1 && (t=[+0x9E48]) != 0 ? [t+8] : 0`. Consumed only by the +0x40 bind, which is dead while owner+0x40 is 0.

Samplers (kind C `37C686A1`, `E75C234D`), the buffer-like kind A semantics (`D00E950B`, `4DC1BCCC`, `B20290F7`, ...) and the many `USER[2]` kind B semantics are **not** bound by this function. They come from the ambient per-pass configuration applied by `BindRenderConfigurationToContext`.

### 1.3 `sub_64959B0(owner, &ctxcell, a3)` [R]

Called at 06494C0E (weak-cell arm) or 06494C68, only when `layer+0x90 != 0`. `a3` = `rbp-0x290`: dword `0x1000001` (byte `rbp-0x28C`=0) by default, `0x1010101` + byte 1 in the flagged arms (06494014..0649401E, 064940A0..064940A7). `a3[0]` is never read by 064959B0 [R]. `a3[1..16]` = `rbp-0x288..-0x208` are zeroed once per layer (06494025..0649403D) and never stored again, so: slot +0x30,+0x32,+0x34 <- handle 0; +0x36,+0x38,+0x3E <- `RetailImOptionalContextImage` handle. (+0x3E is rebound right after to `layer+0xA0` if present.)

### 1.4 Semantic -> technique usage (for choosing which of the above a pass really samples) [R]

From `semantic-routes.tsv` (`postfx_footage`, PS). Blend techniques (selectors 0..26) use these `USER[4]` entries, cbuffer = 9321D753:

| rel pass | textures (semantic @ USER[4]+off) | cbuffer |
|---|---|---|
| 0 Single | 0E3738BB@10, 26A488CB@30, A61A98FC@50, 6AC62E04@70 | @90 |
| 1 Array | 0E3738BB@10, A61A98FC@30, 364E0248@50, 6AC62E04@70 | @90 |
| 2 YUVA | 0E3738BB@10, 9301FB89@30, 36954568@50, C185FC5F@70, A61A98FC@90, 6AC62E04@B0, 40EAE527@D0 | @F0 |
| 3 YYYA | 9301FB89@30, C185FC5F@50, A61A98FC@70, 6AC62E04@90 (0E3738BB@10 absent in blend techniques, cbuffer @B0) | @B0 |
| 4 ICtCpA | 9301FB89@30, 36954568@50, 5EFE5C38@70, C185FC5F@90, A61A98FC@B0, 6AC62E04@D0, 40EAE527@F0, 0E3738BB@10 | @110 |

`FootagePostFxDisplace` (28) and `FootagePostFxBinkQuadDirect` (27) have shifted layouts (same semantics, different offsets; Bink also uses 5EFE5C38 / C4E24509 on some passes). Because the stock binder maps by semantic id, bind by semantic, not by USER offset. **Not fed by this function:** all plane semantics for rel 2..4 (+0x30/+0x32/+0x34 are null, see §1.3) and C4E24509. Rel 4 is never selected (§3.2).

## 2. The 448-byte constants record

Published once per drawn layer at 06494B78 (`ecx = 0x1C0`, `rdx = rbp-0x1F0`). Stack layout [R]: `rec+0x40 .. +0x13F` (256 B) is zeroed first (06494388..06494400 and the 06494025 pattern: `ymm` stores at `rsi=rbp-0x1B0`), then partially overwritten. `rec+0x00..0x3F` has no initial zero (always fully stored). Constants below: `L[x]` = layer record at `a2 + 0xE0*i` (= `r13`), `B` = `UiCompositePostBank 0CD4E270 + 0x11E50 * SHIDWORD(0E6B6FEC)` (update-thread bank, 06494374 `movsxd`, 06494414 `lea rsi,[0CD4E270]`). All SSE/AVX arithmetic is **float32 with FMA** (`vfmadd*`); use `f32::mul_add`.

| rec off | size | type | store VA | source / expression | tag |
|---|---|---|---|---|---|
| 0x00 | 16 | f32x4 | 064948C5 | row 0 of a 4x4 matrix `M` (see 2.1) | R (closed form I) |
| 0x10 | 16 | f32x4 | 064948E1 | row 1 of `M` | R |
| 0x20 | 16 | f32x4 | 06494906 | row 2 of `M` | R |
| 0x30 | 16 | f32x4 | 06494913 | row 3 of `M` | R |
| 0x40 | 16 | f32x4 | 06494A14 | see 2.2 (depends on camera record `byte[+0x714]`) | R |
| 0x50 | 16 | f32x4 | 06494A38 (a default `xmm12 = (1,1,1,1)` 064944FA is overwritten) | `L[0x70..0x7F]` tint (copy) | R |
| 0x60 | 16 | f32x4 | 06494927 | `(L[0x30], L[0x34], L[0x40], L[0x44])` = `unpcklpd(qword L[0x30], qword L[0x40])` | R |
| 0x70 | 8 | f32x2 | 06494933 | `qword L[0x10]` = `(L10, L14)` | R |
| 0x78 | 8 | f32x2 | 0649494E (`vmovlps`) | `(0.5 - 0.5*L10 + 0.5*L00,  0.5 - 0.5*L14 - 0.5*L04)`: `fmsub132(L[0x10..], -0.5, -0.5)`, then `fmadd231(L[0x00..], (0.5,-0.5,0,0) @09AADAB0)`; lanes 2,3 not stored | R |
| 0x80..0xDF | 96 | - | never stored | **zero** (from the 256 B zero fill) | R |
| 0xE0 | 16 | f32x4 | 064944A2 | zero (`xmm13`) | R |
| 0xF0 | 16 | f32x4 | 064944AA | `B+0x1D0` (16 B copy) | R |
| 0x100 | 32 | f32x8 | 064944BB | `B+0x1E0` (32 B copy) | R |
| 0x120 | 16 | f32x4 | 064944D4 | `B+0x200` (16 B copy) | R |
| 0x130 | 8 | u64 | 064944E4 | `qword B+0x1A0` | R |
| 0x138 | 8 | f32x2 | 06494A4D (`vmovlps`) | `(1/max(u16(dstview+0x38) >> mip,1), 1/max(u16(dstview+0x3A) >> mip,1))`, `dstview = [a4+8]`, `mip = (byte[a4+0x12]>>1)&0xF` (06494A22..06494A49: `vpsrlw`, `vpmaxuw` with word 1, `vcvtdq2ps`, `vdivps 1.0`) | R |
| 0x140 | 4 | f32 | 06494A64 | `(float)(int32)L[0x98]` (the 8 B `RendererViewportDefaultDepthLanes` store at 064944F2 is overwritten) | R |
| 0x144 | 4 | f32 | 06494AA8 (16 B) | `L[0x64]` (opacity) | R |
| 0x148 | 4 | f32 | same | `1.0 / max(L[0xB0], 0.001f)` (dword 09C7E280 = 0.001) | R |
| 0x14C | 4 | f32 | same | `0.5 - L[0xAC] * (1.0/max(L[0xB0],0.001f))` (`vfnmadd132ss`, 0.5 = 09C7B784) | R |
| 0x150 | 4 | f32 | 06494AA8; overwritten at 06495499 if `L[0xA0] != 0` | default `-1.0` (dword 09C7B0AC); with LUT image: `((float)(int32)L[0xA8] + 0.5) / (float)u16(lutimg+0x3A)` where `lutimg = L[0xA0]` (0649547C..06495499) | R |
| 0x154 | 32 | f32x8 | 06494475 | lanes: `B+0x120, B+0x124, B+0x12C, B+0x134, B+0x138, B+0x128, B+0x148, B+0x140` (shuffle `0x41`,`0x78`, `vpermpd 0xD0`, blends 0x40/0x80/0x03 at 06494438..0649446F) | R |
| 0x174 | 4 | f32 | 06494486 | `B+0x144` | R |
| 0x178 | 8 | u64 | 06494494 | `qword B+0x170` | R |
| 0x180 | 4 | f32 | 06494ACE | `L[0x80]` | R |
| 0x184 | 4 | u32 | 06494ADA | `L[0x84]` | R |
| 0x188 | 4 | u32 | 06494AE5 | `(u8)L[0x88]` | R |
| 0x18C | 4 | u32 | 06494523 (16 B `vmovdqu` at 0x188) | **0** | R |
| 0x190 | 4 | u32 | 06494523 | `g_retailHdrOutputEnable 0E7BBBB4` as 0/1 (movzx at 06494306) | R |
| 0x194 | 4 | u32 | 06494B08 (default `owner[0x50]` from 06494523 is overwritten) | `*(u32*)(a1 + off)`, `m = L[0x60]`: `off = {0x48,0x4C,0x54,0x58}[m-1]` for `m in 1..4` (table `09C8F600`, qwords `48,4C,54,58`), else `0x50` (06494AC9, 06494AE8..06494B00); engine-interned state id from `sub_394CFA0` | R; shader meaning [?] |
| 0x198 | 4 | u32 | 06494B25 | `L[0xD4] != 0 ? *(u32*)(a1+0x48) : *(u32*)(a1+0x54)` (06494B04..06494B23) | R; meaning [?] |
| 0x19C | 4 | f32 | 06494B3C | `L[0xD0]` | R |
| 0x1A0 | 8 | u64 | 06494B2F (the early `0` store 06494380 is overwritten) | `qword L[0xC0]` (displacement vec2; also the technique test, 3.1) | R |
| 0x1A8 | 4 | f32 | 06494528 | `k * L[0xB4]`, `k = a3flag ? 1.0 : (BuildHdrPaperWhiteConstants-static @0B3D2B48) / dword_0CD26110`; static initialised once under guard `0B3D2B50` (06493E47..06493E65, 064954E4..06495519, 062BB920) | R |
| 0x1AC | 4 | u32 | 06494535 | `L[0xD6] != 0 ? g_retailHdrOutputEnable : 0` (064943C0..064943C8) | R |
| 0x1B0 | 4 | u32 | 06494531 | `(HDR == 0 && L[0x90] == 0) ? 1 : 0` (06494311..0649431C) | R |
| 0x1B4..0x1BF | 12 | - | **never stored** | indeterminate stack bytes (stale); the published 448 B includes them | R |

`rec` bytes not written by stock: `0x80..0xDF` (zero by fill) and `0x1B4..0x1BF` (undefined). A port should write 0 there.

### 2.1 Matrix `rec+0x00..0x3F` [R inputs, I closed form]

Inputs (06494538..064948C5, ~330 instructions, packed FMA throughout): `L[0x00..0x0F]` vec4 (x,y used), `L[0x10]`, `L[0x14]` scalars (w,h), `L[0x20]` angle in **degrees**, reference size `W = (float)(int32)0CD4E260`, `H = (float)(int32)0CD4E264`, `1/W`, `1/H`, constants `1.0`, zero lanes `xmm13`, `RendererViewportDefaultDepthLanes 09ABEEE0` = (0.0, 1.0), `09AB2320 = (0,0,0,1)`, `09AB6460 = (0,0,1,0)`, `09AADAB0` (not used here). Sin/cos of the angle is a hand-vectorised range-reduced polynomial: `deg*0.0111111 (09C7AE90)` -> `trunc(x + copysign(0.5,x))` quadrant, `rad = deg*0.0174533 (09C7E294) - q*(pi/2 split 09C7A094, 09C7B528)` then odd/even polynomials with `09C7B52C, 09C7B0B4, 09C7CE18, 09C7A098, 09C7AE70, 09C7E008`, sign/quadrant select with masks `09C7BE20 (-0.0)`, `09C7C770`, `09C7B9AC`, `09AAA150`. The matrix is the 2D quad transform (translate `(L00,L04)`, scale `(L10,L14)`, rotate `L20`, mapped through `1/W, 1/H` into the layer's clip rect) as the fused product of those rows. **Port by transcribing the instruction block 06494538..064948C5 literally (same op order, FMA where stock FMA), or run the block in an emulator to produce vectors.** A closed-form rewrite will not be bit-exact.

### 2.2 `rec+0x40` camera lanes [R]

`idx = *(i32*)(g_retailBootstrapSchedulerThreadRecord 0E6B6F90 + k)`, `k = 0x5C` if `(tls[-0xF0] & 6) || (tls[-0xF0] & 0x20)` else `0x58` (0649495C..0649497D); `rcam = RetailCameraJitterRecordArray 0DCC8350 + 0x730*idx`; `n = f32[rcam+0x6D0]`, `f = f32[rcam+0x6D4]`.

- `byte[rcam+0x714] == 1` (064949AF): `rec+0x40 = ( f32[rcam+0x6F0], f32[rcam+0x6F4], A, B )` with `A = (f/(f-n)) * (-n)`, `B = -(f/(f-n))` (sign flip by xor with `09C7BE20`; 064949C1..064949F3, blend `3` at 06494A0E).
- else (06495450): with `v = vec4[rcam+0x550]`: `rec+0x40 = ( (v1-v0)*0.5, (v2-v3)*0.5, n, f-n )` (`shufps 0xE9/0xEC`, `vsubps`, `vmulps 0.5`, then the same insertps/blend path at 064949E6..06494A14: lane2 = `n`, lane3 = `f-n`).

## 3. Control flow and selectors

### 3.1 Technique byte (`v431`) [R]

| step | VA | rule |
|---|---|---|
| default | 06493FB2 `lea rdx,[a1+0x26]` -> `[rbp-0x310]` | selector = `byte[a1+0x26]` = technique 28 `FootagePostFxDisplace` |
| override | 06494B96..06494BC4 | `if both lanes 0,1 of vec4 L[0xC0] == 0.0` (`cmpeq`, `not`, `test 3`): selector = `byte[a1 + 8 + (i32)L[0x8C]]` (blend technique index, unbounded) |
| result | 06494BD2 `movzx eax,byte [rax]` -> `[rbp-0x300]` | `0xFF` if the hash was not found in the effect (029A17C0 stores -1) |

Selector bytes [R] (029A1860..029A2000): `a1+8+j = index of k_PostFxFootageTechniqueHashes[j] in eff+0x3200` for `j=0..28`; `a1+0x25` = copy of `j=27` (BinkQuadDirect), `a1+0x26` = copy of `j=28` (Displace) (stores 029A18C4/18BE); `a1+0x24` is Displace too (`j=28`).

### 3.2 Relative pass (`v346`, `r9` of BindRenderConfiguration) [R]

Initial (06494BCC): `r14 = 4`, `cmove r14d,[rbp-0x2d4]` when `[rbp-0x268] == 0`. `[rbp-0x268]` is `a3[5]` of §1.3 and is zero-filled and never stored, so the initial value is **`(a3flag & 0xFF) | 2`** (06493FC1..06493FCE) = **2 (a3flag=0) or 3 (a3flag=1)**. Then:

| condition | VA | pass | slots bound |
|---|---|---|---|
| `L[0x90] == 0` (no layer image) | 06494C1A..06494D69 | **0** (Single) | +0x2A <- `v442` (bank frame, 3.3); 064959B0 not called |
| `L[0x90] != 0` and `i32 L[0x9C] != 0` | 06494CF0 | stays 2 or 3 | no +0x2A/+0x2E bind; 064959B0 binds the null/ImOptional slots |
| `L[0x90] != 0` and `L[0x9C] == 0` | 06494CF9..06494D34 | `q>=2 ? 1 : 0`, `q = (img.byte[+0x3E]==3 ? 1 : u16[img+0x3C]) / (img.byte[+0x3E]==2 ? 6 : 1)` | q>=2: +0x2E <- img; else +0x2A <- img |
| pass 4 (ICtCpA) | - | never in this function | - |

### 3.3 Bank frame image `v442` and layer skipping [R]

Per layer (loop head 06493FDC, `i < i32 a2[0x700]`, stride 0xE0):

1. Skip if `0 >= f32 L[0x64]` (06493FE3/FEA) or if no lane of `L[0x70..0x7F]` is `> 0.0` (06493FF9..06494007).
2. `a3flag != 0` (06494048): if `L[0x9C] != 0` and `dword_0CD4CEE0 > 0`, search records `unk_0CD2B490` (stride 0x948) for `dword[+0x4C8] == L[0x9C]`; if found and `rec[+8] != 0` and `byte[rec[+8]+0x200]==1` set `a3[0] = 0x1010101, byte 1` (dead, never read). Then fall to the bank search.
3. `L[0x9C] != 0`: search `RetailUiVideoFrameBankA 0BF14738` (count `0BF14734`) then `...BankB 0BF15940` (count `0BF1593C`), stride 0x90, `dword[+0] == L[0x9C]`. Record `r`: `v442 = (byte[r+0x75] & 0xC) ? 0 : qword[r+0x48]`; if `v442 == 0 && (i8)byte[r+0x77] < 0`: `byte[r+0x78]==0 ? qword 0BF189D0 : (==1 ? qword 0BF189D8 : skip)`. Not found, or `v442 == 0` -> skip layer (06494109/064940DE/0649427D).
4. `L[0x9C] == 0`: draw iff `L[0x90] != 0` (06494109 `LABEL_53`), else skip.

### 3.4 Pre/post draw per layer [R]

- 06494182 `DrawRetailFootageClearRectangle_Candidate(owner, dest a4, src a5)` (6495670), not mapped here.
- 064941E3 `RecordResourceAccessBookkeeping(ctx,0,src view [a5+8], range [a5+0x18], 131)` when `[view+0x12]-1 < RendererResourceRegistryCapacity 0E7BBC50`; sets `ctx[0x12124]=1`.
- Depth (064941F1..06494298): attach `BF1A428 TemporalReconstructionInputReference08` only if `f32 L[0x80] > 0` **and** `max(u16(dstview+0x38)>>mip,1)` and `max(u16(dstview+0x3A)>>mip,1)` equal those of its view; otherwise depth = null. `v437 = (extents match)` is the **bank selector** of the config lookup below.
- 064942D4 `SelectRenderPhaseColorTargets(ctx,1,&a4,1)`, 064942E9 `SelectRenderPhaseDepthTarget(ctx, depth, 1, 0)`, `ctx[0x1222C]=1`, `ctx[0x123B2]|=0x40`, `ctx[0x12124]=1`.
- 06495000..06495087: config record lookup = first row `i` of `a1[0x88..0x90]/9` (9-byte rows, format rows; vector pair at `a1+0x70`, stride 0x10) with `byte[ [[[[a1+0x70] + 16*i] + (v437<<4)] + (technique<<4)] + 8*pass ] + 0x1F] == byte[a4+0x13]`; no match -> 0 (`0252D688 PrepareRetailJobFootageConfigurationMatrices` owns that table: 9 rows x 2 banks x 29 techniques x 5 passes).
- 0649509A `BindRenderConfigurationToContext(eff+0xC68, eff+0xC70, ctx, cfg, technique, pass)`; then ctx cleanup (`ctx+0x121D0=0` with `ctx[0x123B2]|=0x80`; the `ctx+0x123C0` block zero fill 064950F4..06495185); 064951A0 `RendererDrawAuto(ctx,3,0)`; command-ring rollover test 064951A5..06495412; state-diff replay from `ctx+0x12158` (75224); `ctx[0x1222C]` reset.
- Return (064954BE): `[a4+8]` after the loop; identity shortcut returns `L[0x90]` (064955EE) with no draw. Early `a4==0`, `a5==0`, `count<=0` return 0.

### 3.5 Entry paths [R]

- 06493D7B/D87/D98: `a5(r8) == 0`, `a4(rcx) == 0` or `count==0` -> return 0.
- **Identity shortcut** (06493DA3..06493DD6, 06495534..0649565D): `count==1`, `u16[a2+0x704] in {2,4,8,32,64,0x100,0x200}` and layer 0: `L[0x00],L[0x04]==0`, `L[0x10],L[0x14]==1.0`, `L[0x30],L[0x34]==1.0`, `L[0x40],L[0x44]==0`, `L[0x20]==0`, `byte L[0x50]==0`, `u32 L[0x8C] <= 1`, `L[0x64]==1.0`, `L[0x70..0x7C]==1.0` all lanes, `L[0x90] != 0` with `byte[+0x3E]==3 || u16[+0x3C]==1`, `i32 L[0xA8]==-1`, `L[0xAC]==0.5`, `L[0xB0]==1.0`. If all hold: **no draw**, returns the layer image `L[0x90]`.
- `a6(r9) != 0` (06493E73): one up-front `SelectRenderPhaseColorTargets(ctx,1,&a4,1)`, `SelectRenderPhaseDepthTarget(ctx,0,1,0)`, `PrepareSelectedRenderTargets(ctx,255,0,0)` (06493EE9) with `ctx[0x1222C]=1`, then reset. `RecordPostFxCompositeLayers` passes a non-null stack pointer here.
- `a3flag` (`bl`) effects: constant `rec+0x1A8` scale (2), bank search (3.3), pass 2/3 (3.2).
- The 29-technique selector bytes are produced by `029A17C0` at init; `InitializeStockRetailPostFxFootageOwner` is called again from `03E8D5D0` (`a1+4720`).

### 3.6 `RecordPostFxCompositeLayers 064939E0` [R]

`RecordPostFxComposite(owner = 0C31D4A0+4720, layers, a3=1, a4 = a1[4875+k], a5 = layers-fn a4, a6 = &16B-zero stack buf (non-null), a7 = 0)`; result stored in `a1[4879+k]`; after each call (k=0,1) `RecordResourceAccessBookkeeping(ctx,0,[a1[4875+k]+8], range, 131)`. `a2==1` -> layers `a3+31488` (k=0) then `a3+33296` (k=1, only if its count `>0`); `a2!=1` -> `a3+35104` (k=2). A layer set is processed only if `i32[set+0x700] > 0`. Layer set struct = 0x710 bytes (0x700 = 8 layers x 0xE0, `+0x700` count, `+0x704` u16 kind code).

## 4. Layer record field map (`L`, stride 0xE0) [R, names I]

0x00 vec4 pos (x,y used); 0x10/0x14 size (w,h); 0x20 angle deg; 0x30/0x34 and 0x40/0x44 uv rect; 0x50 byte flag; 0x60 u32 blend-state mode 1..4; 0x64 opacity; 0x70 vec4 tint; 0x80 depth gate f32; 0x84 u32; 0x88 byte; 0x8C i32 blend technique index; 0x90 image ptr; 0x98 i32; 0x9C i32 UI-video bank id; 0xA0 LUT image ptr; 0xA8 i32 LUT row; 0xAC/0xB0 f32 LUT scale/offset; 0xB4 f32 HDR gain; 0xC0 vec2 displacement (technique test); 0xD0 f32; 0xD4/0xD5/0xD6 bytes (blend id pick, aux-image pick, HDR flag).

## 5. Open items

- [?] Shader-side meaning of `rec+0x194/0x198` (interned state ids): a port must produce equivalent ids or a native enum; do not assume the stock numbers are stable across boots.
- [?] Closed form of the matrix `rec+0x00..0x3F` (2.1).
- [?] Who writes `owner+0x40` (3D LUT slot), and what fills `a1[14..18]` (`+0x70..+0x98`, the config pointer table) besides `0252D688`.
- [?] The real consumer of `PS_Composite*` (AB5 §3): not this function.
- [?] Meaning/lifetime of `DrawRetailFootageClearRectangle_Candidate` output for the first layer.
- AB5/AH should replace "06493D50 = postfx PS_Composite" with "postfx_footage blend composite"; AH step 4.A (`RecordPostFxComposite` at 018E5536/018E5C19) therefore draws `PS_PostFXFootage_*`.
