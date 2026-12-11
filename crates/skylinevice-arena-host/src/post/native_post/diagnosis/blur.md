# Original-ELF blur contract

Authority: original ELF `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`, decoded in `data/elf/blur{,-cfg.tsv,.asm}` (file names with a suffix, not a literal brace path). `data/blur-configs.tsv` maps **configuration index** to constructor hash, catalogue selector and relative0 stages. The bulk pseudo-C omits the general kernel branch and misnumbers its switch. It is not authority for this function.

## Arguments and publication

`062A1300(owner, rawTechnique, &S, depth, pyramidBank, params, configFamily, accumulation)` uses SysV integer registers RDI, RSI, RDX, RCX, R8, R9, then two stack arguments. S has seven qwords `(A,B,C,D,E,F,G)`. There is no eighth initialized qword. Select wrapper `src=G?:A`; sample `sample(G) ?: C ?: sample(A)`. C is a sampled-view override, not a wrapper. D is the next colour destination; E/F are its companion/sample identities. Each actual P publication is `(D,E,F,A,B,C,0)`.

Do **not** apply P once per shader, once per enabled filter or by parity. The following publications occur only after the named successful draw. A native failed draw cannot publish its output; preserve earlier completed events and retained submission leases. Preflight a branch's shader/resources before committing its event sequence, or return an explicit partial-recording result for the frame transaction to abort without reusing recorded upload storage.

Common shader inputs: source CA9160AC; easing EA2C7FD4; optional mask params+A8 (0E3738BB), entity/depth input params+B0 (B91F838F); temporal reference97539DDB; owner constant0C22B4DD (160B). Owner field→semantic registration is constructor03944BD0. Only bind inputs actually read by the selected stage; the complete side record is not a liveness proof. Configuration selection in062A0980 depends on destination format, configFamily, depth boolean and original selector byte at owner+12+8*config. It draws three vertices at first0. Preserve actual fixed state/format selection; do not make a new hardcoded fullscreen pipeline.

## Raw dispatch

The second jump table at09D2EF8C is indexed by **raw RSI**, restored to EBX at062A1A04, without decrement. Targets0..4 are062A21D7/23D1/22E3/23BA/22C3. There is also a first scalar-setup jump table at09D2EF78. Config ordinal and selector ordinal are not this dispatch index.

Let `v=params.u8(+40)` (keep raw byte: some arithmetic is not boolean), `mask=params.ptr(+A8)`, `entityKind=params.u32(+A4)`, `kernel=params.u32(+10)`, `pre=params.u8(+80)&1`. The qword at+10 has separate upper-dword flags at+14. `params.u8(+E2)` is a raw copy/tonemap selector; do not conflate it with output HDR.

| raw RSI | Draw sequence | P publications |
|---|---|---|
|1 directional|If pre: config9 into D, P, rebind source. Final config8 if mask!=0, else7 if v&1, else1; into current D.|one per actual draw|
|2 radial|If pre: config10 into D, P, rebind source. Final config `2+9*v`, into current D (raw byte arithmetic).|one per actual draw|
|3 circular|config46 if mask!=0 else3, into D.|one|
|4 sharpen|config47 into D.|one|
|0 general|If pre: config14 if mask!=0 else `(12 OR v)`, into D; P; rebind source. Then kernel-specific path below.|prepass P plus rules below|

Raw values outside0..4 are not an ordinary default fallback: the original indirect tables do not establish safe admission. Restrict the typed producer to the recovered enum rather than silently remapping invalid raw input.

## Raw0 main branch (062A25C0 onward)

### Separable kernels

- Kernels1,3,4,5,7 use the branch selected by bitset0xBA, tested only for kernel<=8.
- If mask!=0: horizontal config34/vertical35, except entityKind==4 selects36/37.
- Without mask: normally configs `30+2*v` / `31+2*v`; kernel5 with `(v&1)==0` instead38/39, and selects the original alternative blend state; this RGBA path passes configFamily1 to both draws, not2. That blend-word change is not restored by the separable path (the pyramid path restores at062A36A8).
- Kernel3 draws **horizontal only**, into D, no P (062A2805→2954).
- Kernel4 draws **vertical only**, into D, no P (062A27F4→2931→2954).
- Kernels1,5,7 draw horizontal into D, P, rebind newly current source, vertical into new D, P (062A2879/2BA1).
- Without mask and without vignette, the native numeric tap/weight upload must reproduce062A2711..27D6 using owner+1D0 weight bank and owner+1D8 index table. Kernel-size cap tables:09C921A0 for kernel1..8,09DCA888 for raw1..4. Numeric data in `data/elf/literal-data.json`; it is not a descriptor heap.

Kernels2,8 use bitset0x104: horizontal40/vertical41 without mask; with mask42/43 or44/45 when entityKind==4. Horizontal uses configFamily1/depth=false, draws D and P (062A266E); rebind source, vertical configFamily2/depth=false draws new D and P (062A2C63). This depth-aware path is not a compute/image-copy shortcut.

### General pyramid branch

Other kernels (including0 and6) enter062A2962. Original no-work admission requires a nonnull pyramidBank and ten nonnull qwords at offsets00,08,10,18,20,28,30,38,40,48. Failure skips **the main pyramid**, retaining any preceding prepass P. These are stock branch conditions, not new native state-shape guards. A selected branch with valid title resources but absent native publications is a missing native dependency, not this stock no-work case.

The bank is twenty qwords:
- `T[0..4]` at00..20: colour level wrappers;
- `U[0..4]` at28..48: companion views of the corresponding colour levels (not separate images);
- `M[0..4]` at50..70: mask level wrappers;
- `M[5..9]` at78..98: mask aliases written during analysis.

`first=params.u8(+2)`; the scalar level end is derived by062A29DF..2DCF from clamped strength and original numeric constants, rounded with VROUNDSS immediate0A then truncated. This is **not** an arbitrary native mip count. For finite normalized strength x: scalar = x*16 when x<=0.0625, otherwise log2f(x)+5; end=ceil(scalar). The original clamp bounds finite x to[0,1], so end<=5. Raw SSE NaN and truncation behavior is preserved by the instruction recipe, not Rust min/max substitution. Literal values and source scalar spans are delivered below. Preserve original bounds for producer-generated indices; a selected index not supported by the native bank is a diagnosed missing resource, never an out-of-bounds read.

`writeBack = (params.u32(+14)>>8)&1`, recovered by BEXTR control0108h at062A2DCF. This is bit8 of the **upper dword**, not bit8 of the low kernel dword. If set, draw config `5+params.u8(+E2)` from current source into D (062A2EE0), without P. This preliminary copy does not change the source selection for analysis.

`hasMaskPyramid = mask!=0 && (params.u32(+14)&1)!=0 && all ten mask qwords nonnull`. Analysis loops l=first..end-1, sourcing the default sampled view of initial G?:A (C is ignored here), then the preceding T[l], writing T[l], no tuple mutation. It optionally writes M[l+5] and reads M[l-1] for l!=0. At l=first choose18 if params+E2 bit0; otherwise default15 (kernel!=0) or25 (kernel==0). With mask pyramid and entityKind!=0 choose16, or17 for entityKind==4. Later levels don't use the initial18 override. Exact call062A32E0 and range062A2F3D..3307 specify the source/access rebinding.

Synthesis walks k=end down to first+1. Source T[k-1]; secondary mask source M[k-2] is rebound only when hasMaskPyramid and not the last iteration (062A33D0..34AA). Intermediate destination T[k-2]. Last destination is D if writeBack, otherwise G?:A. Configuration is constant across this synthesis loop:
- no mask: kernel!=0 selects19 or20 by v&1; kernel==0 selects26 or27;
- mask, kernel==0:28, or29 when entityKind==4;
- mask, kernel!=0:21+hasMaskPyramid, or23+hasMaskPyramid when entityKind==4.
Call062A365D uses configFamily0 and depth flag true **only on the last iteration**. After loops, P occurs only if writeBack (062A36C6→2AC6). Analysis and synthesis may have zero iterations; do not invent a write from a loop which did not execute. The earlier preliminary copy may still be a writer.

## Scalar/constant recipe (native CPU, never stock renderer continuation)

The original bulk pseudo-C lacks crucial raw0 code. Implement numeric CPU calculations from the supplied whole-instruction recipe rather than that pseudo-C. These spans contain no unknown indirect scalar call except the named math imports and scheduler selection:

| Inputs/results | Original span / implementation requirement |
|---|---|
|272-byte params read, wrapper extent/mip and strength adjustment|062A1347..1606; record all source reads, including raw bytesE0/E1/E2/E3 and dataE4..107. Strength adjustment062A13D6..149E uses actual wrapper height and original float constants.|
|Tap counts/inverse dimensions and zeroed constant regions|062A1875..19EF. Cap tables09C921A0/09DCA888; float32 operations, odd tap count followed by signed cap. Dimensions are registry u16 width/height shifted by wrapper mip, each clamped to at least1.|
|Per-raw-technique scalar setup/accumulation|062A19EF..1CF0 and first dispatch table09D2EF78. Do not equate params+2 to the draw swap count. A nonnull accumulation argument receives exact additive/max updates062A1B11..1CEC and062A1E70..1EF0.|
|Camera-derived depth transform|062A1CF0..1DAF and out-of-line062A2C9B..2CC7. Scheduler index is +58 when TLS flags&26h==0, else+5C; selected camera row stride730h. Perspective flag+714==1 uses near/far at6D0/6D4 and data6F0; other branch uses vector550. Snapshot these semantic camera fields, not TLS console context.|
|160B constant publication|062A1DAF..1E70, base RBP-120, lengthA0. Parameters50/60/74 contribute different fields; params70 is scaled using original constant, params7C is a dword. Preserve zeroed bytes and the source mip lane at constant+78 (zero when C already supplies an explicit sampled alias). Do not upload uninitialized stack padding. `data/elf/blur.asm` records each initialized store.|
|Easing, source and optional mask/entity binding|062A1EF0..21C3; fallback easing global resolved in062A3722. Numeric easing index comes from params7C, not technique ordinal.|
|Pyramid levels and constants|062A29DF..2DCF; analysis062A3170..3268 creates64B record atRBP-80: inverse source extent, level, maxLevel5, endLevel, fractional extent/strength scalar, paramsE4..107 fields. Synthesis062A3580..3628 updates its first24B and reuses the already initialized tail from analysis. If analysis had zero iterations, that tail has **no established initialization**: see blocking B-BLUR-ZERO below; do not copy unknown host stack bytes.|

This is an implementation recipe, not an installed numerical encoder. All math literals addressed by these spans are preserved in `literal-data.json` where file-backed; dynamic resource globals are not replaced with file bytes.

## Outer wrapper and lifetimes

`062B3070` copies five272B layer records and resolves params+A8 by entityKind:2→arg3,3→arg4,4→arg5 and params+B0=arg6,5→arg7; default null. Nonzero entityKind with null resolved source zeros strength. See complete body and raw evidence. `062B3420` receives `(tuple,bank,layers,configFamily,mode)`. Original mode1/2 uses a private tuple seeded from B3D1240/B3D1248 (062B344A, the two distinct half-size colour targets created at03FCFED0:1117..1152), local copies and HDR-copy accumulation; other modes clear each selected layer+2 and call raw0..4 on the caller tuple. Selection tests are ordered strength>0, not generic nonzero (NaN is not positive). It executes layers in order with a shared64B accumulation record. That record and tuple references are CPU-local; GPU descriptors/constants must point at native leased ring storage, never the temporary record.

Outer bank snapshots are explicit:
-0384CFBF..D03D: 20 qwords from BF0F220/BF0F250 colour root/companion arrays and BF0F280/BF0F2B0 mask root/alias arrays, passed to pyramid mode1 (exact RIP sources in `outer-rip.tsv`, not inferred from array adjacency);
-03852F1A..7F and03853074..C6: first10 qwords from BF0F2E0/BF0F310 colour root/companion arrays, mask half zeroed;
-03858C35..77: bank all160B zero, passed to raw0 scene tuple; only a selected prepass/separable/depth-aware path can draw, **not** the general pyramid;
-03859A27: same scene tuple and bank stack identity, without inventing a second zero store on that arm.

Acquire each engine root/view/backing and normalized range as one generation-coherent lease. Borrowed defaults, sampled aliases, colour wrappers and storage aliases are different typed views of possibly the same backing, not interchangeable pointer-sized tokens. Native per-level read-after-write and synthesis last-use are determined by these events; hold the level/mask/constant/config/effect leases through native completion. Rebuild invalidates owner publication generations; pointer reuse does not validate old plans.

## Zero-loop proof and masked inherited binding frontier

The original analysis062A2EF0 and synthesis062A33AD both compare the same low dwords as signed integers. first comes from zero-extended byte+2; end comes from CVTTSS2SI. Therefore synthesis runs iff analysis ran at least once: all64B of the level record were initialized at062A31D8..3226 before a synthesis upload. first>=end is valid zero-loop work; do not upload its uninitialized local record preemptively.

**B-BLUR-MASK (selected branch blocking):** synthesis deliberately does not rebind mask semanticACE3726D (owner+1AC) on its last iteration. With multiple iterations it inherits M[first] from the preceding synthesis iteration; with one iteration and first>0 it inherits M[end-2] from analysis. For first0/end1 neither analysis nor synthesis binds that slot. Common setup does not bind it either. PS44/46 reflect this semantic asUSER0+20; the lowered PS44 performs the image sample unconditionally before selecting its masked result (local blur44.spvasm336..349). Thus the emitted native access still requires a valid initialized leased binding even when the original lane predicate suppresses result use. Trace its earlier live binding or correct the native predication/lowering with exact semantics before admitting this case; no invented black mask. The structurally recovered skip is not proof of no native access. Shader-lowering failures are separately blocking per blocking-frontiers.tsv.
