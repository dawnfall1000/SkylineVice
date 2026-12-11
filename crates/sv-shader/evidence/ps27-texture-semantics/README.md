# PS27 texture hardware mechanisms: recovered algorithms, open PS5 binding

**Evidence deliverable, not shader acceptance.** `contract.json` has schema_version1 and shader_acceptance=false. No shader/runtime file was edited; no build, test suite, GPU, window, title or shared cache was used. This directory owns only public-source locators/hashes, analysis, and CPU-only collectors. It commits no shader, SDK, patent PDF, or downloaded compiler payload.

The immutable starting point is Git `7e9e7b931de5099160537e1f0b61fc58fedc67d0`, `crates/sv-shader/evidence/ps27-derivative/{README.md,provenance.json,primary-xml-audit.json}`. Their exact blob SHA-256 values are in `sources.json`. The source identity stays PS27 `734c34ed9656097d`, sample PC0x1d0, split MIMG opcodeA0, A16/D16/NSA0, sampler `[0x92,0xfff000,0x06500000,0]`. This task consumes that completed static diagnosis, not a new shader extraction or a reinterpretation of A0 as public IMAGE_SAMPLE.

## What is new

This route recovers concrete primary mechanisms rather than repeating the public RDNA2 opcode omission:

1. An **AMD patent itself** supplies exact three-pixel finite differences, a texture-unit dataflow and a conditional derivative-generation bypass.
2. An actual AMDGPU compiler pass separates whole-quad **input production** from sample-result activity. AMD's LLPC independently spells out complete coarse/fine VALU partner tables.
3. Two Sony/Cerny patents distinguish a uniform 2x2 gradient transform from shader-supplied per-pixel gradient scaling. Neither identifies PS5 A0.
4. Executed symbolic collection enumerates preserved parked contributions componentwise, and an IEEE-reference countermodel distinguishes true bypass from identity/zero-matrix evaluation on nonfinites.

These are usable conditional algorithms and proof obligations. They **do not** close the PS5 implementation/applicability gap. `proved` in the JSON is scoped to its exact claim. `applies_to_ps5=false` means applicability was not established, not proof of incompatibility.

## Primary-source pins and precise spans

Full URLs, original-source SHA-256, byte sizes and PDF/text extraction hashes are in `sources.json`; each JSON fact repeats the exact applicable source hash and span. PDF page numbers here are one-based file pages, not printed ISA page numbers.

| Source ID | Primary provenance and scope | Required span |
|---|---|---|
| `amd-angular-lod` | US8330767B2; inventors **Konstantine Iourcha, Michael Doggett**; assignee **Advanced Micro Devices, Inc.**; filed2009-03-24, granted2012-12-11. PDF SHA `014fdf5d58bbc261389375c9b213113467fc709ed104df44b61b7bd8f600dc86`. | PDF9 cols3–4 equations(2)–(6) and description of Fig2; PDF4 Fig2; PDF6 Fig5; PDF10–11 branch/dataflow. |
| `llvm-wqm` | LLVM upstream immutable `3b5b5c1ec4a3095ab096dd780e84d7ab81f3d7ff`, AMDGPU `SIWholeQuadMode.cpp`. This is implementation of compiler requirements, not texture RTL. | Lines499–514, particularly509–512; control-flow distinction10–20. |
| `llpc-misc` | AMD GPUOpen LLPC immutable `40cb8d95ad8d6f7f1652e3fd47d39667594cce08`, `lgc/builder/MiscBuilder.cpp`. Compiler says GFX9+ DPP implementation. | Lines197–232. |
| `sony-nonorthogonal` | US11238639B2; inventor **Mark Evan Cerny**, assignee **Sony Interactive Entertainment LLC**; grant2022-02-01. **Not AMD-authored and not a PS5 product declaration.** PDF SHA `8e7229c066e06c093983366ae1aedc70d92b9ee4b1d87ab901347355a76d418c`. | PDF15 cols9–10, Figs2A–2C example; PDF16 cols11–12 transform. System/pipeline figures6A–6B, not Fig7. |
| `sony-per-pixel-scale` | US9652882B2; inventor **Mark Evan Cerny**, assignee **Sony Interactive Entertainment America LLC**; grant2017-05-16. PDF SHA `d72e1d9fde204f87ef69086afa18faa29ba3d9921572b5a5bc83d5795bd17314`. | PDF11 cols9–10 staged operations; PDF12 cols11–12 scaleX/scaleY equations; Fig2E. |
| `pal-gfx10-sampler` | AMD PAL immutable `c5e800072a32f68b6ccc4422936d96167c6e0728`, `gfx10_sq_ko_reg.h`. | Lines497–563. A layout declaration, not a complete execution specification. |

Additional pinned checks are deliberately not promoted: LLPC `ImageBuilder.cpp` distinguishes ordinary sample intrinsics and does not expose `_cd` through this builder (178–191); `LowerImageDerivatives.cpp` handles discard-to-demote decisions (75–143), not PS5 parked-register rules. AMD US10510185B2's coarse quads are **VRS aggregation**, not coarse derivative pair selection (PDF12 cols7–8). AMD R600 ISA Rev0.37 has its own FETCH_WHOLE_QUAD/valid-pixel mechanisms (PDF84 section6.3; PDF320 TEX_DWORD0); these cannot define PS5 behavior. Public RDNA2 and DPP16 FI exclusions from the immutable baseline remain intact.

## 1. Exact partners and ordering: useful algorithms, no PS5 selection

AMD US8330767B2's background equations(2)–(5) give:

```
gx.u = u1-u0;  gx.v = v1-v0
gy.u = u2-u0;  gy.v = v2-v0
```

Its disclosed texture dataflow is coordinates -> derivative generator202 -> singular values210 -> LOD222 / anisotropy220,230 -> texel position/fetch240 -> filter250. Fig5 step510 conditionally skips derivative/SVD calculation when neither mipmapping nor anisotropic filtering is configured. This is a real disclosed sufficient bypass condition, **not** evidence that a one-level resource satisfies it, or that RDNA2/PS5 implements that pipeline.

The Sony spatial example explicitly labels0/1/2 as upper-left/upper-right/lower-left and leaves lower-right3 out. LLPC supplies the following independently executable VALU-derivative convention:

| Comparison model | pixel0 | pixel1 | pixel2 | pixel3 |
|---|---|---|---|---|
| coarse dx | 1−0 | 1−0 | 1−0 | 1−0 |
| coarse dy | 2−0 | 2−0 | 2−0 | 2−0 |
| fine dx | 1−0 | 1−0 | 3−2 | 3−2 |
| fine dy | 2−0 | 3−1 | 2−0 | 3−1 |

`symbolic_obligations.py` parses LLPC's actual FirstDppCtrl/SecondDppCtrl tables and derives these endpoints, rather than hardcoding a presumed hardware texture policy. DPP controls85/0/170/0 are the coarse comparison and245/160/238/68 the fine comparison. This **does not** use DPP FI as a texture inactive-fetch rule. Pixel numbers are not proved PS5 physical SIMD lane IDs; no rule for Wave64's second half is inferred. A source-bound mapping and source-bound A0 pairing choice are still required.

## 2. Inactive inputs and retained registers

LLVM `SIWholeQuadMode.cpp:499–514` propagates WQM to sampling **input uses** while allowing some sample **results** not to execute. That is primary compiler evidence for quad inputs mattering independently of active outputs. It supports, but is not RTL proof of, reading initialized parked operands for supported AMD image instructions. It does not specify A0's inactive-source mux or the value of never-written VGPRs.

The immutable PS27 diagnosis separates:

| State at the dynamic sample | u=v6 | v=v7 |
|---|---|---|
| A, currently sampling | current tap | current tap |
| P, sampled before and retired | last written tap | last written tap |
| O, outer bypass | no established source value | no established source value |
| Z, blur entered but zero samples | established pre-loop value | no established source value |

Z cannot coexist with an A lane under the source zero-trip proof. Established means the shader supplies an operand value, **not that it is finite** or that the hardware sample is defined. O's lack of a launch/shader input is not proof of zero, canonical NaN, hardware clearing, per-read fresh undef, or permission to replace all quad outputs arbitrarily. Initial storage domain and lifetime are separate missing architecture facts.

## 3. Componentwise parked obligations, actually enumerated

For each selected subtraction `C[b,k]-C[a,k]`, operand-establishedness is exactly `established(a,k) AND established(b,k)`. A P endpoint is the last written register bits, never the live lane's new tap or baseUV. The enumeration includes all four choices of active lane, every A/P/O/Z assignment of its three partners, and both comparison models:

- **512 rows**,256 per model.
- **296** rows marked excluded by A/Z zero-trip incompatibility.
- **216** not excluded by that one proof; this is **not** a proof every remaining assignment is reachable.
- Four separate dependency columns dx.u, dx.v, dy.u, dy.v, exact endpoints and parked-value tokens.
- Every whole sample result is explicitly `NOT_CONCLUDED`.

Examples for symbolic ordering0/1/2/3:

* `AOPP`, active0: dx.u/v lack an established O endpoint; dy.u/v preserve P2−A0.
* `APPO`, active0: both derivatives use established A/P operands in both comparison models; O3 does not participate.
* `PAPO`, active1: coarse preserves dx=A1−P0, dy=P2−P0; fine preserves dx but dy depends on O3. This demonstrates why choosing a mode matters.
* `AZPP`, active0: dx.u has both endpoints, dx.v does not; the whole row is source-excluded. It must not be used as a newly admitted shader case.

Undefined dependence in one component can affect LOD and thereby the complete texel result. It cannot retroactively erase an unrelated established subtraction.

## 4. Adjustment enable, disabled path and nonfinites

Sony's uniform correction has the form:

```
D = dx1*dy2 - dx2*dy1
(a,b,c,d) = (dy2/D, -dy1/D, -dx2/D, dx1/D)
(gx',gy') = (a*gx+b*gy, c*gx+d*gy)   # separately for each U/V/W component
```

The finite orthonormal example needs no correction. No NaN/Inf evaluation policy, rounding mandate or descriptor-enable binding follows from that patent. The separate per-pixel patent places scaleX/scaleY after optional grid correction. This warns against identifying every feature called adjustment as one control. It does **not** establish extra operands for A0; a target-specific ordinary-span decode can reject that particular countermodel for its own target.

PAL's declared word2.bit31 is0 for the actual S#, and word3 is0. XY mag/min fields are both1 and mip_filter is1 under that layout. These are arithmetic field facts, not proof that PS5 A0 takes the proposed disabled branch.

The necessary distinction is an architectural bypass mux versus arithmetic transformation. The executed binary32 IEEE-reference illustration has gradient pair `(3,+Inf)`:

* True bypass preserves `(3,+Inf)`.
* Evaluating an identity matrix gives `(NaN,+Inf)` because its off-diagonal zero product need not vanish for infinity.
* Evaluating a zero matrix gives `(NaN,NaN)`.

Finite control `(3,5)` distinguishes zero matrix from bypass as well. **These are CPU mathematical counterexamples, not AMD/PS5 measurements or a proposed emulator.** Source hardware may use a different FP format, zero-product policy, sanitization or short-circuiting; that must be recovered, not guessed.

Even a proved adjustment bypass only forwards *raw* gradients to the ordinary texture pipeline. It does not automatically disable gradient generation or prove ordinary coordinates/result are unaffected by NaN/Inf. AMD's disclosed dataflow makes anisotropic position selection another dependency to consider. One mip and equal min/mag settings do not supply a special-value or no-side-effect contract.

## 5. Formal closure interface and PS5 applicability

`contract.json` lists six concrete obligations. The parent can close the source algorithm by supplying:

1. A0 address layout, physical quad mapping and endpoint functions.
2. Inactive-source forwarding separately for initialized P and never-written O.
3. Never-written bitvector domain, lifetime/consistency and any architecturally permitted unconstrained behavior.
4. Actual adjustment gate, true disabled-path evaluation, arithmetic/special-value policy and any other adjustment controls.
5. Alternatively, a complete gradient noninterference proof: for fixed valid coordinates/resource/sampler, `Sample(c,g1,D)==Sample(c,g2,D)` for **all permitted** gradient states, including nonfinites, status/side effects, address/tap/weight selection and actual producer aliases.
6. Separately, valid native derivative/helper convergence and preservation of original EXEC-masked writes.

The conditional algorithm evaluates exact source-proved endpoint subtractions on the dynamic register snapshot, then a proved adjustment branch, then the proved sampler pipeline. It is not fixedLOD, zero seeding, Grad(baseUV), whole-quad undef or a relaxed admission rule.

Existing independent routes `t_94f020a2` (authorized local toolchain) and `t_1a8ea4d1` (public implementation provenance) already own target/opcode compatibility. New hints were posted promptly to the parent; the public sibling was given the independent official ROCm rocjitsu sample/LOD route. No duplicate producer task or user-input blocker is created. The parent must join actual target evidence rather than treating patent authorship or a desktop compiler as a PS5 bridge. Completion of this evidence card does not authorize completion of the shader proof.

## Reproduction and verification

From this private worktree root:

```sh
unset PYTHONPATH PYTHONHOME
py -3.12 -m pip install --no-deps --target crates/sv-shader/evidence/ps27-texture-semantics/_cache/python pypdf==6.5.0
py -3.12 -B crates/sv-shader/evidence/ps27-texture-semantics/collect_sources.py
py -3.12 -B crates/sv-shader/evidence/ps27-texture-semantics/symbolic_obligations.py
```

The first command installs only a local ignored extraction dependency. Downloads/extractions remain in `_cache/`, not shared caches or git. The collector refuses a changed original-source hash against existing `sources.json`; Google Patents HTML is discovery metadata while the PDF is the stable evidence pin. PDF OCR can be imperfect, so formulas were cross-checked against the publisher's HTML description and cited PDF sections. `symbolic-receipt.json` records actual generated table hash, counts, source-derived pair arrays, field extraction, reference arithmetic counterexamples and PDF-page locator searches. The scripts do not claim a hardware witness, source instruction interpretation or test-suite execution.
