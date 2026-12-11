# PS27 selected sampled-source closure

**Disposition: source facts recovered; shader acceptance remains false.**

This is the static prerequisite result for `t_e41483b0`, not a lowering prescription.
The original scene/post/display root families below really do request one mip;
this is stronger than observing a native one-level allocation. It still does **not**
establish the result of PS5 opcode `0xa0` for an undefined/NaN derived gradient,
and it does not make the mask-driven outer split quad-uniform. Keep the existing
fullquad-seed refusal. No fixed-LOD substitution, zero seed, recomputed parked
coordinates, shader change, or config8 exclusion is authorized by this report.

Machine-readable decision and remaining gaps: [`contract.json`](contract.json).
Producer classification: [`selected-producers.tsv`](selected-producers.tsv).

## Authority and reproduction

Base `55a2471e`, descendant of coherent `7cefa165`. All CPU addresses below are
original PS5 ELF virtual addresses, not PE RVAs and not Scarlett addresses.
`collect.py` decodes complete functions first, then selects instruction excerpts;
it records whole-function byte-span hashes but never emits encoded title/shader
bytes. The original bulk pseudo-C omits much of `062A1300`; its raw switch labels
are not used as authority.

```sh
python crates/sv-shader/evidence/ps27-source-closure/collect.py
```

This is read-only static evidence collection, not a test suite. It reads the local
original ELF/archive and the parent's freshly extracted SGA. It writes metadata
and decoded CPU instructions only inside this directory. No GPU, window, title,
renderer mirror, shared build cache, SDK download or network lookup was used.
`source-receipt.json` pins inputs, exact function spans, per-span SHA-256, the
numeric view-request seeds and generated-table hashes. Local reference identities
and exact spans are in `local-reference-receipt.json`; SDK/header/PDF content is
not copied into git.

| Input | SHA-256 |
|---|---|
| Original ELF `D:/SkylineVice/_decomp/ps5-retail/eboot.elf` | `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` |
| Original `F:/GTAVIPS5/shaders.rpf` | `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788` |
| PS27 SGA, base member `0x40000`, key `734c34ed9656097d` | `c7b447ee7fea1cd58913b28411364cc12d4a1400398b2afbd8fe2dda8c104e91` |
| Header, SGA `[16,368)` | `99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36` |
| Code, SGA `[368,1248)` | `ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c` |

## 1. What config8 actually samples

Constructor configuration8 is hash `12C2BF49`, selector2,
`DirectionalWithMask`, VS3/PS27. Authority:
`55a2471e:crates/skylinevice-arena-host/src/post/native_post/diagnosis/data/blur-configs.tsv:8`
and constructor store `039458C4`. The same diagnosis's
`data/semantic-routes.tsv:1017..1018,1021..1022` maps mask `0E3738BB` to
`USER[0]+0x0`, and sampled source `CA9160AC` to `USER[0]+0x40`.
The failing lowerer's missing reflection is not treated as missing access.

For the seven-qword tuple `S=(A,B,C,D,E,F,G)`:

- Wrapper identity/extent comes from `G ?: A` (`062A1330..1347`).
- Sampled record comes from **`G ? [ [G+8]+0x28 ] : (C ? C : [ [A+8]+0x28 ])`**
  (`062A1F35..1F5C`, zero-C out-of-line arm `062A24A6..24AF`).
- C is already a sampled-record override; it is not another colour wrapper.
- D is the next colour destination. After the draw call returns, the original
  unconditionally publishes `P(S)=(D,E,F,A,B,C,0)` (`062A2AC6..2AEE`);
  there is no success-result test in that caller. This is not an image copy.
  A native recorder refusal must abort its transaction rather than fabricate
  an initialized output merely by reproducing that CPU swap.
- Raw technique1 optionally draws config9 first, publishes P and rebinds source
  (`062A23D1..24A6`, `062A2A28..2A7C`). Therefore a prepass-enabled config8 samples
  the newly produced source, not the prepass's original input.
- Final selection at `062A2A87..2AA0` chooses config8 iff the resolved mask is
  nonnull, otherwise config7/1 according to the original vignette byte. Actual
  draw is `062A2ABD`. **`062A2403` is the config9 prepass, not the config8 draw.**

The selector's mask origin is explicit: `062A156A..1571` copies params+A8 to
RBP-190, and `062A1FCA` loads that slot into R15 used at `062A2A9D`.
The prepass flag is copied from params+80 at `062A14F6..1527`.

The original shader confirms separate dataflow: `s_load_dwordx8@0x34` loads the
mask descriptor, `image_sample_lz@0x84` reads it, and its result participates in
`v_cmpx_gt_f32@0xf0`. `s_load_dwordx8@0xd0` loads the CA9160AC descriptor used by
`image_sample_lz@0x10c` and `image_sample_a@0x1d0`. Thus properties of CA9160AC's
colour pixels do **not** by themselves constrain the outer mask predicate.

The CPU constant recipe publishes the wrapper mip lane only when C is absent
(`062A1E01..1E28`). It does not initialize shader v6/v7 for bypassed lanes, and
it does not rewrite every T# to an explicit level. Do not equate that scalar lane,
the view's base mip and the instruction's implicit derivative/LOD.

## 2. Selected producer graph, without draw-count parity shortcuts

`selected-producers.tsv` distinguishes the complete selected outer/UI/footage
wrapper routes inspected here from unrelated callers. These are static possible
edges, not a claim that every optional branch ran on a captured first frame.
The receipt inventories all 32 prepare/layer/raw calls in those decoded functions.

- Main frame calls at `0384074A/07B7` use the scene tuple. `0384D044` uses staging
  with mode1; `03852F7F` uses staging with mode2. All can reach positive directional
  layer1, subject to a resolved nonnull mask.
- For ordinary modes, `062B3791..37CD` clears layer1's `+2` byte and calls raw1 on
  the caller tuple. Earlier layer0 may already have written/published into it.
- For mode1/2, **the source is not always private**. With layer1+2 zero,
  `062B3934..399E` selects the caller tuple, first flushing an active private
  accumulation if needed. With layer1+2 nonzero, `062B3AF0..3B67` uses the private
  tuple, copying caller input into it if not already active. Both join raw1 at
  `062B3B67`. The private seed is `(B3D1240,0,0,B3D1248,0,0,0)`
  (`062B343B..3470`, including the zeroing of YMM1).
- The ten raw calls directly inside `03837D00` are raw0, except `0385272A`, which
  is raw2. They are possible prior writers, not direct config8 producers.
- Footage's `062BC845` passes zero in all five mask-resolution arguments to
  `062B3070`; that prepared route cannot select config8. Entity kinds requiring a
  missing mask get strength0; kind0 also receives a null mask.
- Ordered UI is **different**: `018E5753` passes RBX as arg3. It can hold the
  optional composite-produced mask (original pseudo-C `018E4F80.c:327..333,410..418`;
  the original instruction receipt preserves the nonzero-capable argument).
  Kind2 can therefore reach config8 at `018E57D8` through mode4. Zeroing args4..7
  is not proof that arg3 is zero. Its external sampled source is a remaining
  event/generation join, not silently equated to a scene root.

Initial scene seed (`038389B7..8A32`) is
`(BF1A3A0,BF1A3A8,0,BF0F148,BF0F150,0,0)`.
Staging seed (`0384C2EF..377`) uses the tail primary as A and the selected output
as D; a resize arm changes B/D/E to `BF1A620/CD26080/BF0F210`.
`0384C3AB` can install the working image in G. The subsequent direct swaps,
by-reference temporal/composite/blur writers, C aliases and `0385254C` G store
must be followed by actual branch-qualified identity. No claim is made that the
register stored at that latter site is nonzero on every incoming path.

The five colour-pyramid root/companion arrays (`BF0F220/BF0F250` or
`BF0F2E0/BF0F310`) are supplied to general raw0 analysis/synthesis. Their existence
is not proof that config8 samples a five-level T#: directional raw1 samples the
current tuple selected above. The previous raw0 event can, however, change that
tuple's current image or contents before raw1.

## 3. Original resource/range facts, not native-allocation inference

The following literal **one-mip original descriptions** are recovered from the
ELF. Exact instructions are in `cpu-excerpts.txt`; `root-references.tsv` resolves
the listed RIP-relative publications. `contract.json` retains their scope limits.

| Root / role | Original producer | Original format | Default sampled T# base/last |
|---|---|---|---|
| `BF1A3A0`, scene initial A | `04236C7B..6D58`; backing call `04236D03` | engine0A | 0/0 |
| `BF0F148`, scene initial D | `03FD1253..12D4`; factory `03FD12C3` | engine0A | 0/0 |
| `CD4E250`, staging initial A | `04238ACE..8B49`; factory `04238B38` | `18 | (2*HDR)` | 0/0 for original HDR0/1 descriptions |
| `CD26080`, resize staging D | `03FD1332..13B4`; factory `03FD13A3` | `18 | (2*HDR)` | same |
| `B3D1240/1248`, private accumulation pair | retained description `03FD0BE8..0C0D`, factories `03FD10CC/110E`, publications `10D5/111D` | `18 | (2*HDR)` | same |
| `BF0E1D0`, working override | address passed at `03864E0D`, call `03864E2E` → `03868C8A` → `03868D90` | `18 | (2*HDR)` | same |
| primary `E7BBB58[index]` | description `0851DEFA..DF14`, slots `0851DF53..DF74` → backing `08521951` and wrapper publication | configured byte `E7BBA94` | 0/0 |
| `BF1A5B0`, HDR/transient override | `04238C89..8D36`; factory `04238D2D` | engine1A | 0/0 |

The descriptions set one layer/kind1 and mip-count byte+0A=1. The ordinary colour
roots use0A=RGBA16F; 18/1A map to packed10-bit UNORM / packed11-11-10 unsigned float
in the existing shared engine format table
`55a2471e:crates/sv-vkcore/src/vk_formats.rs:57,66..69`. These names are a shared
format interpretation, not a new format substitution.

The range derivation is explicit:

1. `01BCC370` copies the original description to backing+56; description+0A is
   backing+66. This is the mip count read by normalization.
2. Default requests use base0/count15/layer0/count4095. For ordinary backings,
   `01BC81A6` loads the base/count portion from `09AB89A0`, then fills kind.
   Transient construction at `040D45F7..4638` uses `09AB0C60={2,0,15,0}` and clears
   request+14 onward. Both call `01BCABF0`.
3. `01BCABF0..AC2B` clamps base/count against backing+66. A one-level backing
   normalizes to base0/count1. Alias constructors must normalize **their own**
   requests too; the literal count15 is not fifteen existing mips.
4. `01BCB047..B05D` first excludes the MSAA type pair (word3 type14/15).
   For these single-sample, one-layer, kind1 original descriptions, sample-count
   byte+9=0 and the unforced dimension branch in `00219770` selects type9;
   it is not that excluded type pair. `01BCB05F..B092` then writes base bits12..15 as
   `max(request.base,request.u32(+14))` and last bits16..19 as
   `request.base+request.count-1`. With the original default override0 this is0/0.

These are derived range facts, not a dump of a live descriptor. Dynamic GPU base,
pitch and transient materialization are not file-backed constants. A descriptor
can also be unmaterialized/zero before its allocation is ready. Explicit C/E/F
aliases must retain their actual backing/range/generation; the arbitrary ordered-UI
source and every by-reference temporal alias have **not** been proved to be one
of the listed default publications. That is stated as a separate partial join in
`CONFIG8-ALL-SOURCE-RANGES`, not hidden behind the known root table.

### Initialization is not pixel uniformity

Mapped creators supply zero RGBA clear metadata. `01BCC370` records logical colour
only for flags intersecting60h (instruction tail `01BCC466..C4A0`); the per-slot
constructor also seeds positive-zero RGBA (`08521908..1920`). This is **not** an
executed image-clear witness. It neither proves untouched first-frame pixel
coverage initialized nor proves a later source spatially constant after actual
scene, composite, temporal, raw0 or config9 writes. Native plans must retain the
actual first writer and successful publication for the selected generation.
A logical clear, image creation, or tuple publication is not a replacement for it.

## 4. Why these facts do not close the derivative guard

The sample_a S# is `[00000092,00fff000,06500000,00000000]`, constructed in PS27
`0x44..0x70` and used at1D0. Under the primary PAL bitfield layout
`gfx10_sq_ko_reg.h:497..563`: min/mag bilinear, mip point, max-aniso0;
MIN_LOD raw0/MAX_LOD rawFFF; derivative-adjust-enable word2bit31=0, values word3=0.
That identifies field values. It does **not** give a PS5 instruction execution rule.
In particular disabled adjustment must not be interpreted as a zero Scarlett
matrix, or as proof that PS5 `_a` is ordinary `image_sample`.

Even after granting an original base=last=0 for **every** source, the tempting
proof only says: for ordinary finite derivatives, a single available level and
identical min/mag filters remove ordinary mip/filter-choice variation. It says
nothing about how an undocumented opcode consumes never-written neighbors,
whether gradient evaluation produces NaN/Inf, or whether the result of such an
access remains an ordinary level0 filtered texel. No local authoritative source
recovered here specifies those cases. Therefore it is not a sufficient equivalence
proof, and fixed LOD is not proposed.

Nor is the outer split uniform: config8 CPU admission tests pointer presence, not
mask pixel values. `062B3070` resolves per-layer kind2/3/4/5 masks from supplied
resource arguments. No recovered mask producer forces every sampled quad to one
side of PS27's f0 threshold. Scalar settings do not turn a spatial sample into a
uniform value. Even an outer-uniform quad can later retire lanes at1B0; those
lanes retain their last written v6/v7 and cannot be replaced with fresh coordinates.
The parent's header/EXEC proof remains controlling for never-written lanes.
The v6/v7 address interpretation is the existing decoder's model, not an
authoritative PS5 opcode-layout specification. The missing contract also includes
the complete A0 address operand count/layout and quad lane ordering, not merely
a choice of derivative formulas after assuming the ordinary base-op layout.

## 5. Authorized local reference search result

No authoritative PS5 compiler/SDK description of the needed opcode semantics was
recovered from the searched loose local corpus. This is a bounded negative result,
not a claim that such documentation does not exist.

- Primary AMD RDNA2 guide SHA `22aec03f...d44795`: local text `2805..2814`
  describes ordinary LOD/derivative suffixes but not opcodeA0's needed contract.
- Primary PAL generated header `497..563` establishes adjust field layout only.
- Authorized offline GDKX `dxc-xbox-intrinsics.md:1662..1688` explicitly covers
  **Xbox Series X|S** gradient adjustments/S1.6 matrix. It is not PS5 evidence.
- Local Kyty `ImageOps.cpp:144..158` supplies names/adjust flags, not authoritative
  PS5 inactive-VGPR semantics.
- Local AnyPS5 `docs/dev/debt/shader.md:95` limits its A-vs-ordinary measurement to
  **PC gfx1036**, and explicitly leaves PS5 gfx1013 unmeasured. It does not measure
  the partial-EXEC/never-written/NaN cases needed here.

The search boundary and full hashes are in `local-reference-receipt.json`.
Other mounts and opaque archives were not silently treated as searched, and no
leaked SDK was downloaded. Further root-range recovery cannot by itself fill the
missing PS5 undefined-gradient/disabled-adjust contract.

## Handoff

Consume `contract.json` with `shader_acceptance=false`. The precise blocking fact
is **`PS27-A-DISABLED-UNDEFINED-GRADIENT`**, together with the lane-pairing rule
needed to preserve all defined parked-lane contributions. The original one-level
root facts and mask/source separation are now source-pinned, but neither offered
closure route is proved. `CONFIG8-ALL-SOURCE-RANGES` separately marks the remaining
per-event alias/content join rather than presenting a partial root census as all
admitted-source proof. The evidence deliverable is complete; PS27 remains blocked
at the existing correct seed refusal.
