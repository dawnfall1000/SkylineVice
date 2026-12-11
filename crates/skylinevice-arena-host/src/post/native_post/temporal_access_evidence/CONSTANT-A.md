# Constant A: complete native producer (208 bytes)

Authority: SHA-verified original ELF; `cpu/{constructor,owner-init,normal,jitter,settings}.asm`. The upload at062EB342..346 is **exactly D0 bytes** of owner `[B8,188)`. Begin from the selected owner's persistent 208-byte CPU state, not zeroed memory; apply only the mutations below in original order. This record, nested B208, and later exposure240 require separate immutable ring leases. No renderer-context backing/console upload runs natively.

## Byte recipe (hex offsets, end exclusive)

| A interval | Owner interval | Native operation / persistent contract |
|---|---|---|
|00..10|B8..C8|float32 signed-i32 renderW,renderH, `1.0/renderW`, `1.0/renderH`;062EAFF0|
|10..20|C8..D8|float32 signed-i32 depthW=`[C042D18]`,depthH=`[CD74850]`, their float32 reciprocals;062EB02C..66|
|20..30|D8..E8|float32 signed-i32 outputW,outputH and reciprocals;062EB023|
|30..3C|E8..F4|raw input176+50,+54,+58 float bits (not its fourth lane);062EB080..91|
|3C..40|F4..F8|u32 zero;062EB09B|
|40..48|F8..100|raw jitter X/Y from owner+190+16*idx;062EB06F. Keep raw, not projection jitter scaled(+2,-2)|
|48..4C|100..104|zero-extend copied input byte+60;062EAF58..5F|
|4C..54|104..10C|selected entity lanes below; preserve old values until continuity computed|
|54..5C|10C..114|per-lane old==new ? **float32 bits3F666666 (0.9)** :0, if input60!=0; otherwise both0. Not u32 one or float1|
|5C..60|114..118|`(old_u32 & ~4) + (u32(raw_byte[B3D1808])<<2)`;062EAF10..3C. Preserve other bits; do not normalize the byte|
|60..64|118..11C|zero-extend **original input176 byte+3E**;062EAF4C..51|
|64..68|11C..120|zero-extend effective reset byte; exact ordered delta rule below|
|68..6C|120..124|persistent u32 integer-output switch; init062E81B9..C4 sets `(owner.u32(+9C)==2)`|
|6C..90|124..148|nine separable filter products, stencil/float32 arithmetic below|
|90..A0|148..158|four persistent float32 parameters. Constructor values bits3F666666,3F7851EC,3F800000,3F800000 (0.9,0.97,1,1)|
|A0..A4|158..15C|persistent float32 bits3CA3D70A (0.02) at construction|
|A4..A8|15C..160|persistent u32 optional-history switch; constructor1. This is the shader's optional test, independent of A+48 and integer A+68|
|A8..B8|160..170|persistent floats bits3F000000,3EAA7EFA,3F800000,3F800000 (0.5,0.333,1,1)|
|B8..BC|170..174|persistent float32; constructor0; vslot15 settings updates it, see below|
|BC..C0|174..178|u32 `[RendererFrameEpoch]` sampled at062EB2AF..B5; not GPU completion|
|C0..D0|178..188|four copies of float32 bits3B808081 =1/255;062EB296..A6|

All persistent bytes have a constructor writer:02AFC04F/57/5F zero the early prefix;02AFC067/72 set -1 indices/zero continuity;02AFC079 sets flags3;02AFC07F/87 zero filters;02AFC08F writes vector09AB0F20 at A90;02AFC09F writes immediate000000013CA3D70A at AA0;02AFC0B0 writes09AAC190 at AA8;02AFC0BC/C4 zero AB8..D0. Initialize the native CPU persistent record using those exact words, then preserve current owner values across recording and rebuild. Native device recreation is not a request to reset title settings. `cpu/constant-a-initial.json` enumerates byte coverage, not live settings.

### Effective reset

At062EAEC5..062EAF43 read copied input+48 as x, raw copied input+3D as h. Let previous=`h!=0 ? x : owner.f32(+A0)`; compute float32 `delta=abs_bits(f32(previous-x))`. If the **ordered** comparison `delta > owner.f32(+A4)` is true, set copied input3D and local h to1; unordered/NaN does not take this branch. Store owner+A0=x, then A64=u32(h). Existing nonzero raw h need not be normalized when comparison is false. Do not equate A64(reset) with A68(integer). The copied input+3D is also what setup A uses for its stock black substitutions. Any black input here must be the existing title default publication, not a made-up replacement UAV.

### Exact entity lane selection

At062ECCD6..062ECD97 use **low byte** of original input.u32(+A0), split low/high nibbles. A nonzero nibble n is admitted only if unsigned-byte `((n-1)^n) > (n-1)`; for n in1..15 this is exactly **one set bit**. Multi-bit n is **-1**, NOT the lowest-set-bit index. For admitted n, `31-lzcnt(n & -n)` yields0..3. When copied input60==0, set both lane indices to-1 and both continuity lanes0. Otherwise compare each new signed index to its old A4C/A50 value (including -1==-1), AND each all-ones equality word with3F666666, store as A54/A58, then replace indices. Input+A0's six signed-positive view tests are specified in `nested/input176.tsv`; do not reinterpret a nibble containing multiple view flags as an arbitrary selected entity.

### Filter arithmetic, all nine writes

062EAFE5 points at BSS stencil **B3D2000**, not a nearby rodata table. Static initializer062954C0 (pseudo-C579,611–635) copies09C829E0 to first32 bytes,09C8B5E0 to next32, then qword0000000100000001. Exact signed-i32 pairs in order:
`(-1,-1),(-1,0),(-1,1),(0,-1),(0,0),(0,1),(1,-1),(1,0),(1,1)`.
For each pair (sx,sy), use selected raw jitter(jx,jy) and **float32** scale ratios `rx=f32(f32(outputW)*f32(1/renderW))`, `ry` analogously, as produced062EB017. Compute
`x = SSE_minss(abs_bits(f32(f32(sx)+jx)*rx), 2.0f32)` and y analogously, retaining each intermediate rounding. SSE minss chooses second operand2 on unordered input. W(t): if f64(t) < **binary64 1e-6 from09C94888**, return1.0f32. Otherwise `a=f32(t*pi32)`; `b=f32(t*(pi32/2))`; return `f32(f32(sinf(a)*sinf(b)) / f32(b*a))`. pi32 bits40490FDB; pi32/2 bits3FC90FDB. The compare is `vucomisd eps,t; ja skip`, NOT a float32 epsilon or a squared radius test. Store `f32(W(y)*W(x))` at A6C+4*i. There is **no normalization sum**. Do not substitute std::f64 sin or fast approximate sinc, fuse multiplies/adds, transpose stencil order, or clamp jitter. Four sinf calls per non-near-zero X/Y pair are visible062EB116/13B/1CF/1F4. Native float32 library-policy equivalence is a numeric regression obligation, not a claim that different libm implementations are bit-identical.

### Persistent raw jitter producer

Owner+190+16*frame-index stores raw X/Y (ZW preserved) at062EAB90. Owner+1B0 selects:1→eight explicit samples from09C8E620/09C80D40;2→radical-inverse base2/base3 of sequence index, minus0.5;3→`fract_trunc(fma(f32(index), vector09AC1C20, +0.5)) -0.5` (the original is `vfmsub132ps` with subtrahend **-0.5**, hence +0.5) with the exact truncation instruction and FMA order in `cpu/jitter.asm`;other→zero XY. For mode2 index0 becomes(-0.5,-0.5). The original selects `[owner+1B4+4*i]`, with i=`i32[E6B6FE8]` for jitter generation; recording chooses scheduler+58 unless post-hook TLS flags&26!=0, then+5C. Preserve these independent indices. Output projection jitter multiplies XY by(+2,-2) into owner+C+8*selected scheduler index; temporal weights use **raw** XY only. Parent may consume an already-published native CPU jitter record at this producer event, but cannot pass a guessed frame-number jitter. The static literal vectors/table bytes are included in CPU extraction data.

### Sampler policy/bias mutation (between recipe6 and0)

`cpu/normal.asm:062EBAxx,062ECD9C..062ECEC5` is authoritative over pseudo-C flags. Owner+A8 mode0→bias+AC=+0;mode1→`f32(log2f(f32(renderW)/f32(outputW)) -1.0)`;mode2→copy+B0;other→keep+AC. Init also samples settings-object+DE4 (via type-getter branch062E9411..9432) into+B0; nonzero or NaN selects mode2/+AC, otherwise uses current mode. Native input snapshots must carry its actual value, not read a console context.

Compare global policy byte0E392A44 and bias float0E392A48 against owner+B4/+AC. If policy unchanged and bias ordered-equal, no repack. On policy change store new policy; old global bias ordered-equal zero reuses the ordinary new-vs-old comparison (so both zero skips repack); old nonzero/NaN goes to repack even when bias equals. Assign new bias only on unordered-or-not-equal. Repack128 rows at0E391808, stride24 hex; for each active row byte0!=0 copy36 bytes. If new global bias is not ordered-equal zero, replace copied row float+4 only when policy!=1 OR row.byte+8 bit20!=0. A new ordered-zero bias leaves that row's original bias (not forced zero). Native sampler owner must preserve this row-selection and policy publication, create/reuse samplers from resulting native descriptions, and retain old sampler leases; do not merely update a float in A. Static inline samplers in these compute kernels keep their source-defined immediate words separately.

### Settings update and replay boundary

062ECF50 vslot15 writes owner+16C (AB4) and+170 (AB8) from the sorted D0B5198 table, countu16[D0B51A0]. For each, the first exact hash wins:16C uses0858D88D then08EB39EA, otherwise preserves old value;170 uses5E156CA7 then689C6BD5, otherwise preserves old. It separately reads four setting pairs with default0 and writes owner+34/+38/+3C/+40 (not A). This is CPU-only state lookup; native owner can port it or consume an attested CPU setting publication. Never replay renderer-owned bodies using a dummy context. Unlisted persistent lanes are current native owner state after these events, not hardcoded constructor values.
