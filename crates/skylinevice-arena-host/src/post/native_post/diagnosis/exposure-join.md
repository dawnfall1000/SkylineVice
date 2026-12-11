# Selected shader joins and exposure boundary

Read `data/stage-contracts.tsv` keyed by **archive_offset/effect/technique_hash/relative/stage**. Numeric stage ordinals are member-local; init im PS26 is not base BlurFilters PS26. The final catalogue covers11 selected base effects plus init im/postfx_footage,879 stage-use links and522 unique stages.341 lowered and passed external spirv-val;181 failed explicitly. `metadata-receipt.json` and `lower-report.tsv` preserve every failure. This supersedes the earlier incomplete333-stage inventory. Zero NOT_ANALYZED links means the catalogue stages were attempted, **not** that failed stages have known native access plans or can execute.

## Proven selected joins

| Producer | Effect / selection | Access/publication |
|---|---|---|
|PO20 DepthUpscale0384B37C..B53D|base postfx, hash6E413D11, relative18,CS935,8x8x1|Sampled depth USER2+0; output image USER2+20; constant USER2[40]+0. Emitted image read+write is a preservation requirement, not proof of full initialization.|
|062A1300 /062A0980|base BlurFilters; constructor/config table in blur-configs.tsv;49 distinct configurations|Exact source/mask/entity/easing/reference semantic paths per recipe; fragment colour attachment is independently supplied. Selected PS26/27/30/31 currently fail; other proven shaders cannot stand in for them.|
|06463960 and064A9C80|init im, blit_draw hashAFFD2FC6,relative0,VS4/PS10|Source arg1→destarg2 in06463960; sourcearg2→destarg1 in064A9C80. Source texture semantic212469A4 from corresponding constructor must be matched by actual key, not destination inferred from BF0BFB0. Their24B vertex streams and96B constants remain native owned.|
|0646CA00 at0384B7B6 /0384C21F|base EntityMask,PostFxMask hash4337BFFE,selector11 in reference catalogue,relative0,VS3/PS406|Destination **arg4**. PS406 reads sampled USER2+0/+20 and constant USER2[40]+0, plus its baked sampler. Constructor029A0F70:218..225 proves byteBED1F04 lookup1127727102. It is not a postfx recipe.|
|012DE6D0→012DE850→0197AF70→0197B3A0|base postfx,hash6E413D11,relative25=PS1913;26=PS1914;29=PS1917;32=PS1920|25/26 sample USER2+0 with distinct baked samplers, source registry semanticE2184FED. Destination is the full-width wrapper arg3.0197AF70 publishes96B+1392B constants, then the actual3-vertex/first3 draw.32 is the specific dither arm, not universal format conversion.|
|06492830 layer LUT bake|base postfx_lut, owner+39088 effect; constructor029A0700 fills selector bytes+39096 onward|Dynamic selector formula described below; compute when arg3 writable view exists, raster otherwise. Do not equate catalogue selector with blend-layer count.|
|064939E0→06493D50 and late062BBE30|**init postfx_footage**,29 blend/displacement techniques×5 relative recipes|Constructor029A17C0; embedded parent+4720 initialized by03E8D5D0:46. Selector and relative recipe chosen by layer fields/source shape; current lowerer fails all its raster stage paths (only one separately inventoried stage succeeds). This is a genuine required-output shader dependency when selected, not CPU binding bookkeeping.|
|Late03857016|base avgLuminanceCompute,AvgLuminanceTechnique hashB71584AA,relative15/16/17=CS48/49/50|16B exposure/lux output, not presentation colour. Separate from postfx_lut/working post. Mode policy below.|

For06463960/064A9C80 the source semantic is hash212469A4 (decimal556034468); constructor029A0F70:274 and corresponding im constructor establish the identity. No wildcard/shorthand is allowed in an actual binding table.

## Dynamic LUT selector algorithm

06492830:707..732 computes a native **configuration index**, then reads the actual catalogue selector at owner+39096+index. Let `tonal=layer.byte(+880h)`, `n=layer.u32(+884h)`, `adjust=a4`, and `special=v166` (producer's recovered enabled special-LUT state). Start index6; when tonal!=0 or n>0: adjust selects5 when n>=9, else3+(n>=5); !adjust selects2 when n>=9, else(n>=5). If special, index7. When arg3 is present add10+9*tonal; otherwise add0. Constructor029A0700 joins those bytes to exact technique hashes, and stage-contracts.tsv contains all corresponding relative0 recipes. The actual scalar/2704B constant producer is06492830:177..706; it is not64B overlay constants062BB670. A native encoder must carry exact layer records and finite-data arithmetic, not upload console slot state. The original source includes decompiler-corrupted numeric comparisons near the layer scan; use original ELF for float branches before changing semantics.

For compute: dispatch ceil(a5/8),ceil(a5/8),a5 (06492830:790..799), with actual shader workgroup/3D storage view. Raster selects its prepared config at owner+39216+8*index and draws. This does not make the entire LUT producer a no-op on a missing writable view: it has a distinct raster path.

## Footage selection, not one invented tonemap shader

029A17C0 publishes29 selector bytes atowner+8..36 and aliases27/28 to+37/+38. It requires `postfx_footage`; tables are exact case-sensitive names/hashes in stage-contracts.tsv. The embedded owner at`[RetailRow179PostEffectsParent]+4720` has the same constructor (03E8D5D0), while the regular callback also has a separately constructed owner (0299F4F0). Do not merge their CPU state by effect pointer equality.

06493D50:950..1190 selects owner+38 when layer+192 XY has a nonzero component (original comparison/mask check), otherwise owner+8+layer.dword(+140). The relative recipe is independently chosen from source/layer state, including movie plane/layer cardinality and the arg-dependent path; recipe selection is **not always0**. Config lookup additionally uses output attachment format and HDR family. The original448B constants at06494B78 and source bindings include ordinary/array/movie/3D LUT choices; absent reflected resources on a failed lowering are UNKNOWN, not a proof of no accesses. `data/elf/footage.asm` and pinned pseudo-C contain the exact branch recipe. Closing native Wave64/export/resource lowering for the actual selected pair is blocking B-FOOTAGE; no full native access set is falsely claimed here.

## Exposure output seam (resident lifetime authority belongs to t_25a39780)

BF03728 is the luminance-owner base, historically named TemporalReconstructionSlotCodeTable. BF037B8=owner+90 effect andBF037C0=owner+98 selector. Creator path03864E14→03868C30→01BC5CB0→029936B0; destructor03865E40. It is **not**01FED3A0, whose owner+39088 is postfx_lut and whose main output is a33³ LUT.

029936B0 initializes:
- roots+38/+40:1 element×16B, allzero; aliases+48/+50 raw storage views of those roots;
- +58:1×16B structured buffer initialized four floats1;
- +8/+10:2×2 RGBA32F images, aliases+18/+20; initial16 floats are two repetitions of `(1,1,1,1,6500,0,6500,0)`;
- additional histogram and mode5-specific images remain distinct resources, not parts of that16B buffer.

Exposure index j=BF03ABC is independently XORed at0626AB94 within0626AB70. TAA owner bank rotation call0626ABD4 is conditional nonnullB3D2138 && B3D2140==0. Never replace both with one submission parity.

Late03856CC7..03857016:
- read root+38+8*j through semanticE7EB5E33 atUSER2+0 (CS49/50 only actual shader read);
- write alias+48+8*(1-j) via268B3496 atUSER2+50;
- sampled luminance texture40D6CB7B atUSER2+10; constantsUSER2[80]+0;
- CS48(relative15): writes four u32 words at indices0..3, guarded by array length>3; no feedback read;
- CS49(relative16): additionally reads the old16B buffer;
- CS50(relative17): additionally sampled37847962 atUSER2+30 and storage imageD43E2341 atUSER2+60.
All dispatch1×1×1. Direct mode6 selects15; modes>=2 other than6 select16; original mode5 selects17. Effective capability/title policy still follows the exact outer CFG, not a hardcoded mode sample. Native mode5→6 policy must run mode6 engine producers, never emulated PSSRCS50. It must not silently reuse the original mode5 exposure resource ABI.

Common exposure readers:0091E330(0) binds current j toC036B20 (DAAF2AC8) and complement1-j toC036B22(38166770).01140C00,0091E010,0092AC80 invoke that binder. Normal mode>=2 outer0384288F..E7 declares complement read **before both temporal call arms**. Actual TAA2U CS2646 reads common SRT(s0)+70 atISA12EC/12FC; TAA2 CS2640 descriptor+70 at420 then data read7D8. Thus late write to1-j requires WAR ordering after the temporal readers even for non-smoothingCS48. A late writer's lack of its own old-buffer read is not permission to overwrite earlier common-reader data.

End000F22A0's relative23/CS53 writes the scheduler-indexed2×2 image+8, **not** the16B exposure bank. postfx_lut01FED3A0 can sample that image via scheduler+58/+5C, separate from j. These axes must remain separate in the shared frame interface.

CPU teardown03865290(a1=0)→03865B70(1)→03865E40 destroys aliases/releases roots and clears fields.03865290(a1=1) releases level targets but keeps the resident tail. Shutdown064B3518..3553 passes callback064B0930 to062B4570; its final callback invocation is immediate, not a queue solely because it accepts a callback. For exact reset/rebuild scheduling and last-use closure use the sibling's reviewed artifact. Native references survive CPU withdrawal until all recorded consumers/escaped references have completed; no final GPU completion is inferred from the CPU tail.
