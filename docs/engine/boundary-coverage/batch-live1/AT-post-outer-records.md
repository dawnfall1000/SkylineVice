# AT — post chain outer records (`03837D00`): 96 B / 1392 B records and staging/scene tuples

[R] read from the retail ELF (`_decomp/ps5-retail/eboot.elf`, VA→file `+0x4000`), `diagnosis/data/elf/outer.asm`, `target/pseudoc`, or the mounted SPIR-V (`target/shader-cache/r380/out/spv`). [I] inference. Static only: no boot, no runtime values, no code or IDA change.
Notation: `R96 = rsp+320`, `R1392 = rsp+380` (rec offsets are `rsp − 0x380`, so the 96 B record is rec `−0x60..−0x01` and `0x320`.. is its own base). `V = [rsp+18] = r13 = 0CD4E270 + 0x11E50·i32[0E6B6FEC]` (frame settings row; `B` in AO1). `S` = staging tuple `rsp+280` `(A,B,C,D,E,F,G)`, scene tuple `rsp+2E0` same layout. `P(T)=(D,E,F,A,B,C,0)`. Outer rsp is fixed; any `[rsp+x]` below that sits after a `sub rsp`/`push` was re-based (see "Pitfalls").

## 0. Consumer calls (all bind the same two blocks)

| Seq | Call VA | Callee / ABI | rel | args [R] |
|---|---|---|---|---|
| 177 | `03853463` | `012DE6D0(rdi=R1392, rsi=R96, rdx=D=[rsp+298], rcx=[cur(S)+8], r8d=0x1D, r9=cfg [0B3D1520] ?: [0B3D1528])` | 29 | `0385344D/55/5D`; `cur(S)=[2B0]?:[280]` |
| 193 | `038563E1` | `012DE6D0(R1392,R96, rdx=rbx=[rsp+100] selected, rcx=[[0BF0F0F0]+8], r8d=0x1A, r9=[0B3D16E0])` | 26 | `038563B6..E1` |
| 194 | `0385674F` | **direct** `0197AF70(rdi=R1392,rsi=R96, rdx=[0BF0E708], rcx=[0B3D1518], r8d=[0A91CCDA], r9d=0x19, xmm0=0, xmm1=(f(u32[0D6FF360])/f(u32[0C042D18]), f(u32[0D6FF364])/f(u32[0CD74850])), xmm2=(-1,1)@09AAAF20, xmm3=(1,-1)@09ABD7E0)` | 25 (`038566E2 mov r9d,0x19`; AB6's "26" is wrong) | `0385643F..6453` loads `edi=C042D18,r15d=CD74850,r12d=D6FF360,r13d=D6FF364`; `[rsp+60]=edi` at `03856475` |
| 195a | `0385681B` (from `03856080` and from `03856815`) | `012DE6D0(R1392,R96, rdx=[rsp+100] (03856078) or rbx (03856812), rcx=[cur(S)+8] (0385606B) or [[0BF0F0F0]+8] (038567F7), r8d=ebx∈{25,32} (03856064) or 0x19 (03856815), r9=[0B3D1540+16·rel] or [0B3D16D0])` | 25 / 32 | `03856054/5C`, `038567FB..` |
| 195b | `038568E4` | `012DE6D0(R1392,R96, rdx=[0BF0F0F0], rcx=[cur(S)+8], r8d=0x19, r9=[0B3D1518])` | 25 | `038568B8..E0` |

[R] `012DE6D0` itself stores `(1/w,1/h,0,0)` to `R96+0x40` (`012DE721 vmovdqu [r12+0x40]`, `w,h = u16[rcx+0x38], u16[rcx+0x3A]`, upper qword zeroed by `vmovq`) and calls `012DE850 → 0197AF70` (`012DE953`) with a8=a9=null ⇒ offset `(0,0)`, scale `(1,1)`. `0197AF70` publishes the records only if `[0BF0E700]==2` (`0197AFE0`: `67716450` ← 96 B, `4EE7C63F` ← 1392 B, `0197B05B` / `0197B103` transient publish; otherwise `PublishTransientConstantBySemanticHash`). Consumer bytes are the published copies.

## 1. 96 B record at `rsp+320` (semantic `67716450`)

| Rec byte range | Last writer before every consumer above | Value [R] | Read by shader |
|---|---|---|---|
| `+0x00..0x07` | `0197AFAD vmovups [rsi], ymm0` (inside the consumer call; earlier bytes are the `03838844` zero fill) | `B−A` = `xmm3−xmm2` = `(1,-1)−(-1,1)` = **(2,−2)** | VS 1824 (rel29) dwords 0,1; VS 1820 (rel25/26), VS 1823 (rel32) dwords 0,1 |
| `+0x08..0x0F` | same store | `A` = `xmm2` = **(−1,1)** (`09AAAF20`) | VS dwords 2,3 |
| `+0x10..0x17` | same store | `scale−offset` = `xmm1−xmm0` | VS dwords 4,5. 177/193/195: `(1,1)−(0,0)` = **(1,1)**; **194**: `(1,1)`→ replaced by ratio `(D6FF360/C042D18, D6FF364/CD74850)` (xmm0=0) |
| `+0x18..0x1F` | same store | `offset` = `xmm0` = **(0,0)** (a8 null; 194: xmm0 zeroed `0385674B`) | VS dwords 6,7 |
| `+0x20..0x2F` | `0197AFB1 vmovups [rsi+0x20], xmm1` | `vbroadcastss 1.0` (cell `0197AFA4`→`InitialAuxiliaryClearOne`) = **(1,1,1,1)** | VS 1824 reads only `+0x20,+0x24` (dwords 8,9); VS 1820/1823 read none |
| `+0x30..0x3F` | `03838844` (ymm zero) only | **0** (no other writer in the outer reaches `+0x30`) | none |
| `+0x40..0x4F` | **177/195a(S)/195b**: `012DE721` (`1/u16[S.backing+0x38]`, `1/u16[+0x3A]`, 0, 0). **193 / 195a(alt)**: same store with `[[0BF0F0F0]+8]`. **194**: caller `03856525 vmovdqu [rsp+0x360]` (same expression, backing = `cur(S)+8`, `03856514..21`). Earlier phases wrote `(1/w,1/h,w,h)` here (`038495B1`, `03849B02`, `0384D5B7`); all superseded before 177. | `(1/w, 1/h, 0, 0)` | **none** of VS 1820/1823/1824, PS 1913/1914/1917 (PS 1920 reads only `4EE7C63F`) |
| `+0x50..0x57` | `03838844` | 0 | none |
| `+0x58..0x5B` | `0197AFB6 mov dword [rsi+0x58], 0x3F800000` | 1.0 | none |
| `+0x5C..0x5F` | `03838844` | 0 | none |

[I] Consequence: the only bytes any rel25/26/29/32 stage reads from this record are `+0x00..0x27`; PS 1917/1913/1914 read **no** byte of it. Method: SPIR-V `OpAccessChain` on the storage-buffer variable (`VS-1824` var 100: byte offsets 0..0x23; `VS-1820/1823` var 97: 0..0x1F), constant byte offsets `>>2`.

## 2. 1392 B record at `rsp+380` (semantic `4EE7C63F`)

[R] Zeroed whole: `03838829 call 08F67830 (memset rdi=rbx=rsp+380, esi=0, edx=0x570)` (`lea rbx` at `03838821`). Writers in outer code order. "Last" = last in ELF order that is on the straight path to `03853463`; alternates are flagged. Unread = no byte of the range is read by PS 1917 (rel29), PS 1913/1914 (none), PS 1920 (rel32 reads only `+0x18C`).

| Rec range (rsp) | Writer VA(s) | Value / source | PS reads |
|---|---|---|---|
| `0x000–0x00F` (380) | `03848119 vmovups`; again `03849487` | `(f32[cam+0x6F0], f32[cam+0x6F4], −n·f/(f−n), −f/(f−n))`, `n=[cam+0x6D0]`, `f=[cam+0x6D4]`, `cam=0DCC8350 + 0x730·i32[row]`; only when `byte[cam+0x714]==1` (else alt lanes `03849DB9`) | none |
| `0x010–0x01F` (390) | `03849487→038494A1` | `(([cam+0x708]+[cam+0x6F8]).xy duplicated)` (`vaddps`,`vshufps 0x50`) | none |
| `0x020–0x3F` (3A0..3BF) | `03838A89 [3A0]`, `03838AC4 [3A4]`, `03838AD5 [3A8]`, `03838A92 [3AC]=0`, `03838B66 [3B0] 16 B` | f32 scalars from `[r12+0x26C/0x274]` and fixed constants; `[3B0]` = `((w_ext/…)` extents ratio vector (`vdivps`) from the output-wrapper extents | none |
| `0x040–0x047` (3C0,3C4) | `038496A2/AB` | `f32[V+0x113F0]`, const | none |
| `0x050,0x054` (3D0,3D4) | `03847ECD/D6` | `f32[r13+0x14C]`,`[r13+0x150]` if `[rsp+A0]≠0` else 0 | none |
| `0x060–0x06F` (3E0..3EC) | `0384A751/5A/6C/75` or `0384A7BB/C4/D6/DF` (two arms of one compare) | low 32 bits of `[rsp+30]`, `[rsp+90]` (EntityMask return), `[rsp+50]` (`0CD4E250`), `[rsp+D0]` (footage aux) – pointer/flag bits, not floats | none |
| **`0x070–0x07F`** (3F0) | **`038532ED`** (K arm, last); earlier `03849842` | see §2.1 | **PS 1917 dwords 28–31** |
| **`0x080–0x083`** (400) | **`03853304`**; earlier `03849859` | see §2.1 | **PS 1917 dword 32** |
| **`0x084–0x093`** (404) | **`03853335`**; earlier `03849895` | see §2.1 | **PS 1917 dwords 33–36** |
| **`0x094–0x09B`** (414) | **`0385335D`**; earlier `038498B7` | see §2.1 | **PS 1917 dwords 37–38** |
| **`0x09C–0x09F`** (41C) | **`03853366`**; earlier `038498C5` | see §2.1 | **PS 1917 dword 39** |
| `0x0A0–0x17F` | zero (memset) | – | none |
| `0x180–0x1BF` (500) | `064B0760 SelectPostFxHdrOutputParameters` at `03838B6F` (rdi=r14=`rsp+500`, `03838982`) and again `038493D1` (`0384926D lea r14,[rsp+500]`) – the later call is the last | writes `+0x00/04/08`, `+0x0C` (=`0x3B808081`≈1/255 non-HDR, `064B0833`; `0` HDR arm `064B091D`), `+0x10/14/18`, `+0x20/24/28/2C`, `+0x30..3F`, `+0x38` | **PS 1920 (rel32) dword at rec `+0x18C` only**; PS 1917/1913/1914 none |
| `0x1C0–0x20F` | zero | – | none |
| **`0x210–0x24F`** (590) | **`062BB670` at `038531F1`** (rsi=`lea rsp+590` `038531E6`, rdx=`rbx=V+0x19E0` `03853170`); earlier `03849905` (rdx=`V+0x19A0`) | see §2.2 | **PS 1917 dwords 132–147 (except +0x34)** |
| `0x250–0x28F` (5D0) | `062BB670` at `03849917` (rsi=r15=`rsp+5D0`, `03849080`); earlier `03847EF8` (seq 91) | same layout as §2.2, input `r13+0x1AA0` | none |
| `0x290–0x323` (610) | `064B0080 PreparePostFxFrameConstants` at `0384991F` (rsi=`rsp+610`); earlier `03847EDF` (seq 90), `03848385` writes `rsp+D90` instead | 0x94 B CPU scalars/vectors (AO1) | none |
| `0x330–0x34F` (6B0..6CC) | `0384994F/58/61/6C` | `V+0x3C0..0x3DF` (vec4,vec2,float,`cvttss2si(V+0x3DC)`) | none |
| `0x350,0x354` (6D0,6D4) | `0384D63D`, `0384D646` | `f32` expression from `[rsp+6B0/6B4]`, int | none |
| `0x360` (6E0), `0x4F0` (870), `0x530` (8B0) | **callee** `012DDEE0` (`03843731`/`03846268`/`038479C1` pass `rdi=rsp+6E0,rsi=rsp+870,rdx=rsp+8B0`) | by-reference outputs (`*rsi=0`, qwords at `+0x14/1C/2C`, dword `+0x38`) | none |
| `0x3C0` (740), `0x3C4–0x3D3` (744) | `0384912E mov [rsp+740], edx`; `03849341 vmovups [rsp+744]` | `edx = cmove(byte[0B3CF8F9], 0)`; `vpermilps([rsp+50],0xC9)` = permuted `0CD4E250` bits | none |
| `0x450–0x467` (7D0,7E0) | `038498D2`, `038498F7` | `V+0x00..0x17` copy | none |
| `0x480–0x49F` (800..81C) | `0384A84E/69/72` and, if `byte[V+0x2060]==1 && byte[[0C31D4A8]+4]==1`, `0384A899/A1` | `V+0x2070..` 16 B, `V+0x2080/0x2090` 8+8 B, 0 | none |
| `0x4A0–0x4EF` (820..86F) | `038388AA/A2/9A/B2` (first fill); again `03849341..5C`; again `0384972B/34/3D/46` (last) | camera row `0CD4E270 + 0x11E50·i32[0E6B6FEC]`: `+0x1D0`→`+0x4A0` (32 B), `+0x1F0`→`+0x4C0` (32 B), `+0x1A0`→`+0x4E0` (8 B), `+0x4E8 = 0` | none |
| `0x500–0x56F` | zero (memset) | – | none |

### 2.1 Inline stores `038531F6–03853366` (last writer of `+0x70..0x9F`, K arm) [R]

Registers: `V = r13`, `HDR = u32[0E7BBBB4]`, `E = u32[0CD260B8]`, `t = f32[V+0x1BB4]·0.025·f32[V+0x1BA8]` (`0.025` = `09C7AEA0`), `frac = t − trunc(t)`.
| Rec | Store | Value |
|---|---|---|
| `+0x70` | `[3F0] lane0` | `frac·0.999 + 0.001` (`09C7C2A8`, `09C7E280`) |
| `+0x74` | lane1 | `1.0` (`insertps 0x10` of `09C7A2DC`) |
| `+0x78` | lane2 | `byte[V+0x1BAC]≠0 ? f32[V+0x1BA4] : −4.0` (`09C79E64`) |
| `+0x7C` | lane3 | `f32[V+0x1BA0]` |
| `+0x80` | `[400]` | `k·f32[V+0x1BB0]`, `k = (byte[HDR]==0) ? 1.0 : (byte[V+0x1BBB]≠0 ? 0.5 : ((byte[V+0x1BBC]&1) ? 0.5 : 0.05))` |
| `+0x84` | `[404]` lane0 | `(u32[V+0x1BB8]&1) ? 1.0 : 0.0` |
| `+0x88` | lane1 | `(HDR&1) ? 1.0 : 0.0` |
| `+0x8C` | lane2 | `(byte[V+0x1BBA]&1) ? 0.0 : 1.0` |
| `+0x90` | lane3 | `(u32[V+0x1BAC]&1) ? 1.0 : 0.0` |
| `+0x94` | `[414]` lane0 | `(HDR&1) ? float(E) : 1.0` (`vcvtsi2ss` of the 32-bit zero-extended `0CD260B8`) |
| `+0x98` | lane1 | `(byte[V+0x1BBB]&1) ? 1.0 : 0.0` |
| `+0x9C` | `[41C]` | `(byte[V+0x1BBC]&1) ? 1.0 : 0.0` |

(The `03849842..038498C5` block is the same expression with `r14=V`, `eax/ecx/edx` loaded from the same cells, stored before `03849905`; superseded under K. Without K, 177 does not run.) Vector constants: `09AB6460=(0,0,1,0)`, `09ABBD40=(1,1,0,1)`, `09ABEEE0=(0,1,0,0)`.

### 2.2 `062BB670(rdi=slot cell, rsi=rec+0x210, rdx=in=V+0x19E0)` stores (`062BB76C..7F8`) [R]

| Rec | Store VA | Value (in = input row) |
|---|---|---|
| `+0x210` | `062BB76C` | `(in.f32[0], in.f32[4], 2/max(in.f32[0x20],c), 2/max(in.f32[0x24],c))` (`vrcpps` + Newton, doubled) |
| `+0x220..0x22B` | `062BB781`, `062BB787` | `(in.u8[0x34]/255.., in.u8[0x35]·.., in.u8[0x36]·..)` (`vpmovzxbd`·`09C7CBC8`) |
| `+0x22C` | `062BB7C8` | `in.f32[0x30]` |
| `+0x230` | `062BB7CE` | `cos(in.f32[0x1C]·09C7E294)` |
| `+0x234` | `062BB7D4` | `−sin(...)` |
| `+0x238` | `062BB7DA` | `sin(...)` |
| `+0x23C` | `062BB7E0` | `cos(...)` |
| `+0x240` | `062BB7E6` | `(max(min(in[0x10],in[0x14]), c))²` |
| `+0x244` | `062BB7EC` | `max(in[0x14]² − (+0x240), c)` (**not read** by PS) |
| `+0x248` | `062BB7F2` | `0`, or when `byte[slot+2]==1 && HDR enable==1`: `B3D2B48·09C7D2C8/0CD26110` |
| `+0x24C` | `062BB7F8` | `c / max(+0x244 value)` |
| side effect | `062BB840..869` | if `u16[slot]≠0`: binds easing image `[0D8270F0+0x208+8·i32(in+0x18)] ?: [0E769EE8]` `+0x28` to texture slot, clears `ctx+0x6200+2·(h>>2)` |

### 2.3 Bytes the consuming shaders read (SPIR-V `OpAccessChain` on the 1392 B buffer; byte offsets = const `>>2` words)

| Stage | rel | buffer | Read byte ranges |
|---|---|---|---|
| **PS 1917** (`PS_LateComposite` 09847184525cb347) | 29 | `USER[2][0x68]` = `4EE7C63F` (27 loads) | `0x70–0x8F` (8 dwords), `0x90–0x9F` (4), `0x210–0x21F` (4), `0x220–0x22B` (3), `0x22C`, `0x230–0x23F` (4), `0x240`, `0x248`, `0x24C` |
| PS 1913 / 1914 | 25 / 26 | no buffer | none |
| PS 1920 (`PS_CopyDithering`) | 32 | `USER[2][0x28]` | `0x18C` only (set by `064B0760`: `+0x0C`) |
| VS 1824 / 1820 / 1823 | 29 / 25,26 / 32 | `67716450` only | 96 B record `+0x00..0x27` / `+0x00..0x1F` / `+0x00..0x1F` |

[R] VS 1824 does **not** bind `4EE7C63F`; PS 1917 does **not** bind `67716450` (stage contract rows). `67716450` is `USER[2]+0x60`, `4EE7C63F` is `USER[2]+0x68` for rel 29.

### 2.4 Net effect on 177 [I]
Everything seq 177's PS needs from the 1392 B record is produced by two writers that run just before it under `K`: `062BB670@038531F1` (`0x210..0x24F`) and the inline stores `038532ED–03853366` (`0x70..0x9F`). All other 1392-record writers are dead for 177's shaders. Nothing between `03853463` and `038568E4` writes the 1392 record again (no outer store hits `rsp+380..8EF` after `03853366`); the consumers only rewrite the 96 B record (`0197AFAD/B1/B6`, `012DE721`, `03856525`).

## 3. Staging tuple `S = rsp+280` (A=280, B=288, C=290, D=298, E=2A0, F=2A8, G=2B0)

### 3.1 Seed (`0384C289..0384C3DE`) [R]
| Step | VA | Store |
|---|---|---|
| select `D` (normal) | `0384C2A4..2B5` | `rdi = [[0E7BBB58] + 8·u32[0E7BB968]]`; `[rsp+160] = [[0E7BBB60] + 8·idx]`; `[rsp+30] = (backing(rsp160)==backing(rdi))` |
| select `D` (override) | `0384C289 cmp byte[0E7BBBB4],1 → 038584D7`; `038584D7 cmp byte[0E384158],1`; `0A3E9DB8` weak; `03858509 cmp qword fs:[−0x418],0` → `03858517 lea rax,[0BF1A5B0]` → `0384C2B5` | `rdi = [0BF1A5B0]` (HDR/transient/TLS override) |
| tuple store | `0384C305` | `A = [rsp+50]` (=`[0CD4E250]` saved at `0384AE3A/4D`) |
|  | `0384C30D` | `B,C = 0` |
|  | `0384C316` | `D = rdi` |
|  | `0384C31E` | `E,F = 0` |
|  | `0384C327` | `G = 0` |
| resize (u32`[0D6FABB0/B4]`≠`[0CD4E260/64]`, `0384C333..341`) | `0384C367/6B/6F/73` | `B = [0BF1A620]` (`rcx−0x20`), `D = [0CD26080]` (`rcx−0x10`), `E = [0BF0F210]` (`rcx−8`), `F,G = 0` (`vmovups [rcx]`), `r14b=1` |
| stable id | `0384C37E` | `[rsp+100] = rdi` preserves the original D selected at `0384C316`, even when resize has replaced the tuple's D |
| G | `0384C3AB` | `G = r12 = [rsp+A0]` from the `[0CD4E250]` save at `03849114` on both direct and cold (`03858139/3E → 0384C3A3`) arms |
| resize flag | `0384C3C8/3DE` | `[rsp+A0] = r14b & (u32[0B3D2130]==1)` |

[R] In the retail ELF control-flow graph, `03849114` dominates both
`0384C3AB` and the PO-25 row 170 call at `03852F7F`. It overwrites the
earlier `[0B3CF8B0]` save at `0384860F`. G and A sample `[0CD4E250]`
at **different times**. At the seed, `cur(S) = G ?: A`. The resize flag
then reuses `[rsp+A0]`. The dominance result says nothing about which
rotations in §3.2 execute before row 170.

The native [seed](../../../../crates/skylinevice-arena-host/src/post/native_post/staging_seed.rs)
keeps the [scene tail](../../../../crates/skylinevice-arena-host/src/post/native_post/scene_tail.rs)
leases from rows 101 and 113 separate. Resize checks the scene companion B
and [display suffix D/E](../../../../crates/skylinevice-arena-host/src/post/native_post/staging_suffix.rs)
independently. See [AU](AU-post-outer-records-native.md#integrated-staging-path)
for the partial publication rules. This is static and source evidence only.

### 3.2 Rotation / mutation sites (`P` = `(D,E,F,A,B,C,0)`)
| Site (VA) | PO / seq | Kind | Note |
|---|---|---|---|
| `0384C9FB..CA3F` | PO-21 (after seq 125, before 126 `0384CA62`) | direct P | gated by `byte[ctx+0x1222C]` reset at `0384C9F2` |
| `0384D044` (arg `lea r13,[rsp+280]` `0384CFE6`) | PO-21 seq 131 | by-ref `062B3420` mode 1, raw layers | callee may rotate |
| `0384D853..D897` | PO-21 seq 135 (before turbulent `0384D8CC`) | direct P | |
| `0384D8CC` (arg `lea rdi,[rsp+280]` `0384D8BB`) | PO-21 seq 136 | by-ref `062BA480`; rotates inside only on drawing arm | |
| `0384D908..D94C` | PO-21 seq 137 (after mosaic `0384D903`) | direct P | |
| `03851BA6..BEA` | PO-23 seq 158 (after `03851B81 062B6420`) | direct P | |
| `038524CD..0385254C` | PO-23 seq 159 | **sight override**: rotation written in place but `G = r13` (`0385254C`, `r13 = [rsp+278] ?: [rsp+248]`, `03850CAF/BC` – sight-owned tuple) | never replace with `P(S)` |
| `038526CB` (arg `lea rdx,[rsp+280]` `038526B4`) | PO-23/24 | `062A0E40` BlurCopy reads S as source; no publish into S | |
| `03852917..295B` | PO-24 seq 163 | direct P | |
| `03852F7F` (arg `lea rdi,[rsp+280]` `03852F38`) | PO-25 seq 170 | by-ref `062B3420` (mode 2) | |
| `03853468..34AC` | PO-25 seq 177 | direct P (after `03853463`) | |
| `038534E4` (arg `038534D8`) | PO-25 seq 178 | by-ref `062BA480` | |
| `03853572..35B6` | PO-25 seq 180 | direct P (after `0385356D`) | only if mosaic enabled |
| (reads only, no write) `038533AD`, `03853434`, `038555F3..`, `03855F61`, `0385603A`, `03856253`, `0385684A..`, `038568A5` | PO-25/26/27 | `cur(S)=[2B0]?:[280]` | 193/194/195 sample/copy `cur(S)` |

[R] No PO-01..PO-12 write to S (S is created at `0384C305`, after PO-20 seq 122). No write after `03853572` (all later reads are consumers). PO-26/27 never rotate S.

## 4. Scene tuple `rsp+2E0` (A=2E0, B=2E8, C=2F0, D=2F8, E=300, F=308, G=310)

| Site (VA) | PO / seq | Kind / stores |
|---|---|---|
| `038389F4/FC`, `03838A04/0C`, `03838A14`, `03838A20` | pre-PO-04 (after seq 8, before 9) | **seed**: `A=[0BF1A3A0]`, `B=[0BF1A3A8]`, `C=0`, `D=[0BF0F148]`, `E=[0BF0F150]`, `F,G=0` (`vmovups [308]=0`) |
| `03839A63` | PO-06 (`sub_13397C0`) | `rcx=rsp+2E0` stored to `[r14+0x1C0]` (by-ref context field) [I] mutation not shown |
| `0383BC0C` | PO-07 | `[rsp+14C0]=rsp+2E0` arg record [I] |
| `0384074A`, `038407B7` | PO-10 seq 54/56 | by-ref `062B3420` |
| `03840EE8` | PO-11 seq 61 | `[rsp+14C0]=rsp+2E0` for DOF recorder [I] |
| `03841647..0384168B` | PO-12 | direct P (`D`,`C`.. rotate) |
| `03842D6D`, `03842D76` | PO-13 after seq 67 (`062BB350` TAA2) | **bulk assign**: `[2F8..317]=[rsp+9D8..9F7]`, `[2E0..2FF]=[rsp+9C0..9DF]` (TAA2 resolve tuple) |
| `03845865..038458B6` and `038458D4..03845918` | PO-13 seq 72 | two direct P (second one is also P, both `310=0`) |
| `03858B7A..03858BBE` | PO-28 seq 211 (cold, from `0384D1E5/D31F`) | direct P |
| `03858C48`→`03858C7F`, `03859A07`→`03859A27` | PO-28 seq 212 / 214 | by-ref raw0 `062A1300` (late blur) |
| reads (G?:A as `[310]?:[2E0]`) | `0384116E`, `038420B4`, `0384350E`, `03846181`, `03846290`, `03847B8F`, `03847F77/FB4`, `03848300`, `038483AB`, `038494B1`, `0384952E/51`, `03849A7F/AA2/B22`, `0384BC26`, `03858C97`, `03858D14` | consumers only |

## 5. Pitfalls and open items
- [R] Several `lea reg,[rsp+X]` in the outer follow `sub rsp,0x10` / pushes (stack-argument calls, e.g. `03847A0A..A8D`, `0384D7B5`, `0384AD0A`): the displayed offset is the outer offset **+ delta**. Those three sites call `012DE850` with `r8d=0x16/0x17/0x18/0x1B` and bind R1392/R96 at outer `+380/+320` (not seq 177's consumers). `0384ACF4` passes `a8=V+0x3F4`, `a9=V+0x3FC` as stack args (non-null offset/scale), unlike the five requested calls.
- [I] `rec+0x4A0..` rewrites at `03849341` vs `0384972B`: both write the same camera row; which executes last is CFG-dependent (neither is read by rel 29).
- [I] Whether `0197AF70`'s publish ran (`BF0E700==2`) is a runtime fact; static analysis gives only the byte contents above.
- [I] `+0x20..0x3F`, `0x180..0x1BF`, `0x290..0x323` field meanings beyond the cited stores are not recovered here (not read by the rel-25/26/29/32 shaders).
