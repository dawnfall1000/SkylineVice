# Complete 512-byte output recipe

The executable definition is `numeric_recipe.S` (not the pseudo-C). Each
`L_XXXXXXXX` label corresponds to the instruction at the original ELF VA.
Execute its CFG from `L_00C90510` to RET with api.rs inputs; there are no external
helpers, console memory reads, or unresolved numeric branches. Original bytes
are in C90510.asm. This is a field-by-field index into that **closed numerical
program**, rather than a suggestion to discover missing formulae.

Notation: `flags124` / `flags128` refer to decimal light offsets124/128
(hex7C/80); `Loff` and output offsets below are hexadecimal.
`H(x)` means the actual F16C conversion with immediate3 (toward zero;
NaNs/overflow/subnormals retain the instruction's behavior). `Q(x)` is ordered
`x>1 ?255 : 0>x ?0 : low8(CVTTSS2SI(FMA(255,x,0.5)))`. `max/min` below mean SSE
operand-ordered MAX/MIN, not Rust's NaN-ignoring or signed-zero normalizers.
`A` means NumericArgs, `Loff` a light field, `E` NumericEnvironment. The labels
are normative where an expression has more than one type/flag path.

## Numerical phases (all branches included)

| Source labels | Executable calculation |
|---|---|
| C90524–C90597 | Sixteen 32-byte zero stores initialize every result byte, including disabled optional blocks and padding |
| C905A9–C9085A; direct arm C927C0 | Relative position and radius: if A30==1 use L40; otherwise compute signed L78 timecycle scale when flags7C&200, combine ordinary/classified radius gates, take min, multiply L40, floor by0.01; pack H(radius) and H(1/(radius*radius)) |
| C9085D–C908E7 plus C91CB3/C91D5D/C91F21/C9233E/C923D6/C924BB/C926F3 | Eight optional32-byte plane blocks and first-zero active-prefix count; detailed below |
| C908E7–C90B52 plus C91E4A/C92560/C927D7/C92E02/C931D3/C93210 | Kind1/2/4/32 shape terms, cone reciprocal/sqrt, dimensions, type/flag metadata. Comparison branches are original JA/JBE immediately after VUCOMISS, not pseudoc tests of kind |
| C90B52–C90E26, cold arms C91EB1/C91ED2/C91EF5/C924EB/C92E86 | Byte-table conversion, distance/colour/fade pipeline; exact RCPPS/RSQRTPS seeds plus ordered Newton FMA, per-lane blend and optional flags400000 range fade |
| C90E26–C91165 plus C92845/C9289C | Half/slot/flag packing +10..3C, +30 Q(L324); includes BOTH +30 stores |
| C91165–C913F8 plus C9229B/C92544/C92552/C92939/C92991/C929E2/C93066 | Kind-specific +40..5C fields, +4C independent scalar, profile-gated half L374 |
| C914DE–C915E1 plus C92A38/C92DD5/C92E47/C9317A | +60 Q(fade.y), +64 reciprocal polynomial, +68 frame-selected half, +6C bitfields; **resource2 selection is separate** |
| C915E4–C91A90 | Signed dimension conversion and numerical inverse-transform calculation; packed-world-origin correction and exact FMA cofactor/inverse schedule; +70..7C and +190..1BF |
| C91A93–C921B5 plus C91FD8/C92083/C920B4 | Extent/falloff/aux-state tail, history flags, timecycle caps, +80..8F; clear +1F0..1FF |
| C921BE–C9226D | Optional source bounding volume (L3C2&4); +1C0..1FF and aux slot+2 |

**Important predicates corrected against ELF:** C9066D/71 selects sign row by
ordered `(-L78)>L78` (negative nonzero; NaN selects row0). C90AD5/ADD rejects
ordered `0>2*r0`; C90AE3/AEB and C90AF1/AF9 take JBE including unordered. The
ordinary timecycle scale is replaced by1 only for actual flags predicate
0x02080418 or equal-ordered source values, not the pseudo-C's synthesized
integer condition. C91036/3A bounds the reciprocal at -65504 with ordered
JA; C915F2/F6 picks the **smaller** signed-i32-converted dimension: y unless ordered y>x, in which case x (unordered selects y).
C91AA4/B4/B7 is `!(L3C2&100) && ordered(extent>0)`, not the pseudo-C's impossible
`x && !x`. C91B77/7B/7D is `distance !=0 OR unordered`; C91B93/97 uses ordered
comparison against a binary64 threshold, not a leftover flags124 test.

## Every output word, including numeric defaults

`output-stores.tsv` lists **all** original non-stack output stores, their byte
width, operand source and original bytes. The table below accounts for every
byte of [0,200). A disabled path keeps the initialization's zero, never unowned
memory. Multiword rows specify the exact store/register program; do not replace
these with a struct guessed from field names.

| Offset | Exact numeric packing / instruction recipe |
|---|---|
| 000,004,008 | Three separate binary32 differences L00/04/08 − camera-origin0/1/2; qword store C90842 + dword C90846 |
| 00C | `H(1/(r*r)) | (H(r)<<16)`; r from C905D4/C90810 branch. Original DIVSS, not reciprocal estimate here |
| 010 | `(A08&1FF) | ((A00<<9)&3FE00) | ((3C0000+(A1C<<18))&3C0000) | ((H(max(0,selected_scalar))>>5)<<22)`; selected_scalar=L338 unless A2A!=0 thenL384; C90E26–C90F0E |
| 014 | `H(L20) | H(L24)<<16` |
| 018 | `H(L28) | type_word | ((packed_flags<<16)&3FFF0000)`; type_word is exact C90B18/C91E8A/C92077/C9259C (and their cold duplicates), respectively kind2/4/1/32 =>40000000/80000000/0/C0000000, not a guessed enum number; C90988–C90B76 gives packed_flags |
| 01C | Shape reciprocal/attenuation half from XMM8 at C90E2B in low16; shape half from stackB0 in high16; C90E49–C90F9C |
| 020 | `H(L30) | H(L34)<<16` |
| 024 | `H(L38) | ((L290>>5)&07FF0000)` |
| 028 | Low16=H(stackE0 shape scalar); high16=H(stack140 shape scalar), exactly C90F88–C90FEF |
| 02C | Low16=H(type-selected r0); high16=H(type-selected r1), C90FD1–C90FEF |
| 030 | **N1 `Q(L324)` u32**, resources.texture0 separate. Original main C91135 and alternate C928E5 are BOTH adapted; +34 is never erased |
| 034 | `H(-min(65504,bounded_inverse_diff)) | ((A20<<16)&01FF0000) | (low32(CVTTSS2SI64(FMA(127,shape_coefficient,0.5)))<<25)`; bound/order exact C90FF4–C91138 |
| 038 | `(-L48) * (1/max(L4C-L48, constant9C7DBD0))`; source XOR sign and source MAX order preserved |
| 03C | `H(1/max(L4C-L48,k)) | Q(XMM0 at C91104)<<16 | active_planes<<24`; the alternate JA arm stores FF in bits16..23; count isn't tied to brightness |
| 040 | `Q(L388)<<24 | colour_bytes`; when L80 bit30 set, three independent Qs of bytesL308/309/30A × constant9C7CBC8; otherwise low24=0; C91165/C9229B/C92332 |
| 044 | Low16=H(kind-selected scalar in XMM2); high16=H(kind-selected scalar in XMM0); C91176–C91319 |
| 048 | Low16=`BEXTR(bits_from_H(L74),5,10) | (low32(CVTTSS2SI64(62*ordered_clamp(L350*0.5,0,1)))<<10)`; high16=H(stackD0 shape scalar). Follow original OR width, not an extra invented mask |
| 04C | **N1 independent Q(max(L3A0,min(0.03,type_r0)))** u32; resources.texture1 separate; C911EF/C91259/C912CA/C9131E |
| 050 | `H(1/type_r0) | H(1/type_r1)<<16`, C9129B–C913A7 |
| 054 | `(A04&1FF) | Q(L2C4)<<9 | (low32(H(L3C4))<<17)`; original shift17, not16; CVT half upper bits are zero, topbit is discarded by32-bit shift |
| 058 | Source type-dependent reciprocal-square scalar from stackA0, C91393/C913BA |
| 05C | Half XMM15 selected by kind at C911AD, OR `H(L390)<<16`, C9123C/C913BF |
| 060 | **N1 independent Q(XMM1.y at C913FF)** u32; resource2 separate; C914DE–C915C4 |
| 064 | Exact `FMA(square(min(10,L32C)), bounded_inverse_diff, 1)` with source MIN order and reciprocal branches from C90FF4–C9106F; C91582/C915C7 |
| 068 | H(L374) after original profile/flags minimum correction, OR raw u16 `L[3BC+2*A2F]<<16`; C913B0–C913F8/C923EB/C91527/C915CC |
| 06C | `(A2F<<25) | (selected_source_flags &017FFFFF) | ((L80<<11)&800000)`; selected_source_flags = L290 low21, conditional bit21 from L7Cbit6 or forced L3C2 sign, L7Cbit26→bit22, plus exact class-gated bit24 (C9156B/C9158D/C92E47/C9317A). Original 17FFFFF mask deliberately omits bit23 before independent OR |
| 070 | Raw u32 L330 (not pointer or converted float) |
| 074,078 | Four RTZ halfs from source dimension/cone path, packed by C91982–C91A8B. Full expression is the literal numerical program C915E4–C916C6 then C91982–C919FD; no helper/effect is missing |
| 07C | `H(max(r*L33C,0.01)) | H(1/(scaled_r*scaled_r))<<16`; operand order differs from00C, C91A13–C91A90 |
| 080 | Two half extents. C91AA4–C91ADD selects H(0.01*L378) for both lanes if flag100clear and orderedpositive, OR if extent>max(r0,r1); otherwise use savedH(r0)/H(r1), C92DB6. C92166 writes4bytes |
| 084 | H(distance/falloff XMM8 at C920E6) OR `(L334<<16)` with actual32-bit shift; not H(L334) |
| 088 | `H(final_tail_scale*r) | H(min(final_tail_scale+const9C7C28C,const9C7C50C)*r)<<16`; source final_tail_scale selection C91C31–C9214A, stores C921A7 |
| 08C | `((L.u64@290>>29)&00FFFFF8) | (A2D +4*A2C +2*A2E) | optional_bit25`; optional bit25 requires A00>=0, selected bank threshold>0.5, aux16Dbit0, L7Cbit3 and L3C8bit27; C91BB3–C921AE. Preserve ordinary addition, not a Booleanized OR for arbitrary noncanonical input bytes |
| 090..18F | Eight32-byte blocks; detailed below; inactive suffix zero except sentinel block already stored |
| 190..1BF | Exactly48bytes of numeric relative light transform, 32+16 stores C91A78/C91A80. C916C6–C9197D computes inverse/cofactor transforms from L00/L20/L30 and L90/LA0/LB0, using packed origin correction D8269A0 and numeric constants9AAAED0/9AABB80; preserve every FMA and reciprocal refinement. The output is NOT a copy of a console descriptor or a host matrix-library inverse |
| 1C0..1EF | Initiallyzero; if L3C2bit2 set, numeric bounding-volume basis/extent record from L1D0/L1E0/L1F0/L200/L210: literal C921BE–C92251 writes32+16bytes |
| 1F0..1FB | Explicit16-byte zero at C921B5, then optional12-byte transformed centre at C9225A/C92263; +1FC is excluded from that12-byte payload |
| 1FC | Zero without L3C2bit2; otherwise wrapping u32 `(A24+2)`, C921F0/C9226D. Missing aux=-1 therefore packs1, NOT0 or FFFFFFFF |

Half expressions in +14..24 are supported by the exact vector packing program
C90E2B–C90F9C (including INSERTQ16/16 and VINSERTPS4E). Do not compute all of
XMM0's upper lanes as scalar broadcasts: the original merge/zero masks matter.
The literal SIMD recipe covers all numerical type-dependent fields above;
the neutral names are intentional, not unfinished discovery.

## Eight32-byte plane blocks and count

Source `flags124 &0x40000` gates **all** L[D0..1CF] plane loads. If clear, the
producer feeds +0 words to plane packing. If `flags128 &0x10`, XOR the sign bit
of **all eight floats of each loaded plane**; this includes ±0 and NaN sign.
Do not use unary float negation with canonicalization. Source normals/metadata
are just raw float bits; no descriptor or command meaning exists here.

For block i, the payload is the32 source bytes `[D0+32*i,D0+32*(i+1))`, optionally
sign-XORed. The instruction sequence interleaves qword halves but preserves
this final linear order. Store the block **before** checking its first four
source float lanes. Nonzero means ordered unequal OR unordered; both signs
of zero are inactive. If all firstfour are zero, stop: later blocks stay zero,
but the sentinel block (including its possibly nonzero last16bytes) has already
been stored. Active count is the contiguous nonzero prefix, not number of all
nonzero blocks, and not a length gate to omit a stored sentinel's tail.

| i | Source | Destination | Store | Count/sentinel program |
|---|---|---|---|---|
|0|D0..EF|90..AF|C908CF|C908D7/C908DC/C908E1 tests all firstfour; r13 seeded0 |
|1|F0..10F|B0..CF|C91D0F|C91D17–C91D57; tentative2 then reduce to1 on zero |
|2|110..12F|D0..EF|C91DAB|C91DB3–C91E09 |
|3|130..14F|F0..10F|C91F6F|C91F77–C91FCD |
|4|150..16F|110..12F|C9238C|C92394–C923D1 |
|5|170..18F|130..14F|C9246D|C92475–C924B6 |
|6|190..1AF|150..16F|C92694|C9269C–C926EE |
|7|1B0..1CF|170..18F|C92744|C9274C–C927B2; count7/8 then C908E7 |

Count is packed only in byte+3F (out+3C high8). Full prefix zeroing ensures all
512 output bytes have defined values; caller-owned args defaults are a separate
contract, not permission to clear live source-selected numeric/resource state.
